use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};

use crate::view::View;

/// One editable annotation drawn on top of the captured image.
#[derive(Clone, Debug)]
pub enum Annotation {
    Arrow {
        start: Pos2,
        end: Pos2,
        color: Color32,
        width: f32,
    },
    Line {
        start: Pos2,
        end: Pos2,
        color: Color32,
        width: f32,
    },
    Box {
        rect: Rect,
        color: Color32,
        width: f32,
        filled: bool,
    },
    Ellipse {
        rect: Rect,
        color: Color32,
        width: f32,
        filled: bool,
    },
    Highlight {
        rect: Rect,
        color: Color32,
    },
    Pen {
        points: Vec<Pos2>,
        color: Color32,
        width: f32,
    },
    Text {
        pos: Pos2,
        text: String,
        color: Color32,
        size: f32,
        font_family: String,
    },
    Step {
        center: Pos2,
        number: u32,
        color: Color32,
        radius: f32,
    },
    /// Text box with a filled background and a tail pointing at `tail_to`.
    Callout {
        rect: Rect,
        text: String,
        color: Color32,
        font_size: f32,
        tail_to: Pos2,
        font_family: String,
    },
    /// A big glyph badge (✓, !, ★, …) in a filled circle.
    Stamp {
        center: Pos2,
        glyph: String,
        color: Color32,
        size: f32,
    },
    /// Dims everything outside `rect`.
    Spotlight { rect: Rect, alpha: u8 },
    /// Circular magnifier: shows `source` enlarged around `dest_center`.
    Magnify {
        source: Rect,
        dest_center: Pos2,
        radius: f32,
        color: Color32,
    },
}

