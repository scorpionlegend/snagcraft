//! `.snagx` (and compatible `.scraft`) project files.
//!
//! A `.snagx` file is a ZIP archive. Real Snagit files contain a full-res
//! `{GUID}.png` (unannotated), a `thumbnail.png` (flattened preview), and
//! JSON metadata. SnagCraft reads the best available image from those, and
//! writes its own editable container with the same layout plus a
//! `project.json` holding live annotation data.

use std::io::{Cursor, Read, Write};
use std::path::Path;

use egui::{Color32, Pos2, Rect, Vec2};
use image::RgbaImage;
use serde_json::{json, Value};

use crate::annotation::Annotation;
use crate::document::Document;

pub struct LoadedSnagx {
    pub image: RgbaImage,
    pub annotations: Vec<Annotation>,
    pub title: String,
    /// True when the file carried SnagCraft `project.json` edit data.
    pub editable: bool,
}

// ------------------------------------------------------------- serialization

fn color_json(c: Color32) -> Value {
    json!([c.r(), c.g(), c.b(), c.a()])
}

fn color_from(v: &Value) -> Color32 {
    let a = v.as_array();
    let get = |i: usize| a.and_then(|arr| arr.get(i)).and_then(|x| x.as_u64()).unwrap_or(255) as u8;
    Color32::from_rgba_unmultiplied(get(0), get(1), get(2), get(3))
}

fn pos_json(p: Pos2) -> Value {
    json!([p.x, p.y])
}

fn pos_from(v: &Value) -> Pos2 {
    let a = v.as_array();
    let get = |i: usize| a.and_then(|arr| arr.get(i)).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32;
    Pos2::new(get(0), get(1))
}

fn rect_json(r: Rect) -> Value {
    json!([r.min.x, r.min.y, r.width(), r.height()])
}

fn rect_from(v: &Value) -> Rect {
    let a = v.as_array();
    let get = |i: usize| a.and_then(|arr| arr.get(i)).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32;
    Rect::from_min_size(Pos2::new(get(0), get(1)), Vec2::new(get(2), get(3)))
}

fn fnum(v: &Value, key: &str) -> f32 {
    v.get(key).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32
}

pub fn annotation_to_json(a: &Annotation) -> Value {
    match a {
        Annotation::Arrow { start, end, color, width } => {
            json!({"kind":"arrow","start":pos_json(*start),"end":pos_json(*end),"color":color_json(*color),"width":width})
        }
        Annotation::Line { start, end, color, width } => {
            json!({"kind":"line","start":pos_json(*start),"end":pos_json(*end),"color":color_json(*color),"width":width})
        }
        Annotation::Box { rect, color, width, filled } => {
            json!({"kind":"box","rect":rect_json(*rect),"color":color_json(*color),"width":width,"filled":filled})
        }
        Annotation::Ellipse { rect, color, width, filled } => {
            json!({"kind":"ellipse","rect":rect_json(*rect),"color":color_json(*color),"width":width,"filled":filled})
        }
        Annotation::Highlight { rect, color } => {
            json!({"kind":"highlight","rect":rect_json(*rect),"color":color_json(*color)})
        }
        Annotation::Pen { points, color, width } => {
            let pts: Vec<Value> = points.iter().map(|p| pos_json(*p)).collect();
            json!({"kind":"pen","points":pts,"color":color_json(*color),"width":width})
        }
        Annotation::Text { pos, text, color, size, font_family } => {
            json!({"kind":"text","pos":pos_json(*pos),"text":text,"color":color_json(*color),"size":size,"font_family":font_family})
        }
        Annotation::Step { center, number, color, radius } => {
            json!({"kind":"step","center":pos_json(*center),"number":number,"color":color_json(*color),"radius":radius})
        }
        Annotation::Callout { rect, text, color, font_size, tail_to, font_family } => {
            json!({"kind":"callout","rect":rect_json(*rect),"text":text,"color":color_json(*color),"font_size":font_size,"tail_to":pos_json(*tail_to),"font_family":font_family})
        }
        Annotation::Stamp { center, glyph, color, size } => {
            json!({"kind":"stamp","center":pos_json(*center),"glyph":glyph,"color":color_json(*color),"size":size})
        }
        Annotation::Spotlight { rect, alpha } => {
            json!({"kind":"spotlight","rect":rect_json(*rect),"alpha":alpha})
        }
        Annotation::Magnify { source, dest_center, radius, color } => {
            json!({"kind":"magnify","source":rect_json(*source),"dest_center":pos_json(*dest_center),"radius":radius,"color":color_json(*color)})
        }
    }
}

