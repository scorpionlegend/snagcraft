use egui::Rect;
use image::RgbaImage;

use crate::ocr::OcrWord;

/// Something that looks like sensitive information.
#[derive(Clone, Debug)]
pub struct Redaction {
    pub rect: Rect,
    pub kind: &'static str,
    pub text: String,
}

fn digits_only(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_digit()).collect()
}

fn is_digit_group(s: &str) -> bool {
    let d = digits_only(s);
    !d.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '-' | '+' | '(' | ')' | '.'))
        && d.len() >= 3
}

fn same_line(a: &OcrWord, b: &OcrWord) -> bool {
    let overlap = (a.rect.max.y.min(b.rect.max.y) - a.rect.min.y.max(b.rect.min.y)).max(0.0);
    overlap > 0.5 * a.rect.height().min(b.rect.height())
}

/// Heuristic detection (not ML): emails, phone numbers, card-like digit
/// sequences and ID-number-like patterns, based on OCR word boxes.
pub fn detect(words: &[OcrWord]) -> Vec<Redaction> {
    let mut out: Vec<Redaction> = Vec::new();
    let mut used = vec![false; words.len()];

    // Single-word checks.
    for (i, w) in words.iter().enumerate() {
        let t = w.text.trim();
        if t.contains('@') && t.split('@').nth(1).is_some_and(|d| d.contains('.')) && t.len() >= 5 {
            out.push(Redaction {
                rect: w.rect.expand(3.0),
                kind: "email address",
                text: t.to_string(),
            });
            used[i] = true;
            continue;
        }
        if (t.contains("://") || t.to_ascii_lowercase().starts_with("www.")) && t.len() >= 8 {
            out.push(Redaction {
                rect: w.rect.expand(3.0),
                kind: "URL",
                text: t.to_string(),
            });
            used[i] = true;
            continue;
        }
        let ip_parts: Vec<&str> = t.split('.').collect();
        if ip_parts.len() == 4
            && ip_parts
                .iter()
                .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) && p.parse::<u32>().is_ok_and(|n| n <= 255))
        {
            out.push(Redaction {
                rect: w.rect.expand(3.0),
                kind: "IP address",
                text: t.to_string(),
            });
            used[i] = true;
            continue;
        }
        let digits = digits_only(t);
        let digitish = t
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '-' | '+' | '(' | ')' | '.'));
        if digitish && digits.len() == 9 && t.contains('-') {
            out.push(Redaction {
                rect: w.rect.expand(3.0),
                kind: "ID number",
                text: t.to_string(),
            });
            used[i] = true;
            continue;
        }
        if digitish && (13..=19).contains(&digits.len()) {
            out.push(Redaction {
                rect: w.rect.expand(3.0),
                kind: "card number",
                text: t.to_string(),
            });
            used[i] = true;
        }
    }

    // Multi-word digit sequences on one line (phone / card groups).
    let mut order: Vec<usize> = (0..words.len()).collect();
    order.sort_by(|&a, &b| {
        words[a]
            .rect
            .min
            .y
            .partial_cmp(&words[b].rect.min.y)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(
                words[a]
                    .rect
                    .min
                    .x
                    .partial_cmp(&words[b].rect.min.x)
                    .unwrap_or(std::cmp::Ordering::Equal),
            )
    });

    let mut i = 0;
    while i < order.len() {
        let start = order[i];
        if used[start] || !is_digit_group(&words[start].text) {
            i += 1;
            continue;
        }
        let mut seq = vec![start];
        let mut j = i + 1;
        while j < order.len() {
            let idx = order[j];
            if used[idx] || !is_digit_group(&words[idx].text) || !same_line(&words[start], &words[idx]) {
                break;
            }
            seq.push(idx);
            j += 1;
        }
        let joined: String = seq.iter().map(|&k| words[k].text.clone()).collect::<Vec<_>>().join(" ");
        let digit_count = digits_only(&joined).len();
        let is_card = (13..=19).contains(&digit_count) && seq.len() >= 2;
        let is_phone = (7..=15).contains(&digit_count) && seq.len() >= 2 && !is_card;
        if is_card || is_phone {
            let mut rect = words[seq[0]].rect;
            for &k in &seq[1..] {
                rect = rect.union(words[k].rect);
            }
            out.push(Redaction {
                rect: rect.expand(3.0),
                kind: if is_card { "card number" } else { "phone number" },
                text: joined,
            });
            for &k in &seq {
                used[k] = true;
            }
            i = j;
        } else {
            i += 1;
        }
    }

    out
}

