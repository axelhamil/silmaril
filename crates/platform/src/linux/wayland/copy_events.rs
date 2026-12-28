//! What ext-image-copy-capture answers: the images it can fill, and how each copy went.

use std::time::Duration;

use wayland_client::{Connection, Dispatch, QueueHandle, WEnum, delegate_noop};
use wayland_protocols::ext::image_capture_source::v1::client::{
    ext_foreign_toplevel_image_capture_source_manager_v1::ExtForeignToplevelImageCaptureSourceManagerV1,
    ext_image_capture_source_v1::ExtImageCaptureSourceV1,
};
use wayland_protocols::ext::image_copy_capture::v1::client::{
    ext_image_copy_capture_frame_v1::{self, ExtImageCopyCaptureFrameV1, FailureReason},
    ext_image_copy_capture_manager_v1::ExtImageCopyCaptureManagerV1,
    ext_image_copy_capture_session_v1::{self, ExtImageCopyCaptureSessionV1},
};

use super::State;

#[derive(Default)]
pub struct SessionState {
    pub serial: u64,
    pub constraints: Option<Constraints>,
    /// Size of the images.
    pub size: (u32, u32),
    pub stopped: bool,
    incoming: Constraints,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Constraints {
    pub width: u32,
    pub height: u32,
    pub shm: Vec<u32>,
    pub dmabuf: Vec<(u32, Vec<u64>)>,
    /// Graphics card of the compositor.
    pub card: Option<u64>,
}

#[derive(Default)]
pub struct FrameState {
    pub serial: u64,
    pub copied_at: Duration,
    pub outcome: Option<Result<(), WEnum<FailureReason>>>,
}

pub struct Serial(pub u64);

impl SessionState {
    pub fn new(serial: u64) -> Self {
        Self { serial, ..Self::default() }
    }
}

delegate_noop!(State: ignore ExtImageCaptureSourceV1);
delegate_noop!(State: ignore ExtForeignToplevelImageCaptureSourceManagerV1);
delegate_noop!(State: ignore ExtImageCopyCaptureManagerV1);

impl Dispatch<ExtImageCopyCaptureSessionV1, Serial> for State {
    fn event(
        state: &mut Self,
        _: &ExtImageCopyCaptureSessionV1,
        event: ext_image_copy_capture_session_v1::Event,
        serial: &Serial,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use ext_image_copy_capture_session_v1::Event;

        let session = &mut state.session;
        if session.serial != serial.0 {
            return;
        }

        match event {
            Event::BufferSize { width, height } => {
                session.incoming.width = width;
                session.incoming.height = height;
            }
            Event::ShmFormat { format } => session.incoming.shm.push(format.into()),
            Event::DmabufDevice { device } => {
                session.incoming.card = device.try_into().ok().map(u64::from_ne_bytes);
            }
            Event::DmabufFormat { format, modifiers } => {
                let modifiers = modifiers.chunks_exact(8).filter_map(|chunk| chunk.try_into().ok());
                session.incoming.dmabuf.push((format, modifiers.map(u64::from_ne_bytes).collect()));
            }
            Event::Done => {
                let constraints = std::mem::take(&mut session.incoming);
                session.size = (constraints.width, constraints.height);
                session.constraints = Some(constraints);
            }
            Event::Stopped => session.stopped = true,
            _ => {}
        }
    }
}

impl Dispatch<ExtImageCopyCaptureFrameV1, Serial> for State {
    fn event(
        state: &mut Self,
        _: &ExtImageCopyCaptureFrameV1,
        event: ext_image_copy_capture_frame_v1::Event,
        serial: &Serial,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use ext_image_copy_capture_frame_v1::Event;

        let frame = &mut state.frame;
        if frame.serial != serial.0 {
            return;
        }

        match event {
            Event::PresentationTime { tv_sec_hi, tv_sec_lo, tv_nsec } => {
                frame.copied_at = Duration::new((u64::from(tv_sec_hi) << 32) | u64::from(tv_sec_lo), tv_nsec);
            }
            Event::Ready => frame.outcome = Some(Ok(())),
            Event::Failed { reason } => frame.outcome = Some(Err(reason)),
            _ => {}
        }
    }
}