pub fn annotation_from_json(v: &Value) -> Option<Annotation> {
    let kind = v.get("kind")?.as_str()?;
    let color = v.get("color").map(color_from).unwrap_or(Color32::WHITE);
    Some(match kind {
        "arrow" => Annotation::Arrow {
            start: pos_from(v.get("start")?),
            end: pos_from(v.get("end")?),
            color,
            width: fnum(v, "width"),
        },
        "line" => Annotation::Line {
            start: pos_from(v.get("start")?),
            end: pos_from(v.get("end")?),
            color,
            width: fnum(v, "width"),
        },
        "box" => Annotation::Box {
            rect: rect_from(v.get("rect")?),
            color,
            width: fnum(v, "width"),
            filled: v.get("filled").and_then(|x| x.as_bool()).unwrap_or(false),
        },
        "ellipse" => Annotation::Ellipse {
            rect: rect_from(v.get("rect")?),
            color,
            width: fnum(v, "width"),
            filled: v.get("filled").and_then(|x| x.as_bool()).unwrap_or(false),
        },
        "highlight" => Annotation::Highlight {
            rect: rect_from(v.get("rect")?),
            color,
        },
        "pen" => {
            let points = v
                .get("points")?
                .as_array()?
                .iter()
                .map(pos_from)
                .collect();
            Annotation::Pen { points, color, width: fnum(v, "width") }
        }
        "text" => Annotation::Text {
            pos: pos_from(v.get("pos")?),
            text: v.get("text")?.as_str()?.to_string(),
            color,
            size: fnum(v, "size"),
            font_family: v.get("font_family").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        },
        "step" => Annotation::Step {
            center: pos_from(v.get("center")?),
            number: v.get("number").and_then(|x| x.as_u64()).unwrap_or(1) as u32,
            color,
            radius: fnum(v, "radius"),
        },
        "callout" => Annotation::Callout {
            rect: rect_from(v.get("rect")?),
            text: v.get("text")?.as_str()?.to_string(),
            color,
            font_size: fnum(v, "font_size"),
            tail_to: pos_from(v.get("tail_to")?),
            font_family: v.get("font_family").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        },
        "stamp" => Annotation::Stamp {
            center: pos_from(v.get("center")?),
            glyph: v.get("glyph")?.as_str()?.to_string(),
            color,
            size: fnum(v, "size"),
        },
        "spotlight" => Annotation::Spotlight {
            rect: rect_from(v.get("rect")?),
            alpha: v.get("alpha").and_then(|x| x.as_u64()).unwrap_or(160) as u8,
        },
        "magnify" => Annotation::Magnify {
            source: rect_from(v.get("source")?),
            dest_center: pos_from(v.get("dest_center")?),
            radius: fnum(v, "radius"),
            color,
        },
        _ => return None,
    })
}

// ------------------------------------------------------------------- saving

fn png_bytes(img: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    img.write_to(&mut Cursor::new(&mut buf), image::ImageFormat::Png)
        .map_err(|e| format!("could not encode the image: {e}"))?;
    Ok(buf)
}

/// Write a `.snagx` project (ZIP: capture.png + thumbnail.png + project.json
/// + metadata.json + index.json).
pub fn save_snagx(path: &Path, doc: &Document, title: &str) -> Result<(), String> {
    let file = std::fs::File::create(path)
        .map_err(|e| format!("could not create {}: {e}", path.display()))?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Stored);

    zip.start_file("capture.png", options)
        .map_err(|e| e.to_string())?;
    zip.write_all(&png_bytes(&doc.base)?)
        .map_err(|e| e.to_string())?;

    let flat = doc.flatten();
    let thumb = if flat.width() > 1024 {
        let nh = ((flat.height() as u64 * 1024) / flat.width() as u64).max(1) as u32;
        image::imageops::resize(&flat, 1024, nh, image::imageops::FilterType::Triangle)
    } else {
        flat
    };
    zip.start_file("thumbnail.png", options)
        .map_err(|e| e.to_string())?;
    zip.write_all(&png_bytes(&thumb)?)
        .map_err(|e| e.to_string())?;

    let annotations: Vec<Value> = doc.annotations.iter().map(annotation_to_json).collect();
    let project = json!({
        "version": 1,
        "app": "SnagCraft",
        "title": title,
        "width": doc.base.width(),
        "height": doc.base.height(),
        "annotations": annotations,
    });
    zip.start_file("project.json", options)
        .map_err(|e| e.to_string())?;
    zip.write_all(project.to_string().as_bytes())
        .map_err(|e| e.to_string())?;

    let metadata = json!({
        "title": title,
        "app": "SnagCraft",
        "width": doc.base.width(),
        "height": doc.base.height(),
    });
    zip.start_file("metadata.json", options)
        .map_err(|e| e.to_string())?;
    zip.write_all(metadata.to_string().as_bytes())
        .map_err(|e| e.to_string())?;

    zip.start_file("index.json", options)
        .map_err(|e| e.to_string())?;
    zip.write_all(b"{}").map_err(|e| e.to_string())?;

    zip.finish().map_err(|e| e.to_string())?;
    Ok(())
}

// ------------------------------------------------------------------- loading

