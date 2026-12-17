use egui::{Pos2, Rect, Vec2};
use image::{imageops::FilterType, RgbaImage};

use crate::annotation::Annotation;

// ---------------------------------------------------------------- lasso geometry

type LP = (f32, f32);

fn cross(o: LP, a: LP, b: LP) -> f64 {
    ((a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)) as f64
}

fn on_segment(p: LP, a: LP, b: LP) -> bool {
    cross(a, b, p).abs() < 1e-9
        && p.0 >= a.0.min(b.0) - 1e-9
        && p.0 <= a.0.max(b.0) + 1e-9
        && p.1 >= a.1.min(b.1) - 1e-9
        && p.1 <= a.1.max(b.1) + 1e-9
}

/// True if segment `ab` crosses segment `cd`.
fn seg_intersect(a: LP, b: LP, c: LP, d: LP) -> bool {
    let d1 = cross(c, d, a);
    let d2 = cross(c, d, b);
    let d3 = cross(a, b, c);
    let d4 = cross(a, b, d);
    if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0))
        && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
    {
        return true;
    }
    d1.abs() < 1e-9 && on_segment(a, c, d)
        || d2.abs() < 1e-9 && on_segment(b, c, d)
        || d3.abs() < 1e-9 && on_segment(c, a, b)
        || d4.abs() < 1e-9 && on_segment(d, a, b)
}

