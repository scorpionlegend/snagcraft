use image::RgbaImage;

/// One recognized word with its bounding box (image pixels).
#[derive(Clone, Debug)]
pub struct OcrWord {
    pub text: String,
    pub rect: egui::Rect,
}

/// Recognize all words (with positions) in an image.
pub fn recognize_words(img: &RgbaImage) -> Result<Vec<OcrWord>, String> {
    #[cfg(target_os = "windows")]
    {
        if let Ok(words) = recognize_words_windows(img) {
            return Ok(words);
        }
    }
    tesseract_words(img)
}

fn tesseract_words(img: &RgbaImage) -> Result<Vec<OcrWord>, String> {
    let dir = std::env::temp_dir();
    let path = dir.join("snagcraft_ocr_input.png");
    img.save(&path)
        .map_err(|e| format!("could not prepare the image for OCR: {e}"))?;
    let output = std::process::Command::new("tesseract")
        .arg(&path)
        .arg("stdout")
        .arg("tsv")
        .output()
        .map_err(|_| {
            "No OCR engine found. On Windows 10/11 the built-in recognizer is used automatically; \
             on macOS/Linux install Tesseract (e.g. `brew install tesseract` / `apt install tesseract-ocr`)."
                .to_string()
        })?;
    if !output.status.success() {
        return Err(format!(
            "Tesseract failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut words = Vec::new();
    for line in text.lines().skip(1) {
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() < 12 {
            continue;
        }
        let word = cols[11].trim();
        if word.is_empty() {
            continue;
        }
        let parse = |s: &str| s.parse::<f32>().unwrap_or(0.0);
        let (x, y, w, h) = (
            parse(cols[6]),
            parse(cols[7]),
            parse(cols[8]),
            parse(cols[9]),
        );
        if w > 0.0 && h > 0.0 {
            words.push(OcrWord {
                text: word.to_string(),
                rect: egui::Rect::from_min_size(egui::Pos2::new(x, y), egui::Vec2::new(w, h)),
            });
        }
    }
    Ok(words)
}

#[cfg(target_os = "windows")]
fn recognize_words_windows(img: &RgbaImage) -> Result<Vec<OcrWord>, String> {
    use std::future::IntoFuture;
    use std::task::{Context, Poll, Wake, Waker};

    use windows::core::Interface;
    use windows::Graphics::Imaging::{BitmapBufferAccessMode, BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Win32::System::WinRT::IMemoryBufferByteAccess;

    unsafe {
        let _ = windows::Win32::System::WinRT::RoInitialize(
            windows::Win32::System::WinRT::RO_INIT_MULTITHREADED,
        );
    }

    let (w, h) = (img.width() as i32, img.height() as i32);
    if w <= 0 || h <= 0 {
        return Err("the image is empty".into());
    }
    let bitmap = SoftwareBitmap::Create(BitmapPixelFormat::Bgra8, w, h)
        .map_err(|e| format!("Windows OCR: could not create a bitmap: {e}"))?;

    {
        let buffer = bitmap
            .LockBuffer(BitmapBufferAccessMode::ReadWrite)
            .map_err(|e| format!("Windows OCR: could not lock the bitmap: {e}"))?;
        let desc = buffer
            .GetPlaneDescription(0)
            .map_err(|e| format!("Windows OCR: bad plane: {e}"))?;
        let reference = buffer
            .CreateReference()
            .map_err(|e| format!("Windows OCR: bad buffer reference: {e}"))?;
        let access: IMemoryBufferByteAccess = reference
            .cast()
            .map_err(|e| format!("Windows OCR: bad byte access: {e}"))?;
        let (mut ptr, mut capacity) = (std::ptr::null_mut::<u8>(), 0u32);
        unsafe {
            access
                .GetBuffer(&mut ptr, &mut capacity)
                .map_err(|e| format!("Windows OCR: could not map the buffer: {e}"))?;
        }
        if ptr.is_null() {
            return Err("Windows OCR: empty pixel buffer".into());
        }
        let stride = desc.Stride as usize;
        let start = desc.StartIndex as usize;
        let src_w = img.width() as usize;
        for y in 0..img.height() as usize {
            let row = &img.as_raw()[y * src_w * 4..(y + 1) * src_w * 4];
            let dst_base = start + y * stride;
            if dst_base + src_w * 4 > capacity as usize {
                break;
            }
            let dst = unsafe { std::slice::from_raw_parts_mut(ptr.add(dst_base), src_w * 4) };
            for x in 0..src_w {
                dst[x * 4] = row[x * 4 + 2];
                dst[x * 4 + 1] = row[x * 4 + 1];
                dst[x * 4 + 2] = row[x * 4];
                dst[x * 4 + 3] = row[x * 4 + 3];
            }
        }
    }

    let engine = OcrEngine::TryCreateFromUserProfileLanguages()
        .map_err(|e| format!("Windows OCR is not available on this PC: {e}"))?;
    let operation = engine
        .RecognizeAsync(&bitmap)
        .map_err(|e| format!("Windows OCR failed to start: {e}"))?;

    struct NoopWaker;
    impl Wake for NoopWaker {
        fn wake(self: std::sync::Arc<Self>) {}
    }
    let mut fut = Box::pin(operation.into_future());
    let waker = Waker::from(std::sync::Arc::new(NoopWaker));
    let mut cx = Context::from_waker(&waker);
    let result = loop {
        match fut.as_mut().poll(&mut cx) {
            Poll::Ready(r) => break r,
            Poll::Pending => std::thread::sleep(std::time::Duration::from_millis(10)),
        }
    }
    .map_err(|e| format!("Windows OCR failed: {e}"))?;

    let lines = result
        .Lines()
        .map_err(|e| format!("Windows OCR: bad result: {e}"))?;
    let mut out = Vec::new();
    for line in lines {
        let words = line
            .Words()
            .map_err(|e| format!("Windows OCR: bad line: {e}"))?;
        for word in words {
            let text = word.Text().unwrap_or_default().to_string();
            if text.is_empty() {
                continue;
            }
            if let Ok(r) = word.BoundingRect() {
                out.push(OcrWord {
                    text,
                    rect: egui::Rect::from_min_size(
                        egui::Pos2::new(r.X, r.Y),
                        egui::Vec2::new(r.Width, r.Height),
                    ),
                });
            }
        }
    }
    Ok(out)
}

/// Recognize text in an image, returning one line per recognized line.
pub fn recognize(img: &RgbaImage) -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        if let Ok(text) = recognize_windows(img) {
            return Ok(text);
        }
        // Fall through to Tesseract if the Windows engine is unavailable.
    }
    recognize_tesseract(img)
}

#[cfg(not(target_os = "windows"))]
fn recognize_tesseract(img: &RgbaImage) -> Result<String, String> {
    tesseract(img)
}

#[cfg(target_os = "windows")]
fn recognize_tesseract(img: &RgbaImage) -> Result<String, String> {
    tesseract(img)
}

fn tesseract(img: &RgbaImage) -> Result<String, String> {
    let dir = std::env::temp_dir();
    let path = dir.join("snagcraft_ocr_input.png");
    img.save(&path)
        .map_err(|e| format!("could not prepare the image for OCR: {e}"))?;
    let output = std::process::Command::new("tesseract")
        .arg(&path)
        .arg("stdout")
        .output()
        .map_err(|_| {
            "No OCR engine found. On Windows 10/11 the built-in recognizer is used automatically; \
             on macOS/Linux install Tesseract (e.g. `brew install tesseract` / `apt install tesseract-ocr`)."
                .to_string()
        })?;
    if !output.status.success() {
        return Err(format!(
            "Tesseract failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim_end().to_string())
}

#[cfg(target_os = "windows")]
fn recognize_windows(img: &RgbaImage) -> Result<String, String> {
    use std::future::{Future, IntoFuture};
    use std::task::{Context, Poll, Wake, Waker};

    use windows::core::Interface;
    use windows::Graphics::Imaging::{BitmapBufferAccessMode, BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Win32::System::WinRT::IMemoryBufferByteAccess;

    // One-time MTA initialization for this thread (no-op if already initialized).
    unsafe {
        let _ = windows::Win32::System::WinRT::RoInitialize(
            windows::Win32::System::WinRT::RO_INIT_MULTITHREADED,
        );
    }

    let (w, h) = (img.width() as i32, img.height() as i32);
    if w <= 0 || h <= 0 {
        return Err("the image is empty".into());
    }

    let bitmap = SoftwareBitmap::Create(BitmapPixelFormat::Bgra8, w, h)
        .map_err(|e| format!("Windows OCR: could not create a bitmap: {e}"))?;

    {
        let buffer = bitmap
            .LockBuffer(BitmapBufferAccessMode::ReadWrite)
            .map_err(|e| format!("Windows OCR: could not lock the bitmap: {e}"))?;
        let desc = buffer
            .GetPlaneDescription(0)
            .map_err(|e| format!("Windows OCR: bad plane: {e}"))?;
        let reference = buffer
            .CreateReference()
            .map_err(|e| format!("Windows OCR: bad buffer reference: {e}"))?;
        let access: IMemoryBufferByteAccess = reference
            .cast()
            .map_err(|e| format!("Windows OCR: bad byte access: {e}"))?;
        let (mut ptr, mut capacity) = (std::ptr::null_mut::<u8>(), 0u32);
        unsafe {
            access
                .GetBuffer(&mut ptr, &mut capacity)
                .map_err(|e| format!("Windows OCR: could not map the buffer: {e}"))?;
        }
        if ptr.is_null() {
            return Err("Windows OCR: empty pixel buffer".into());
        }
        let stride = desc.Stride as usize;
        let start = desc.StartIndex as usize;
        let src_w = img.width() as usize;
        for y in 0..img.height() as usize {
            let row = &img.as_raw()[y * src_w * 4..(y + 1) * src_w * 4];
            let dst_base = start + y * stride;
            if dst_base + src_w * 4 > capacity as usize {
                break;
            }
            let dst = unsafe { std::slice::from_raw_parts_mut(ptr.add(dst_base), src_w * 4) };
            for x in 0..src_w {
                dst[x * 4] = row[x * 4 + 2]; // B
                dst[x * 4 + 1] = row[x * 4 + 1]; // G
                dst[x * 4 + 2] = row[x * 4]; // R
                dst[x * 4 + 3] = row[x * 4 + 3]; // A
            }
        }
    }

    let engine = OcrEngine::TryCreateFromUserProfileLanguages()
        .map_err(|e| format!("Windows OCR is not available on this PC: {e}"))?;
    let operation = engine
        .RecognizeAsync(&bitmap)
        .map_err(|e| format!("Windows OCR failed to start: {e}"))?;

    // Block on the WinRT async operation with a no-op waker poll loop.
    struct NoopWaker;
    impl Wake for NoopWaker {
        fn wake(self: std::sync::Arc<Self>) {}
    }
    let waker = Waker::from(std::sync::Arc::new(NoopWaker));
    let mut cx = Context::from_waker(&waker);
    let mut fut = Box::pin(operation.into_future());
    let result = loop {
        match fut.as_mut().poll(&mut cx) {
            Poll::Ready(r) => break r,
            Poll::Pending => std::thread::sleep(std::time::Duration::from_millis(10)),
        }
    }
    .map_err(|e| format!("Windows OCR failed: {e}"))?;

    let lines = result
        .Lines()
        .map_err(|e| format!("Windows OCR: bad result: {e}"))?;
    let mut out = String::new();
    for line in lines {
        let text = line
            .Text()
            .map_err(|e| format!("Windows OCR: bad line: {e}"))?;
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&text.to_string());
    }
    Ok(out)
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    use super::*;
    use ab_glyph::{FontArc, PxScale};
    use image::Rgba;
    use imageproc::drawing::draw_text_mut;

    #[test]
    fn recognizes_rendered_text() {
        let mut img = RgbaImage::from_pixel(320, 90, Rgba([255, 255, 255, 255]));
        let font_path = "C:\\Windows\\Fonts\\arial.ttf";
        let bytes = std::fs::read(font_path).expect("arial.ttf should exist on Windows");
        let font = FontArc::try_from_vec(bytes).expect("font should load");
        draw_text_mut(
            &mut img,
            Rgba([0, 0, 0, 255]),
            16,
            28,
            PxScale::from(36.0),
            &font,
            "Hello OCR",
        );
        let text = recognize(&img).expect("OCR should succeed");
        assert!(
            text.to_lowercase().contains("hello"),
            "expected 'hello' in OCR output, got: {text:?}"
        );
    }
}
