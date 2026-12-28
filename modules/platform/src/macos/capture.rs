//! Captures one window with ScreenCaptureKit and hands its frames to wgpu without a copy.

use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use anyhow::{Context, anyhow, bail, ensure};
use block2::RcBlock;
use dispatch2::{DispatchQueue, DispatchRetained};
use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{AllocAnyThread, DefinedClass, define_class, msg_send};
use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType};
use objc2_core_graphics::kCGColorSpaceSRGB;
use objc2_core_media::{CMSampleBuffer, kCMTimeZero};
use objc2_core_video::{
    CVPixelBuffer, CVPixelBufferGetHeight, CVPixelBufferGetIOSurface, CVPixelBufferGetPixelFormatType,
    CVPixelBufferGetWidth, kCVPixelFormatType_32BGRA,
};
use objc2_foundation::NSError;
use objc2_metal::{MTLDevice, MTLPixelFormat, MTLTextureDescriptor, MTLTextureType, MTLTextureUsage};
use objc2_screen_capture_kit::{
    SCCaptureResolutionType, SCContentFilter, SCFrameStatus, SCShareableContent, SCStream, SCStreamConfiguration,
    SCStreamDelegate, SCStreamErrorCode, SCStreamFrameInfoStatus, SCStreamOutput, SCStreamOutputType, SCWindow,
};
use wgpu::hal;

/// ScreenCaptureKit answers in milliseconds; past this it is stuck.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(10);
const STOP_TIMEOUT: Duration = Duration::from_secs(1);

/// Surfaces that ScreenCaptureKit cycles through: the last frame, the next one, and those the GPU still reads.
const QUEUE_DEPTH: isize = 6;

/// An object handed from a ScreenCaptureKit queue to the main thread.
struct Handover<T>(T);

// SAFETY: an `SCWindow` is a read-only snapshot, with an atomic reference count and no thread affinity.
unsafe impl Send for Handover<Retained<SCWindow>> {}
// SAFETY: the pixels are never written once delivered, and the buffer has an atomic reference count and no thread
// affinity.
unsafe impl Send for Handover<CFRetained<CVPixelBuffer>> {}
// SAFETY: see `Send`, shared access only reads.
unsafe impl Sync for Handover<CFRetained<CVPixelBuffer>> {}

/// A captured frame. Its surface goes back to ScreenCaptureKit when this drops.
pub struct Frame(Handover<CFRetained<CVPixelBuffer>>);

pub enum Stop {
    /// The user ended the sharing from the menu bar.
    ByUser,
    Failed(String),
}

#[derive(Default)]
struct Shared {
    frame: Option<Frame>,
    stop: Option<Stop>,
}

define_class!(
    // SAFETY: `NSObject` has no subclassing requirement, and the class does not implement `Drop`.
    #[unsafe(super(NSObject))]
    #[name = "SilmarilStreamReceiver"]
    #[ivars = Arc<Mutex<Shared>>]
    struct Receiver;

    // SAFETY: `NSObjectProtocol` has no safety requirement.
    unsafe impl NSObjectProtocol for Receiver {}

    // SAFETY: the signature is the one of the protocol.
    unsafe impl SCStreamOutput for Receiver {
        #[unsafe(method(stream:didOutputSampleBuffer:ofType:))]
        fn did_output(&self, _stream: &SCStream, sample: &CMSampleBuffer, kind: SCStreamOutputType) {
            if kind != SCStreamOutputType::Screen || !is_complete(sample) {
                return;
            }

            // SAFETY: the sample buffer is valid during the callback, and the result is retained.
            let Some(pixels) = (unsafe { sample.image_buffer() }) else { return };

            lock(self.ivars()).frame = Some(Frame(Handover(pixels)));
            wake_main_thread();
        }
    }

    // SAFETY: the signature is the one of the protocol.
    unsafe impl SCStreamDelegate for Receiver {
        #[unsafe(method(stream:didStopWithError:))]
        fn did_stop(&self, _stream: &SCStream, error: &NSError) {
            lock(self.ivars()).stop = Some(stop_reason(error));
            wake_main_thread();
        }
    }
);

impl Receiver {
    fn new(shared: Arc<Mutex<Shared>>) -> Retained<Self> {
        let this = Self::alloc().set_ivars(shared);
        // SAFETY: `init` of `NSObject` takes no argument and returns the object.
        unsafe { msg_send![super(this), init] }
    }
}

pub struct Capture {
    stream: Retained<SCStream>,
    shared: Arc<Mutex<Shared>>,
    configured: (u32, u32),
    requested: (u32, u32),
    _receiver: Retained<Receiver>,
    _queue: DispatchRetained<DispatchQueue>,
}