/// A color that stays readable on top of `background`.
pub fn contrast_text(background: Color32) -> Color32 {
    let l = 0.299 * background.r() as f32 + 0.587 * background.g() as f32 + 0.114 * background.b() as f32;
    if l > 140.0 {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

fn ellipse_points(rect: Rect, n: usize) -> Vec<Pos2> {
    let c = rect.center();
    let r = rect.size() / 2.0;
    (0..n)
        .map(|i| {
            let t = i as f32 / n as f32 * std::f32::consts::TAU;
            c + Vec2::new(r.x * t.cos(), r.y * t.sin())
        })
        .collect()
}

fn segment_distance(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let len2 = ab.length_sq();
    if len2 <= f32::EPSILON {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

/// Font families offered in the UI.
pub const FONT_FAMILIES: &[&str] = &[
    "Default",
    "Arial",
    "Segoe UI",
    "Calibri",
    "Times New Roman",
    "Georgia",
    "Verdana",
    "Tahoma",
    "Trebuchet MS",
    "Courier New",
    "Consolas",
    "Comic Sans MS",
];

/// Map a font family name to an egui FontId. Families are registered at startup
/// when their font files are found; unknown names fall back to proportional.
pub fn font_id_for(family: &str, size: f32) -> FontId {
    let family = family.trim();
    if family.is_empty() || family.eq_ignore_ascii_case("default") {
        FontId::proportional(size)
    } else if family.eq_ignore_ascii_case("monospace") {
        FontId::monospace(size)
    } else {
        FontId::new(size, egui::FontFamily::Name(family.into()))
    }
}

/// Candidate font file names for a family (used by flatten and font loading).
pub fn font_file_candidates(family: &str) -> &'static [&'static str] {
    match family.trim().to_ascii_lowercase().as_str() {
        "arial" => &["arial.ttf", "Arial.ttf", "LiberationSans-Regular.ttf", "DejaVuSans.ttf"],
        "segoe ui" => &["segoeui.ttf", "SegoeUI.ttf"],
        "calibri" => &["calibri.ttf", "Calibri.ttf"],
        "times new roman" => &["times.ttf", "Times New Roman.ttf", "LiberationSerif-Regular.ttf", "DejaVuSerif.ttf"],
        "georgia" => &["georgia.ttf", "Georgia.ttf"],
        "verdana" => &["verdana.ttf", "Verdana.ttf", "DejaVuSans.ttf"],
        "tahoma" => &["tahoma.ttf", "Tahoma.ttf", "DejaVuSans.ttf"],
        "trebuchet ms" => &["trebuc.ttf", "Trebuchet MS.ttf", "DejaVuSans.ttf"],
        "courier new" => &["cour.ttf", "Courier New.ttf", "LiberationMono-Regular.ttf", "DejaVuSansMono.ttf"],
        "consolas" => &["consola.ttf", "Consolas.ttf", "LiberationMono-Regular.ttf", "DejaVuSansMono.ttf"],
        "comic sans ms" => &["comic.ttf", "Comic Sans MS.ttf", "DejaVuSans.ttf"],
        _ => &[],
    }
}

impl Annotation {
    pub fn kind_name(&self) -> &'static str {
        match self {
            Annotation::Arrow { .. } => "Arrow",
            Annotation::Line { .. } => "Line",
            Annotation::Box { .. } => "Rectangle",
            Annotation::Ellipse { .. } => "Ellipse",
            Annotation::Highlight { .. } => "Highlight",
            Annotation::Pen { .. } => "Pen",
            Annotation::Text { .. } => "Text",
            Annotation::Step { .. } => "Step",
            Annotation::Callout { .. } => "Callout",
            Annotation::Stamp { .. } => "Stamp",
            Annotation::Spotlight { .. } => "Spotlight",
            Annotation::Magnify { .. } => "Magnify",
        }
    }

    pub fn draw(&self, painter: &Painter, view: &View) {
        let s = view.scale;
        match self {
            Annotation::Arrow {
                start,
                end,
                color,
                width,
            } => {
                let a = view.to_screen(*start);
                let b = view.to_screen(*end);
                let w = (width * s).max(1.0);
                painter.line_segment([a, b], Stroke::new(w, *color));
                let d = b - a;
                if d.length() > 1.0 {
                    let dir = d.normalized();
                    let perp = Vec2::new(-dir.y, dir.x);
                    let head = (w * 3.5).max(9.0);
                    painter.add(Shape::convex_polygon(
                        vec![
                            b,
                            b - dir * head + perp * head * 0.45,
                            b - dir * head - perp * head * 0.45,
                        ],
                        *color,
                        Stroke::NONE,
                    ));
                }
            }
            Annotation::Line {
                start,
                end,
                color,
                width,
            } => {
                painter.line_segment(
                    [view.to_screen(*start), view.to_screen(*end)],
                    Stroke::new((width * s).max(1.0), *color),
                );
            }
            Annotation::Box {
                rect,
                color,
                width,
                filled,
            } => {
                let r = view.rect_to_screen(*rect);
                if *filled {
                    painter.rect_filled(r, 0.0, *color);
                } else {
                    painter.rect_stroke(
                        r,
                        0.0,
                        Stroke::new((width * s).max(1.0), *color),
                        egui::StrokeKind::Inside,
                    );
                }
            }
            Annotation::Ellipse {
                rect,
                color,
                width,
                filled,
            } => {
                let r = view.rect_to_screen(*rect);
                let pts = ellipse_points(r, 64);
                if *filled {
                    painter.add(Shape::convex_polygon(pts, *color, Stroke::NONE));
                } else {
                    painter.add(Shape::closed_line(
                        pts,
                        Stroke::new((width * s).max(1.0), *color),
                    ));
                }
            }
            Annotation::Highlight { rect, color } => {
                painter.rect_filled(view.rect_to_screen(*rect), 0.0, *color);
            }
            Annotation::Pen {
                points,
                color,
                width,
            } => {
                if points.len() >= 2 {
                    let pts: Vec<Pos2> = points.iter().map(|p| view.to_screen(*p)).collect();
                    painter.add(Shape::line(pts, Stroke::new((width * s).max(1.0), *color)));
                }
            }
            Annotation::Text {
                pos,
                text,
                color,
                size,
                font_family,
            } => {
                let p = view.to_screen(*pos);
                let font = font_id_for(font_family, (size * s).max(4.0));
                let line_h = size * s * 1.25;
                for (i, line) in text.lines().enumerate() {
                    painter.text(
                        p + Vec2::new(0.0, i as f32 * line_h),
                        Align2::LEFT_TOP,
                        line,
                        font.clone(),
                        *color,
                    );
                }
            }
            Annotation::Step {
                center,
                number,
                color,
                radius,
            } => {
                let c = view.to_screen(*center);
                let r = (radius * s).max(4.0);
                painter.circle_filled(c, r, *color);
                painter.text(
                    c,
                    Align2::CENTER_CENTER,
                    number.to_string(),
                    FontId::proportional((r * 1.1).max(6.0)),
                    contrast_text(*color),
                );
            }
            Annotation::Callout {
                rect,
                text,
                color,
                font_size,
                tail_to,
                font_family,
            } => {
                let r = view.rect_to_screen(*rect);
                let tip = view.to_screen(*tail_to);
                // Tail: triangle from the box bottom edge to the tip.
                let a = Pos2::new(r.center().x - r.width() * 0.18, r.max.y);
                let b = Pos2::new(r.center().x + r.width() * 0.18, r.max.y);
                painter.add(Shape::convex_polygon(vec![a, b, tip], *color, Stroke::NONE));
                painter.rect_filled(r, 6.0 * s, *color);
                let font = font_id_for(font_family, (font_size * s).max(4.0));
                let pad = 8.0 * s;
                painter.with_clip_rect(r.shrink(pad / 2.0)).text(
                    r.min + Vec2::splat(pad),
                    Align2::LEFT_TOP,
                    text.as_str(),
                    font,
                    contrast_text(*color),
                );
            }
            Annotation::Stamp {
                center,
                glyph,
                color,
                size,
            } => {
                let c = view.to_screen(*center);
                let r = (size * 0.62 * s).max(5.0);
                painter.circle_filled(c, r, *color);
                painter.text(
                    c,
                    Align2::CENTER_CENTER,
                    glyph.as_str(),
                    FontId::proportional((size * s).max(6.0)),
                    contrast_text(*color),
                );
            }
            Annotation::Spotlight { rect, alpha } => {
                let r = view.rect_to_screen(*rect);
                let big = r.expand(6000.0);
                let shade = Color32::from_rgba_unmultiplied(0, 0, 0, *alpha);
                painter.rect_filled(
                    Rect::from_min_max(big.min, Pos2::new(big.max.x, r.min.y)),
                    0.0,
                    shade,
                );
                painter.rect_filled(
                    Rect::from_min_max(Pos2::new(big.min.x, r.max.y), big.max),
                    0.0,
                    shade,
                );
                painter.rect_filled(
                    Rect::from_min_max(
                        Pos2::new(big.min.x, r.min.y),
                        Pos2::new(r.min.x, r.max.y),
                    ),
                    0.0,
                    shade,
                );
                painter.rect_filled(
                    Rect::from_min_max(
                        Pos2::new(r.max.x, r.min.y),
                        Pos2::new(big.max.x, r.max.y),
                    ),
                    0.0,
                    shade,
                );
                painter.rect_stroke(
                    r,
                    0.0,
                    Stroke::new(1.5, Color32::WHITE.gamma_multiply(0.7)),
                    StrokeKind::Inside,
                );
            }
            Annotation::Magnify {
                source,
                dest_center,
                radius,
                color,
            } => {
                let src = view.rect_to_screen(*source);
                painter.rect_stroke(
                    src,
                    0.0,
                    Stroke::new(1.2, *color),
                    StrokeKind::Inside,
                );
                let c = view.to_screen(*dest_center);
                let r = (radius * s).max(4.0);
                painter.circle_stroke(c, r, Stroke::new(2.5, *color));
                // Connector from source centre to the lens.
                painter.line_segment(
                    [src.center(), c],
                    Stroke::new(1.2, *color),
                );
            }
        }
    }

    pub fn bounds(&self) -> Rect {
        match self {
            Annotation::Arrow { start, end, .. } | Annotation::Line { start, end, .. } => {
                Rect::from_two_pos(*start, *end)
            }
            Annotation::Box { rect, .. }
            | Annotation::Ellipse { rect, .. }
            | Annotation::Highlight { rect, .. } => *rect,
            Annotation::Pen { points, .. } => {
                if points.is_empty() {
                    return Rect::ZERO;
                }
                let mut min = points[0];
                let mut max = points[0];
                for p in points {
                    min = Pos2::new(min.x.min(p.x), min.y.min(p.y));
                    max = Pos2::new(max.x.max(p.x), max.y.max(p.y));
                }
                Rect::from_min_max(min, max)
            }
            Annotation::Text {
                pos, text, size, ..
            } => {
                let lines: Vec<&str> = text.lines().collect();
                let longest = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0) as f32;
                Rect::from_min_size(
                    *pos,
                    Vec2::new(
                        (longest * size * 0.55).max(*size),
                        (lines.len().max(1) as f32) * size * 1.25,
                    ),
                )
            }
            Annotation::Step {
                center, radius, ..
            } => Rect::from_center_size(*center, Vec2::splat(radius * 2.0)),
            Annotation::Callout {
                rect, tail_to, ..
            } => rect.union(Rect::from_min_size(*tail_to, Vec2::ZERO)),
            Annotation::Stamp {
                center, size, ..
            } => Rect::from_center_size(*center, Vec2::splat(size * 1.3)),
            Annotation::Spotlight { rect, .. } => *rect,
            Annotation::Magnify {
                source,
                dest_center,
                radius,
                ..
            } => source.union(Rect::from_center_size(*dest_center, Vec2::splat(radius * 2.0))),
        }
    }

    pub fn hit(&self, p: Pos2, tol: f32) -> bool {
        match self {
            Annotation::Arrow { start, end, .. } | Annotation::Line { start, end, .. } => {
                segment_distance(p, *start, *end) <= tol
            }
            Annotation::Box {
                rect,
                filled: true,
                ..
            } => rect.contains(p),
            Annotation::Box { rect, .. } => {
                let outer = rect.expand(tol);
                outer.contains(p) && !rect.shrink(tol).contains(p)
            }
            Annotation::Ellipse { rect, .. } => {
                let c = rect.center();
                let r = rect.size() / 2.0;
                if r.x <= 0.0 || r.y <= 0.0 {
                    return false;
                }
                let d = ((p - c) / r).length();
                let approx_dist = (d - 1.0).abs() * r.x.min(r.y);
                approx_dist <= tol || d <= 1.0
            }
            Annotation::Highlight { rect, .. } => rect.contains(p),
            Annotation::Pen { points, .. } => points
                .windows(2)
                .any(|w| segment_distance(p, w[0], w[1]) <= tol),
            Annotation::Text { .. } => self.bounds().contains(p),
            Annotation::Step {
                center, radius, ..
            } => center.distance(p) <= radius + tol,
            Annotation::Callout { rect, tail_to, .. } => {
                rect.contains(p) || segment_distance(p, rect.center(), *tail_to) <= tol
            }
            Annotation::Stamp {
                center, size, ..
            } => center.distance(p) <= size * 0.65 + tol,
            Annotation::Spotlight { rect, .. } => rect.expand(tol).contains(p),
            Annotation::Magnify {
                source,
                dest_center,
                radius,
                ..
            } => {
                source.expand(tol).contains(p)
                    || dest_center.distance(p) <= radius + tol
            }
        }
    }

    pub fn translate(&mut self, d: Vec2) {
        match self {
            Annotation::Arrow { start, end, .. } | Annotation::Line { start, end, .. } => {
                *start += d;
                *end += d;
            }
            Annotation::Box { rect, .. }
            | Annotation::Ellipse { rect, .. }
            | Annotation::Highlight { rect, .. } => *rect = rect.translate(d),
            Annotation::Pen { points, .. } => {
                for p in points {
                    *p += d;
                }
            }
            Annotation::Text { pos, .. } => *pos += d,
            Annotation::Step { center, .. } => *center += d,
            Annotation::Callout { rect, tail_to, .. } => {
                *rect = rect.translate(d);
                *tail_to += d;
            }
            Annotation::Stamp { center, .. } => *center += d,
            Annotation::Spotlight { rect, .. } => *rect = rect.translate(d),
            // Moving a magnifier moves the lens only; the source stays put.
            Annotation::Magnify { dest_center, .. } => *dest_center += d,
        }
    }

    pub fn color(&self) -> Color32 {
        match self {
            Annotation::Arrow { color, .. }
            | Annotation::Line { color, .. }
            | Annotation::Box { color, .. }
            | Annotation::Ellipse { color, .. }
            | Annotation::Highlight { color, .. }
            | Annotation::Pen { color, .. }
            | Annotation::Text { color, .. }
            | Annotation::Step { color, .. }
            | Annotation::Callout { color, .. }
            | Annotation::Stamp { color, .. }
            | Annotation::Magnify { color, .. } => *color,
            Annotation::Spotlight { .. } => Color32::BLACK,
        }
    }

    pub fn set_color(&mut self, c: Color32) {
        match self {
            Annotation::Arrow { color, .. }
            | Annotation::Line { color, .. }
            | Annotation::Box { color, .. }
            | Annotation::Ellipse { color, .. }
            | Annotation::Highlight { color, .. }
            | Annotation::Pen { color, .. }
            | Annotation::Text { color, .. }
            | Annotation::Step { color, .. }
            | Annotation::Callout { color, .. }
            | Annotation::Stamp { color, .. }
            | Annotation::Magnify { color, .. } => *color = c,
            Annotation::Spotlight { .. } => {}
        }
    }

    pub fn width(&self) -> Option<f32> {
        match self {
            Annotation::Arrow { width, .. }
            | Annotation::Line { width, .. }
            | Annotation::Box { width, .. }
            | Annotation::Ellipse { width, .. }
            | Annotation::Pen { width, .. } => Some(*width),
            _ => None,
        }
    }

    pub fn set_width(&mut self, w: f32) {
        match self {
            Annotation::Arrow { width, .. }
            | Annotation::Line { width, .. }
            | Annotation::Box { width, .. }
            | Annotation::Ellipse { width, .. }
            | Annotation::Pen { width, .. } => *width = w,
            _ => {}
        }
    }

    /// Map every coordinate through `f` (for resize/rotate/cut-out), and
    /// multiply stroke/font sizes by `size_scale`.
    pub fn remap(&mut self, f: impl Fn(Pos2) -> Pos2, size_scale: f32) {
        match self {
            Annotation::Arrow { start, end, width, .. }
            | Annotation::Line { start, end, width, .. } => {
                *start = f(*start);
                *end = f(*end);
                *width *= size_scale;
            }
            Annotation::Box { rect, width, .. } | Annotation::Ellipse { rect, width, .. } => {
                let a = f(rect.min);
                let b = f(rect.max);
                *rect = Rect::from_two_pos(a, b);
                *width *= size_scale;
            }
            Annotation::Highlight { rect, .. } => {
                let a = f(rect.min);
                let b = f(rect.max);
                *rect = Rect::from_two_pos(a, b);
            }
            Annotation::Pen { points, width, .. } => {
                for p in points.iter_mut() {
                    *p = f(*p);
                }
                *width *= size_scale;
            }
            Annotation::Text { pos, size, .. } => {
                *pos = f(*pos);
                *size *= size_scale;
            }
            Annotation::Step { center, radius, .. } => {
                *center = f(*center);
                *radius *= size_scale;
            }
            Annotation::Callout {
                rect,
                tail_to,
                font_size,
                ..
            } => {
                let a = f(rect.min);
                let b = f(rect.max);
                *rect = Rect::from_two_pos(a, b);
                *tail_to = f(*tail_to);
                *font_size *= size_scale;
            }
            Annotation::Stamp { center, size, .. } => {
                *center = f(*center);
                *size *= size_scale;
            }
            Annotation::Spotlight { rect, .. } => {
                let a = f(rect.min);
                let b = f(rect.max);
                *rect = Rect::from_two_pos(a, b);
            }
            Annotation::Magnify {
                source,
                dest_center,
                radius,
                ..
            } => {
                let a = f(source.min);
                let b = f(source.max);
                *source = Rect::from_two_pos(a, b);
                *dest_center = f(*dest_center);
                *radius *= size_scale;
            }
        }
    }
}
