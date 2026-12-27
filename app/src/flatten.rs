use ab_glyph::{FontArc, PxScale};
use egui::Color32;
use image::{Rgba, RgbaImage};
use imageproc::drawing::{
    draw_filled_circle_mut, draw_filled_ellipse_mut, draw_filled_rect_mut, draw_hollow_ellipse_mut,
    draw_hollow_rect_mut, draw_line_segment_mut, draw_text_mut,
};
use imageproc::rect::Rect as ImgRect;

use crate::annotation::Annotation;

/// Burn every annotation into a copy of `base`, producing the final image.
pub fn render(base: &RgbaImage, annotations: &[Annotation]) -> RgbaImage {
    let mut img = base.clone();
    let default_font = load_font();
    let mut font_cache: std::collections::HashMap<String, Option<FontArc>> = std::collections::HashMap::new();
    for a in annotations {
        let family = annotation_font_family(a);
        let font = if family.is_empty() {
            default_font.as_ref()
        } else {
            font_cache
                .entry(family.to_string())
                .or_insert_with(|| load_font_for_family(family).or_else(|| default_font.clone()))
                .as_ref()
        };
        draw(&mut img, a, font, base);
    }
    img
}

fn annotation_font_family(a: &Annotation) -> &str {
    match a {
        Annotation::Text { font_family, .. } => font_family.as_str(),
        Annotation::Callout { font_family, .. } => font_family.as_str(),
        _ => "",
    }
}

pub(crate) fn load_font_for_family(family: &str) -> Option<FontArc> {
    let candidates = crate::annotation::font_file_candidates(family);
    if candidates.is_empty() {
        return None;
    }
    for dir in font_dirs() {
        for name in candidates {
            let path = dir.join(name);
            if let Ok(bytes) = std::fs::read(&path) {
                if let Ok(f) = FontArc::try_from_vec(bytes) {
                    return Some(f);
                }
            }
        }
    }
    // Fallback: scan for matching file names.
    for dir in font_dirs() {
        let mut found = Vec::new();
        collect_fonts(&dir, 2, &mut found);
        for path in found {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if candidates.iter().any(|c| name == c.to_ascii_lowercase()) {
                if let Ok(bytes) = std::fs::read(&path) {
                    if let Ok(f) = FontArc::try_from_vec(bytes) {
                        return Some(f);
                    }
                }
            }
        }
    }
    None
}

pub(crate) fn load_font() -> Option<FontArc> {
    let mut candidates: Vec<std::path::PathBuf> = Vec::new();
    #[cfg(target_os = "windows")]
    {
        for f in ["segoeui.ttf", "arial.ttf", "calibri.ttf"] {
            candidates.push(std::path::Path::new("C:\\Windows\\Fonts").join(f));
        }
    }
    #[cfg(target_os = "macos")]
    {
        for p in [
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/Library/Fonts/Arial.ttf",
            "/System/Library/Fonts/Helvetica.ttf",
            "/System/Library/Fonts/SFNS.ttf",
        ] {
            candidates.push(p.into());
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        for p in [
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
            "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
            "/usr/share/fonts/liberation-sans/LiberationSans-Regular.ttf",
        ] {
            candidates.push(p.into());
        }
    }

    let mut found = Vec::new();
    for dir in font_dirs() {
        collect_fonts(&dir, 3, &mut found);
    }
    candidates.extend(found);

    for path in candidates {
        if let Ok(bytes) = std::fs::read(&path)
            && let Ok(f) = FontArc::try_from_vec(bytes)
        {
            return Some(f);
        }
    }
    None
}

fn font_dirs() -> Vec<std::path::PathBuf> {
    let mut dirs: Vec<std::path::PathBuf> = Vec::new();
    #[cfg(target_os = "windows")]
    {
        dirs.push("C:\\Windows\\Fonts".into());
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            dirs.push(std::path::Path::new(&local).join("Microsoft\\Windows\\Fonts"));
        }
    }
    #[cfg(target_os = "macos")]
    {
        dirs.push("/System/Library/Fonts".into());
        dirs.push("/System/Library/Fonts/Supplemental".into());
        dirs.push("/Library/Fonts".into());
        if let Ok(home) = std::env::var("HOME") {
            dirs.push(std::path::Path::new(&home).join("Library/Fonts"));
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        dirs.push("/usr/share/fonts".into());
        dirs.push("/usr/local/share/fonts".into());
        if let Ok(home) = std::env::var("HOME") {
            dirs.push(std::path::Path::new(&home).join(".local/share/fonts"));
            dirs.push(std::path::Path::new(&home).join(".fonts"));
        }
    }
    dirs
}

fn collect_fonts(dir: &std::path::Path, depth: usize, out: &mut Vec<std::path::PathBuf>) {
    if depth == 0 || out.len() > 64 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_fonts(&path, depth - 1, out);
        } else {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if ext == "ttf" || ext == "otf" {
                out.push(path);
            }
        }
    }
}

