use egui::{ColorImage, Pos2, Rect, TextureHandle, TextureOptions};
use image::RgbaImage;

/// A frozen screenshot of a monitor, shown while the user picks a region.
pub struct CaptureState {
    pub screen: RgbaImage,
    pub texture: TextureHandle,
    pub drag_start: Option<Pos2>,
    pub drag_end: Option<Pos2>,
    pub cursor: CursorShape,
    pub cursor_size: f32,
    /// Extra regions for "multiple areas" mode (x, y, w, h in image coords).
    pub extras: Vec<egui::Rect>,
    pub last_extra: Option<egui::Rect>,
}

/// How the mouse pointer should appear in the capture.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CursorShape {
    Include,
    Hide,
    Arrow,
}

impl CaptureState {
    /// The region picked so far, in screen-image coordinates.
    pub fn selection(&self) -> Option<egui::Rect> {
        let a = self.drag_start?;
        let b = self.drag_end?;
        let screen = self.bounds();
        let r = egui::Rect::from_two_pos(a, b).intersect(screen);
        if r.width() > 2.0 && r.height() > 2.0 {
            Some(r)
        } else {
            None
        }
    }

    pub fn bounds(&self) -> egui::Rect {
        egui::Rect::from_min_size(
            Pos2::ZERO,
            egui::Vec2::new(self.screen.width() as f32, self.screen.height() as f32),
        )
    }
}

/// Draw an arrow cursor onto `img` at `pos` (image coordinates), at `scale` (1.0 = normal).
pub fn draw_cursor(img: &mut RgbaImage, pos: Pos2, scale: f32) {
    let scale = scale.clamp(0.25, 3.0);
    let (w, h) = (img.width() as i32, img.height() as i32);
    let s = scale;
    let poly: [(f32, f32); 7] = [
        (0.0, 0.0),
        (0.0, 16.0 * s),
        (4.4 * s, 12.3 * s),
        (7.0 * s, 18.0 * s),
        (9.7 * s, 16.9 * s),
        (7.2 * s, 11.4 * s),
        (12.0 * s, 11.4 * s),
    ];
    let (ox, oy) = (pos.x.round() as i32, pos.y.round() as i32);

    let minx = poly.iter().map(|p| p.0).fold(f32::INFINITY, f32::min) as i32;
    let maxx = poly.iter().map(|p| p.0).fold(f32::NEG_INFINITY, f32::max).ceil() as i32;
    let miny = poly.iter().map(|p| p.1).fold(f32::INFINITY, f32::min) as i32;
    let maxy = poly.iter().map(|p| p.1).fold(f32::NEG_INFINITY, f32::max).ceil() as i32;

    for yy in miny..=maxy {
        for xx in minx..=maxx {
            let px = (xx as f32 + 0.5, yy as f32 + 0.5);
            if point_in_polygon(px, &poly) {
                let ix = ox + xx;
                let iy = oy + yy;
                if ix >= 0 && iy >= 0 && ix < w && iy < h {
                    img.put_pixel(ix as u32, iy as u32, image::Rgba([18, 18, 20, 255]));
                }
            }
        }
    }

    // White outline pass just outside the fill.
    for yy in miny..=maxy {
        for xx in minx..=maxx {
            let px = (xx as f32 + 0.5, yy as f32 + 0.5);
            if !point_in_polygon(px, &poly) {
                let ix = ox + xx;
                let iy = oy + yy;
                if ix >= 0 && iy >= 0 && ix < w && iy < h {
                    img.put_pixel(ix as u32, iy as u32, image::Rgba([250, 250, 250, 255]));
                }
            }
        }
    }
}

