use std::io::{BufReader, BufWriter};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui::{Pos2, Rect};
use image::RgbaImage;

/// Parameters for a recording session.
#[derive(Clone)]
pub struct RecordParams {
    /// Fixed area in logical points.
    pub area: Rect,
    /// Pixels per point at spawn time (for region grabbing).
    pub scale: f32,
    pub fps: u32,
    pub highlight_cursor: bool,
    pub ripple_clicks: bool,
    /// Downscale so width never exceeds this (0 = native).
    pub max_width: u32,
    /// Encode MP4 via ffmpeg instead of GIF.
    pub format_mp4: bool,
    pub pip: Option<PipParams>,
}

#[derive(Clone)]
pub struct PipParams {
    pub frames: Arc<Mutex<Option<RgbaImage>>>,
    pub circle: bool,
    pub size_frac: f32,
    /// 0 bottom-right, 1 bottom-left, 2 top-right, 3 top-left
    pub corner: u8,
}

pub struct RecordingHandle {
    pub stop: Arc<AtomicBool>,
    pub thread: Option<std::thread::JoinHandle<Result<PathBuf, String>>>,
    pub started: Instant,
    pub mp4: bool,
}

/// Spawn the recorder thread. Frames are captured at `fps`, optionally
/// composited with a cursor highlight and click ripples, then encoded
/// to an animated GIF at `out_path` when stopped.
pub fn start_recording(params: RecordParams, out_path: PathBuf) -> RecordingHandle {
    let stop = Arc::new(AtomicBool::new(false));
    let stop_thread = stop.clone();
    let thread_path = out_path.clone();
    let format_mp4 = params.format_mp4;
    let thread = std::thread::spawn(move || run_recorder(params, thread_path, stop_thread));
    RecordingHandle {
        stop,
        thread: Some(thread),
        started: Instant::now(),
        mp4: format_mp4,
    }
}

