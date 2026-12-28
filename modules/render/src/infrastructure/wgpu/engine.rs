//! What every engine shares: where it stands, a load that no frame waits for, and the wait before it goes.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

use anyhow::anyhow;

/// Where an engine the settings ask for stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EngineState {
    /// Frames are rendered without it meanwhile.
    Loading,
    Running,
    /// It cannot run, and why.
    Unavailable(String),
}

/// A load on a thread of its own. Dropping it waits for the thread: left alone, it would outlive the device it was given,
/// or the process itself.
pub(crate) struct BackgroundLoad<T>(Option<JoinHandle<anyhow::Result<T>>>);

impl<T> BackgroundLoad<T> {
    pub fn start(name: &str, load: impl FnOnce() -> anyhow::Result<T> + Send + 'static) -> anyhow::Result<Self>
    where
        T: Send + 'static,
    {
        let thread = std::thread::Builder::new().name(name.to_owned()).spawn(load)?;

        Ok(Self(Some(thread)))
    }

    /// What it loaded, given once, when the thread is over.
    pub fn take(&mut self) -> Option<anyhow::Result<T>> {
        let thread = self.0.take_if(|thread| thread.is_finished())?;

        Some(thread.join().unwrap_or_else(|_| Err(anyhow!("its load crashed"))))
    }

    /// Whether dropping it now would wait.
    pub fn is_busy(&self) -> bool {
        self.0.as_ref().is_some_and(|thread| !thread.is_finished())
    }
}

impl<T> Drop for BackgroundLoad<T> {
    fn drop(&mut self) {
        if let Some(thread) = self.0.take() {
            drop(thread.join());
        }
    }
}

/// Held while an engine takes its video memory: RTX Video checks that enough is free, then uses it, and the network
/// must not take it in between.
pub(crate) fn take_video_memory() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());

    TURN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// To call before an engine frees its buffers: the last frames may still read them.
pub(crate) fn wait_for_last_frames(device: &wgpu::Device, engine: &str) {
    if let Err(error) = device.poll(wgpu::PollType::wait_indefinitely()) {
        log::error!("the GPU did not finish before {engine} was dropped: {error}");
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    fn wait<T>(load: &mut BackgroundLoad<T>) -> anyhow::Result<T> {
        while load.is_busy() {
            std::thread::yield_now();
        }
        load.take().expect("the thread is over")
    }

    #[test]
    fn a_load_is_given_once_and_only_when_it_is_over() {
        let (finish, is_asked) = mpsc::channel();
        let mut load = BackgroundLoad::start("test", move || Ok(is_asked.recv()?)).expect("starts");

        assert!(load.is_busy() && load.take().is_none());
        finish.send(7).expect("the thread listens");

        assert_eq!(wait(&mut load).expect("loads"), 7);
        assert!(!load.is_busy() && load.take().is_none());
    }

    #[test]
    fn a_crash_is_an_error() {
        let mut load = BackgroundLoad::<()>::start("test", || panic!("on purpose")).expect("starts");

        assert!(wait(&mut load).is_err());
    }
}