fn opaque(c: Color32) -> Rgba<u8> {
    Rgba([c.r(), c.g(), c.b(), 255])
}

fn thick_line(img: &mut RgbaImage, a: (f32, f32), b: (f32, f32), w: f32, color: Rgba<u8>) {
    let n = (w.round() as i32).max(1);
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let len = (dx * dx + dy * dy).sqrt().max(0.001);
    let px = -dy / len;
    let py = dx / len;
    for i in 0..n {
        let off = i as f32 - (n as f32 - 1.0) / 2.0;
        draw_line_segment_mut(
            img,
            (a.0 + px * off, a.1 + py * off),
            (b.0 + px * off, b.1 + py * off),
            color,
        );
    }
}

fn thick_rect(img: &mut RgbaImage, x: i32, y: i32, w: i32, h: i32, t: i32, color: Rgba<u8>) {
    for i in 0..t.max(1) {
        let rw = (w + 2 * i).max(1) as u32;
        let rh = (h + 2 * i).max(1) as u32;
        draw_hollow_rect_mut(img, ImgRect::at(x - i, y - i).of_size(rw, rh), color);
    }
}

fn blend_rect(img: &mut RgbaImage, x0: i32, y0: i32, x1: i32, y1: i32, color: Color32) {
    let alpha = color.a() as f32 / 255.0;
    let (w, h) = img.dimensions();
    let x0 = x0.clamp(0, w as i32) as u32;
    let y0 = y0.clamp(0, h as i32) as u32;
    let x1 = x1.clamp(0, w as i32) as u32;
    let y1 = y1.clamp(0, h as i32) as u32;
    for y in y0..y1 {
        for x in x0..x1 {
            let p = img.get_pixel_mut(x, y);
            p.0[0] = (p.0[0] as f32 * (1.0 - alpha) + color.r() as f32 * alpha) as u8;
            p.0[1] = (p.0[1] as f32 * (1.0 - alpha) + color.g() as f32 * alpha) as u8;
            p.0[2] = (p.0[2] as f32 * (1.0 - alpha) + color.b() as f32 * alpha) as u8;
        }
    }
}

fn draw_text_block(
    img: &mut RgbaImage,
    font: &FontArc,
    x: f32,
    y: f32,
    size: f32,
    color: Color32,
    text: &str,
) {
    let scale = PxScale::from(size);
    for (i, line) in text.lines().enumerate() {
        draw_text_mut(
            img,
            opaque(color),
            x as i32,
            (y + i as f32 * size * 1.25) as i32,
            scale,
            font,
            line,
        );
    }
}