/// Burn black boxes over `img` at the given rects.
pub fn apply_black_boxes(img: &mut RgbaImage, rects: &[Rect]) {
    for r in rects {
        let (x0, y0) = (
            r.min.x.floor().clamp(0.0, img.width() as f32) as u32,
            r.min.y.floor().clamp(0.0, img.height() as f32) as u32,
        );
        let (x1, y1) = (
            r.max.x.ceil().clamp(0.0, img.width() as f32) as u32,
            r.max.y.ceil().clamp(0.0, img.height() as f32) as u32,
        );
        for y in y0..y1.min(img.height()) {
            for x in x0..x1.min(img.width()) {
                img.put_pixel(x, y, image::Rgba([0, 0, 0, 255]));
            }
        }
    }
}

// ---------------------------------------------------------------- simplify

type Rgb = (u8, u8, u8);

fn channel_range(samples: &[Rgb], ch: usize) -> u32 {
    let (mut lo, mut hi) = (255u32, 0u32);
    for p in samples {
        let v = [p.0, p.1, p.2][ch] as u32;
        lo = lo.min(v);
        hi = hi.max(v);
    }
    hi - lo
}

/// Median-cut palette reduction ("simplify" a busy screenshot into flat
/// colour areas). Destructive on the returned image; callers keep undo.
pub fn simplify(img: &RgbaImage, colors: usize) -> RgbaImage {
    let colors = colors.clamp(4, 64);
    let pixels: Vec<Rgb> = img.pixels().map(|p| (p.0[0], p.0[1], p.0[2])).collect();
    if pixels.is_empty() {
        return img.clone();
    }

    let step = (pixels.len() / 50_000).max(1);
    let samples: Vec<Rgb> = pixels.iter().step_by(step).copied().collect();

    let mut boxes: Vec<Vec<Rgb>> = vec![samples];
    while boxes.len() < colors {
        // Split the box with the largest channel range.
        let mut best: Option<(usize, usize, u32)> = None;
        for (bi, b) in boxes.iter().enumerate() {
            if b.len() < 2 {
                continue;
            }
            for ch in 0..3 {
                let range = channel_range(b, ch);
                if best.is_none_or(|(_, _, r)| range > r) {
                    best = Some((bi, ch, range));
                }
            }
        }
        let Some((bi, ch, _)) = best else { break };
        let mut b = std::mem::take(&mut boxes[bi]);
        b.sort_by_key(|p| [p.0, p.1, p.2][ch]);
        let mid = b.len() / 2;
        let right = b.split_off(mid);
        boxes.push(b);
        boxes.push(right);
    }

    let palette: Vec<Rgb> = boxes
        .iter()
        .filter(|b| !b.is_empty())
        .map(|b| {
            let n = b.len() as u64;
            (
                (b.iter().map(|p| p.0 as u64).sum::<u64>() / n) as u8,
                (b.iter().map(|p| p.1 as u64).sum::<u64>() / n) as u8,
                (b.iter().map(|p| p.2 as u64).sum::<u64>() / n) as u8,
            )
        })
        .collect();

    let mut out = RgbaImage::new(img.width(), img.height());
    for (dst, src) in out.pixels_mut().zip(img.pixels()) {
        let p = (src.0[0], src.0[1], src.0[2]);
        let mut best = palette[0];
        let mut best_d = u32::MAX;
        for c in &palette {
            let d = (p.0 as i32 - c.0 as i32).pow(2) as u32
                + (p.1 as i32 - c.1 as i32).pow(2) as u32
                + (p.2 as i32 - c.2 as i32).pow(2) as u32;
            if d < best_d {
                best_d = d;
                best = *c;
            }
        }
        *dst = image::Rgba([best.0, best.1, best.2, src.0[3]]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Pos2, Vec2};

    fn word(text: &str, x: f32, y: f32) -> OcrWord {
        OcrWord {
            text: text.into(),
            rect: Rect::from_min_size(Pos2::new(x, y), Vec2::new(40.0, 12.0)),
        }
    }

    #[test]
    fn detects_email_and_grouped_card() {
        let words = vec![
            word("mail", 0.0, 0.0),
            word("john@example.com", 50.0, 0.0),
            word("4111", 0.0, 30.0),
            word("1111", 45.0, 30.0),
            word("1111", 90.0, 30.0),
            word("1111", 135.0, 30.0),
            word("hello", 0.0, 60.0),
        ];
        let found = detect(&words);
        assert!(found.iter().any(|r| r.kind == "email address"));
        assert!(found.iter().any(|r| r.kind == "card number"));
        assert!(!found.iter().any(|r| r.text == "hello"));
    }

    #[test]
    fn simplify_reduces_colours() {
        let mut img = RgbaImage::new(40, 40);
        for (i, p) in img.pixels_mut().enumerate() {
            let v = (i % 251) as u8;
            *p = image::Rgba([v, v.wrapping_mul(2), 128, 255]);
        }
        let out = simplify(&img, 8);
        let mut uniq = std::collections::HashSet::new();
        for p in out.pixels() {
            uniq.insert((p.0[0], p.0[1], p.0[2]));
        }
        assert!(uniq.len() <= 8, "expected <=8 colours, got {}", uniq.len());
    }
}