fn run_recorder(
    params: RecordParams,
    out_path: PathBuf,
    stop: Arc<AtomicBool>,
) -> Result<PathBuf, String> {
    let frame_dur = Duration::from_secs_f64(1.0 / params.fps.max(1) as f64);
    let mut frames: Vec<RgbaImage> = Vec::new();
    let mut clicks: Vec<(Pos2, Instant)> = Vec::new();
    let mut was_down = false;
    let mut last_frame = Instant::now() - frame_dur;
    let start = Instant::now();

    while !stop.load(Ordering::Relaxed) {
        if start.elapsed() > Duration::from_secs(600) {
            break; // hard cap: 10 minutes
        }
        let cursor = cursor_pos_logical(params.scale);
        let down = left_button_down();
        if down && !was_down {
            if let Some(c) = cursor {
                clicks.push((c, Instant::now()));
            }
        }
        was_down = down;
        clicks.retain(|(_, t)| t.elapsed() < Duration::from_millis(700));

        if last_frame.elapsed() >= frame_dur {
            last_frame = Instant::now();
            let frame = crate::capture::grab_region(params.area, None, params.scale);
            if let Ok(mut frame) = frame {
                if params.max_width > 0 && frame.width() > params.max_width {
                    let nh = ((frame.height() as u64 * params.max_width as u64)
                        / frame.width() as u64)
                        .max(1) as u32;
                    frame = image::imageops::resize(
                        &frame,
                        params.max_width,
                        nh,
                        image::imageops::FilterType::Triangle,
                    );
                }
                apply_overlays(
                    &mut frame,
                    &params,
                    cursor,
                    &clicks,
                    params.area.min,
                );
                frames.push(frame);
                if frames.len() > 2400 {
                    break;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(4));
    }

    if frames.is_empty() {
        return Err("no frames were captured".into());
    }
    if params.format_mp4 {
        encode_mp4_ffmpeg(&frames, params.fps, &out_path)?;
    } else {
        encode_gif(&frames, params.fps, &out_path)?;
    }
    Ok(out_path)
}

fn apply_overlays(
    frame: &mut RgbaImage,
    params: &RecordParams,
    cursor: Option<Pos2>,
    clicks: &[(Pos2, Instant)],
    area_origin: Pos2,
) {
    let scale_x = frame.width() as f32 / params.area.width().max(1.0);
    let scale_y = frame.height() as f32 / params.area.height().max(1.0);
    let to_frame = |p: Pos2| -> Option<Pos2> {
        let rel = p - area_origin;
        if rel.x < 0.0 || rel.y < 0.0 || rel.x > params.area.width() || rel.y > params.area.height() {
            None
        } else {
            Some(Pos2::new(rel.x * scale_x, rel.y * scale_y))
        }
    };

    if params.highlight_cursor
        && let Some(c) = cursor
        && let Some(fc) = to_frame(c)
    {
        blend_circle(frame, fc, 30.0 * scale_x, image::Rgba([255, 45, 170, 110]));
        crate::capture::draw_cursor(frame, fc, scale_x);
    }

    if params.ripple_clicks {
        for (pos, t) in clicks {
            if let Some(fc) = to_frame(*pos) {
                let age = t.elapsed().as_secs_f64() / 0.7;
                if age < 1.0 {
                    let r = ((8.0 + age * 46.0) as f32) * scale_x;
                    ring_circle(frame, fc, r, image::Rgba([255, 60, 60, 255]));
                }
            }
        }
    }

    if let Some(pip) = &params.pip {
        composite_pip(frame, pip);
    }
}

fn composite_pip(frame: &mut RgbaImage, pip: &PipParams) {
    let cam = {
        let Ok(slot) = pip.frames.lock() else { return };
        slot.clone()
    };
    let Some(cam) = cam else { return };
    let (fw, fh) = (frame.width(), frame.height());
    let pw = ((fw as f32 * pip.size_frac).round() as u32).clamp(8, fw);
    let ph = (((cam.height() as u64 * pw as u64) / cam.width().max(1) as u64).max(8) as u32)
        .min(fh);
    let small = image::imageops::resize(&cam, pw, ph, image::imageops::FilterType::Triangle);
    let margin = 12i64;
    let (x, y) = match pip.corner {
        1 => (margin, fh as i64 - ph as i64 - margin),
        2 => (fw as i64 - pw as i64 - margin, margin),
        3 => (margin, margin),
        _ => (fw as i64 - pw as i64 - margin, fh as i64 - ph as i64 - margin),
    };

    if pip.circle {
        let (cx, cy) = (small.width() as f32 / 2.0, small.height() as f32 / 2.0);
        for py in 0..small.height() {
            for px in 0..small.width() {
                let d = (((px as f32 - cx) / cx.max(1.0)).powi(2)
                    + ((py as f32 - cy) / cy.max(1.0)).powi(2))
                .sqrt();
                if d <= 1.0 {
                    let (tx, ty) = (x + px as i64, y + py as i64);
                    if tx >= 0 && ty >= 0 && tx < fw as i64 && ty < fh as i64 {
                        let mut p = *small.get_pixel(px, py);
                        if d > 0.94 {
                            p = image::Rgba([255, 255, 255, 255]);
                        }
                        frame.put_pixel(tx as u32, ty as u32, p);
                    }
                }
            }
        }
    } else {
        image::imageops::overlay(frame, &small, x, y);
    }
}

fn blend_circle(img: &mut RgbaImage, center: Pos2, radius: f32, color: image::Rgba<u8>) {
    let a = color.0[3] as f32 / 255.0;
    let (x0, y0) = (
        (center.x - radius).floor().max(0.0) as i32,
        (center.y - radius).floor().max(0.0) as i32,
    );
    let (x1, y1) = (
        (center.x + radius).ceil().min(img.width() as f32) as i32,
        (center.y + radius).ceil().min(img.height() as f32) as i32,
    );
    for y in y0..y1 {
        for x in x0..x1 {
            let dx = x as f32 - center.x;
            let dy = y as f32 - center.y;
            if dx * dx + dy * dy <= radius * radius {
                let p = img.get_pixel_mut(x as u32, y as u32);
                p.0[0] = (p.0[0] as f32 * (1.0 - a) + color.0[0] as f32 * a) as u8;
                p.0[1] = (p.0[1] as f32 * (1.0 - a) + color.0[1] as f32 * a) as u8;
                p.0[2] = (p.0[2] as f32 * (1.0 - a) + color.0[2] as f32 * a) as u8;
            }
        }
    }
}

fn ring_circle(img: &mut RgbaImage, center: Pos2, radius: f32, color: image::Rgba<u8>) {
    for i in 0..3 {
        imageproc::drawing::draw_hollow_circle_mut(
            img,
            (center.x as i32, center.y as i32),
            (radius as i32 - i).max(1),
            color,
        );
    }
}

#[cfg(target_os = "windows")]
fn cursor_pos_logical(scale: f32) -> Option<Pos2> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let mut pt = POINT { x: 0, y: 0 };
    let ok = unsafe { GetCursorPos(&mut pt) };
    if ok == 0 {
        None
    } else {
        Some(Pos2::new(pt.x as f32 / scale, pt.y as f32 / scale))
    }
}

#[cfg(not(target_os = "windows"))]
fn cursor_pos_logical(_scale: f32) -> Option<Pos2> {
    None
}

#[cfg(target_os = "windows")]
fn left_button_down() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    unsafe { GetAsyncKeyState(0x01) as u16 & 0x8000 != 0 }
}

#[cfg(not(target_os = "windows"))]
fn left_button_down() -> bool {
    false
}

// ------------------------------------------------------------------- GIF io