fn entry_bytes(archive: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Option<Vec<u8>> {
    let mut entry = archive.by_name(name).ok()?;
    let mut buf = Vec::new();
    entry.read_to_end(&mut buf).ok()?;
    Some(buf)
}

fn decode_image(bytes: &[u8]) -> Option<RgbaImage> {
    image::load_from_memory(bytes).ok().map(|d| d.to_rgba8())
}

/// Load a `.snagx` file. SnagCraft files (with `project.json`) come back
/// editable; real Snagit files yield their best flattened image.
pub fn load_snagx(path: &Path) -> Result<LoadedSnagx, String> {
    let file = std::fs::File::open(path)
        .map_err(|e| format!("could not open {}: {e}", path.display()))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|e| format!("{} is not a valid .snagx/ZIP file: {e}", path.display()))?;

    let names: Vec<String> = (0..archive.len())
        .filter_map(|i| archive.by_index(i).ok().map(|f| f.name().to_string()))
        .collect();

    let title_from = |bytes: &[u8]| -> Option<String> {
        let v: Value = serde_json::from_slice(bytes).ok()?;
        v.get("title")
            .and_then(|t| t.as_str())
            .map(|s| s.to_string())
    };
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Capture".into());
    let metadata_title = entry_bytes(&mut archive, "metadata.json").and_then(|b| title_from(&b));

    // Our editable project?
    if let Some(project_bytes) = entry_bytes(&mut archive, "project.json")
        && let Ok(project) = serde_json::from_slice::<Value>(&project_bytes)
        && project.get("app").and_then(|v| v.as_str()) == Some("SnagCraft")
    {
        let annotations = project
            .get("annotations")
            .and_then(|a| a.as_array())
            .map(|arr| arr.iter().filter_map(annotation_from_json).collect())
            .unwrap_or_default();
        let image = entry_bytes(&mut archive, "capture.png")
            .and_then(|b| decode_image(&b))
            .or_else(|| entry_bytes(&mut archive, "thumbnail.png").and_then(|b| decode_image(&b)))
            .ok_or("the .snagx file contains no readable image")?;
        return Ok(LoadedSnagx {
            image,
            annotations,
            title: title_from(&project_bytes).or(metadata_title).unwrap_or(stem),
            editable: true,
        });
    }

    // Real Snagit file: choose between {GUID}.png (full-res, unannotated)
    // and thumbnail.png (flattened, possibly downscaled to 1024 wide).
    let guid_entry = names.iter().find(|n| {
        let lower = n.to_ascii_lowercase();
        (lower.ends_with(".png") || lower.ends_with(".jpg") || lower.ends_with(".jpeg"))
            && !lower.ends_with("thumbnail.png")
            && !lower.ends_with("capture.png")
    });
    let guid_img = guid_entry
        .and_then(|n| entry_bytes(&mut archive, n))
        .and_then(|b| decode_image(&b));
    let thumb_img = entry_bytes(&mut archive, "thumbnail.png").and_then(|b| decode_image(&b));

    let image = match (guid_img, thumb_img) {
        (Some(g), Some(t)) => {
            let g_area = g.width() as u64 * g.height() as u64;
            let t_area = t.width() as u64 * t.height() as u64;
            // Prefer the annotated thumbnail unless the GUID image is much
            // larger (meaning the thumbnail was downscaled).
            if t_area * 4 >= g_area { t } else { g }
        }
        (Some(g), None) => g,
        (None, Some(t)) => t,
        (None, None) => entry_bytes(&mut archive, "capture.png")
            .and_then(|b| decode_image(&b))
            .ok_or("the .snagx file contains no readable image")?,
    };

    Ok(LoadedSnagx {
        image,
        annotations: Vec::new(),
        title: metadata_title.unwrap_or(stem),
        editable: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snagx_round_trip_is_editable() {
        let mut doc = Document::new(RgbaImage::new(40, 30));
        doc.annotations.push(Annotation::Arrow {
            start: Pos2::new(2.0, 3.0),
            end: Pos2::new(30.0, 20.0),
            color: Color32::RED,
            width: 4.0,
        });
        doc.annotations.push(Annotation::Step {
            center: Pos2::new(10.0, 10.0),
            number: 2,
            color: Color32::BLUE,
            radius: 12.0,
        });
        let path = std::env::temp_dir().join("snagcraft_test_roundtrip.snagx");
        save_snagx(&path, &doc, "Round Trip").unwrap();
        let loaded = load_snagx(&path).unwrap();
        assert!(loaded.editable);
        assert_eq!(loaded.title, "Round Trip");
        assert_eq!((loaded.image.width(), loaded.image.height()), (40, 30));
        assert_eq!(loaded.annotations.len(), 2);
        assert!(matches!(loaded.annotations[0], Annotation::Arrow { .. }));
        assert!(matches!(loaded.annotations[1], Annotation::Step { number: 2, .. }));
        let _ = std::fs::remove_file(&path);
    }
}