impl Capture {
    /// Starts capturing the window at `size`, in pixels.
    pub fn start(window: u32, size: (u32, u32)) -> anyhow::Result<Self> {
        let window = find_window(window)?;
        // SAFETY: the window comes from ScreenCaptureKit.
        let filter = unsafe { SCContentFilter::initWithDesktopIndependentWindow(SCContentFilter::alloc(), &window) };

        let shared = Arc::<Mutex<Shared>>::default();
        let receiver = Receiver::new(Arc::clone(&shared));
        let queue = DispatchQueue::new("silmaril.capture", None);

        // SAFETY: the receiver implements the delegate protocol and lives as long as the stream.
        let stream = unsafe {
            SCStream::initWithFilter_configuration_delegate(
                SCStream::alloc(),
                &filter,
                &configuration(size),
                Some(ProtocolObject::from_ref(&*receiver)),
            )
        };
        // SAFETY: the receiver only touches state behind a mutex, any serial queue may call it.
        let added = unsafe {
            stream.addStreamOutput_type_sampleHandlerQueue_error(
                ProtocolObject::from_ref(&*receiver),
                SCStreamOutputType::Screen,
                Some(&queue),
            )
        };
        added.map_err(|error| anyhow!("cannot receive the frames of the window: {}", describe(&error)))?;

        let capture = Self { stream, shared, configured: size, requested: size, _receiver: receiver, _queue: queue };
        capture.wait_for_start()?;
        Ok(capture)
    }

    pub fn take_frame(&self) -> Option<Frame> {
        lock(&self.shared).frame.take()
    }

    pub fn take_stop(&self) -> Option<Stop> {
        lock(&self.shared).stop.take()
    }

    /// Follows the size of the window. Called regularly: the stream is only reconfigured once the size settles, since
    /// doing it at each step of a resize stalls the capture.
    pub fn follow_size(&mut self, size: (u32, u32)) {
        let settled = size == self.requested;
        self.requested = size;

        if !settled || size == self.configured {
            return;
        }

        self.configured = size;
        let done = RcBlock::new(|error: *mut NSError| {
            if let Some(reason) = failure(error) {
                log::warn!("the capture kept its previous size: {reason}");
            }
        });
        // SAFETY: the configuration is complete, and the block has the expected signature.
        unsafe { self.stream.updateConfiguration_completionHandler(&configuration(size), Some(&done)) };
    }

    fn wait_for_start(&self) -> anyhow::Result<()> {
        let (sender, receiver) = mpsc::channel();
        let done = RcBlock::new(move |error: *mut NSError| {
            let _ = sender.send(failure(error));
        });
        // SAFETY: the block has the expected signature and only uses a channel, from any thread.
        unsafe { self.stream.startCaptureWithCompletionHandler(Some(&done)) };

        let failure = receiver.recv_timeout(ANSWER_TIMEOUT).context("ScreenCaptureKit did not start the capture")?;
        match failure {
            Some(reason) => bail!("cannot capture the window: {reason}"),
            None => Ok(()),
        }
    }
}

impl Drop for Capture {
    /// Waits for the end, so that no callback reaches a receiver that is gone.
    fn drop(&mut self) {
        let (sender, receiver) = mpsc::channel();
        let done = RcBlock::new(move |_: *mut NSError| {
            let _ = sender.send(());
        });
        // SAFETY: the block has the expected signature and only uses a channel, from any thread.
        unsafe { self.stream.stopCaptureWithCompletionHandler(Some(&done)) };

        if receiver.recv_timeout(STOP_TIMEOUT).is_err() {
            log::warn!("ScreenCaptureKit did not confirm the end of the capture");
        }
    }
}

impl Frame {
    /// Wraps the surface of the frame in a texture. The surface stays out of the capture queue until wgpu, GPU work
    /// included, is done with the texture.
    pub fn into_texture(self, device: &wgpu::Device) -> anyhow::Result<wgpu::Texture> {
        let pixels = &self.0.0;
        ensure!(CVPixelBufferGetPixelFormatType(pixels) == kCVPixelFormatType_32BGRA, "the frame is not in BGRA");

        let surface = CVPixelBufferGetIOSurface(Some(pixels)).context("the frame has no IOSurface")?;
        let (width, height) = (CVPixelBufferGetWidth(pixels), CVPixelBufferGetHeight(pixels));
        let size = wgpu::Extent3d { width: width.try_into()?, height: height.try_into()?, depth_or_array_layers: 1 };

        // SAFETY: the size is the one of an existing surface.
        let descriptor = unsafe {
            MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
                MTLPixelFormat::BGRA8Unorm,
                width,
                height,
                false,
            )
        };
        descriptor.setUsage(MTLTextureUsage::ShaderRead);

        // SAFETY: the raw device is only used to create a texture.
        let hal_device = unsafe { device.as_hal::<hal::api::Metal>() }.context("the device does not run on Metal")?;
        let texture = hal_device
            .raw_device()
            .newTextureWithDescriptor_iosurface_plane(&descriptor, &surface, 0)
            .context("Metal refused the surface of the frame")?;
        drop(hal_device);