/// Ray-casting point-in-polygon test.
pub fn point_in_polygon(p: LP, poly: &[LP]) -> bool {
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        if (yi > p.1) != (yj > p.1) && p.0 < (xj - xi) * (p.1 - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Whether any part of `rect` lies inside or crosses the lasso polygon.
pub fn rect_hits_lasso(r: Rect, poly: &[LP]) -> bool {
    let n = poly.len();
    if n < 3 {
        return false;
    }
    for &p in poly {
        if r.contains(Pos2::new(p.0, p.1)) {
            return true;
        }
    }
    let corners = [
        r.min,
        r.max,
        r.left_top(),
        r.right_top(),
        r.left_bottom(),
        r.right_bottom(),
    ];
    for &c in &corners {
        if point_in_polygon((c.x, c.y), poly) {
            return true;
        }
    }
    let redges = [
        (r.left_top(), r.right_top()),
        (r.right_top(), r.right_bottom()),
        (r.right_bottom(), r.left_bottom()),
        (r.left_bottom(), r.left_top()),
    ];
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        for (c, d) in redges {
            if seg_intersect(a, b, (c.x, c.y), (d.x, d.y)) {
                return true;
            }
        }
    }
    false
}

/// Indices of annotations whose bounds intersect the lasso polygon.
pub fn lasso_select_indices(annotations: &[Annotation], poly: &[LP]) -> Vec<usize> {
    (0..annotations.len())
        .filter(|&i| rect_hits_lasso(annotations[i].bounds(), poly))
        .collect()
}

struct Snapshot {
    base: RgbaImage,
    annotations: Vec<Annotation>,
}

/// The captured image plus its annotations and undo history.
pub struct Document {
    pub base: RgbaImage,
    pub annotations: Vec<Annotation>,
    pub selected: Vec<usize>,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    dirty: bool,
    edited: bool,
}

impl Document {
    pub fn empty() -> Self {
        Self::new(RgbaImage::new(1, 1))
    }

    pub fn new(base: RgbaImage) -> Self {
        Self {
            base,
            annotations: Vec::new(),
            selected: Vec::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            dirty: true,
            edited: false,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.base.width() <= 1 && self.base.height() <= 1 && self.annotations.is_empty()
    }

    pub fn size(&self) -> Vec2 {
        Vec2::new(self.base.width() as f32, self.base.height() as f32)
    }

    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    /// Whether the document has unsaved edits.
    pub fn edited(&self) -> bool {
        self.edited
    }

    pub fn mark_edited(&mut self) {
        self.edited = true;
    }

    pub fn mark_saved(&mut self) {
        self.edited = false;
    }

    pub fn push_undo(&mut self) {
        self.undo.push(Snapshot {
            base: self.base.clone(),
            annotations: self.annotations.clone(),
        });
        if self.undo.len() > 40 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.dirty = true;
        self.edited = true;
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) -> bool {
        if let Some(s) = self.undo.pop() {
            self.redo.push(Snapshot {
                base: std::mem::replace(&mut self.base, s.base),
                annotations: std::mem::replace(&mut self.annotations, s.annotations),
            });
            self.selected.clear();
            self.dirty = true;
            self.edited = true;
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if let Some(s) = self.redo.pop() {
            self.undo.push(Snapshot {
                base: std::mem::replace(&mut self.base, s.base),
                annotations: std::mem::replace(&mut self.annotations, s.annotations),
            });
            self.selected.clear();
            self.dirty = true;
            self.edited = true;
            true
        } else {
            false
        }
    }

    pub fn hit(&self, p: Pos2, tol: f32) -> Option<usize> {
        (0..self.annotations.len())
            .rev()
            .find(|&i| self.annotations[i].hit(p, tol))
    }

    pub fn remove_selected(&mut self) -> bool {
        if self.selected.is_empty() {
            return false;
        }
        self.push_undo();
        let mut idxs: Vec<usize> = self.selected.clone();
        idxs.sort_unstable();
        idxs.reverse();
        for i in idxs {
            if i < self.annotations.len() {
                self.annotations.remove(i);
            }
        }
        self.selected.clear();
        true
    }

    pub fn raise_selected(&mut self) {
        if self.selected.is_empty() {
            return;
        }
        let idxs: Vec<usize> = self.selected.clone();
        if idxs.iter().all(|&i| i + 1 >= self.annotations.len()) {
            return;
        }
        self.push_undo();
        let mut items: Vec<Annotation> = Vec::new();
        for (i, a) in self.annotations.drain(..).enumerate() {
            if idxs.contains(&i) {
                items.push(a);
            }
        }
        let start = self.annotations.len();
        let mut new_sel = Vec::new();
        for (k, a) in items.into_iter().enumerate() {
            self.annotations.push(a);
            new_sel.push(start + k);
        }
        self.selected = new_sel;
    }

    pub fn lower_selected(&mut self) {
        if self.selected.is_empty() {
            return;
        }
        let idxs: Vec<usize> = self.selected.clone();
        self.push_undo();
        let mut items: Vec<Annotation> = Vec::new();
        for (i, a) in self.annotations.drain(..).enumerate() {
            if idxs.contains(&i) {
                items.push(a);
            }
        }
        let mut new_sel = Vec::new();
        for (k, a) in items.into_iter().enumerate() {
            self.annotations.insert(k, a);
            new_sel.push(k);
        }
        self.selected = new_sel;
    }

    /// Duplicate every selected annotation (offset copy) and select the copies.
    pub fn copy_selected(&mut self) -> bool {
        if self.selected.is_empty() {
            return false;
        }
        let mut copies: Vec<Annotation> = Vec::new();
        for &i in &self.selected {
            if let Some(a) = self.annotations.get(i).cloned() {
                let mut c = a;
                c.translate(Vec2::new(24.0, 0.0));
                copies.push(c);
            }
        }
        if copies.is_empty() {
            return false;
        }
        self.push_undo();
        let start = self.annotations.len();
        for c in copies {
            self.annotations.push(c);
        }
        self.selected = (start..self.annotations.len()).collect();
        true
    }

    /// Average colour of the 1px ring just outside `(x, y, w, h)`.
    fn border_average(&self, x: u32, y: u32, w: u32, h: u32) -> image::Rgba<u8> {
        let mut sum = [0u64; 3];
        let mut count = 0u64;
        let mut sample = |px: i32, py: i32| {
            if px >= 0
                && py >= 0
                && px < self.base.width() as i32
                && py < self.base.height() as i32
            {
                let p = self.base.get_pixel(px as u32, py as u32).0;
                sum[0] += p[0] as u64;
                sum[1] += p[1] as u64;
                sum[2] += p[2] as u64;
                count += 1;
            }
        };
        for dx in 0..w as i32 {
            sample(x as i32 + dx, y as i32 - 1);
            sample(x as i32 + dx, y as i32 + h as i32);
        }
        for dy in 0..h as i32 {
            sample(x as i32 - 1, y as i32 + dy);
            sample(x as i32 + w as i32, y as i32 + dy);
        }
        if count > 0 {
            image::Rgba([
                (sum[0] / count) as u8,
                (sum[1] / count) as u8,
                (sum[2] / count) as u8,
                255,
            ])
        } else {
            image::Rgba([255, 255, 255, 255])
        }
    }

    /// Clear the pixels inside `poly` (image coords), either to transparent or
    /// to the average of the surrounding colour. Undoable.
    pub fn clear_region(&mut self, poly: &[(f32, f32)], bounds: Rect, autofill: bool) -> bool {
        let (x, y, w, h) = self.clamp_rect(bounds);
        if w < 2 || h < 2 || poly.len() < 3 {
            return false;
        }
        self.push_undo();
        let fill = if autofill {
            self.border_average(x, y, w, h)
        } else {
            image::Rgba([0, 0, 0, 0])
        };
        for py in y..y + h {
            for px in x..x + w {
                if point_in_polygon((px as f32 + 0.5, py as f32 + 0.5), poly) {
                    self.base.put_pixel(px, py, fill);
                }
            }
        }
        self.dirty = true;
        true
    }

    /// Move the pixels inside `poly` by `offset`; the vacated area is filled
    /// with the surrounding colour (or transparent). Undoable.
    pub fn move_region_masked(
        &mut self,
        poly: &[(f32, f32)],
        bounds: Rect,
        offset: Vec2,
        autofill: bool,
    ) -> bool {
        let (x, y, w, h) = self.clamp_rect(bounds);
        if w < 2 || h < 2 || poly.len() < 3 || offset.length() < 1.0 {
            return false;
        }
        self.push_undo();
        let mut patch = RgbaImage::new(w, h);
        for py in 0..h {
            for px in 0..w {
                if point_in_polygon(
                    ((x + px) as f32 + 0.5, (y + py) as f32 + 0.5),
                    poly,
                ) {
                    patch.put_pixel(px, py, *self.base.get_pixel(x + px, y + py));
                }
            }
        }
        let fill = if autofill {
            self.border_average(x, y, w, h)
        } else {
            image::Rgba([0, 0, 0, 0])
        };
        for py in y..y + h {
            for px in x..x + w {
                if point_in_polygon((px as f32 + 0.5, py as f32 + 0.5), poly) {
                    self.base.put_pixel(px, py, fill);
                }
            }
        }
        let dx = (x as f32 + offset.x.round()) as i64;
        let dy = (y as f32 + offset.y.round()) as i64;
        image::imageops::overlay(&mut self.base, &patch, dx, dy);
        self.dirty = true;
        true
    }

    /// The pixels inside `poly` as an RGBA patch (transparent outside the
    /// polygon), for copying a selection to the clipboard.
    pub fn region_patch(&self, poly: &[(f32, f32)], bounds: Rect) -> Option<RgbaImage> {
        let (x, y, w, h) = self.clamp_rect(bounds);
        if w < 2 || h < 2 || poly.len() < 3 {
            return None;
        }
        let mut out = RgbaImage::new(w, h);
        let mut any = false;
        for py in 0..h {
            for px in 0..w {
                if point_in_polygon(
                    ((x + px) as f32 + 0.5, (y + py) as f32 + 0.5),
                    poly,
                ) {
                    out.put_pixel(px, py, *self.base.get_pixel(x + px, y + py));
                    any = true;
                }
            }
        }
        any.then_some(out)
    }

    /// Mark the base image as changed (texture refresh + thumbnail update).
    pub fn touch(&mut self) {
        self.dirty = true;
        self.edited = true;
    }

    /// Move a rectangular area of the base image by `offset` (image px).
    /// The vacated area is filled with the average colour of its border.
    /// Destructive on the base image, but undoable.
    pub fn move_region(&mut self, rect: Rect, offset: Vec2) {
        let (x, y, w, h) = self.clamp_rect(rect);
        if w < 2 || h < 2 || offset.length() < 1.0 {
            return;
        }
        self.push_undo();
        let patch = image::imageops::crop_imm(&self.base, x, y, w, h).to_image();

        // Border-average fill colour sampled just outside the source rect.
        let mut sum = [0u64; 3];
        let mut count = 0u64;
        let sample = |img: &RgbaImage, px: i32, py: i32, sum: &mut [u64; 3], count: &mut u64| {
            if px >= 0 && py >= 0 && px < img.width() as i32 && py < img.height() as i32 {
                let p = img.get_pixel(px as u32, py as u32).0;
                sum[0] += p[0] as u64;
                sum[1] += p[1] as u64;
                sum[2] += p[2] as u64;
                *count += 1;
            }
        };
        for dx in 0..w as i32 {
            sample(&self.base, x as i32 + dx, y as i32 - 1, &mut sum, &mut count);
            sample(&self.base, x as i32 + dx, y as i32 + h as i32, &mut sum, &mut count);
        }
        for dy in 0..h as i32 {
            sample(&self.base, x as i32 - 1, y as i32 + dy, &mut sum, &mut count);
            sample(&self.base, x as i32 + w as i32, y as i32 + dy, &mut sum, &mut count);
        }
        let fill = if count > 0 {
            image::Rgba([
                (sum[0] / count) as u8,
                (sum[1] / count) as u8,
                (sum[2] / count) as u8,
                255,
            ])
        } else {
            image::Rgba([255, 255, 255, 255])
        };
        for py in y..y + h {
            for px in x..x + w {
                self.base.put_pixel(px, py, fill);
            }
        }

        let max_w = self.base.width() as i32;
        let max_h = self.base.height() as i32;
        let dx = (x as i32 + offset.x.round() as i32).clamp(0, (max_w - w as i32).max(0));
        let dy = (y as i32 + offset.y.round() as i32).clamp(0, (max_h - h as i32).max(0));
        image::imageops::replace(&mut self.base, &patch, dx as i64, dy as i64);
        self.dirty = true;
    }

    /// Crop the base image to `rect` (image coordinates) and shift annotations along.
    pub fn crop(&mut self, rect: Rect) {
        let (x, y, w, h) = self.clamp_rect(rect);
        if w < 2 || h < 2 {
            return;
        }
        self.push_undo();
        self.base = image::imageops::crop_imm(&self.base, x, y, w, h).to_image();
        let d = Vec2::new(-(x as f32), -(y as f32));
        for a in &mut self.annotations {
            a.translate(d);
        }
        self.selected.clear();
        self.dirty = true;
    }

    /// Blur (or pixelate) a region of the base image. Destructive, undoable.
    pub fn blur_region(&mut self, rect: Rect, strength: f32, pixelate: bool) {
        let (x, y, w, h) = self.clamp_rect(rect);
        if w < 2 || h < 2 {
            return;
        }
        self.push_undo();
        let sub = image::imageops::crop_imm(&self.base, x, y, w, h).to_image();
        let done = if pixelate {
            let block = ((strength / 2.0).round() as u32).max(2);
            let bw = (w / block).max(1);
            let bh = (h / block).max(1);
            let small = image::imageops::resize(&sub, bw, bh, FilterType::Nearest);
            image::imageops::resize(&small, w, h, FilterType::Nearest)
        } else {
            image::imageops::blur(&sub, strength / 2.0)
        };
        image::imageops::replace(&mut self.base, &done, x as i64, y as i64);
        self.dirty = true;
    }

    pub fn clamp_rect(&self, rect: Rect) -> (u32, u32, u32, u32) {
        let max_w = self.base.width();
        let max_h = self.base.height();
        let x0 = rect.min.x.floor().clamp(0.0, max_w as f32) as u32;
        let y0 = rect.min.y.floor().clamp(0.0, max_h as f32) as u32;
        let x1 = rect.max.x.ceil().clamp(0.0, max_w as f32) as u32;
        let y1 = rect.max.y.ceil().clamp(0.0, max_h as f32) as u32;
        (x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0))
    }

    /// Base image with all annotations burned in, ready to save or copy.
    pub fn flatten(&self) -> RgbaImage {
        crate::flatten::render(&self.base, &self.annotations)
    }

    /// Resize the canvas (base image resampled, annotations scaled along).
    pub fn resize_canvas(&mut self, new_w: u32, new_h: u32) {
        let (ow, oh) = (self.base.width(), self.base.height());
        if new_w == 0 || new_h == 0 || (new_w == ow && new_h == oh) {
            return;
        }
        self.push_undo();
        let fx = new_w as f32 / ow.max(1) as f32;
        let fy = new_h as f32 / oh.max(1) as f32;
        self.base = image::imageops::resize(
            &self.base,
            new_w,
            new_h,
            image::imageops::FilterType::Lanczos3,
        );
        let s = (fx + fy) / 2.0;
        for a in &mut self.annotations {
            a.remap(|p| Pos2::new(p.x * fx, p.y * fy), s);
        }
        self.selected.clear();
        self.dirty = true;
    }

    /// Rotate the page 90Â° clockwise (or counter-clockwise).
    pub fn rotate_quarter(&mut self, clockwise: bool) {
        let (ow, oh) = (self.base.width(), self.base.height());
        self.push_undo();
        self.base = if clockwise {
            image::imageops::rotate90(&self.base)
        } else {
            image::imageops::rotate270(&self.base)
        };
        let (w, h) = (ow as f32, oh as f32);
        if clockwise {
            for a in &mut self.annotations {
                a.remap(|p| Pos2::new(h - p.y, p.x), 1.0);
            }
        } else {
            for a in &mut self.annotations {
                a.remap(|p| Pos2::new(p.y, w - p.x), 1.0);
            }
        }
        self.selected.clear();
        self.dirty = true;
    }

    /// Rotate the page 180Â°.
    pub fn rotate_half(&mut self) {
        self.push_undo();
        self.base = image::imageops::rotate180(&self.base);
        let (w, h) = (self.base.width() as f32, self.base.height() as f32);
        for a in &mut self.annotations {
            a.remap(|p| Pos2::new(w - p.x, h - p.y), 1.0);
        }
        self.selected.clear();
        self.dirty = true;
    }

    /// Remove a full-width (horizontal) or full-height (vertical) band and
    /// join the pieces. `torn` gives the seam a jagged transparent edge.
    pub fn cut_out_band(&mut self, band: Rect, horizontal: bool, torn: bool) {
        let (iw, ih) = (self.base.width(), self.base.height());
        if horizontal {
            let y0 = band.min.y.round().clamp(0.0, ih as f32) as u32;
            let y1 = band.max.y.round().clamp(y0 as f32, ih as f32) as u32;
            let band_h = y1.saturating_sub(y0);
            if band_h == 0 || y1 >= ih {
                return;
            }
            self.push_undo();
            let mut out = RgbaImage::new(iw, ih - band_h);
            let top_part = image::imageops::crop_imm(&self.base, 0, 0, iw, y0).to_image();
            let bottom_part = image::imageops::crop_imm(&self.base, 0, y1, iw, ih - y1).to_image();
            image::imageops::replace(&mut out, &top_part, 0, 0);
            image::imageops::replace(&mut out, &bottom_part, 0, y0 as i64);
            if torn {
                torn_seam(&mut out, (iw, y0), true);
            }
            self.base = out;
            let (top, hh) = (y0 as f32, band_h as f32);
            for a in &mut self.annotations {
                a.remap(
                    |p| {
                        if p.y < top {
                            p
                        } else if p.y >= top + hh {
                            Pos2::new(p.x, p.y - hh)
                        } else {
                            Pos2::new(p.x, top)
                        }
                    },
                    1.0,
                );
            }
        } else {
            let x0 = band.min.x.round().clamp(0.0, iw as f32) as u32;
            let x1 = band.max.x.round().clamp(x0 as f32, iw as f32) as u32;
            let band_w = x1.saturating_sub(x0);
            if band_w == 0 || x1 >= iw {
                return;
            }
            self.push_undo();
            let mut out = RgbaImage::new(iw - band_w, ih);
            let left_part = image::imageops::crop_imm(&self.base, 0, 0, x0, ih).to_image();
            let right_part = image::imageops::crop_imm(&self.base, x1, 0, iw - x1, ih).to_image();
            image::imageops::replace(&mut out, &left_part, 0, 0);
            image::imageops::replace(&mut out, &right_part, x0 as i64, 0);
            if torn {
                torn_seam(&mut out, (x0, ih), false);
            }
            self.base = out;
            let (left, ww) = (x0 as f32, band_w as f32);
            for a in &mut self.annotations {
                a.remap(
                    |p| {
                        if p.x < left {
                            p
                        } else if p.x >= left + ww {
                            Pos2::new(p.x - ww, p.y)
                        } else {
                            Pos2::new(left, p.y)
                        }
                    },
                    1.0,
                );
            }
        }
        self.selected.clear();
        self.dirty = true;
    }

    /// Add a border frame of `thickness` px around the page.
    pub fn add_border(&mut self, thickness: u32, color: image::Rgba<u8>) {
        let t = thickness.max(1);
        self.push_undo();
        let (w, h) = (self.base.width(), self.base.height());
        let mut out = RgbaImage::from_pixel(w + 2 * t, h + 2 * t, color);
        image::imageops::replace(&mut out, &self.base, t as i64, t as i64);
        self.base = out;
        for a in &mut self.annotations {
            a.translate(Vec2::new(t as f32, t as f32));
        }
        self.dirty = true;
    }

    /// Make the border-connected background transparent (tolerance-based
    /// flood fill from the edges - a magic-wand style remover).
    pub fn remove_background(&mut self, tolerance: f32) {
        self.push_undo();
        let (w, h) = (self.base.width() as usize, self.base.height() as usize);
        if w == 0 || h == 0 {
            return;
        }
        let tol2 = (tolerance.max(0.0).powi(2)) * 3.0;
        let dist2 = |a: &image::Rgba<u8>, b: &image::Rgba<u8>| -> f32 {
            let dr = a.0[0] as f32 - b.0[0] as f32;
            let dg = a.0[1] as f32 - b.0[1] as f32;
            let db = a.0[2] as f32 - b.0[2] as f32;
            dr * dr + dg * dg + db * db
        };
        let corner = *self.base.get_pixel(0, 0);
        let mut bg = vec![false; w * h];
        let mut queue: Vec<(usize, usize)> = Vec::new();
        for x in 0..w {
            queue.push((x, 0));
            queue.push((x, h - 1));
        }
        for y in 0..h {
            queue.push((0, y));
            queue.push((w - 1, y));
        }
        let mut head = 0;
        while head < queue.len() {
            let (x, y) = queue[head];
            head += 1;
            let idx = y * w + x;
            if bg[idx] {
                continue;
            }
            let px = *self.base.get_pixel(x as u32, y as u32);
            if dist2(&px, &corner) > tol2 && !(x == 0 && y == 0) {
                // Gradient chaining: accept if close to an accepted neighbour.
                let mut chained = false;
                for (nx, ny) in neigh(x, y, w, h) {
                    if bg[ny * w + nx] {
                        let nb = *self.base.get_pixel(nx as u32, ny as u32);
                        if dist2(&px, &nb) <= tol2 / 4.0 {
                            chained = true;
                            break;
                        }
                    }
                }
                if !chained {
                    continue;
                }
            }
            bg[idx] = true;
            for (nx, ny) in neigh(x, y, w, h) {
                if !bg[ny * w + nx] {
                    queue.push((nx, ny));
                }
            }
        }
        for y in 0..h {
            for x in 0..w {
                if bg[y * w + x] {
                    self.base.get_pixel_mut(x as u32, y as u32).0[3] = 0;
                }
            }
        }
        self.dirty = true;
    }
}

fn neigh(x: usize, y: usize, w: usize, h: usize) -> Vec<(usize, usize)> {
    let mut out = Vec::with_capacity(4);
    if x > 0 { out.push((x - 1, y)); }
    if x + 1 < w { out.push((x + 1, y)); }
    if y > 0 { out.push((x, y - 1)); }
    if y + 1 < h { out.push((x, y + 1)); }
    out
}

/// Jagged transparent seam where a band was cut out.
fn torn_seam(img: &mut RgbaImage, at: (u32, u32), horizontal: bool) {
    let hash = |n: u32| ((n.wrapping_mul(2654435761)) >> 24) % 7;
    if horizontal {
        let (w, seam_y) = at;
        for x in 0..w {
            let depth = hash(x);
            for d in 0..depth {
                if seam_y > d {
                    img.get_pixel_mut(x, seam_y - 1 - d).0[3] = 0;
                }
            }
        }
    } else {
        let (seam_x, h) = at;
        for y in 0..h {
            let depth = hash(y + 1000);
            for d in 0..depth {
                if seam_x > d {
                    img.get_pixel_mut(seam_x - 1 - d, y).0[3] = 0;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edited_flag_tracks_changes_and_saving() {
        let mut doc = Document::new(RgbaImage::new(10, 10));
        assert!(!doc.edited());
        doc.push_undo();
        assert!(doc.edited());
        doc.mark_saved();
        assert!(!doc.edited());
        let _ = doc.undo();
        assert!(doc.edited());
    }

    #[test]
    fn rotate_and_cut_and_border_geometry() {
        let mut doc = Document::new(RgbaImage::new(20, 10));
        doc.rotate_quarter(true);
        assert_eq!((doc.base.width(), doc.base.height()), (10, 20));
        doc.rotate_half();
        assert_eq!((doc.base.width(), doc.base.height()), (10, 20));

        let mut doc = Document::new(RgbaImage::new(20, 30));
        doc.cut_out_band(Rect::from_min_size(Pos2::new(0.0, 10.0), Vec2::new(20.0, 5.0)), true, true);
        assert_eq!(doc.base.height(), 25);

        let mut doc = Document::new(RgbaImage::new(20, 30));
        doc.add_border(3, image::Rgba([255, 0, 0, 255]));
        assert_eq!((doc.base.width(), doc.base.height()), (26, 36));
        assert_eq!(doc.base.get_pixel(0, 0).0, [255, 0, 0, 255]);
    }

    #[test]
    fn background_remover_clears_edges_only() {
        let mut img = RgbaImage::from_pixel(20, 20, image::Rgba([255, 255, 255, 255]));
        for y in 5..15 {
            for x in 5..15 {
                img.put_pixel(x, y, image::Rgba([200, 30, 30, 255]));
            }
        }
        let mut doc = Document::new(img);
        doc.remove_background(40.0);
        assert_eq!(doc.base.get_pixel(0, 0).0[3], 0);
        assert_eq!(doc.base.get_pixel(10, 10).0[3], 255);
    }

    #[test]
    fn lasso_select_indices_hits_overlapping_annotations() {
        use crate::annotation::Annotation;
        use egui::Color32;

        let mut doc = Document::new(RgbaImage::new(100, 100));
        doc.annotations.push(Annotation::Box {
            rect: Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(20.0, 20.0)),
            color: Color32::WHITE,
            width: 2.0,
            filled: true,
        });
        doc.annotations.push(Annotation::Box {
            rect: Rect::from_min_size(Pos2::new(50.0, 50.0), Vec2::new(20.0, 20.0)),
            color: Color32::WHITE,
            width: 2.0,
            filled: true,
        });
        // A lasso covering the left half only (right box is outside).
        let poly = vec![(0.0, 0.0), (45.0, 0.0), (45.0, 45.0), (0.0, 45.0)];
        let idxs = lasso_select_indices(&doc.annotations, &poly);
        assert_eq!(idxs, vec![0]);

        // A lasso around both boxes.
        let poly2 = vec![(0.0, 0.0), (75.0, 0.0), (75.0, 75.0), (0.0, 75.0)];
        assert_eq!(lasso_select_indices(&doc.annotations, &poly2), vec![0, 1]);
    }

    #[test]
    fn rect_hits_lasso_detects_overlap() {
        // Polygon entirely outside the rect.
        let r = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(10.0, 10.0));
        let poly = vec![(20.0, 20.0), (40.0, 20.0), (40.0, 40.0), (20.0, 40.0)];
        assert!(!rect_hits_lasso(r, &poly));

        // Polygon vertex inside the rect.
        let poly2 = vec![(5.0, 5.0), (30.0, 5.0), (30.0, 30.0), (5.0, 30.0)];
        assert!(rect_hits_lasso(r, &poly2));

        // Rect corner inside the polygon.
        let poly3 = vec![(0.0, 0.0), (50.0, 0.0), (50.0, 50.0), (0.0, 50.0)];
        assert!(rect_hits_lasso(r, &poly3));

        // Polygon edge crossing the rect (edge x=5 passes through the rect).
        let poly4 = vec![(5.0, -5.0), (15.0, -5.0), (15.0, 15.0), (5.0, 15.0)];
        assert!(rect_hits_lasso(r, &poly4));

        // Degenerate polygon.
        let poly5 = vec![(5.0, 5.0), (5.0, 5.0)];
        assert!(!rect_hits_lasso(r, &poly5));
    }

    #[test]
    fn copy_selected_duplicates_and_selects_copies() {
        use crate::annotation::Annotation;
        use egui::Color32;

        let mut doc = Document::new(RgbaImage::new(100, 100));
        doc.annotations.push(Annotation::Box {
            rect: Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(5.0, 5.0)),
            color: Color32::WHITE,
            width: 2.0,
            filled: true,
        });
        doc.annotations.push(Annotation::Box {
            rect: Rect::from_min_size(Pos2::new(40.0, 40.0), Vec2::new(5.0, 5.0)),
            color: Color32::WHITE,
            width: 2.0,
            filled: true,
        });
        doc.selected = vec![0, 1];
        assert!(doc.copy_selected());
        assert_eq!(doc.annotations.len(), 4);
        // Copies are offset by (24, 0).
        assert_eq!(
            doc.annotations[2].bounds().min,
            Pos2::new(34.0, 10.0)
        );
        assert_eq!(doc.selected, vec![2, 3]);
    }

    #[test]
    fn clear_region_clears_only_inside_polygon() {
        let mut img = RgbaImage::from_pixel(20, 20, image::Rgba([10, 20, 30, 255]));
        let mut doc = Document::new(std::mem::take(&mut img));
        // Square polygon covering the top-left 10x10 area.
        let poly = vec![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        let bounds = Rect::from_min_size(Pos2::ZERO, Vec2::new(10.0, 10.0));
        assert!(doc.clear_region(&poly, bounds, false));
        assert_eq!(doc.base.get_pixel(5, 5).0[3], 0); // inside -> transparent
        assert_eq!(doc.base.get_pixel(15, 15).0[3], 255); // outside untouched
    }

    #[test]
    fn clear_region_autofill_uses_surrounding_colour() {
        let mut img = RgbaImage::from_pixel(20, 20, image::Rgba([200, 40, 40, 255]));
        // A differently coloured 6x6 patch in the middle.
        for y in 7..13 {
            for x in 7..13 {
                img.put_pixel(x, y, image::Rgba([0, 0, 255, 255]));
            }
        }
        let mut doc = Document::new(img);
        let poly = vec![(7.0, 7.0), (13.0, 7.0), (13.0, 13.0), (7.0, 13.0)];
        let bounds = Rect::from_min_size(Pos2::new(7.0, 7.0), Vec2::new(6.0, 6.0));
        assert!(doc.clear_region(&poly, bounds, true));
        let px = doc.base.get_pixel(10, 10).0;
        assert_eq!(&px[..3], &[200, 40, 40]); // filled with the border colour
        assert_eq!(px[3], 255);
    }

    #[test]
    fn move_region_masked_moves_pixels() {
        let mut img = RgbaImage::from_pixel(20, 20, image::Rgba([0, 0, 0, 255]));
        for y in 2..6 {
            for x in 2..6 {
                img.put_pixel(x, y, image::Rgba([255, 255, 0, 255]));
            }
        }
        let mut doc = Document::new(img);
        let poly = vec![(2.0, 2.0), (6.0, 2.0), (6.0, 6.0), (2.0, 6.0)];
        let bounds = Rect::from_min_size(Pos2::new(2.0, 2.0), Vec2::new(4.0, 4.0));
        assert!(doc.move_region_masked(&poly, bounds, Vec2::new(10.0, 10.0), false));
        assert_eq!(doc.base.get_pixel(4, 4).0[3], 0); // source cleared (transparent)
        assert_eq!(doc.base.get_pixel(14, 14).0, [255, 255, 0, 255]); // moved
    }

    #[test]
    fn region_patch_returns_masked_pixels() {
        let mut img = RgbaImage::from_pixel(20, 20, image::Rgba([9, 9, 9, 255]));
        img.put_pixel(5, 5, image::Rgba([1, 2, 3, 255]));
        let doc = Document::new(img);
        let poly = vec![(4.0, 4.0), (7.0, 4.0), (7.0, 7.0), (4.0, 7.0)];
        let bounds = Rect::from_min_size(Pos2::new(4.0, 4.0), Vec2::new(3.0, 3.0));
        let patch = doc.region_patch(&poly, bounds).unwrap();
        assert_eq!(patch.get_pixel(1, 1).0, [1, 2, 3, 255]); // inside keeps pixels
        assert_eq!(patch.get_pixel(0, 0).0[3], 255);
    }

    #[test]
    fn remove_selected_removes_all_selected() {
        use crate::annotation::Annotation;
        use egui::Color32;

        let mut doc = Document::new(RgbaImage::new(100, 100));
        for y in 0..3 {
            doc.annotations.push(Annotation::Box {
                rect: Rect::from_min_size(Pos2::new(0.0, y as f32 * 10.0), Vec2::new(5.0, 5.0)),
                color: Color32::WHITE,
                width: 2.0,
                filled: true,
            });
        }
        doc.selected = vec![0, 1, 2];
        assert!(doc.remove_selected());
        assert!(doc.annotations.is_empty());
        assert!(doc.selected.is_empty());
        // Removing again is a no-op returning false.
        assert!(!doc.remove_selected());
    }
}
