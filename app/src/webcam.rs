use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use image::RgbaImage;
use nokhwa::pixel_format::RgbFormat;
use nokhwa::utils::{ApiBackend, CameraIndex, RequestedFormat, RequestedFormatType};

#[derive(Clone, Debug)]
pub struct CamInfo {
    pub name: String,
    pub index: u32,
}

/// List attached cameras.
pub fn list() -> Vec<CamInfo> {
    match nokhwa::query(ApiBackend::Auto) {
        Ok(infos) => infos
            .into_iter()
            .enumerate()
            .map(|(pos, info)| {
                let index = match info.index() {
                    CameraIndex::Index(n) => *n,
                    _ => pos as u32,
                };
                CamInfo {
                    name: info.human_name(),
                    index,
                }
            })
            .collect(),
        Err(_) => Vec::new(),
    }
}

fn open_camera(index: u32) -> Result<nokhwa::Camera, String> {
    let format = RequestedFormat::new::<RgbFormat>(
        RequestedFormatType::AbsoluteHighestResolution,
    );
    let mut cam = nokhwa::Camera::new(CameraIndex::Index(index), format)
        .map_err(|e| format!("could not open the webcam: {e}"))?;
    cam.open_stream()
        .map_err(|e| format!("could not start the webcam stream: {e}"))?;
    // Let exposure settle / first frame arrive.
    std::thread::sleep(Duration::from_millis(120));
    Ok(cam)
}

fn decode_frame(cam: &mut nokhwa::Camera) -> Result<RgbaImage, String> {
    let buffer = cam
        .frame()
        .map_err(|e| format!("could not read a webcam frame: {e}"))?;
    let img = buffer
        .decode_image::<RgbFormat>()
        .map_err(|e| format!("could not decode the webcam frame: {e}"))?;
    Ok(image::DynamicImage::ImageRgb8(img).to_rgba8())
}

/// Capture a single webcam photo.
pub fn grab_photo(index: u32) -> Result<RgbaImage, String> {
    let mut cam = open_camera(index)?;
    decode_frame(&mut cam)
}

/// Continuously publishes the latest webcam frame (downscaled) for PiP compositing.
pub struct PipFeeder {
    pub latest: Arc<Mutex<Option<RgbaImage>>>,
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

pub fn start_feeder(index: u32) -> Result<PipFeeder, String> {
    // Probe once so permission errors surface immediately.
    {
        let mut cam = open_camera(index)?;
        let _ = decode_frame(&mut cam)?;
    }
    let latest = Arc::new(Mutex::new(None));
    let stop = Arc::new(AtomicBool::new(false));
    let latest_thread = latest.clone();
    let stop_thread = stop.clone();
    let handle = std::thread::spawn(move || {
        let Ok(mut cam) = open_camera(index) else {
            return;
        };
        while !stop_thread.load(Ordering::Relaxed) {
            match decode_frame(&mut cam) {
                Ok(mut frame) => {
                    if frame.width() > 320 {
                        let nh = ((frame.height() as u64 * 320) / frame.width() as u64).max(1) as u32;
                        frame = image::imageops::resize(
                            &frame,
                            320,
                            nh,
                            image::imageops::FilterType::Triangle,
                        );
                    }
                    if let Ok(mut slot) = latest_thread.lock() {
                        *slot = Some(frame);
                    }
                }
                Err(_) => std::thread::sleep(Duration::from_millis(40)),
            }
        }
    });
    Ok(PipFeeder {
        latest,
        stop,
        handle: Some(handle),
    })
}

impl PipFeeder {
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for PipFeeder {
    fn drop(&mut self) {
        self.stop();
    }
}