fn draw(img: &mut RgbaImage, a: &Annotation, font: Option<&FontArc>, src_base: &RgbaImage) {
    match a {
        Annotation::Arrow {
            start,
            end,
            color,
            width,
        } => {
            thick_line(
                img,
                (start.x, start.y),
                (end.x, end.y),
                *width,
                opaque(*color),
            );
            let d = *end - *start;
            if d.length() > 1.0 {
                let dir = d.normalized();
                let perp = egui::Vec2::new(-dir.y, dir.x);
                let head = (width * 3.5).max(9.0);
                let tip = *end;
                let left = tip - dir * head + perp * head * 0.45;
                let right = tip - dir * head - perp * head * 0.45;
                thick_line(img, (tip.x, tip.y), (left.x, left.y), *width, opaque(*color));
                thick_line(img, (tip.x, tip.y), (right.x, right.y), *width, opaque(*color));
            }
        }
        Annotation::Line {
            start,
            end,
            color,
            width,
        } => {
            thick_line(
                img,
                (start.x, start.y),
                (end.x, end.y),
                *width,
                opaque(*color),
            );
        }
        Annotation::Box {
            rect,
            color,
            width,
            filled,
        } => {
            let (x, y, w, h) = self::clamp(*rect, img);
            if w <= 0 || h <= 0 {
                return;
            }
            if *filled {
                draw_filled_rect_mut(
                    img,
                    ImgRect::at(x, y).of_size(w as u32, h as u32),
                    opaque(*color),
                );
            } else {
                thick_rect(img, x, y, w, h, width.round() as i32, opaque(*color));
            }
        }
        Annotation::Ellipse {
            rect,
            color,
            width,
            filled,
        } => {
            let c = rect.center();
            let r = rect.size() / 2.0;
            if r.x < 1.0 || r.y < 1.0 {
                return;
            }
            if *filled {
                draw_filled_ellipse_mut(
                    img,
                    (c.x as i32, c.y as i32),
                    r.x as i32,
                    r.y as i32,
                    opaque(*color),
                );
            } else {
                let n = (width.round() as i32).max(1);
                for i in 0..n {
                    let off = i - n / 2;
                    draw_hollow_ellipse_mut(
                        img,
                        (c.x as i32, c.y as i32),
                        (r.x as i32 + off).max(1),
                        (r.y as i32 + off).max(1),
                        opaque(*color),
                    );
                }
            }
        }
        Annotation::Highlight { rect, color } => {
            let (x, y, w, h) = self::clamp(*rect, img);
            blend_rect(img, x, y, x + w, y + h, *color);
        }
        Annotation::Pen {
            points,
            color,
            width,
        } => {
            for w in points.windows(2) {
                thick_line(
                    img,
                    (w[0].x, w[0].y),
                    (w[1].x, w[1].y),
                    *width,
                    opaque(*color),
                );
            }
        }
        Annotation::Text {
            pos,
            text,
            color,
            size,
            ..
        } => {
            if let Some(font) = font {
                draw_text_block(img, font, pos.x, pos.y, *size, *color, text);
            }
        }
        Annotation::Step {
            center,
            number,
            color,
            radius,
        } => {
            draw_filled_circle_mut(
                img,
                (center.x as i32, center.y as i32),
                *radius as i32,
                opaque(*color),
            );
            if let Some(font) = font {
                let text = number.to_string();
                let size = radius * 1.1;
                let tw = text.len() as f32 * size * 0.6;
                draw_text_block(
                    img,
                    font,
                    center.x - tw / 2.0,
                    center.y - size * 0.62,
                    size,
                    crate::annotation::contrast_text(*color),
                    &text,
                );
            }
        }
        Annotation::Callout {
            rect,
            text,
            color,
            font_size,
            tail_to,
            ..
        } => {
            // Tail first, then the box on top.
            let a = egui::pos2(rect.center().x - rect.width() * 0.18, rect.max.y);
            let b = egui::pos2(rect.center().x + rect.width() * 0.18, rect.max.y);
            thick_line(img, (a.x, a.y), (tail_to.x, tail_to.y), 3.0, opaque(*color));
            thick_line(img, (b.x, b.y), (tail_to.x, tail_to.y), 3.0, opaque(*color));
            thick_line(img, (a.x, a.y), (b.x, b.y), 3.0, opaque(*color));
            let (x, y, w, h) = self::clamp(*rect, img);
            if w > 0 && h > 0 {
                draw_filled_rect_mut(
                    img,
                    ImgRect::at(x, y).of_size(w as u32, h as u32),
                    opaque(*color),
                );
            }
            if let Some(font) = font {
                draw_text_block(
                    img,
                    font,
                    rect.min.x + font_size * 0.4,
                    rect.min.y + font_size * 0.35,
                    *font_size,
                    crate::annotation::contrast_text(*color),
                    text,
                );
            }
        }
        Annotation::Stamp {
            center,
            glyph,
            color,
            size,
        } => {
            draw_filled_circle_mut(
                img,
                (center.x as i32, center.y as i32),
                (size * 0.62) as i32,
                opaque(*color),
            );
            if let Some(font) = font {
                let tw = glyph.chars().count() as f32 * size * 0.6;
                draw_text_block(
                    img,
                    font,
                    center.x - tw / 2.0,
                    center.y - size * 0.62,
                    *size,
                    crate::annotation::contrast_text(*color),
                    glyph,
                );
            }
        }
        Annotation::Spotlight { rect, alpha } => {
            let a = *alpha as f32 / 255.0;
            let (w, h) = img.dimensions();
            for y in 0..h {
                for x in 0..w {
                    let inside = (x as f32) >= rect.min.x
                        && (x as f32) < rect.max.x
                        && (y as f32) >= rect.min.y
                        && (y as f32) < rect.max.y;
                    if !inside {
                        let p = img.get_pixel_mut(x, y);
                        p.0[0] = (p.0[0] as f32 * (1.0 - a)) as u8;
                        p.0[1] = (p.0[1] as f32 * (1.0 - a)) as u8;
                        p.0[2] = (p.0[2] as f32 * (1.0 - a)) as u8;
                    }
                }
            }
            let (x, y, rw, rh) = self::clamp(*rect, img);
            if rw > 0 && rh > 0 {
                draw_hollow_rect_mut(
                    img,
                    ImgRect::at(x, y).of_size(rw as u32, rh as u32),
                    Rgba([255, 255, 255, 255]),
                );
            }
        }
        Annotation::Magnify {
            source,
            dest_center,
            radius,
            color,
        } => {
            draw_magnify_into(img, src_base, *source, *dest_center, *radius, *color);
        }
    }
}