        let copy_size = hal::CopyExtent { width: size.width, height: size.height, depth: 1 };
        // SAFETY: the texture comes from this device, and the arguments repeat its descriptor.
        let hal_texture = unsafe {
            hal::metal::Device::texture_from_raw(
                texture,
                wgpu::TextureFormat::Bgra8Unorm,
                MTLTextureType::Type2D,
                1,
                1,
                copy_size,
                Some(Box::new(move || drop(self))),
            )
        };

        let descriptor = wgpu::TextureDescriptor {
            label: Some("captured frame"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Bgra8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        };
        // SAFETY: the texture respects the descriptor, and ScreenCaptureKit has finished writing a complete frame.
        Ok(unsafe {
            device.create_texture_from_hal::<hal::api::Metal>(
                hal_texture,
                &descriptor,
                wgpu::TextureUses::RESOURCE,
                true,
            )
        })
    }
}

fn configuration((width, height): (u32, u32)) -> Retained<SCStreamConfiguration> {
    // SAFETY: a new configuration is valid, the setters get values of the documented ranges, and the constants are
    // initialized when their framework loads.
    unsafe {
        let configuration = SCStreamConfiguration::new();
        configuration.setWidth(width as usize);
        configuration.setHeight(height as usize);
        configuration.setCaptureResolution(SCCaptureResolutionType::Best);

        configuration.setPixelFormat(kCVPixelFormatType_32BGRA);
        configuration.setColorSpaceName(kCGColorSpaceSRGB);

        configuration.setMinimumFrameInterval(kCMTimeZero);
        configuration.setQueueDepth(QUEUE_DEPTH);

        configuration.setShowsCursor(false);
        configuration.setIgnoreShadowsSingleWindow(true);
        configuration.setIgnoreGlobalClipSingleWindow(true);
        configuration
    }
}

fn find_window(id: u32) -> anyhow::Result<Retained<SCWindow>> {
    let (sender, receiver) = mpsc::channel();
    let done = RcBlock::new(move |content: *mut SCShareableContent, error: *mut NSError| {
        // SAFETY: the pointer is null or valid during the callback.
        let content = unsafe { content.as_ref() };
        let answer = match content {
            Some(content) => Ok(window_in(content, id).map(Handover)),
            None => Err(failure(error).unwrap_or_else(|| "no reason given".to_owned())),
        };
        let _ = sender.send(answer);
    });
    // SAFETY: the block has the expected signature and only uses a channel, from any thread.
    unsafe {
        SCShareableContent::getShareableContentExcludingDesktopWindows_onScreenWindowsOnly_completionHandler(
            true, false, &done,
        );
    }

    let answer = receiver.recv_timeout(ANSWER_TIMEOUT).context("ScreenCaptureKit did not list the windows")?;
    let window = answer.map_err(|reason| anyhow!("cannot list the windows to capture: {reason}"))?;

    window.map(|window| window.0).context("the window closed before its capture started")
}

fn window_in(content: &SCShareableContent, id: u32) -> Option<Retained<SCWindow>> {
    // SAFETY: plain getters on valid objects.
    unsafe { content.windows().iter().find(|window| window.windowID() == id) }
}

/// Whether the sample carries new pixels. Idle and blank samples have none.
fn is_complete(sample: &CMSampleBuffer) -> bool {
    // SAFETY: the sample buffer is valid during the callback.
    let Some(attachments) = (unsafe { sample.sample_attachments_array(false) }) else { return false };
    // SAFETY: the attachments are documented to be an array of dictionaries whose keys are strings.
    let attachments = unsafe { CFRetained::cast_unchecked::<CFArray<CFDictionary<CFString, CFType>>>(attachments) };

    // SAFETY: the constant is initialized when ScreenCaptureKit loads.
    let key: &CFString = unsafe { SCStreamFrameInfoStatus }.as_ref();
    let status = attachments
        .get(0)
        .and_then(|info| info.get(key))
        .and_then(|status| status.downcast::<CFNumber>().ok())
        .and_then(|status| status.as_isize());

    status == Some(SCFrameStatus::Complete.0)
}

fn stop_reason(error: &NSError) -> Stop {
    if error.code() == SCStreamErrorCode::UserStopped.0 {
        return Stop::ByUser;
    }

    Stop::Failed(describe(error))
}

fn failure(error: *mut NSError) -> Option<String> {
    // SAFETY: the completion handlers get a null pointer or an error that is valid during the call.
    unsafe { error.as_ref() }.map(describe)
}

fn describe(error: &NSError) -> String {
    format!("{} (code {})", error.localizedDescription(), error.code())
}

/// The main run loop serves the main queue, so an empty block is enough to end its wait, even if it comes just before.
fn wake_main_thread() {
    DispatchQueue::main().exec_async(|| {});
}

fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}