/// True when an `ffmpeg` executable is reachable.
pub fn ffmpeg_available() -> bool {
    std::process::Command::new("ffmpeg")
        .arg("-version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Encode frames to MP4 by piping raw RGBA into ffmpeg (libx264).
pub fn encode_mp4_ffmpeg(
    frames: &[RgbaImage],
    fps: u32,
    path: &std::path::Path,
) -> Result<(), String> {
    if frames.is_empty() {
        return Err("no frames to encode".into());
    }
    let (w, h) = (frames[0].width(), frames[0].height());
    let mut child = std::process::Command::new("ffmpeg")
        .args([
            "-y",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-s",
            &format!("{w}x{h}"),
            "-r",
            &fps.to_string(),
            "-i",
            "pipe:0",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-movflags",
            "+faststart",
        ])
        .arg(path)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|_| {
            "ffmpeg was not found. Install ffmpeg (https://ffmpeg.org/download.html) and put it on PATH, or record as GIF.".to_string()
        })?;
    {
        use std::io::Write;
        let stdin = child.stdin.as_mut().expect("ffmpeg stdin");
        for f in frames {
            if f.width() != w || f.height() != h {
                continue;
            }
            stdin
                .write_all(f.as_raw())
                .map_err(|e| format!("ffmpeg stopped accepting frames: {e}"))?;
        }
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("ffmpeg failed: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "ffmpeg failed: {}",
            String::from_utf8_lossy(&out.stderr)
                .lines()
                .last()
                .unwrap_or("unknown error")
        ))
    }
}

/// Mux a WAV track into an MP4 (video stream copied, audio re-encoded to AAC).
pub fn mux_audio(video: &std::path::Path, wav: &std::path::Path) -> Result<(), String> {
    let tmp = video.with_extension("muxed.mp4");
    let out = std::process::Command::new("ffmpeg")
        .args(["-y", "-i"])
        .arg(video)
        .args(["-i"])
        .arg(wav)
        .args([
            "-map",
            "0:v:0",
            "-map",
            "1:a:0",
            "-c:v",
            "copy",
            "-c:a",
            "aac",
            "-shortest",
        ])
        .arg(&tmp)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .output()
        .map_err(|e| format!("ffmpeg failed: {e}"))?;
    if !out.status.success() {
        return Err("audio muxing failed".into());
    }
    std::fs::rename(&tmp, video).map_err(|e| format!("could not finish the MP4: {e}"))?;
    Ok(())
}

/// Encode RGBA frames to an animated GIF (fixed delay per frame).
pub fn encode_gif(frames: &[RgbaImage], fps: u32, path: &std::path::Path) -> Result<(), String> {
    if frames.is_empty() {
        return Err("no frames to encode".into());
    }
    let file = std::fs::File::create(path)
        .map_err(|e| format!("could not create {}: {e}", path.display()))?;
    let mut encoder = image::codecs::gif::GifEncoder::new(BufWriter::new(file));
    let delay = image::Delay::from_numer_denom_ms(1000, fps.max(1));
    for f in frames {
        encoder
            .encode_frame(image::Frame::from_parts(f.clone(), 0, 0, delay))
            .map_err(|e| format!("GIF encoding failed: {e}"))?;
    }
    Ok(())
}

/// Encode frames with per-frame durations (slideshow).
pub fn encode_gif_delays(
    frames: &[(RgbaImage, Duration)],
    path: &std::path::Path,
) -> Result<(), String> {
    if frames.is_empty() {
        return Err("no frames to encode".into());
    }
    let file = std::fs::File::create(path)
        .map_err(|e| format!("could not create {}: {e}", path.display()))?;
    let mut encoder = image::codecs::gif::GifEncoder::new(BufWriter::new(file));
    for (img, dur) in frames {
        let ms = dur.as_millis().max(10) as u32;
        let delay = image::Delay::from_numer_denom_ms(ms, 1);
        encoder
            .encode_frame(image::Frame::from_parts(img.clone(), 0, 0, delay))
            .map_err(|e| format!("GIF encoding failed: {e}"))?;
    }
    Ok(())
}

/// Decode an animated GIF into frames + per-frame delays.
pub fn decode_gif(path: &std::path::Path) -> Result<Vec<(RgbaImage, Duration)>, String> {
    use image::AnimationDecoder;

    let file = std::fs::File::open(path)
        .map_err(|e| format!("could not open {}: {e}", path.display()))?;
    let decoder = image::codecs::gif::GifDecoder::new(BufReader::new(file))
        .map_err(|e| format!("not a GIF: {e}"))?;
    let mut frames = Vec::new();
    for frame in decoder.into_frames() {
        let frame = frame.map_err(|e| format!("bad GIF frame: {e}"))?;
        let (numer, denom) = frame.delay().numer_denom_ms();
        let dur = Duration::from_millis((numer / denom.max(1)) as u64);
        // The decoder iterator already composites disposal/partial frames.
        frames.push((
            frame.into_buffer(),
            if dur.is_zero() { Duration::from_millis(100) } else { dur },
        ));
    }
    if frames.is_empty() {
        Err("the GIF has no frames".into())
    } else {
        Ok(frames)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn gif_round_trip() {
        let dir = std::env::temp_dir();
        let path = dir.join("snagcraft_test_roundtrip.gif");
        let a = RgbaImage::from_pixel(16, 12, Rgba([255, 0, 0, 255]));
        let b = RgbaImage::from_pixel(16, 12, Rgba([0, 0, 255, 255]));
        encode_gif(&[a, b], 10, &path).unwrap();
        let frames = decode_gif(&path).unwrap();
        assert_eq!(frames.len(), 2);
        let _ = std::fs::remove_file(&path);
    }
}
