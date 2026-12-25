//! A short-lived WinRT video-only reader. Frames never leave this process.
use super::{Event, model::survey_url};
use async_channel::Sender;
use gpui_liquid_glass::gpui::RenderImage;
use image::{Frame, GrayImage, RgbaImage};
use std::{
    sync::Arc,
    thread,
    time::{Duration, Instant},
};
use windows::{
    Media::{
        Capture::{
            Frames::{MediaFrameReader, MediaFrameReaderStartStatus, MediaFrameSourceKind},
            MediaCapture, MediaCaptureInitializationSettings, MediaCaptureMemoryPreference,
            MediaCaptureSharingMode, StreamingCaptureMode,
        },
        MediaProperties::MediaEncodingSubtypes,
    },
    Storage::Streams::{Buffer, DataReader},
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
    core::{Error, Result},
};

pub(super) fn scan(events: &Sender<Event>) -> std::result::Result<String, String> {
    // Called on a dedicated worker. Balance a successful initialization on this same thread.
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { RoUninitialize() }
        }
    }
    unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(|_| "无法初始化 Windows 相机服务。")?;
    let _apartment = Apartment;
    let camera = MediaCapture::new().map_err(|_| "此设备不支持 Windows 相机服务。")?;
    let result = read(&camera, events);
    let _ = camera.Close();
    result.map_err(|_| "无法读取相机，请检查设备和 Windows 相机权限。".into())
}

fn read(camera: &MediaCapture, events: &Sender<Event>) -> Result<String> {
    let settings = MediaCaptureInitializationSettings::new()?;
    settings.SetStreamingCaptureMode(StreamingCaptureMode::Video)?;
    settings.SetMemoryPreference(MediaCaptureMemoryPreference::Cpu)?;
    settings.SetSharingMode(MediaCaptureSharingMode::SharedReadOnly)?;
    camera.InitializeWithSettingsAsync(&settings)?.join()?;
    let source = camera
        .FrameSources()?
        .into_iter()
        .filter_map(|pair| pair.Value().ok())
        .find(|source| {
            source.Info().and_then(|s| s.SourceKind()).ok() == Some(MediaFrameSourceKind::Color)
        })
        .ok_or_else(Error::empty)?;
    let reader = camera
        .CreateFrameReaderWithSubtypeAsync(&source, &MediaEncodingSubtypes::Bgra8()?)?
        .join()?;
    if reader.StartAsync()?.join()? != MediaFrameReaderStartStatus::Success {
        return Err(Error::empty());
    }
    let result = capture_frames(&reader, events);
    let _ = reader.StopAsync().and_then(|op| op.join());
    let _ = reader.Close();
    result
}

fn capture_frames(reader: &MediaFrameReader, events: &Sender<Event>) -> Result<String> {
    let mut last_frame = Instant::now();
    let mut last_scan = None;
    while !events.is_closed() {
        thread::sleep(Duration::from_millis(65));
        // TryAcquireLatestFrame can return a null reference between frames.
        let Ok(frame) = reader.TryAcquireLatestFrame() else {
            if last_frame.elapsed() > Duration::from_secs(6) {
                return Err(Error::empty());
            }
            continue;
        };
        last_frame = Instant::now();
        let bitmap = frame.VideoMediaFrame()?.SoftwareBitmap()?;
        let (w, h) = (bitmap.PixelWidth()? as u32, bitmap.PixelHeight()? as u32);
        let len = w
            .checked_mul(h)
            .and_then(|n| n.checked_mul(4))
            .ok_or_else(Error::empty)?;
        let buffer = Buffer::Create(len)?;
        bitmap.CopyToBuffer(&buffer)?;
        let mut bgra = vec![0; len as usize];
        DataReader::FromBuffer(&buffer)?.ReadBytes(&mut bgra)?;
        bitmap.Close()?;
        frame.Close()?;
        if last_scan.is_none_or(|t: Instant| t.elapsed() >= Duration::from_millis(250)) {
            last_scan = Some(Instant::now());
            // Green gives good contrast for black-on-white codes without a second color conversion.
            let gray = GrayImage::from_fn(w, h, |x, y| {
                image::Luma([bgra[((w * y + x) * 4 + 1) as usize]])
            });
            if let Some(url) = crate::qr::try_rqrr(gray).iter().find_map(|s| survey_url(s)) {
                return Ok(url);
            }
        }
        let image = RgbaImage::from_raw(w, h, bgra).ok_or_else(Error::empty)?;
        let preview = RenderImage::new([Frame::new(image)]);
        let _ = events.try_send(Event::Preview(Arc::new(preview)));
    }
    Err(Error::empty())
}