/// Sample `source` from `src` into the lens circle on `img`.
fn draw_magnify_into(
    img: &mut RgbaImage,
    src: &RgbaImage,
    source: egui::Rect,
    dest_center: egui::Pos2,
    radius: f32,
    ring: Color32,
) {
    let r = radius.round().max(4.0);
    let d = (r * 2.0) as u32;
    let (cx, cy) = (dest_center.x, dest_center.y);
    for dy in 0..d {
        for dx in 0..d {
            let px = (dx as f32) - r + 0.5;
            let py = (dy as f32) - r + 0.5;
            if px * px + py * py > r * r {
                continue;
            }
            let u = (dx as f32 + 0.5) / d as f32;
            let v = (dy as f32 + 0.5) / d as f32;
            let sx = source.min.x + u * source.width();
            let sy = source.min.y + v * source.height();
            let (tx, ty) = (cx - r + dx as f32, cy - r + dy as f32);
            if tx < 0.0
                || ty < 0.0
                || tx >= img.width() as f32
                || ty >= img.height() as f32
                || sx < 0.0
                || sy < 0.0
                || sx >= src.width() as f32
                || sy >= src.height() as f32
            {
                continue;
            }
            let p = *src.get_pixel(sx as u32, sy as u32);
            img.put_pixel(tx as u32, ty as u32, p);
        }
    }
    imageproc::drawing::draw_hollow_circle_mut(
        img,
        (cx.round() as i32, cy.round() as i32),
        r as i32,
        opaque(ring),
    );
}

/// Render one magnifier lens as a transparent-centred preview image.
pub fn magnify_preview(
    base: &RgbaImage,
    source: egui::Rect,
    _dest_center: egui::Pos2,
    radius: f32,
    ring: Color32,
) -> RgbaImage {
    let d = (radius.round().max(4.0) * 2.0) as u32;
    let mut out = RgbaImage::new(d.max(1), d.max(1));
    // Draw at temporary centre (image coords) then the caller positions it.
    let tmp_center = egui::pos2(d as f32 / 2.0, d as f32 / 2.0);
    let r = radius.round().max(4.0);
    for dy in 0..d {
        for dx in 0..d {
            let px = dx as f32 - r + 0.5;
            let py = dy as f32 - r + 0.5;
            if px * px + py * py > r * r {
                continue;
            }
            let u = (dx as f32 + 0.5) / d as f32;
            let v = (dy as f32 + 0.5) / d as f32;
            let sx = source.min.x + u * source.width();
            let sy = source.min.y + v * source.height();
            if sx < 0.0
                || sy < 0.0
                || sx >= base.width() as f32
                || sy >= base.height() as f32
            {
                continue;
            }
            let p = *base.get_pixel(sx as u32, sy as u32);
            out.put_pixel(dx, dy, p);
        }
    }
    imageproc::drawing::draw_hollow_circle_mut(
        &mut out,
        (tmp_center.x as i32, tmp_center.y as i32),
        r as i32,
        opaque(ring),
    );
    out
}

fn clamp(rect: egui::Rect, img: &RgbaImage) -> (i32, i32, i32, i32) {
    let (w, h) = img.dimensions();
    let x0 = rect.min.x.round().clamp(0.0, w as f32) as i32;
    let y0 = rect.min.y.round().clamp(0.0, h as f32) as i32;
    let x1 = rect.max.x.round().clamp(0.0, w as f32) as i32;
    let y1 = rect.max.y.round().clamp(0.0, h as f32) as i32;
    (x0, y0, x1 - x0, y1 - y0)
}
