// No console window on Windows (GUI subsystem); ignored on other platforms.
#![windows_subsystem = "windows"]

mod annotation;
mod app;
mod ai;
mod audio;
mod capture;
mod config;
mod document;
mod flatten;
#[cfg(target_os = "macos")]
mod mac_menu;
#[allow(unused)]
mod github;
mod library;
mod ocr;
mod redact;
mod pdf;
mod pdfwrite;
mod printer;
mod recorder;
mod share;
mod snagx;
mod steprec;
mod view;
mod webcam;

use std::path::PathBuf;

use app::SnagApp;

fn main() {
    let mut screenshot: Option<PathBuf> = None;
    let mut image: Option<PathBuf> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--screenshot" {
            screenshot = args.next().map(PathBuf::from);
        } else if !arg.starts_with('-') {
            image = Some(PathBuf::from(arg));
        }
    }

    // Remove the executable left over from a previous Windows update.
    github::clean_old_update();

    let shot_mode = screenshot.is_some();
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_inner_size([1360.0, 860.0])
        .with_min_inner_size([900.0, 600.0])
        .with_title("SnagCraft");
    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(icon);
    }
    if shot_mode {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(eframe::egui::WindowLevel::AlwaysOnBottom);
        }
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    if let Err(e) = eframe::run_native(
        "SnagCraft",
        options,
        Box::new(move |cc| Ok(Box::new(SnagApp::new(cc, screenshot.clone(), image.clone())))),
    ) {
        show_start_error(&format!("SnagCraft could not start:\n\n{e}"));
    }
}

/// Decode the embedded app icon (256×256) for the window/taskbar.
fn load_window_icon() -> Option<std::sync::Arc<eframe::egui::IconData>> {
    let bytes = include_bytes!("../../packaging/icons/snagcraft.png");
    let img = image::load_from_memory(bytes).ok()?;
    let img = img.resize_exact(256, 256, image::imageops::FilterType::Triangle);
    let rgba = img.to_rgba8();
    Some(std::sync::Arc::new(eframe::egui::IconData {
        rgba: rgba.into_raw(),
        width: 256,
        height: 256,
    }))
}

/// Report a startup failure visibly even without a console attached.
fn show_start_error(message: &str) {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
        let text: Vec<u16> = message.encode_utf16().chain(std::iter::once(0)).collect();
        let caption: Vec<u16> = "SnagCraft".encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                text.as_ptr(),
                caption.as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        eprintln!("{message}");
    }
}