fn point_in_polygon(p: (f32, f32), poly: &[(f32, f32)]) -> bool {
    let (x, y) = p;
    let mut inside = false;
    let n = poly.len();
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

pub fn color_image(img: &RgbaImage) -> ColorImage {
    ColorImage::from_rgba_unmultiplied(
        [img.width() as usize, img.height() as usize],
        img.as_raw(),
    )
}

/// Grab the monitor nearest to `window_center` (in physical pixels), else the primary one.
pub fn grab_monitor(window_center: Option<Pos2>, scale: f32) -> Result<RgbaImage, String> {
    let monitors = xcap::Monitor::all().map_err(|e| format!("could not list monitors: {e}"))?;
    if monitors.is_empty() {
        return Err("no monitor found".into());
    }
    let monitor = pick_monitor(window_center, scale, &monitors);
    let img = monitor
        .capture_image()
        .map_err(|e| format!("could not capture the screen: {e}"))?;
    let (w, h) = (img.width(), img.height());
    let raw = img.into_raw();
    RgbaImage::from_raw(w, h, raw).ok_or_else(|| "the captured image was invalid".to_string())
}

fn pick_monitor<'a>(
    window_center: Option<Pos2>,
    scale: f32,
    monitors: &'a [xcap::Monitor],
) -> &'a xcap::Monitor {
    let target = window_center.map(|c| c * scale);
    target
        .and_then(|c| {
            monitors.iter().find(|m| {
                let (x, y) = (m.x().unwrap_or(0) as f32, m.y().unwrap_or(0) as f32);
                let (w, h) = (m.width().unwrap_or(0) as f32, m.height().unwrap_or(0) as f32);
                c.x >= x && c.y >= y && c.x < x + w && c.y < y + h
            })
        })
        .or_else(|| monitors.iter().find(|m| m.is_primary().unwrap_or(false)))
        .unwrap_or(&monitors[0])
}

/// Grab the region of the monitor under `rect` (logical points) at native resolution.
pub fn grab_region(
    rect: egui::Rect,
    window_center: Option<Pos2>,
    scale: f32,
) -> Result<RgbaImage, String> {
    let monitors = xcap::Monitor::all().map_err(|e| format!("could not list monitors: {e}"))?;
    if monitors.is_empty() {
        return Err("no monitor found".into());
    }
    let monitor = pick_monitor(window_center.or(Some(rect.center())), scale, &monitors);
    let img = monitor
        .capture_image()
        .map_err(|e| format!("could not capture the screen: {e}"))?;
    let (mw, mh) = (img.width() as f32, img.height() as f32);
    let (mx, my) = (
        monitor.x().unwrap_or(0) as f32,
        monitor.y().unwrap_or(0) as f32,
    );

    // Rect is in logical points relative to the screen origin.
    let rx = (rect.min.x * scale - mx).clamp(0.0, mw);
    let ry = (rect.min.y * scale - my).clamp(0.0, mh);
    let rw = (rect.width() * scale).round().max(1.0) as u32;
    let rh = (rect.height() * scale).round().max(1.0) as u32;
    let x = (rx as u32).min(img.width().saturating_sub(1));
    let y = (ry as u32).min(img.height().saturating_sub(1));
    let w = rw.min(img.width() - x).max(1);
    let h = rh.min(img.height() - y).max(1);
    Ok(image::imageops::crop_imm(&img, x, y, w, h).to_image())
}

/// Stitch `fresh` below `base`. `overlap` is how many rows of `fresh`'s top
/// duplicate the bottom rows of `base`.
pub fn stitch(base: &RgbaImage, fresh: &RgbaImage, overlap: u32) -> Option<RgbaImage> {
    let w = base.width();
    if fresh.width() != w {
        return None;
    }
    let (bh, fh) = (base.height(), fresh.height());
    let overlap = overlap.min(bh.min(fh));
    let total = bh as u64 + (fh - overlap) as u64;
    if total > 200_000 || total < 1 {
        return None;
    }
    let mut out = RgbaImage::new(w, total as u32);
    image::imageops::replace(&mut out, base, 0, 0);
    let tail = image::imageops::crop_imm(fresh, 0, overlap, w, fh - overlap).to_image();
    image::imageops::replace(&mut out, &tail, 0, bh as i64);
    Some(out)
}

fn row_score(a: &RgbaImage, ay: u32, b: &RgbaImage, by: u32) -> u32 {
    let w = a.width().min(b.width()) as u32;
    if w == 0 {
        return 0;
    }
    let mut score = 0u32;
    let step = (w / 64).max(1);
    for x in (0..w).step_by(step as usize) {
        let pa = a.get_pixel(x, ay).0;
        let pb = b.get_pixel(x, by).0;
        let d = (pa[0] as i32 - pb[0] as i32).abs()
            + (pa[1] as i32 - pb[1] as i32).abs()
            + (pa[2] as i32 - pb[2] as i32).abs();
        score += (255 - d.min(255)) as u32;
    }
    score
}

