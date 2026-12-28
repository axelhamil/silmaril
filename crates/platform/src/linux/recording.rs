//! A recording that a service of the session bus runs for us, until one of the two ends it.

use std::cell::RefCell;
use std::time::Duration;

use async_io::Timer;
use futures_lite::{StreamExt, future};
use zbus::Message;
use zbus::blocking::{Connection, Proxy};
use zbus::proxy::SignalStream;
use zbus::zvariant::OwnedObjectPath;

use super::pipewire::RecordingSession;

const PATIENCE: Duration = Duration::from_secs(5);

/// Its `Closed` signal tells that the service ended it.
pub struct BusSession {
    proxy: Proxy<'static>,
    /// The method that ends it.
    end: &'static str,
    closed: RefCell<SignalStream<'static>>,
}

impl BusSession {
    pub fn new(
        bus: &Connection,
        service: &'static str,
        path: OwnedObjectPath,
        interface: &'static str,
        end: &'static str,
    ) -> anyhow::Result<Self> {
        let proxy = Proxy::new(bus, service, path, interface)?;
        let closed = RefCell::new(future::block_on(proxy.inner().receive_signal("Closed"))?);

        Ok(Self { proxy, end, closed })
    }

    /// Waits for `signal`. `None` when the service ends the recording first, or is silent.
    pub fn first(&self, signal: &mut SignalStream<'static>) -> Option<Message> {
        let mut closed = self.closed.borrow_mut();
        let is_over = async {
            let is_closed = async { drop(closed.next().await) };
            let is_silent = async {
                Timer::after(PATIENCE).await;
            };
            future::or(is_closed, is_silent).await;
            None
        };

        future::block_on(future::or(signal.next(), is_over))
    }

    pub fn proxy(&self) -> &Proxy<'static> {
        &self.proxy
    }
}

impl RecordingSession for BusSession {
    fn is_closed(&self) -> bool {
        let mut closed = self.closed.borrow_mut();
        future::block_on(future::poll_once(closed.next())).is_some()
    }
}

impl Drop for BusSession {
    fn drop(&mut self) {
        if let Err(error) = self.proxy.call_method(self.end, &()) {
            log::debug!("the recording was already closed: {error}");
        }
    }
}
