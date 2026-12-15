use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings, render};
use image::RgbaImage;

/// Render the first page of a PDF into an RGBA image (2x scale for legibility).
pub fn first_page(bytes: Vec<u8>) -> Result<RgbaImage, String> {
    let pdf = Pdf::new(bytes).map_err(|e| format!("could not read the PDF: {e:?}"))?;
    let page = pdf.pages().first().ok_or("the PDF has no pages")?;
    let cache = RenderCache::new();
    let pixmap = render(
        page,
        &cache,
        &InterpreterSettings::default(),
        &RenderSettings::default(),
        &PixmapSettings {
            x_scale: 2.0,
            y_scale: 2.0,
            bg_color: WHITE,
        },
    );
    let (w, h) = (pixmap.width() as u32, pixmap.height() as u32);
    let mut out = RgbaImage::new(w, h);
    for (px, p) in out.pixels_mut().zip(pixmap.data()) {
        let a = p.a as u32;
        let (r, g, b) = if a == 0 {
            (0, 0, 0)
        } else {
            (
                (p.r as u32 * 255 / a) as u8,
                (p.g as u32 * 255 / a) as u8,
                (p.b as u32 * 255 / a) as u8,
            )
        };
        *px = image::Rgba([r, g, b, p.a]);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stream_obj(content: &str) -> String {
        format!("<< /Length {} >>\nstream\n{}\nendstream", content.len(), content)
    }

    fn minimal_pdf() -> Vec<u8> {
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_string(),
            stream_obj("BT /F1 24 Tf 20 40 Td (Hello) Tj ET 0 0 1 rg 10 10 180 20 re f"),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
        ];
        let mut out = String::from("%PDF-1.4\n");
        let mut offsets = Vec::new();
        for (i, o) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.push_str(&format!("{} 0 obj\n{}\nendobj\n", i + 1, o));
        }
        let xref = out.len();
        out.push_str(&format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1));
        for off in offsets {
            out.push_str(&format!("{off:010} 00000 n \n"));
        }
        out.push_str(&format!(
            "trailer << /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF",
            objects.len() + 1
        ));
        out.into_bytes()
    }

    #[test]
    fn renders_a_minimal_pdf() {
        let img = first_page(minimal_pdf()).expect("the test PDF should render");
        assert_eq!((img.width(), img.height()), (400, 200));
        let has_ink = img
            .pixels()
            .any(|p| p.0[0] < 250 || p.0[1] < 250 || p.0[2] < 250);
        assert!(has_ink, "the rendered page should not be blank");
    }
}