/// Best overlap (rows) when `fresh` is placed below `base`: how many top rows
/// of `fresh` match the bottom rows of `base`.
pub fn find_overlap(base: &RgbaImage, fresh: &RgbaImage) -> (u32, f32) {
    if base.width() != fresh.width() || base.height() == 0 || fresh.height() == 0 {
        return (0, 0.0);
    }
    let bh = base.height();
    let fh = fresh.height();
    let max_overlap = bh.min(fh).saturating_sub(1);
    // Ignore tiny overlaps unless the frames are close to identical.
    let mut best = (0u32, -1.0f32);
    for overlap in (0..=max_overlap).rev() {
        let mut total: u64 = 0;
        let mut samples = 0u32;
        let rows_to_check = overlap.min(12);
        for r in 0..rows_to_check {
            total += row_score(base, bh - rows_to_check + r, fresh, r) as u64;
            samples += 1;
        }
        let avg = total as f32 / (samples.max(1) as f32 * 255.0 * ((base.width() / 64).max(1) as f32));
        if avg > best.1 {
            best = (overlap, avg);
            if overlap > 0 && avg > 0.92 {
                break;
            }
        }
    }
    (best.0, best.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stitch_extends_by_the_new_rows() {
        let base = RgbaImage::from_pixel(4, 6, image::Rgba([10, 10, 10, 255]));
        let fresh = RgbaImage::from_pixel(4, 6, image::Rgba([200, 200, 200, 255]));
        let stitched = stitch(&base, &fresh, 2).unwrap();
        assert_eq!(stitched.height(), 10);
    }

    #[test]
    fn cursor_draw_does_not_panic_at_edges() {
        let mut img = RgbaImage::new(50, 50);
        draw_cursor(&mut img, Pos2::new(0.0, 0.0), 1.0);
        draw_cursor(&mut img, Pos2::new(48.0, 48.0), 2.0);
        let has_dark = img.pixels().any(|p| p.0[0] < 40);
        assert!(has_dark);
    }
}

/// Logical-point rect of the monitor nearest `window_center` (physical px).
pub fn monitor_logical_rect(window_center: Option<Pos2>, scale: f32) -> Rect {
    let monitors = xcap::Monitor::all().unwrap_or_default();
    if monitors.is_empty() {
        return Rect::from_min_size(Pos2::ZERO, egui::Vec2::new(1920.0, 1080.0));
    }
    let m = pick_monitor(window_center, scale, &monitors);
    let (x, y) = (
        m.x().unwrap_or(0) as f32 / scale,
        m.y().unwrap_or(0) as f32 / scale,
    );
    let (w, h) = (
        m.width().unwrap_or(0) as f32 / scale,
        m.height().unwrap_or(0) as f32 / scale,
    );
    Rect::from_min_size(Pos2::new(x, y), egui::Vec2::new(w, h))
}

pub fn load_capture_texture(ctx: &egui::Context, img: &RgbaImage) -> TextureHandle {
    ctx.load_texture("capture-screen", color_image(img), TextureOptions::LINEAR)
}

/// A capturable window (for window/object capture).
#[derive(Clone, Debug)]
pub struct WindowInfo {
    pub title: String,
    pub width: u32,
    pub height: u32,
}

/// List capturable windows, largest first.
pub fn list_windows() -> Vec<WindowInfo> {
    let Ok(windows) = xcap::Window::all() else {
        return Vec::new();
    };
    let mut out: Vec<WindowInfo> = windows
        .iter()
        .filter_map(|w| {
            let title = w.title().unwrap_or_default();
            let width = w.width().unwrap_or(0);
            let height = w.height().unwrap_or(0);
            if width < 24 || height < 24 || title.trim().is_empty() || title == "SnagCraft" {
                return None;
            }
            Some(WindowInfo {
                title,
                width,
                height,
            })
        })
        .collect();
    out.sort_by_key(|w| std::cmp::Reverse(w.width as u64 * w.height as u64));
    out.dedup_by(|a, b| a.title == b.title && a.width == b.width && a.height == b.height);
    out
}

/// Capture the window at `index` in the current [`list_windows`] ordering.
pub fn grab_window(index: usize) -> Result<RgbaImage, String> {
    let info = list_windows()
        .get(index)
        .cloned()
        .ok_or("that window is no longer available")?;
    let windows = xcap::Window::all().map_err(|e| format!("could not list windows: {e}"))?;
    let window = windows
        .iter()
        .find(|w| {
            w.title().unwrap_or_default() == info.title
                && w.width().unwrap_or(0) == info.width
                && w.height().unwrap_or(0) == info.height
        })
        .ok_or("that window is no longer available")?;
    let img = window
        .capture_image()
        .map_err(|e| format!("could not capture the window: {e}"))?;
    let (w, h) = (img.width(), img.height());
    RgbaImage::from_raw(w, h, img.into_raw())
        .ok_or_else(|| "the captured window image was invalid".to_string())
}
