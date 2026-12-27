use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Layout, Margin, Pos2, Rect,
    RichText, Sense, Shape, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, Vec2,
};
use image::{Rgba, RgbaImage};

use crate::annotation::Annotation;
use crate::capture::{self, CaptureState};
use crate::document::Document;
use crate::view::View;

// ---------------------------------------------------------------- theme

const BG: Color32 = Color32::from_rgb(0x16, 0x17, 0x19);
const PANEL: Color32 = Color32::from_rgb(0x20, 0x22, 0x25);
const HEADER: Color32 = Color32::from_rgb(0x1b, 0x1d, 0x20);
const RAIL: Color32 = Color32::from_rgb(0x1d, 0x1f, 0x22);
const HOVER: Color32 = Color32::from_rgb(0x2e, 0x31, 0x35);
const ACCENT: Color32 = Color32::from_rgb(0xf2, 0x7b, 0x1b);
const ACCENT_SOFT: Color32 = Color32::from_rgb(0x45, 0x30, 0x1d);
const TEXT: Color32 = Color32::from_rgb(0xe6, 0xe7, 0xe9);
const SUBTLE: Color32 = Color32::from_rgb(0x9a, 0x9e, 0xa4);
const BORDER: Color32 = Color32::from_rgb(0x33, 0x36, 0x3a);
const CANVAS_BG: Color32 = Color32::from_rgb(0x11, 0x12, 0x14);

/// Resolved UI colours for the current theme mode.
#[derive(Clone, Copy)]
struct ThemePalette {
    bg: Color32,
    panel: Color32,
    header: Color32,
    rail: Color32,
    hover: Color32,
    accent_soft: Color32,
    text: Color32,
    subtle: Color32,
    border: Color32,
    canvas_bg: Color32,
}

const DARK_PALETTE: ThemePalette = ThemePalette {
    bg: BG,
    panel: PANEL,
    header: HEADER,
    rail: RAIL,
    hover: HOVER,
    accent_soft: ACCENT_SOFT,
    text: TEXT,
    subtle: SUBTLE,
    border: BORDER,
    canvas_bg: CANVAS_BG,
};

const LIGHT_PALETTE: ThemePalette = ThemePalette {
    bg: Color32::from_rgb(0xf3, 0xf4, 0xf6),
    panel: Color32::from_rgb(0xff, 0xff, 0xff),
    header: Color32::from_rgb(0xec, 0xee, 0xf1),
    rail: Color32::from_rgb(0xe8, 0xea, 0xed),
    hover: Color32::from_rgb(0xdf, 0xe3, 0xe8),
    accent_soft: Color32::from_rgb(0xfd, 0xe8, 0xd8),
    text: Color32::from_rgb(0x1c, 0x1d, 0x20),
    subtle: Color32::from_rgb(0x6b, 0x70, 0x78),
    border: Color32::from_rgb(0xcf, 0xd3, 0xda),
    canvas_bg: Color32::from_rgb(0xdf, 0xe2, 0xe7),
};

fn palette_for(light: bool) -> ThemePalette {
    if light { LIGHT_PALETTE } else { DARK_PALETTE }
}

const PALETTE: [Color32; 12] = [
    Color32::from_rgb(0xff, 0x4d, 0x4f),
    Color32::from_rgb(0xf2, 0x7b, 0x1b),
    Color32::from_rgb(0xff, 0xd6, 0x0a),
    Color32::from_rgb(0x3d, 0xd6, 0x8c),
    Color32::from_rgb(0x2f, 0x9e, 0xff),
    Color32::from_rgb(0x9b, 0x6b, 0xff),
    Color32::from_rgb(0xff, 0x5e, 0xc8),
    Color32::WHITE,
    Color32::from_rgb(0x1c, 0x1d, 0x20),
    Color32::from_rgb(0x8a, 0x90, 0x99),
    Color32::from_rgb(0xb4, 0x6b, 0x3d),
    Color32::from_rgb(0x0a, 0x5c, 0x4a),
];

// ---------------------------------------------------------------- tools

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    Select,
    Crop,
    Arrow,
    Line,
    BoxShape,
    Ellipse,
    Highlight,
    Pen,
    Text,
    Step,
    Blur,
    MoveRegion,
    Callout,
    Stamp,
    Spotlight,
    Magnify,
    CutOut,
    Lasso,
}

impl Tool {
    fn all() -> [Tool; 18] {
        [
            Tool::Select,
            Tool::Crop,
            Tool::Arrow,
            Tool::Line,
            Tool::BoxShape,
            Tool::Ellipse,
            Tool::Highlight,
            Tool::Pen,
            Tool::Text,
            Tool::Step,
            Tool::Blur,
            Tool::MoveRegion,
            Tool::Callout,
            Tool::Stamp,
            Tool::Spotlight,
            Tool::Magnify,
            Tool::CutOut,
            Tool::Lasso,
        ]
    }

    fn name(self) -> &'static str {
        match self {
            Tool::Select => "Selection",
            Tool::Crop => "Crop",
            Tool::Arrow => "Arrow",
            Tool::Line => "Line",
            Tool::BoxShape => "Rectangle",
            Tool::Ellipse => "Ellipse",
            Tool::Highlight => "Highlight",
            Tool::Pen => "Pen",
            Tool::Text => "Text",
            Tool::Step => "Step",
            Tool::Blur => "Blur",
            Tool::MoveRegion => "Move area",
            Tool::Callout => "Callout",
            Tool::Stamp => "Stamp",
            Tool::Spotlight => "Spotlight",
            Tool::Magnify => "Magnify",
            Tool::CutOut => "Cut out",
            Tool::Lasso => "Lasso",
        }
    }

    fn short_name(self) -> &'static str {
        match self {
            Tool::BoxShape => "Shape",
            Tool::MoveRegion => "Move",
            Tool::CutOut => "Cut",
            _ => self.name(),
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Tool::Select => "Drag to select part of the image, then move it, cut it, or copy it. Alt-drag pans.",
            Tool::Crop => "Drag over the image to choose the crop area, then press Enter.",
            Tool::Arrow => "Drag to draw an arrow.",
            Tool::Line => "Drag to draw a line.",
            Tool::BoxShape => "Drag to draw a rectangle.",
            Tool::Ellipse => "Drag to draw an ellipse.",
            Tool::Highlight => "Drag to highlight an area.",
            Tool::Pen => "Draw freehand with the mouse.",
            Tool::Text => "Click where the text should go, then type in the edit window (or in Properties on the right).",
            Tool::Step => "Click to place the next numbered step marker.",
            Tool::Blur => "Drag over something private to blur or pixelate it.",
            Tool::MoveRegion => "Drag to select an area, then drag inside it to move that part of the image (smart-move lite). The gap is filled with the surrounding colour.",
            Tool::Callout => "Drag to draw a callout box. Edit its text on the right; drag the callout to aim its tail.",
            Tool::Stamp => "Click to place a stamp. Pick the mark on the right.",
            Tool::Spotlight => "Drag over the part to keep clear; everything around it dims.",
            Tool::Magnify => "Drag over an area to magnify it. Drag the lens to reposition it.",
            Tool::CutOut => "Drag a band to remove: wide drags cut horizontally, tall drags vertically. The pieces join (optionally with a torn edge).",
            Tool::Lasso => "Drag to lasso-select overlapping items. Then move, cut, or copy the selection.",
        }
    }
}

struct Style {
    color: Color32,
    width: f32,
    font_size: f32,
    font_family: String,
    fill: bool,
    highlight_alpha: u8,
    blur_strength: f32,
    pixelate: bool,
    step_radius: f32,
    stamp_glyph: String,
    spotlight_alpha: u8,
    magnify_radius: f32,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            color: PALETTE[0],
            width: 5.0,
            font_size: 24.0,
            font_family: String::new(),
            fill: false,
            highlight_alpha: 90,
            blur_strength: 12.0,
            pixelate: true,
            step_radius: 18.0,
            stamp_glyph: "✓".into(),
            spotlight_alpha: 160,
            magnify_radius: 90.0,
        }
    }
}

// ---------------------------------------------------------------- state

enum Draft {
    Shape { start: Pos2, current: Pos2 },
    Pen { points: Vec<Pos2> },
    Crop { start: Pos2, current: Pos2 },
    Blur { start: Pos2, current: Pos2 },
    Lasso { points: Vec<Pos2> },
    SelRect { start: Pos2, current: Pos2 },
    SelFree { points: Vec<Pos2> },
}

/// Shape used by the Selection tool.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SelShape {
    Rect,
    Ellipse,
    Polygon,
    Freehand,
}

/// A closed pixel selection on the canvas (image coordinates).
#[derive(Clone)]
struct SelRegion {
    points: Vec<Pos2>,
    bounds: Rect,
}

/// One saved capture preset: a name and a fixed capture size.
#[derive(Clone)]
struct CapturePreset {
    name: String,
    width: u32,
    height: u32,
    /// Optional hotkey text, e.g. "ctrl+shift+1" (empty = none).
    hotkey: String,
}

fn default_presets() -> Vec<CapturePreset> {
    let mk = |name: &str, width: u32, height: u32| CapturePreset {
        name: name.into(),
        width,
        height,
        hotkey: String::new(),
    };
    vec![
        mk("640 × 360", 640, 360),
        mk("1280 × 720", 1280, 720),
        mk("1920 × 1080", 1920, 1080),
        mk("A4 (print)", 2480, 3508),
        mk("Half screen", 960, 540),
    ]
}

struct PendingCapture {
    resume_at: Instant,
    restore: Option<Pos2>,
    monitor_center: Option<Pos2>,
    /// Capture settings chosen before starting (delay already folded in).
    cursor: capture::CursorShape,
    cursor_size: f32,
    preset: Option<CapturePreset>,
    exact: Option<(u32, u32)>,
}

/// State for a scrolling (full-page) capture.
struct Scrolling {
    resume_at: Instant,
    restore: Option<Pos2>,
    monitor_center: Option<Pos2>,
    cursor: capture::CursorShape,
    cursor_size: f32,
    /// Frozen screen while choosing the area (shown like a capture).
    screen: Option<RgbaImage>,
    texture: Option<TextureHandle>,
    drag_start: Option<Pos2>,
    drag_end: Option<Pos2>,
    /// The fixed area on the screen (logical points).
    area: Option<Rect>,
    /// Stitched image so far (native resolution).
    base: Option<RgbaImage>,
    /// Last grabbed frame (native resolution) of the fixed area.
    last: Option<RgbaImage>,
    stalled: usize,
}

impl Scrolling {
    fn selection(&self) -> Option<Rect> {
        let a = self.drag_start?;
        let b = self.drag_end?;
        let r = Rect::from_two_pos(a, b);
        if r.width() > 8.0 && r.height() > 8.0 {
            Some(r)
        } else {
            None
        }
    }
}

struct ScreenshotMode {
    path: PathBuf,
    frames: u32,
    requested: bool,
}

/// A saved quick-style preset (colour + stroke + font).
#[derive(Clone)]
struct QuickStyle {
    name: String,
    color: Color32,
    width: f32,
    font_size: f32,
    font_family: String,
    fill: bool,
}

fn default_quick_styles() -> Vec<QuickStyle> {
    vec![
        QuickStyle { name: "Marker".into(), color: PALETTE[0], width: 5.0, font_size: 24.0, font_family: String::new(), fill: false },
        QuickStyle { name: "Callout blue".into(), color: PALETTE[4], width: 3.0, font_size: 20.0, font_family: String::new(), fill: true },
        QuickStyle { name: "Note".into(), color: PALETTE[2], width: 4.0, font_size: 18.0, font_family: String::new(), fill: false },
        QuickStyle { name: "Fine pen".into(), color: PALETTE[8], width: 2.0, font_size: 16.0, font_family: String::new(), fill: false },
    ]
}

/// One document in the capture tray. The active page's document lives in
/// `SnagApp::doc` instead, so its slot holds `None`.
struct Page {
    doc: Option<Document>,
    title: String,
    thumb: Option<TextureHandle>,
    thumb_dirty: bool,
}

impl Page {
    fn empty(title: impl Into<String>) -> Self {
        Self {
            doc: None,
            title: title.into(),
            thumb: None,
            thumb_dirty: true,
        }
    }
}

/// Progress of an update running on a worker thread.
#[derive(Clone, Default)]
struct UpdateJob {
    phase: UpdatePhase,
    version: String,
    downloaded: u64,
    total: u64,
    error: String,
    exe: Option<PathBuf>,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum UpdatePhase {
    #[default]
    Checking,
    Downloading,
    Installing,
    Ready,
    UpToDate,
    Failed,
}

/// State for the GIF trim/combine dialog.
struct GifTrim {
    frames: Vec<(RgbaImage, Duration)>,
    start: usize,
    end: usize, // exclusive
    name: String,
    preview: Option<(usize, TextureHandle)>,
}

pub struct SnagApp {
    doc: Document,
    pages: Vec<Page>,
    active_page: usize,
    tool: Tool,
    style: Style,
    zoom: f32,
    pan: Vec2,
    needs_fit: bool,
    texture: Option<TextureHandle>,
    texture_dirty: bool,
    capture: Option<CaptureState>,
    pending_capture: Option<PendingCapture>,
    crop_pending: Option<Rect>,
    draft: Option<Draft>,
    moving: bool,
    panning: bool,
    sel_shape: SelShape,
    snap_to_object: bool,
    sel_autofill: bool,
    sel_region: Option<SelRegion>,
    poly_points: Vec<Pos2>,
    sel_moving: bool,
    sel_move_from: Option<Pos2>,
    sel_move_to: Option<Pos2>,
    step_next: u32,
    file_path: Option<PathBuf>,
    status: String,
    screenshot: Option<ScreenshotMode>,
    show_about: bool,
    last_print_check: Option<Instant>,
    last_print_seen: Option<SystemTime>,
    /// Clipboard screenshot watcher (Snipping Tool / Snip & Sketch / macOS screenshot).
    clip_check: Option<Instant>,
    clip_last: Option<u64>,
    clip_queue: Vec<RgbaImage>,
    clip_preview: Option<(u64, TextureHandle)>,
    clip_remember: bool,
    clip_action: String,
    confirm_close: Option<usize>,
    capture_delay: u32,
    capture_exact_w: u32,
    capture_exact_h: u32,
    capture_presets: Vec<CapturePreset>,
    capture_cursor: capture::CursorShape,
    cursor_size: f32,
    multiple_areas: bool,
    interval_active: bool,
    interval_secs: u32,
    next_shot: Option<Instant>,
    scrolling: Option<Scrolling>,
    ocr_text: Option<String>,
    show_ocr: bool,
    recorder: Option<crate::steprec::Recorder>,
    step_count: u32,
    move_area: Option<Rect>,
    move_from: Option<Pos2>,
    move_to: Option<Pos2>,
    show_window_picker: bool,
    window_list: Vec<capture::WindowInfo>,
    capture_hotkey: String,
    magnify_cache: Option<Vec<(TextureHandle, Pos2, f32)>>,
    quick_styles: Vec<QuickStyle>,
    canvas_theme: String,
    recording: Option<crate::recorder::RecordingHandle>,
    rec_fps: u32,
    rec_highlight: bool,
    rec_ripple: bool,
    record_after_pick: bool,
    gif_slide_secs: f32,
    gif_trim: Option<GifTrim>,
    rec_mp4: bool,
    pip_enabled: bool,
    pip_circle: bool,
    pip_size: f32,
    webcam_list: Vec<crate::webcam::CamInfo>,
    webcam_sel: usize,
    mic_enabled: bool,
    pip_feeder: Option<crate::webcam::PipFeeder>,
    mic_capture: Option<crate::audio::MicCapture>,
    last_audio_wav: Option<PathBuf>,
    resize_w: u32,
    resize_h: u32,
    border_thickness: u32,
    border_alpha: u8,
    torn_edges: bool,
    bg_tolerance: f32,
    show_batch: bool,
    batch_folder: Option<PathBuf>,
    batch_simplify: bool,
    batch_redact: bool,
    project_path: Option<PathBuf>,
    show_library: bool,
    library: crate::library::Library,
    lib_search: String,
    lib_kind: String,
    lib_sort: String,
    lib_selected: Option<usize>,
    lib_tags_edit: String,
    lib_thumbs: std::collections::HashMap<String, TextureHandle>,
    lib_confirm_delete: bool,
    share_server: Option<crate::share::ShareServer>,
    show_publish: bool,
    publish_repo: String,
    publish_branch: String,
    show_settings: bool,
    prefs_tab: usize,
    update_status: String,
    text_edit_target: Option<usize>,
    update_job: Option<std::sync::Arc<std::sync::Mutex<UpdateJob>>>,
    update_ready_exe: Option<PathBuf>,
    ai_provider: String,
    ai_model: String,
    ai_endpoint: String,
    ai_key_buffer: String,
    ai_key_status: String,
    theme_mode: String,
    palette: ThemePalette,
    #[cfg(target_os = "macos")]
    mac_menu: Option<crate::mac_menu::MacMenu>,
}

impl SnagApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        screenshot: Option<PathBuf>,
        image: Option<PathBuf>,
    ) -> Self {
        let config = crate::config::load();
        let initial_palette = setup_theme(&cc.egui_ctx, &config.theme_mode);
        register_text_fonts(&cc.egui_ctx);
        let loaded_presets: Vec<CapturePreset> = if config.presets.is_empty() {
            default_presets()
        } else {
            config
                .presets
                .iter()
                .map(|p| CapturePreset {
                    name: p.name.clone(),
                    width: p.width,
                    height: p.height,
                    hotkey: p.hotkey.clone(),
                })
                .collect()
        };
        let loaded_capture_hotkey = config.capture_hotkey.clone();
        let loaded_styles: Vec<QuickStyle> = if config.styles.is_empty() {
            default_quick_styles()
        } else {
            config
                .styles
                .iter()
                .map(|s| QuickStyle {
                    name: s.name.clone(),
                    color: Color32::from_rgb(s.color[0], s.color[1], s.color[2]),
                    width: s.width,
                    font_size: s.font_size,
                    font_family: s.font_family.clone(),
                    fill: s.fill,
                })
                .collect()
        };
        let loaded_theme = config.canvas_theme.clone();
        let mut app = Self {
            doc: Document::empty(),
            pages: vec![Page::empty("Untitled")],
            active_page: 0,
            tool: Tool::Select,
            style: Style::default(),
            zoom: 1.0,
            pan: Vec2::ZERO,
            needs_fit: true,
            texture: None,
            texture_dirty: true,
            capture: None,
            pending_capture: None,
            crop_pending: None,
            draft: None,
            moving: false,
            panning: false,
            sel_shape: SelShape::Rect,
            snap_to_object: true,
            sel_autofill: false,
            sel_region: None,
            poly_points: Vec::new(),
            sel_moving: false,
            sel_move_from: None,
            sel_move_to: None,
            step_next: 1,
            file_path: None,
            status: "Capture your screen or open an image to get started.".into(),
            screenshot: None,
            show_about: false,
            last_print_check: None,
            last_print_seen: None,
            clip_check: None,
            clip_last: None,
            clip_queue: Vec::new(),
            clip_preview: None,
            clip_remember: false,
            clip_action: config.clip_screenshot_action.clone(),
            confirm_close: None,
            capture_delay: 0,
            capture_exact_w: 640,
            capture_exact_h: 360,
            capture_presets: loaded_presets,
            capture_hotkey: loaded_capture_hotkey,
            quick_styles: loaded_styles,
            canvas_theme: loaded_theme,
            recording: None,
            rec_fps: 12,
            rec_highlight: true,
            rec_ripple: true,
            record_after_pick: false,
            gif_slide_secs: 1.5,
            gif_trim: None,
            rec_mp4: false,
            pip_enabled: false,
            pip_circle: false,
            pip_size: 0.30,
            webcam_list: Vec::new(),
            webcam_sel: 0,
            mic_enabled: false,
            pip_feeder: None,
            mic_capture: None,
            last_audio_wav: None,
            resize_w: 0,
            resize_h: 0,
            border_thickness: 12,
            border_alpha: 255,
            torn_edges: true,
            bg_tolerance: 60.0,
            show_batch: false,
            batch_folder: None,
            batch_simplify: false,
            batch_redact: false,
            project_path: None,
            show_library: false,
            library: crate::library::load(),
            lib_search: String::new(),
            lib_kind: "all".into(),
            lib_sort: "newest".into(),
            lib_selected: None,
            lib_tags_edit: String::new(),
            lib_thumbs: std::collections::HashMap::new(),
            lib_confirm_delete: false,
            share_server: None,
            show_publish: false,
            publish_repo: crate::github::DEFAULT_REPO.into(),
            publish_branch: "main".into(),
            show_settings: false,
            prefs_tab: 0,
            update_status: String::new(),
            text_edit_target: None,
            update_job: None,
            update_ready_exe: None,
            ai_provider: config.ai.provider.clone(),
            ai_model: config.ai.model.clone(),
            ai_endpoint: config.ai.endpoint.clone(),
            ai_key_buffer: String::new(),
            ai_key_status: String::new(),
            theme_mode: config.theme_mode.clone(),
            palette: initial_palette,
            capture_cursor: capture::CursorShape::Hide,
            cursor_size: 1.0,
            multiple_areas: false,
            interval_active: false,
            interval_secs: 2,
            next_shot: None,
            scrolling: None,
            ocr_text: None,
            show_ocr: false,
            recorder: None,
            step_count: 0,
            move_area: None,
            move_from: None,
            move_to: None,
            show_window_picker: false,
            window_list: Vec::new(),
            magnify_cache: None,
            #[cfg(target_os = "macos")]
            mac_menu: Some(crate::mac_menu::install()),
        };
        // Baseline the clipboard so a screenshot copied before launch is not prompted.
        app.clip_last = clipboard_image().map(|img| clip_hash(&img));
        if let Some(path) = screenshot {
            app.screenshot = Some(ScreenshotMode {
                path,
                frames: 0,
                requested: false,
            });
            app.seed_demo_pages();
            // Optional: open the Preferences window for documentation shots.
            if let Some(tab) = std::env::var_os("SNAGCRAFT_SHOT_PREFS") {
                app.show_settings = true;
                app.prefs_tab = tab.to_string_lossy().parse().unwrap_or(0);
            }
            // Optional: seed the capture-selection screen for documentation shots.
            if std::env::var_os("SNAGCRAFT_SHOT_CAPTURE").is_some() {
                let screen = app.doc.base.clone();
                let texture = capture::load_capture_texture(&cc.egui_ctx, &screen);
                app.capture = Some(CaptureState {
                    screen,
                    texture,
                    drag_start: Some(Pos2::new(150.0, 120.0)),
                    drag_end: Some(Pos2::new(760.0, 470.0)),
                    cursor: capture::CursorShape::Hide,
                    cursor_size: 1.0,
                    extras: Vec::new(),
                    last_extra: None,
                });
            }
        } else if let Some(path) = image {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase())
                .unwrap_or_default();
            if ext == "snagx" || ext == "scraft" {
                match crate::snagx::load_snagx(&path) {
                    Ok(loaded) => {
                        let mut doc = Document::new(loaded.image);
                        doc.annotations = loaded.annotations;
                        app.push_page(doc, loaded.title.clone());
                        app.project_path = if loaded.editable { Some(path.clone()) } else { None };
                        app.status = "Project opened.".into();
                    }
                    Err(e) => app.status = format!("Could not open the project: {e}"),
                }
            } else {
                match load_image_or_pdf(&path) {
                    Ok(img) => {
                        app.push_page(Document::new(img), "Opened image");
                        app.file_path = Some(path);
                        app.status = "Image opened.".into();
                    }
                    Err(e) => app.status = format!("Could not open the file: {e}"),
                }
            }
        }
        app
    }

    // ------------------------------------------------------------ helpers

    /// Fill the tray with sample pages for the headless screenshot check.
    fn seed_demo_pages(&mut self) {
        self.pages.clear();
        self.doc = demo_document();
        self.pages.push(Page::empty("Screenshot.png"));
        for (seed, title) in [(1u32, "Report.pdf"), (2, "Notes.pdf"), (3, "Invoice.pdf")] {
            let mut page = Page::empty(title);
            page.doc = Some(paper_page(seed));
            self.pages.push(page);
        }
        self.active_page = 0;
        self.needs_fit = true;
        self.texture_dirty = true;
    }

    fn view(&self, canvas: Rect, img_size: Vec2) -> View {
        View {
            origin: canvas.center() - img_size * self.zoom / 2.0 + self.pan,
            scale: self.zoom,
        }
    }

    fn ensure_texture(&mut self, ctx: &egui::Context) {
        if self.texture_dirty || self.texture.is_none() {
            let color = capture::color_image(&self.doc.base);
            self.texture = Some(ctx.load_texture("base-image", color, TextureOptions::LINEAR));
            self.texture_dirty = false;
        }
    }

    fn make_shape(&self, start: Pos2, end: Pos2) -> Annotation {
        let rect = Rect::from_two_pos(start, end);
        match self.tool {
            Tool::Arrow => Annotation::Arrow {
                start,
                end,
                color: self.style.color,
                width: self.style.width,
            },
            Tool::Line => Annotation::Line {
                start,
                end,
                color: self.style.color,
                width: self.style.width,
            },
            Tool::BoxShape => Annotation::Box {
                rect,
                color: self.style.color,
                width: self.style.width,
                filled: self.style.fill,
            },
            Tool::Ellipse => Annotation::Ellipse {
                rect,
                color: self.style.color,
                width: self.style.width,
                filled: self.style.fill,
            },
            Tool::Highlight => Annotation::Highlight {
                rect,
                color: Color32::from_rgba_unmultiplied(
                    self.style.color.r(),
                    self.style.color.g(),
                    self.style.color.b(),
                    self.style.highlight_alpha,
                ),
            },
            _ => Annotation::Line {
                start,
                end,
                color: self.style.color,
                width: self.style.width,
            },
        }
    }

    fn print_image(&mut self) {
        if self.doc.is_empty() {
            self.status = "Nothing to print yet.".into();
            return;
        }
        let flat = self.doc.flatten();
        let path = std::env::temp_dir().join("snagcraft_print.png");
        if let Err(e) = flat.save(&path) {
            self.status = format!("Print failed: {e}");
            return;
        }
        #[cfg(target_os = "windows")]
        {
            let ok = print_file_with_shell(&path);
            self.status = if ok {
                "Print dialog opened.".into()
            } else {
                "Windows could not start printing.".into()
            };
        }
        #[cfg(target_os = "macos")]
        {
            match std::process::Command::new("open")
                .arg("-a")
                .arg("Preview")
                .arg(&path)
                .spawn()
            {
                Ok(_) => {
                    self.status = "Opened in Preview - press Cmd+P there to print.".into()
                }
                Err(e) => self.status = format!("Could not open the print preview: {e}"),
            }
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            match std::process::Command::new("lp").arg(&path).spawn() {
                Ok(_) => self.status = "Sent to the default printer (lp).".into(),
                Err(_) => match std::process::Command::new("xdg-open").arg(&path).spawn() {
                    Ok(_) => {
                        self.status = "Opened the image - print it from your viewer.".into()
                    }
                    Err(e) => self.status = format!("Could not open the printable copy: {e}"),
                },
            }
        }
    }

    // ------------------------------------------------------------ pages

    /// Add a document as a new page (or reuse the empty first page).
    fn push_page(&mut self, doc: Document, title: impl Into<String>) {
        let title = title.into();
        if self.doc.is_empty() {
            self.doc = doc;
            self.pages[self.active_page].title = title;
        } else {
            let old = std::mem::replace(&mut self.doc, doc);
            self.pages[self.active_page].doc = Some(old);
            self.pages.push(Page::empty(title));
            self.active_page = self.pages.len() - 1;
        }
        self.pages[self.active_page].thumb_dirty = true;
        self.file_path = None;
        self.texture_dirty = true;
        self.needs_fit = true;
        self.step_next = 1;
        self.crop_pending = None;
        self.draft = None;
        self.sel_region = None;
        self.poly_points.clear();
        self.text_edit_target = None;
        self.resize_w = self.doc.base.width();
        self.resize_h = self.doc.base.height();
        self.magnify_cache = None;
    }

    fn switch_page(&mut self, i: usize) {
        if i == self.active_page || i >= self.pages.len() {
            return;
        }
        self.pages[self.active_page].doc = Some(std::mem::replace(&mut self.doc, Document::empty()));
        self.doc = self.pages[i].doc.take().unwrap_or_else(Document::empty);
        self.active_page = i;
        self.file_path = None;
        self.texture_dirty = true;
        self.needs_fit = true;
        self.crop_pending = None;
        self.draft = None;
        self.sel_region = None;
        self.poly_points.clear();
        self.text_edit_target = None;
        self.move_area = None;
        self.move_from = None;
        self.move_to = None;
        self.magnify_cache = None;
        self.resize_w = self.doc.base.width();
        self.resize_h = self.doc.base.height();
    }

    fn close_page(&mut self, i: usize) {        if i >= self.pages.len() {
            return;
        }
        if i == self.active_page {
            self.pages.remove(i);
            if self.pages.is_empty() {
                self.pages.push(Page::empty("Untitled"));
                self.active_page = 0;
                self.doc = Document::empty();
            } else {
                let next = i.min(self.pages.len() - 1);
                self.doc = self.pages[next].doc.take().unwrap_or_else(Document::empty);
                self.active_page = next;
            }
            self.texture_dirty = true;
            self.needs_fit = true;
        } else {
            self.pages.remove(i);
            if i < self.active_page {
                self.active_page -= 1;
            }
        }
        self.file_path = None;
    }

    fn page_has_unsaved(&self, i: usize) -> bool {
        if i == self.active_page {
            self.doc.edited()
        } else {
            self.pages[i].doc.as_ref().is_some_and(|d| d.edited())
        }
    }

    /// Close a page, asking first when it has unsaved changes.
    fn request_close_page(&mut self, i: usize) {
        if self.page_has_unsaved(i) {
            self.confirm_close = Some(i);
        } else {
            self.close_page(i);
        }
    }

    fn page_thumb(&mut self, ui: &mut Ui, i: usize) -> (egui::Response, bool) {
        if self.pages[i].thumb_dirty || self.pages[i].thumb.is_none() {
            let color = {
                let base = if i == self.active_page {
                    Some(&self.doc.base)
                } else {
                    self.pages[i].doc.as_ref().map(|d| &d.base)
                };
                base.and_then(|base| {
                    if base.width() > 1 || base.height() > 1 {
                        let small = image::imageops::thumbnail(base, 96, 60);
                        Some(capture::color_image(&small))
                    } else {
                        None
                    }
                })
            };
            if let Some(color) = color {
                self.pages[i].thumb = Some(ui.ctx().load_texture(
                    format!("page-thumb-{i}"),
                    color,
                    TextureOptions::LINEAR,
                ));
            }
            self.pages[i].thumb_dirty = false;
        }

        let (rect, resp) = ui.allocate_exact_size(Vec2::new(108.0, 64.0), Sense::click());
        let painter = ui.painter().clone();
        let active = i == self.active_page;
        painter.rect_filled(rect, CornerRadius::same(5), if active { self.palette.accent_soft } else { self.palette.panel });
        if active {
            painter.rect_stroke(
                rect,
                CornerRadius::same(5),
                Stroke::new(1.5, ACCENT),
                StrokeKind::Inside,
            );
        } else if resp.hovered() {
            painter.rect_stroke(
                rect,
                CornerRadius::same(5),
                Stroke::new(1.0, self.palette.subtle),
                StrokeKind::Inside,
            );
        }
        if let Some(tex) = &self.pages[i].thumb {
            let inner = rect.shrink(6.0);
            let ts = tex.resolution_vec2();
            let scale = (inner.width() / ts.x).min(inner.height() / ts.y).min(1.0);
            let draw = Rect::from_center_size(inner.center(), ts * scale);
            painter.image(
                tex.id(),
                draw,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        } else {
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "Empty",
                FontId::proportional(11.0),
                self.palette.subtle,
            );
        }
        painter.text(
            rect.left_bottom() + Vec2::new(6.0, -4.0),
            Align2::LEFT_BOTTOM,
            format!("{}", i + 1),
            FontId::proportional(10.0),
            self.palette.subtle,
        );

        let mut close_clicked = false;
        if active || resp.hovered() {
            let xr = Rect::from_center_size(
                rect.right_top() + Vec2::new(-11.0, 11.0),
                Vec2::splat(18.0),
            );
            painter.circle_filled(xr.center(), 8.5, Color32::from_black_alpha(180));
            painter.text(
                xr.center(),
                Align2::CENTER_CENTER,
                "×",
                FontId::proportional(12.0),
                Color32::WHITE,
            );
            let close = ui.interact(xr, ui.scope_id().with(("close-page", i)), Sense::click());
            if close.clicked() {
                close_clicked = true;
            }
            if close.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
        }
        let mut menu_close = false;
        resp.context_menu(|ui| {
            if ui.button("Close page").clicked() {
                menu_close = true;
                ui.close();
            }
        });
        if resp.middle_clicked() {
            close_clicked = true;
        }
        (resp, close_clicked || menu_close)
    }

    fn filmstrip(&mut self, ui: &mut Ui) {
        egui::Panel::bottom("filmstrip")
            .resizable(false)
            .exact_size(86.0)
            .frame(
                egui::Frame::new()
                    .fill(self.palette.header)
                    .inner_margin(Margin::symmetric(8, 6)),
            )
            .show(ui, |ui| {
                egui::ScrollArea::horizontal()
                    .id_salt("filmstrip-scroll")
                    .show(ui, |ui| {
                        let mut switch_req = None;
                        let mut close_req = None;
                        let mut close_active = false;
                        ui.horizontal(|ui| {
                            for i in 0..self.pages.len() {
                                let (resp, close) = self.page_thumb(ui, i);
                                if close {
                                    close_req = Some(i);
                                } else if resp.clicked() {
                                    switch_req = Some(i);
                                }
                                ui.add_space(4.0);
                            }
                            ui.add_space(8.0);
                            if ui
                                .button("Close page")
                                .on_hover_text("Close the current page (Ctrl+W)")
                                .clicked()
                            {
                                close_active = true;
                            }
                        });
                        if let Some(i) = switch_req {
                            self.switch_page(i);
                        }
                        if let Some(i) = close_req.or(close_active.then_some(self.active_page)) {
                            self.request_close_page(i);
                        }
                    });
            });
    }

    // ------------------------------------------------------------ files

    fn open_path(&mut self, path: PathBuf) {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        if ext == "snagx" || ext == "scraft" {
            match crate::snagx::load_snagx(&path) {
                Ok(loaded) => {
                    let mut doc = Document::new(loaded.image);
                    doc.annotations = loaded.annotations;
                    let next = doc
                        .annotations
                        .iter()
                        .filter_map(|a| match a {
                            Annotation::Step { number, .. } => Some(*number + 1),
                            _ => None,
                        })
                        .max()
                        .unwrap_or(1);
                    self.push_page(doc, loaded.title.clone());
                    self.step_next = next;
                    self.project_path = if loaded.editable { Some(path.clone()) } else { None };
                    self.status = if loaded.editable {
                        format!("Opened project {} (editable).", loaded.title)
                    } else {
                        format!("Opened Snagit capture {} (flattened image).", loaded.title)
                    };
                }
                Err(e) => self.status = format!("Could not open the .snagx file: {e}"),
            }
            return;
        }
        let is_pdf = ext == "pdf";
        match load_image_or_pdf(&path) {
            Ok(img) => {
                let title = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("Opened image")
                    .to_string();
                self.push_page(Document::new(img), title);
                if !is_pdf {
                    self.file_path = Some(path);
                }
                self.status = if is_pdf {
                    "PDF opened (first page).".into()
                } else {
                    "Image opened.".into()
                };
            }
            Err(e) => self.status = format!("Could not open the file: {e}"),
        }
    }

    /// Watch the virtual-printer inbox for newly printed documents.
    fn poll_printer(&mut self, ctx: &egui::Context) {
        if self.screenshot.is_some() {
            return;
        }
        if self
            .last_print_check
            .is_some_and(|t| t.elapsed() < Duration::from_millis(400))
        {
            return;
        }
        self.last_print_check = Some(Instant::now());

        let Some(pending) = crate::printer::pending_print(self.last_print_seen) else {
            return;
        };
        // Give the spooler a moment to finish writing before reading it.
        if pending
            .modified
            .elapsed()
            .map(|d| d < Duration::from_millis(300))
            .unwrap_or(false)
        {
            return;
        }
        match crate::pdf::first_page(pending.bytes.clone()) {
            Ok(img) => {
                self.last_print_seen = Some(pending.modified);
                self.push_page(Document::new(img), "Printed page");
                crate::printer::clear_inbox();
                self.status = "Printed document opened in a new page.".into();
                ctx.request_repaint();
            }
            Err(e) => {
                self.last_print_seen = Some(pending.modified);
                self.status = format!("A printed document could not be opened: {e}");
            }
        }
    }

    /// Watch the clipboard for screenshots copied by system tools
    /// (Snipping Tool, Snip & Sketch, the macOS screenshot tool …).
    fn clipboard_tick(&mut self, ctx: &egui::Context) {
        if self.screenshot.is_some() || self.capture.is_some() || self.pending_capture.is_some() {
            return;
        }
        if let Some(last) = self.clip_check {
            let wait = Duration::from_millis(500).saturating_sub(last.elapsed());
            if !wait.is_zero() {
                ctx.request_repaint_after(wait);
                return;
            }
        }
        self.clip_check = Some(Instant::now());
        ctx.request_repaint_after(Duration::from_millis(500));

        let Some(img) = clipboard_image() else { return };
        let hash = clip_hash(&img);
        if self.clip_last == Some(hash) {
            return;
        }
        self.clip_last = Some(hash);
        if img.width() < 8 || img.height() < 8 {
            return; // Tiny copies (icons, colours) are not screenshots.
        }
        match self.clip_action.as_str() {
            "open" => {
                self.bring_to_front(ctx);
                self.open_clip_screenshot(img);
            }
            "ignore" => {}
            _ => {
                if self.clip_queue.is_empty() {
                    self.bring_to_front(ctx);
                }
                self.clip_queue.push(img);
                if self.clip_queue.len() > 8 {
                    self.clip_queue.remove(0);
                }
            }
        }
    }

    fn bring_to_front(&self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }

    fn open_clip_screenshot(&mut self, img: RgbaImage) {
        let (w, h) = img.dimensions();
        self.push_page(Document::new(img), format!("Screenshot {w}×{h}"));
        self.status = format!("Opened the {w} × {h} px screenshot from the clipboard.");
    }

    /// The "Open screenshot in SnagCraft?" prompt with its remember checkbox.
    fn clipboard_prompt(&mut self, ctx: &egui::Context) {
        let Some((w, h)) = self.clip_queue.first().map(|img| img.dimensions()) else {
            self.clip_preview = None;
            return;
        };
        let hash = clip_hash(&self.clip_queue[0]);
        if self.clip_preview.as_ref().map(|(h, _)| *h) != Some(hash) {
            let small = {
                let front = &self.clip_queue[0];
                let scale = (420.0 / w as f32).min(260.0 / h as f32).min(1.0);
                let tw = ((w as f32 * scale).round() as u32).max(1);
                let th = ((h as f32 * scale).round() as u32).max(1);
                if tw < w || th < h {
                    image::imageops::thumbnail(front, tw, th)
                } else {
                    front.clone()
                }
            };
            let tex = ctx.load_texture(
                "clipboard-screenshot",
                capture::color_image(&small),
                TextureOptions::LINEAR,
            );
            self.clip_preview = Some((hash, tex));
        }
        let queued = self.clip_queue.len();
        let mut choice = 0u8; // 0 = nothing, 1 = open, 2 = ignore
        let mut window_open = true;
        egui::Window::new("Open screenshot in SnagCraft?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .open(&mut window_open)
            .show(ctx, |ui| {
                ui.label(format!("A screenshot ({w} × {h} px) is on the clipboard."));
                if let Some((_, tex)) = &self.clip_preview {
                    ui.image((tex.id(), tex.resolution_vec2()));
                }
                if queued > 1 {
                    ui.label(
                        RichText::new(format!("{} more waiting.", queued - 1))
                            .size(12.0)
                            .color(self.palette.subtle),
                    );
                }
                ui.checkbox(&mut self.clip_remember, "Remember my choice");
                ui.horizontal(|ui| {
                    if ui.button("Open in SnagCraft").clicked() {
                        choice = 1;
                    }
                    if ui.button("Ignore").clicked() {
                        choice = 2;
                    }
                });
            });
        if choice == 0 && !window_open {
            choice = 2; // closing the prompt ignores just this screenshot
        }
        if choice == 0 || self.clip_queue.is_empty() {
            return;
        }
        let img = self.clip_queue.remove(0);
        if choice == 1 {
            self.open_clip_screenshot(img);
        }
        if self.clip_remember {
            self.clip_action = if choice == 1 { "open".into() } else { "ignore".into() };
            self.save_config();
            let rest: Vec<RgbaImage> = self.clip_queue.drain(..).collect();
            if self.clip_action == "open" {
                for img in rest {
                    self.open_clip_screenshot(img);
                }
            }
            self.clip_remember = false;
        }
        self.clip_preview = None; // refreshed for the next queued image
    }

    fn open_image(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Images", &["png", "jpg", "jpeg", "bmp", "gif", "webp"])
            .add_filter("PDF", &["pdf"])
            .add_filter("Snagit project", &["snagx", "scraft"])
            .pick_file()
        {
            self.open_path(path);
        }
    }

    fn save_flattened_to(&self, path: &std::path::Path) -> Result<(), String> {
        let flat = self.doc.flatten();
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_else(|| "png".into());
        if ext == "pdf" {
            return crate::pdfwrite::write_pdf(&flat, path);
        }
        let format = image::ImageFormat::from_extension(&ext)
            .ok_or_else(|| format!("unknown export format: {ext}"))?;
        let mut buf = Vec::new();
        let mut cursor = std::io::Cursor::new(&mut buf);
        if format == image::ImageFormat::Jpeg {
            image::DynamicImage::ImageRgba8(flat.clone())
                .to_rgb8()
                .write_to(&mut cursor, format)
                .map_err(|e| format!("export failed: {e}"))?;
        } else {
            flat.write_to(&mut cursor, format)
                .map_err(|e| format!("export failed: {e}"))?;
        }
        std::fs::write(path, buf).map_err(|e| format!("could not write {}: {e}", path.display()))
    }

    fn save_image(&mut self, save_as: bool) -> bool {
        if self.doc.is_empty() {
            self.status = "Nothing to save yet.".into();
            return false;
        }
        let path = if save_as { None } else { self.file_path.clone() }.or_else(|| {
            rfd::FileDialog::new()
                .add_filter("PNG image", &["png"])
                .add_filter("JPEG image", &["jpg", "jpeg"])
                .add_filter("Bitmap", &["bmp"])
                .add_filter("WebP", &["webp"])
                .add_filter("GIF", &["gif"])
                .add_filter("TIFF", &["tiff", "tif"])
                .add_filter("PDF document", &["pdf"])
                .set_file_name("snag.png")
                .save_file()
        });
        if let Some(path) = path {
            match self.save_flattened_to(&path) {
                Ok(_) => {
                    self.status = format!("Saved to {}", path.display());
                    self.file_path = Some(path);
                    self.doc.mark_saved();
                    return true;
                }
                Err(e) => self.status = format!("Save failed: {e}"),
            }
        }
        false
    }

    fn send_copy_to_folder(&mut self) {
        if self.doc.is_empty() {
            self.status = "Nothing to send yet.".into();
            return;
        }
        let Some(folder) = rfd::FileDialog::new().pick_folder() else {
            return;
        };
        let title = self.pages[self.active_page].title.clone();
        let stem: String = title
            .chars()
            .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' { c } else { '_' })
            .collect();
        let stem = if stem.trim().is_empty() { "capture".to_string() } else { stem };
        let path = folder.join(format!("{stem}.png"));
        match self.save_flattened_to(&path) {
            Ok(_) => self.status = format!("Copy saved to {}", path.display()),
            Err(e) => self.status = e,
        }
    }

    fn email_image(&mut self) {
        if self.doc.is_empty() {
            self.status = "Nothing to email yet.".into();
            return;
        }
        let flat = self.doc.flatten();
        let mut png = Vec::new();
        if flat
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .is_err()
        {
            self.status = "Could not encode the image for email.".into();
            return;
        }
        let title = self.pages[self.active_page].title.clone();
        let boundary = "SnagCraftBoundary7f3a";
        let mut eml = String::new();
        eml.push_str(&format!("Subject: {title}\r\n"));
        eml.push_str("MIME-Version: 1.0\r\n");
        eml.push_str(&format!(
            "Content-Type: multipart/mixed; boundary=\"{boundary}\"\r\n\r\n"
        ));
        eml.push_str(&format!(
            "--{boundary}\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nAttached: {title} (sent from SnagCraft)\r\n"
        ));
        eml.push_str(&format!(
            "--{boundary}\r\nContent-Type: image/png; name=\"capture.png\"\r\nContent-Transfer-Encoding: base64\r\nContent-Disposition: attachment; filename=\"capture.png\"\r\n\r\n"
        ));
        eml.push_str(&base64_encode(&png));
        eml.push_str(&format!("\r\n--{boundary}--\r\n"));
        let path = std::env::temp_dir().join("snagcraft_email.eml");
        if std::fs::write(&path, eml).is_err() {
            self.status = "Could not write the email file.".into();
            return;
        }
        open_path_with_shell(&path);
        self.status = "Email draft opened in your mail app.".into();
    }

    fn share_link(&mut self) {
        if self.doc.is_empty() {
            self.status = "Nothing to share yet.".into();
            return;
        }
        let flat = self.doc.flatten();
        let mut png = Vec::new();
        if flat
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .is_err()
        {
            self.status = "Could not encode the image for sharing.".into();
            return;
        }
        let title = self.pages[self.active_page].title.clone();
        if let Some(old) = &mut self.share_server {
            old.stop();
        }
        match crate::share::ShareServer::start(png, &title) {
            Ok(server) => {
                let url = server.url.clone();
                self.share_server = Some(server);
                if let Ok(mut cb) = arboard::Clipboard::new() {
                    let _ = cb.set_text(url.clone());
                }
                self.status = format!("Share link copied: {url} (serves while SnagCraft is open)");
            }
            Err(e) => self.status = e,
        }
    }

    fn publish_github(&mut self) {
        if self.doc.is_empty() {
            self.status = "Nothing to publish yet.".into();
            return;
        }
        let flat = self.doc.flatten();
        let mut png = Vec::new();
        if flat
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .is_err()
        {
            self.status = "Could not encode the image for publishing.".into();
            return;
        }
        let title = self.pages[self.active_page].title.clone();
        let stem: String = title
            .chars()
            .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
            .collect::<String>()
            .trim_matches('_')
            .to_string();
        let stem = if stem.is_empty() { "capture".to_string() } else { stem };
        let path_in_repo = format!(
            "images/{stem}-{}.png",
            crate::library::now_unix()
        );
        match crate::github::publish_image(
            &self.publish_repo.clone(),
            &self.publish_branch.clone(),
            &path_in_repo,
            &png,
            &format!("Share {title} via SnagCraft"),
        ) {
            Ok(url) => {
                if let Ok(mut cb) = arboard::Clipboard::new() {
                    let _ = cb.set_text(url.clone());
                }
                self.status = format!("Published — link copied: {url}");
            }
            Err(e) => self.status = e,
        }
    }

    fn transcribe_cloud_audio(&mut self) {
        let Some(wav) = self.last_audio_wav.clone() else {
            self.status = "No recorded audio yet — record with the microphone first.".into();
            return;
        };
        let Some(s) = self.ai_settings() else {
            self.status =
                "No cloud AI provider configured. Open Preferences, pick a provider and save a key."
                    .into();
            return;
        };
        match crate::ai::transcribe_cloud(&s, &wav) {
            Ok(srt) => {
                let out = wav.with_extension("srt");
                match std::fs::write(&out, srt) {
                    Ok(_) => self.status = format!("Cloud captions written to {}", out.display()),
                    Err(e) => self.status = format!("Could not write captions: {e}"),
                }
            }
            Err(e) => self.status = e,
        }
    }

    fn transcribe_last_audio(&mut self) {
        let Some(wav) = self.last_audio_wav.clone() else {
            self.status = "No recorded audio yet — record with the microphone first.".into();
            return;
        };
        match crate::ai::transcribe(&wav) {
            Ok(srt) => self.status = format!("Captions written to {}", srt.display()),
            Err(e) => self.status = e,
        }
    }

    fn chapters_from_pages(&mut self) {
        let mut pages: Vec<(String, String)> = Vec::new();
        for i in 0..self.pages.len() {
            let (title, flat) = if i == self.active_page {
                if self.doc.is_empty() {
                    continue;
                }
                (self.pages[i].title.clone(), self.doc.flatten())
            } else if let Some(d) = &self.pages[i].doc {
                (self.pages[i].title.clone(), d.flatten())
            } else {
                continue;
            };
            let text = crate::ocr::recognize(&flat).unwrap_or_default();
            pages.push((title, text));
        }
        if pages.is_empty() {
            self.status = "No pages to make chapters from.".into();
            return;
        }
        let mut titles = crate::ai::chapter_titles(&pages);
        let mut polished = false;
        if let Some(s) = self.ai_settings()
            && let Ok(p) = crate::ai::polish_titles_with(&s, &titles)
        {
            titles = p;
            polished = true;
        }
        let mut content = String::from("Chapters\n\n");
        for (i, t) in titles.iter().enumerate() {
            content.push_str(&format!("{}. {}\n", i + 1, t));
        }
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Text chapters", &["txt"])
            .set_file_name("chapters.txt")
            .save_file()
        else {
            return;
        };
        match std::fs::write(&path, content) {
            Ok(_) => {
                self.status = format!(
                    "Chapters saved to {}{}.",
                    path.display(),
                    if polished { " (titles polished by your local Ollama model)" } else { "" }
                )
            }
            Err(e) => self.status = format!("Could not write chapters: {e}"),
        }
    }

    // ------------------------------------------------------------ library

    fn save_to_library(&mut self) {
        if self.doc.is_empty() {
            self.status = "Nothing to save yet.".into();
            return;
        }
        let dir = crate::library::library_dir();
        if let Err(e) = std::fs::create_dir_all(&dir) {
            self.status = format!("Could not create the library folder: {e}");
            return;
        }
        let title = self.pages[self.active_page].title.clone();
        let stem: String = title
            .chars()
            .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
            .collect::<String>()
            .trim_matches('_')
            .to_string();
        let stem = if stem.is_empty() { "capture".to_string() } else { stem };
        let mut name = format!("{stem}.png");
        let mut n = 2;
        while dir.join(&name).exists() {
            name = format!("{stem}_{n}.png");
            n += 1;
        }
        let flat = self.doc.flatten();
        let (w, h) = (flat.width(), flat.height());
        match flat.save(dir.join(&name)) {
            Ok(_) => {
                self.library.entries.push(crate::library::Entry {
                    file: name,
                    title,
                    tags: Vec::new(),
                    created: crate::library::now_unix(),
                    kind: "image".into(),
                    width: w,
                    height: h,
                });
                crate::library::save(&self.library);
                self.lib_thumbs.clear();
                self.status = "Saved to library.".into();
            }
            Err(e) => self.status = format!("Library save failed: {e}"),
        }
    }

    fn import_to_library(&mut self) {
        let Some(paths) = rfd::FileDialog::new()
            .add_filter("Images & projects", &["png", "jpg", "jpeg", "bmp", "gif", "webp", "snagx", "scraft"])
            .pick_files()
        else {
            return;
        };
        let mut added = 0usize;
        for src in &paths {
            let ext = src
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase())
                .unwrap_or_default();
            let (kind, dims) = if ext == "snagx" || ext == "scraft" {
                let d = crate::snagx::load_snagx(src)
                    .map(|l| (l.image.width(), l.image.height()))
                    .unwrap_or((0, 0));
                ("snagx", d)
            } else if ext == "gif" {
                ("gif", image::image_dimensions(src).unwrap_or((0, 0)))
            } else {
                ("image", image::image_dimensions(src).unwrap_or((0, 0)))
            };
            if let Ok(name) = crate::library::import_file(src) {
                let title = src
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "capture".into());
                self.library.entries.push(crate::library::Entry {
                    file: name,
                    title,
                    tags: Vec::new(),
                    created: crate::library::now_unix(),
                    kind: kind.into(),
                    width: dims.0,
                    height: dims.1,
                });
                added += 1;
            }
        }
        crate::library::save(&self.library);
        self.lib_thumbs.clear();
        self.status = format!("Imported {added} item(s) into the library.");
    }

    fn lib_thumb(&mut self, ui: &Ui, entry: &crate::library::Entry) -> Option<TextureHandle> {
        if let Some(tex) = self.lib_thumbs.get(&entry.file) {
            return Some(tex.clone());
        }
        let path = crate::library::library_dir().join(&entry.file);
        let img = if entry.kind == "snagx" {
            crate::snagx::load_snagx(&path).ok().map(|l| l.image)
        } else {
            image::open(&path).ok().map(|d| d.to_rgba8())
        }?;
        let (w, h) = (img.width(), img.height());
        let thumb = if w > 180 {
            let nh = ((h as u64 * 180) / w as u64).max(1) as u32;
            image::imageops::resize(&img, 180, nh, image::imageops::FilterType::Triangle)
        } else {
            img
        };
        let tex = ui.ctx().load_texture(
            format!("lib-{}", entry.file),
            capture::color_image(&thumb),
            TextureOptions::LINEAR,
        );
        self.lib_thumbs.insert(entry.file.clone(), tex.clone());
        Some(tex)
    }

    fn library_window(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        // Filter + sort.
        let query = self.lib_search.trim().to_lowercase();
        let mut indices: Vec<usize> = self
            .library
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                let kind_ok = match self.lib_kind.as_str() {
                    "image" => e.kind == "image",
                    "gif" => e.kind == "gif",
                    "snagx" => e.kind == "snagx",
                    _ => true,
                };
                kind_ok
                    && (query.is_empty()
                        || e.title.to_lowercase().contains(&query)
                        || e.tags.iter().any(|t| t.to_lowercase().contains(&query)))
            })
            .map(|(i, _)| i)
            .collect();
        match self.lib_sort.as_str() {
            "oldest" => indices.sort_by_key(|&i| self.library.entries[i].created),
            "name" => indices.sort_by(|&a, &b| {
                self.library.entries[a]
                    .title
                    .to_lowercase()
                    .cmp(&self.library.entries[b].title.to_lowercase())
            }),
            "size" => indices.sort_by_key(|&i| {
                std::cmp::Reverse(
                    self.library.entries[i].width as u64 * self.library.entries[i].height as u64,
                )
            }),
            _ => indices.sort_by_key(|&i| std::cmp::Reverse(self.library.entries[i].created)),
        }

        let mut open_idx: Option<usize> = None;
        let mut delete_idx: Option<usize> = None;
        let mut import = false;
        let mut refresh = false;
        let mut save_current = false;
        let mut close_lib = false;
        let mut window_open = self.show_library;

        egui::Window::new("Library")
            .collapsible(false)
            .resizable(true)
            .default_width(820.0)
            .default_height(540.0)
            .open(&mut window_open)
            .show(&ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Search");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.lib_search)
                            .desired_width(170.0)
                            .hint_text("title or tag"),
                    );
                    egui::ComboBox::from_id_salt("lib-kind")
                        .selected_text(match self.lib_kind.as_str() {
                            "image" => "Images",
                            "gif" => "GIFs",
                            "snagx" => "Projects",
                            _ => "All",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.lib_kind, "all".into(), "All");
                            ui.selectable_value(&mut self.lib_kind, "image".into(), "Images");
                            ui.selectable_value(&mut self.lib_kind, "gif".into(), "GIFs");
                            ui.selectable_value(&mut self.lib_kind, "snagx".into(), "Projects");
                        });
                    egui::ComboBox::from_id_salt("lib-sort")
                        .selected_text(match self.lib_sort.as_str() {
                            "oldest" => "Oldest",
                            "name" => "Name",
                            "size" => "Largest",
                            _ => "Newest",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.lib_sort, "newest".into(), "Newest");
                            ui.selectable_value(&mut self.lib_sort, "oldest".into(), "Oldest");
                            ui.selectable_value(&mut self.lib_sort, "name".into(), "Name");
                            ui.selectable_value(&mut self.lib_sort, "size".into(), "Largest");
                        });
                    if ui.button("Import…").clicked() {
                        import = true;
                    }
                    if ui.button("Refresh").clicked() {
                        refresh = true;
                    }
                    if ui.button("Save current page").clicked() {
                        save_current = true;
                    }
                });
                ui.separator();

                ui.horizontal(|ui| {
                    // Grid
                    egui::ScrollArea::vertical()
                        .id_salt("lib-grid-scroll")
                        .max_width(580.0)
                        .show(ui, |ui| {
                            if indices.is_empty() {
                                ui.label("Nothing here yet. Import files or save the current page.");
                            }
                            for chunk in indices.chunks(3) {
                                ui.horizontal(|ui| {
                                    for &idx in chunk {
                                        let entry = self.library.entries[idx].clone();
                                        let selected = self.lib_selected == Some(idx);
                                        ui.vertical(|ui| {
                                            ui.set_width(178.0);
                                            let thumb = self.lib_thumb(ui, &entry);
                                            let (rect, resp) = ui.allocate_exact_size(
                                                Vec2::new(168.0, 104.0),
                                                Sense::click(),
                                            );
                                            let painter = ui.painter().clone();
                                            painter.rect_filled(
                                                rect,
                                                CornerRadius::same(5),
                                                if selected { self.palette.accent_soft } else { self.palette.panel },
                                            );
                                            if selected {
                                                painter.rect_stroke(
                                                    rect,
                                                    CornerRadius::same(5),
                                                    Stroke::new(1.5, ACCENT),
                                                    StrokeKind::Inside,
                                                );
                                            }
                                            if let Some(tex) = thumb {
                                                let ts = tex.resolution_vec2();
                                                let scale = (160.0 / ts.x)
                                                    .min(96.0 / ts.y)
                                                    .min(1.0);
                                                let draw_rect = Rect::from_center_size(
                                                    rect.center(),
                                                    ts * scale,
                                                );
                                                painter.image(
                                                    tex.id(),
                                                    draw_rect,
                                                    Rect::from_min_max(
                                                        Pos2::ZERO,
                                                        Pos2::new(1.0, 1.0),
                                                    ),
                                                    Color32::WHITE,
                                                );
                                            } else {
                                                painter.text(
                                                    rect.center(),
                                                    Align2::CENTER_CENTER,
                                                    entry.kind.as_str(),
                                                    FontId::proportional(12.0),
                                                    self.palette.subtle,
                                                );
                                            }
                                            if resp.clicked() {
                                                self.lib_selected = Some(idx);
                                                self.lib_tags_edit =
                                                    entry.tags.join(", ");
                                                self.lib_confirm_delete = false;
                                            }
                                            if resp.double_clicked() {
                                                open_idx = Some(idx);
                                            }
                                            ui.label(
                                                RichText::new(&entry.title)
                                                    .size(12.0)
                                                    .color(self.palette.text),
                                            );
                                            if !entry.tags.is_empty() {
                                                ui.label(
                                                    RichText::new(entry.tags.join(" · "))
                                                        .size(11.0)
                                                        .color(self.palette.subtle),
                                                );
                                            }
                                        });
                                    }
                                });
                            }
                        });

                    ui.separator();

                    // Detail pane
                    ui.vertical(|ui| {
                        ui.set_width(200.0);
                        if let Some(idx) = self.lib_selected
                            && let Some(entry) = self.library.entries.get(idx).cloned()
                        {
                            ui.label(RichText::new(&entry.title).strong().color(self.palette.text));
                            ui.label(
                                RichText::new(format!(
                                    "{} · {}×{} · {}",
                                    entry.kind,
                                    entry.width,
                                    entry.height,
                                    format_unix(entry.created)
                                ))
                                .size(12.0)
                                .color(self.palette.subtle),
                            );
                            ui.label(RichText::new("Tags (comma separated)").size(12.0).color(self.palette.subtle));
                            let changed = ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.lib_tags_edit)
                                        .desired_width(190.0)
                                        .hint_text("sales, how-to"),
                                )
                                .changed();
                            if changed {
                                let tags: Vec<String> = self
                                    .lib_tags_edit
                                    .split(',')
                                    .map(|s| s.trim().to_string())
                                    .filter(|s| !s.is_empty())
                                    .collect();
                                if let Some(e) = self.library.entries.get_mut(idx) {
                                    e.tags = tags;
                                }
                                crate::library::save(&self.library);
                            }
                            ui.add_space(6.0);
                            if ui.button("Open").clicked() {
                                open_idx = Some(idx);
                            }
                            if self.lib_confirm_delete {
                                ui.label("Delete this file?");
                                if ui.button("Yes, delete").clicked() {
                                    delete_idx = Some(idx);
                                }
                                if ui.button("Keep").clicked() {
                                    self.lib_confirm_delete = false;
                                }
                            } else if ui.button("Delete…").clicked() {
                                self.lib_confirm_delete = true;
                            }
                        } else {
                            ui.label("Select an item.");
                        }
                        ui.separator();
                        if ui.button("Close library").clicked() {
                            close_lib = true;
                        }
                    });
                });
            });

        if import {
            self.import_to_library();
        }
        if refresh {
            self.library = crate::library::load();
            self.lib_thumbs.clear();
            self.lib_selected = None;
        }
        if save_current {
            self.save_to_library();
        }
        if let Some(idx) = delete_idx {
            if let Some(entry) = self.library.entries.get(idx).cloned() {
                let _ = std::fs::remove_file(crate::library::library_dir().join(&entry.file));
                self.lib_thumbs.remove(&entry.file);
            }
            if idx < self.library.entries.len() {
                self.library.entries.remove(idx);
                crate::library::save(&self.library);
            }
            self.lib_selected = None;
            self.lib_confirm_delete = false;
            self.status = "Deleted from library.".into();
        }
        if let Some(idx) = open_idx
            && let Some(entry) = self.library.entries.get(idx).cloned()
        {
            let path = crate::library::library_dir().join(&entry.file);
            self.open_path(path);
            self.show_library = false;
        }
        if close_lib || !window_open {
            self.show_library = false;
        }
    }

    fn save_project(&mut self, save_as: bool) {        if self.doc.is_empty() {
            self.status = "Nothing to save yet.".into();
            return;
        }
        let title = self.pages[self.active_page].title.clone();
        let path = if save_as { None } else { self.project_path.clone() }.or_else(|| {
            rfd::FileDialog::new()
                .add_filter("Snagit project", &["snagx"])
                .set_file_name(format!("{title}.snagx"))
                .save_file()
        });
        if let Some(path) = path {
            match crate::snagx::save_snagx(&path, &self.doc, &title) {
                Ok(_) => {
                    self.project_path = Some(path.clone());
                    self.doc.mark_saved();
                    self.status = format!("Project saved to {}", path.display());
                }
                Err(e) => self.status = format!("Save failed: {e}"),
            }
        }
    }

    fn copy_image(&mut self) {
        if self.doc.is_empty() {
            self.status = "Nothing to copy yet.".into();
            return;
        }
        let flat = self.doc.flatten();
        let (w, h) = flat.dimensions();
        let hash = clip_hash(&flat);
        match arboard::Clipboard::new() {
            Ok(mut cb) => {
                let data = arboard::ImageData {
                    width: w as usize,
                    height: h as usize,
                    bytes: std::borrow::Cow::Owned(flat.into_raw()),
                };
                match cb.set_image(data) {
                    Ok(_) => {
                        // Our own copy is not a "system screenshot" to prompt about.
                        self.clip_last = Some(hash);
                        self.status = "Copied to clipboard.".into();
                    }
                    Err(e) => self.status = format!("Copy failed: {e}"),
                }
            }
            Err(e) => self.status = format!("Clipboard unavailable: {e}"),
        }
    }

    fn paste_image(&mut self) {
        match arboard::Clipboard::new().and_then(|mut cb| cb.get_image()) {
            Ok(img) => {
                if let Some(rgba) =
                    RgbaImage::from_raw(img.width as u32, img.height as u32, img.bytes.into_owned())
                {
                    // The pasted image is already handled; don't prompt for it too.
                    let hash = clip_hash(&rgba);
                    self.clip_last = Some(hash);
                    self.clip_queue.retain(|q| clip_hash(q) != hash);
                    self.push_page(Document::new(rgba), "Pasted image");
                    self.status = format!("Pasted {} × {} px.", img.width, img.height);
                }
            }
            Err(e) => self.status = format!("Nothing to paste: {e}"),
        }
    }

    fn start_capture(&mut self, ctx: &egui::Context) {
        self.start_capture_opts(ctx, None, None);
    }

    fn start_capture_opts(
        &mut self,
        ctx: &egui::Context,
        preset: Option<CapturePreset>,
        exact: Option<(u32, u32)>,
    ) {
        if self.capture.is_some() || self.pending_capture.is_some() {
            return;
        }
        let (restore, monitor_center) = ctx.input(|i| {
            (
                i.viewport().outer_rect.map(|r| r.min),
                i.viewport().outer_rect.map(|r| r.center()),
            )
        });
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(Pos2::new(
            -30000.0, -30000.0,
        )));
        let delay = Duration::from_secs(self.capture_delay.min(30) as u64)
            + Duration::from_millis(200);
        self.pending_capture = Some(PendingCapture {
            resume_at: Instant::now() + delay,
            restore,
            monitor_center,
            cursor: self.capture_cursor,
            cursor_size: self.cursor_size,
            preset,
            exact,
        });
        self.status = if self.capture_delay > 0 {
            format!("Capturing in {} s…", self.capture_delay)
        } else {
            "Capturing the screen…".into()
        };
        ctx.request_repaint();
    }

    /// Start a scrolling capture: keeps the window hidden and grabs scrolling
    /// steps of the fixed area until the user presses Enter or Esc.
    fn start_scrolling_capture(&mut self, ctx: &egui::Context) {
        if self.capture.is_some() || self.pending_capture.is_some() || self.scrolling.is_some() {
            return;
        }
        let (restore, monitor_center) = ctx.input(|i| {
            (
                i.viewport().outer_rect.map(|r| r.min),
                i.viewport().outer_rect.map(|r| r.center()),
            )
        });
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(Pos2::new(
            -30000.0, -30000.0,
        )));
        let delay = Duration::from_secs(self.capture_delay.min(30) as u64)
            + Duration::from_millis(200);
        self.scrolling = Some(Scrolling {
            resume_at: Instant::now() + delay,
            restore,
            monitor_center,
            cursor: self.capture_cursor,
            cursor_size: self.cursor_size,
            screen: None,
            texture: None,
            drag_start: None,
            drag_end: None,
            area: None,
            base: None,
            last: None,
            stalled: 0,
        });
        self.status = "Scrolling capture starting…".into();
        ctx.request_repaint();
    }

    /// Keep grabbing shifted frames of the fixed area and stitch them together.
    fn scrolling_tick(&mut self, ctx: &egui::Context) {
        // Phase 1: pick the area on the frozen screen.
        let area_chosen = self
            .scrolling
            .as_ref()
            .is_some_and(|s| s.area.is_some());
        if !area_chosen {
            let Some(sc) = &mut self.scrolling else { return };
            if sc.screen.is_some() {
                return;
            }
            if Instant::now() < sc.resume_at {
                ctx.request_repaint_after(Duration::from_millis(50));
                return;
            }
            let monitor_center = sc.monitor_center;
            let scale = ctx.pixels_per_point();
            match capture::grab_monitor(monitor_center, scale) {
                Ok(screen) => {
                    let texture = capture::load_capture_texture(ctx, &screen);
                    let sc = self.scrolling.as_mut().unwrap();
                    sc.texture = Some(texture);
                    sc.screen = Some(screen);
                    self.status = "Scrolling capture: drag to choose the area, then scroll the content underneath. Enter finishes, Esc cancels.".into();
                }
                Err(e) => {
                    self.status = e;
                    self.scrolling = None;
                }
            }
            return;
        }

        // Phase 2: window hidden, area fixed on screen. Grab and stitch.
        let (area, monitor_center) = {
            let sc = self.scrolling.as_ref().unwrap();
            (sc.area.unwrap(), sc.monitor_center)
        };
        let scale = ctx.pixels_per_point();
        match capture::grab_region(area, monitor_center, scale) {
            Ok(frame) => {
                let sc = self.scrolling.as_mut().unwrap();
                if sc.base.is_none() {
                    sc.base = Some(frame.clone());
                    sc.last = Some(frame);
                    self.status =
                        "Base frame captured — now scroll the content under the area…".into();
                    return;
                }
                let prev = sc.base.clone().unwrap();
                let overlap = capture::find_overlap(&prev, &frame).0;
                match capture::stitch(&prev, &frame, overlap) {
                    Some(stitched) => {
                        let grew = stitched.height() > prev.height();
                        sc.base = Some(stitched);
                        sc.last = Some(frame);
                        sc.stalled = if grew { 0 } else { sc.stalled + 1 };
                        let h = sc.base.as_ref().unwrap().height();
                        self.status = format!(
                            "Scrolling capture… {h} px tall{}",
                            if sc.stalled >= 3 { " (no new content)" } else { "" }
                        );
                    }
                    None => {
                        self.status =
                            "Scrolling capture stopped: the area changed size.".into();
                        self.finish_scrolling(ctx);
                        return;
                    }
                }
            }
            Err(e) => {
                self.status = format!("Scrolling capture stopped: {e}");
                self.finish_scrolling(ctx);
                return;
            }
        }
        ctx.request_repaint_after(Duration::from_millis(160));
    }

    fn finish_scrolling(&mut self, ctx: &egui::Context) {
        let Some(mut sc) = self.scrolling.take() else { return };
        if let Some(mut base) = sc.base.take() {
            let (w0, h0) = (base.width(), base.height());
            if sc.cursor == capture::CursorShape::Arrow {
                capture::draw_cursor(
                    &mut base,
                    Pos2::new(w0 as f32 / 2.0, h0 as f32 / 2.0),
                    sc.cursor_size,
                );
            }
            let (w, h) = (w0, h0);
            self.push_page(Document::new(base), format!("Scrolling {w}×{h}"));
            self.status = format!("Scrolling capture finished: {w} × {h} px.");
        } else {
            self.status = "Scrolling capture cancelled.".into();
        }
        if let Some(pos) = sc.restore {
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
        }
        ctx.request_repaint();
    }

    fn pending_tick(&mut self, ctx: &egui::Context) {
        let Some(due) = self.pending_capture.as_ref().map(|p| p.resume_at) else {
            return;
        };
        let now = Instant::now();
        if now < due {
            ctx.request_repaint_after(due - now);
            return;
        }
        let pending = self.pending_capture.take().unwrap();
        let scale = ctx.pixels_per_point();
        let result = capture::grab_monitor(pending.monitor_center, scale);
        if let Some(pos) = pending.restore {
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
        }
        match result {
            Ok(mut screen) => {
                // Immediate capture for presets / exact sizes (no region picking).
                let fixed = pending
                    .exact
                    .or_else(|| pending.preset.as_ref().map(|p| (p.width, p.height)));
                if let Some((fw, fh)) = fixed {
                    let (sw, sh) = (screen.width(), screen.height());
                    let fw = fw.min(sw);
                    let fh = fh.min(sh);
                    let x = (sw - fw) / 2;
                    let y = (sh - fh) / 2;
                    let mut cropped = image::imageops::crop_imm(&screen, x, y, fw, fh).to_image();
                    if pending.cursor == capture::CursorShape::Arrow {
                        capture::draw_cursor(
                            &mut cropped,
                            Pos2::new(fw as f32 / 2.0, fh as f32 / 2.0),
                            pending.cursor_size,
                        );
                    }
                    let label = pending
                        .preset
                        .as_ref()
                        .map(|p| p.name.clone())
                        .unwrap_or_else(|| format!("{fw}×{fh}"));
                    self.push_page(Document::new(cropped), format!("Capture {label}"));
                    self.status = format!("Captured {fw} × {fh} px ({label}).");
                    ctx.request_repaint();
                    return;
                }
                let texture = capture::load_capture_texture(ctx, &screen);
                self.capture = Some(CaptureState {
                    screen: {
                        let _ = &mut screen;
                        screen
                    },
                    texture,
                    drag_start: None,
                    drag_end: None,
                    cursor: pending.cursor,
                    cursor_size: pending.cursor_size,
                    extras: Vec::new(),
                    last_extra: None,
                });
                self.status = "Drag to select a region, then press Enter.".into();
            }
            Err(e) => self.status = e,
        }
        ctx.request_repaint();
    }

    fn apply_capture(&mut self, full: bool, ctx: &egui::Context) {
        let Some(mut cap) = self.capture.take() else {
            return;
        };
        let screen_rect = cap.bounds();
        let rect = if full {
            screen_rect
        } else {
            match cap.selection() {
                Some(r) => r,
                None => {
                    self.capture = Some(cap);
                    self.status = "Drag a region on the screenshot first.".into();
                    return;
                }
            }
        };
        let rect = rect.intersect(screen_rect);

        if self.record_after_pick {
            self.record_after_pick = false;
            let ppp = ctx.pixels_per_point().max(0.01);
            let logical = Rect::from_min_max(rect.min / ppp, rect.max / ppp);
            self.begin_recording(logical, ctx);
            return;
        }
        let (x, y, w, h) = (
            rect.min.x.round() as u32,
            rect.min.y.round() as u32,
            rect.width().max(1.0) as u32,
            rect.height().max(1.0) as u32,
        );
        let w = w.min(cap.screen.width().saturating_sub(x)).max(1);
        let h = h.min(cap.screen.height().saturating_sub(y)).max(1);
        let mut cropped = image::imageops::crop_imm(&cap.screen, x, y, w, h).to_image();

        if cap.cursor == capture::CursorShape::Arrow {
            // Draw the cursor at the centre of the selection (the frozen shot
            // has no live pointer; centre is a sensible, editable default).
            capture::draw_cursor(
                &mut cropped,
                Pos2::new(w as f32 / 2.0, h as f32 / 2.0),
                cap.cursor_size,
            );
        }

        self.push_page(Document::new(cropped), format!("Capture {w}×{h}"));

        // Multiple areas: every extra region becomes its own page.
        let extras = std::mem::take(&mut cap.extras);
        for er in extras {
            let er = er.intersect(screen_rect);
            if er.width() < 4.0 || er.height() < 4.0 {
                continue;
            }
            let (ex, ey, ew, eh) = (
                er.min.x.round() as u32,
                er.min.y.round() as u32,
                er.width().max(1.0) as u32,
                er.height().max(1.0) as u32,
            );
            let ew = ew.min(cap.screen.width().saturating_sub(ex));
            let eh = eh.min(cap.screen.height().saturating_sub(ey));
            if ew == 0 || eh == 0 {
                continue;
            }
            let mut extra_img = image::imageops::crop_imm(&cap.screen, ex, ey, ew, eh).to_image();
            if cap.cursor == capture::CursorShape::Arrow {
                capture::draw_cursor(
                    &mut extra_img,
                    Pos2::new(ew as f32 / 2.0, eh as f32 / 2.0),
                    cap.cursor_size,
                );
            }
            self.push_page(Document::new(extra_img), format!("Capture {ew}×{eh}"));
        }
        self.status = format!("Captured {w} × {h} px.");
    }

    /// Interval / time-lapse: grab the same area every N seconds as new pages.
    fn interval_tick(&mut self, ctx: &egui::Context) {
        if !self.interval_active {
            return;
        }
        let due = self
            .next_shot
            .is_some_and(|t| Instant::now() >= t);
        if !due {
            if let Some(t) = self.next_shot {
                ctx.request_repaint_after(t.saturating_duration_since(Instant::now()));
            }
            return;
        }
        match capture::grab_monitor(None, ctx.pixels_per_point()) {
            Ok(screen) => {
                let (w, h) = (screen.width(), screen.height());
                let mut img = screen;
                if self.capture_cursor == capture::CursorShape::Arrow {
                    capture::draw_cursor(
                        &mut img,
                        Pos2::new(w as f32 / 2.0, h as f32 / 2.0),
                        self.cursor_size,
                    );
                }
                self.push_page(Document::new(img), format!("Interval {w}×{h}"));
                self.status = "Interval capture taken.".into();
            }
            Err(e) => self.status = format!("Interval capture failed: {e}"),
        }
        self.next_shot = Some(
            Instant::now() + Duration::from_secs(self.interval_secs.max(1) as u64),
        );
        ctx.request_repaint();
    }

    fn save_ai_config(&self) {
        let mut config = crate::config::load();
        config.ai = crate::config::AiConfig {
            provider: self.ai_provider.clone(),
            model: self.ai_model.clone(),
            endpoint: self.ai_endpoint.clone(),
        };
        crate::config::save(&config);
    }

    fn ai_keyring_entry(&self) -> Option<keyring::Entry> {
        keyring::Entry::new("snagcraft", &format!("ai:{}", self.ai_provider)).ok()
    }

    fn ai_key_saved(&self) -> bool {
        self.ai_keyring_entry()
            .and_then(|e| e.get_password().ok())
            .is_some_and(|k| !k.is_empty())
    }

    fn ai_settings(&self) -> Option<crate::ai::AiSettings> {
        // Ollama works keyless locally, but may carry a key (Ollama Cloud /
        // proxied instances) — always try the keychain for every provider.
        let api_key = self
            .ai_keyring_entry()
            .and_then(|e| e.get_password().ok())
            .filter(|k| !k.is_empty());
        if !crate::ai::is_local_provider(&self.ai_provider) && api_key.is_none() {
            return None;
        }
        Some(crate::ai::AiSettings {
            provider: self.ai_provider.clone(),
            model: self.ai_model.clone(),
            endpoint: self.ai_endpoint.clone(),
            api_key,
        })
    }

    fn settings_window(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let mut window_open = self.show_settings;
        let mut do_test = false;
        let mut restart_now = false;
        let has_unsaved_pages = (0..self.pages.len()).any(|i| self.page_has_unsaved(i));
        let update_ready = self.update_ready_exe.is_some();
        let providers: [(&str, &str); 11] = [
            ("ollama", "Ollama (local)"),
            ("lmstudio", "LM Studio (local)"),
            ("llamacpp", "llama.cpp server (local)"),
            ("localai", "LocalAI (local)"),
            ("vllm", "vLLM (local)"),
            ("openai", "OpenAI"),
            ("anthropic", "Anthropic"),
            ("gemini", "Google Gemini"),
            ("openrouter", "OpenRouter"),
            ("abacus", "Abacus AI RouteLLM"),
            ("custom", "Custom (OpenAI-compatible)"),
        ];
        egui::Window::new("Preferences")
            .collapsible(false)
            .resizable(false)
            .default_width(460.0)
            .open(&mut window_open)
            .show(&ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.prefs_tab, 0, "General");
                    ui.selectable_value(&mut self.prefs_tab, 1, "AI provider");
                    ui.selectable_value(&mut self.prefs_tab, 2, "Updates");
                });
                ui.separator();

                if self.prefs_tab == 0 {
                    ui.label(RichText::new("Appearance").strong().color(self.palette.text));
                    let mut chosen: Option<&str> = None;
                    ui.horizontal(|ui| {
                        if ui.selectable_label(self.theme_mode == "dark", "Dark").clicked() {
                            chosen = Some("dark");
                        }
                        if ui.selectable_label(self.theme_mode == "light", "Light").clicked() {
                            chosen = Some("light");
                        }
                        if ui.selectable_label(self.theme_mode == "system", "Follow system").clicked() {
                            chosen = Some("system");
                        }
                    });
                    if let Some(mode) = chosen {
                        let ctx = ui.ctx().clone();
                        self.set_theme_mode(mode, &ctx);
                    }
                    ui.add_space(8.0);
                    ui.label(RichText::new("Canvas background").strong().color(self.palette.text));
                    let mut theme_changed = false;
                    ui.horizontal(|ui| {
                        theme_changed |= ui
                            .radio_value(&mut self.canvas_theme, "dark".to_string(), "Dark")
                            .changed();
                        theme_changed |= ui
                            .radio_value(&mut self.canvas_theme, "light".to_string(), "Light")
                            .changed();
                        theme_changed |= ui
                            .radio_value(&mut self.canvas_theme, "checker".to_string(), "Checker")
                            .changed();
                    });
                    if theme_changed {
                        self.save_config();
                    }
                    ui.add_space(8.0);
                    ui.label(RichText::new("System screenshots").strong().color(self.palette.text));
                    ui.label(
                        RichText::new(
                            "When a screenshot from a system tool (Snipping Tool, Snip & Sketch, macOS screenshot) is copied to the clipboard:",
                        )
                        .size(12.0)
                        .color(self.palette.subtle),
                    );
                    let mut clip_changed = false;
                    clip_changed |= ui
                        .radio_value(&mut self.clip_action, "ask".to_string(), "Ask me each time")
                        .changed();
                    clip_changed |= ui
                        .radio_value(&mut self.clip_action, "open".to_string(), "Always open in SnagCraft")
                        .changed();
                    clip_changed |= ui
                        .radio_value(&mut self.clip_action, "ignore".to_string(), "Ignore them")
                        .changed();
                    if clip_changed {
                        self.save_config();
                    }
                }

                if self.prefs_tab == 2 {
                    ui.label(RichText::new("Updates").strong().color(self.palette.text));
                    ui.label(format!("SnagCraft {}", env!("CARGO_PKG_VERSION")));
                    if ui
                        .add_enabled(
                            self.update_job.is_none(),
                            egui::Button::new("Check for updates (GitHub)"),
                        )
                        .clicked()
                    {
                        self.start_update();
                    }
                    if let Some(job) = &self.update_job {
                        let state = job.lock().map(|s| s.clone()).unwrap_or_default();
                        match state.phase {
                            UpdatePhase::Checking => {
                                ui.label("Checking for updates…");
                            }
                            UpdatePhase::Downloading => {
                                ui.label(format!("Downloading SnagCraft {}…", state.version));
                                let fraction = if state.total > 0 {
                                    state.downloaded as f32 / state.total as f32
                                } else {
                                    0.0
                                };
                                ui.add(egui::ProgressBar::new(fraction).show_percentage());
                            }
                            UpdatePhase::Installing => {
                                ui.label("Installing the update…");
                            }
                            _ => {}
                        }
                    }
                    if update_ready {
                        ui.label(
                            RichText::new("Restart SnagCraft to use the new version.")
                                .size(12.0)
                                .color(self.palette.subtle),
                        );
                        if ui.button("Restart now").clicked() {
                            restart_now = true;
                        }
                        if has_unsaved_pages {
                            ui.label(
                                RichText::new("Unsaved pages will be lost - save them first.")
                                    .size(12.0)
                                    .color(Color32::from_rgb(230, 160, 80)),
                            );
                        }
                    }
                    if !self.update_status.is_empty() {
                        ui.label(RichText::new(&self.update_status).size(12.0).color(self.palette.subtle));
                    }
                }

                if self.prefs_tab == 1 {
                ui.label(RichText::new("AI provider (bring your own key)").strong().color(self.palette.text));
                ui.label(
                    RichText::new("Used for chapter polishing and cloud transcription. Keys are stored in your OS keychain, never in the config file.")
                        .size(12.0)
                        .color(self.palette.subtle),
                );
                ui.add_space(4.0);

                let current = self.ai_provider.clone();
                let current_label = providers
                    .iter()
                    .find(|(id, _)| *id == current)
                    .map(|(_, label)| *label)
                    .unwrap_or("Custom");
                let mut chosen: Option<String> = None;
                egui::ComboBox::from_id_salt("ai-provider")
                    .selected_text(current_label)
                    .show_ui(ui, |ui| {
                        for (id, label) in providers {
                            if ui.selectable_value(&mut self.ai_provider.clone(), id.to_string(), label).clicked() {
                                chosen = Some(id.to_string());
                            }
                        }
                    });
                if let Some(id) = chosen {
                    self.ai_provider = id.clone();
                    if self.ai_model.is_empty() {
                        self.ai_model = crate::ai::default_model(&id).to_string();
                    }
                    self.save_ai_config();
                }

                if crate::ai::is_local_provider(&self.ai_provider) || self.ai_provider == "abacus" {
                    ui.horizontal(|ui| {
                        ui.label("Endpoint");
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut self.ai_endpoint)
                                    .desired_width(280.0)
                                    .hint_text(crate::ai::default_endpoint(&self.ai_provider)),
                            )
                            .changed()
                        {
                            self.save_ai_config();
                        }
                    });
                    ui.label(
                        RichText::new("Leave empty for the default. Enterprise Abacus workspaces use https://<workspace>.abacus.ai/v1")
                            .size(12.0)
                            .color(self.palette.subtle),
                    );
                } else {
                    ui.label(
                        RichText::new(format!(
                            "Endpoint: {}",
                            crate::ai::default_endpoint(&self.ai_provider)
                        ))
                        .size(12.0)
                        .color(self.palette.subtle),
                    );
                }

                ui.horizontal(|ui| {
                    ui.label("Model");
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut self.ai_model)
                                .desired_width(240.0)
                                .hint_text(crate::ai::default_model(&self.ai_provider)),
                        )
                        .changed()
                    {
                        self.save_ai_config();
                    }
                });
                let presets = crate::ai::model_presets(&self.ai_provider);
                if !presets.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        for p in presets {
                            if ui.small_button(*p).clicked() {
                                self.ai_model = p.to_string();
                                self.save_ai_config();
                            }
                        }
                    });
                }

                ui.separator();
                if crate::ai::is_local_provider(&self.ai_provider) {
                    ui.label(
                        RichText::new("API key (optional — local servers usually need none; set one only for cloud/proxied/auth setups)")
                            .size(12.0)
                            .color(self.palette.subtle),
                    );
                }
                    ui.horizontal(|ui| {
                        ui.label("API key");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.ai_key_buffer)
                                .password(true)
                                .desired_width(240.0)
                                .hint_text("paste key"),
                        );
                    });
                    ui.horizontal(|ui| {
                        if ui.button("Save key to keychain").clicked() {
                            match self.ai_keyring_entry() {
                                Some(entry) => match entry.set_password(self.ai_key_buffer.trim()) {
                                    Ok(_) => {
                                        self.ai_key_status =
                                            "Key saved in the OS keychain.".into();
                                        self.ai_key_buffer.clear();
                                    }
                                    Err(e) => {
                                        self.ai_key_status =
                                            format!("Could not save to keychain: {e}");
                                    }
                                },
                                None => self.ai_key_status =
                                    "Keychain unavailable on this system.".into(),
                            }
                        }
                        if ui.button("Clear key").clicked() {
                            if let Some(entry) = self.ai_keyring_entry() {
                                let _ = entry.delete_credential();
                            }
                            self.ai_key_status = "Key removed.".into();
                        }
                        if self.ai_key_saved() {
                            ui.label(RichText::new("✓ saved").color(Color32::from_rgb(80, 200, 120)));
                        }
                    });
                if !self.ai_key_status.is_empty() {
                    ui.label(RichText::new(&self.ai_key_status).size(12.0).color(self.palette.subtle));
                }
                ui.add_space(4.0);
                if ui.button("Test connection").clicked() {
                    do_test = true;
                }
                }
            });
        if do_test {
            match self.ai_settings() {
                Some(s) => match crate::ai::test_connection(&s) {
                    Ok(m) => self.ai_key_status = m,
                    Err(e) => self.ai_key_status = format!("Not connected: {e}"),
                },
                None => {
                    self.ai_key_status =
                        "No API key saved for this provider (or Ollama is unreachable).".into()
                }
            }
        }
        if !window_open {
            self.show_settings = false;
        }
        if restart_now
            && let Some(exe) = self.update_ready_exe.take()
        {
            match crate::github::restart(&exe) {
                Ok(_) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                Err(e) => self.update_status = e,
            }
        }
    }

    /// Check GitHub for a newer release, download it and install it on a
    /// worker thread; [`Self::update_tick`] shows the progress.
    fn start_update(&mut self) {
        if self.update_job.is_some() {
            return;
        }
        self.update_status.clear();
        self.update_ready_exe = None;
        let job = std::sync::Arc::new(std::sync::Mutex::new(UpdateJob::default()));
        self.update_job = Some(job.clone());
        std::thread::spawn(move || {
            if let Err(e) = run_update(&job) {
                if let Ok(mut state) = job.lock() {
                    state.phase = UpdatePhase::Failed;
                    state.error = e;
                }
            }
        });
    }

    fn update_tick(&mut self, ctx: &egui::Context) {
        let Some(job) = self.update_job.clone() else { return };
        let state = match job.lock() {
            Ok(state) => state.clone(),
            Err(_) => {
                self.update_status = "Update failed: the update state is unavailable.".into();
                self.update_job = None;
                return;
            }
        };
        match state.phase {
            UpdatePhase::Checking | UpdatePhase::Downloading | UpdatePhase::Installing => {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
            UpdatePhase::Ready => {
                self.update_status = format!("SnagCraft {} installed.", state.version);
                self.update_ready_exe = state.exe;
                self.update_job = None;
            }
            UpdatePhase::UpToDate => {
                self.update_status = "You're up to date.".into();
                self.update_job = None;
            }
            UpdatePhase::Failed => {
                self.update_status = format!("Update failed: {}", state.error);
                self.update_job = None;
            }
        }
    }

    fn set_theme_mode(&mut self, mode: &str, ctx: &egui::Context) {
        self.theme_mode = mode.to_string();
        self.palette = setup_theme(ctx, mode);
        self.save_config();
    }

    fn is_light_theme(&self) -> bool {
        self.palette.bg == LIGHT_PALETTE.bg
    }

    fn save_config(&self) {
        let config = crate::config::Config {
            presets: self
                .capture_presets
                .iter()
                .map(|p| crate::config::PresetConfig {
                    name: p.name.clone(),
                    width: p.width,
                    height: p.height,
                    hotkey: p.hotkey.clone(),
                })
                .collect(),
            capture_hotkey: self.capture_hotkey.clone(),
            styles: self
                .quick_styles
                .iter()
                .map(|s| crate::config::StyleConfig {
                    name: s.name.clone(),
                    color: [s.color.r(), s.color.g(), s.color.b()],
                    width: s.width,
                    font_size: s.font_size,
                    font_family: s.font_family.clone(),
                    fill: s.fill,
                })
                .collect(),
            canvas_theme: self.canvas_theme.clone(),
            theme_mode: self.theme_mode.clone(),
            clip_screenshot_action: self.clip_action.clone(),
            ai: crate::config::AiConfig {
                provider: self.ai_provider.clone(),
                model: self.ai_model.clone(),
                endpoint: self.ai_endpoint.clone(),
            },
        };
        crate::config::save(&config);
    }

    fn check_hotkeys(&mut self, ctx: &egui::Context) -> bool {
        let pressed = |text: &str, ctx: &egui::Context| -> bool {
            let Some((cmd, shift, alt, key)) = crate::config::parse_hotkey(text) else {
                return false;
            };
            ctx.input(|i| {
                i.modifiers.command == cmd
                    && i.modifiers.shift == shift
                    && i.modifiers.alt == alt
                    && i.key_pressed(key)
            })
        };

        if pressed(&self.capture_hotkey.clone(), ctx) {
            self.start_capture(ctx);
            return true;
        }
        for preset in self.capture_presets.clone() {
            if !preset.hotkey.trim().is_empty() && pressed(&preset.hotkey, ctx) {
                self.start_capture_opts(ctx, Some(preset), None);
                return true;
            }
        }
        false
    }

    /// Begin screen recording (GIF or MP4 via ffmpeg) of a logical-points area.
    fn begin_recording(&mut self, area: Rect, ctx: &egui::Context) {
        if self.recording.is_some() {
            self.status = "Already recording.".into();
            return;
        }
        if self.rec_mp4 && !crate::recorder::ffmpeg_available() {
            self.status =
                "MP4 needs ffmpeg, which was not found on PATH. Install it or record as GIF."
                    .into();
            return;
        }
        let (ext, fname) = if self.rec_mp4 {
            ("mp4", "recording.mp4")
        } else {
            ("gif", "recording.gif")
        };
        let Some(path) = rfd::FileDialog::new()
            .add_filter(if self.rec_mp4 { "MP4 video" } else { "GIF animation" }, &[ext])
            .set_file_name(fname)
            .save_file()
        else {
            self.status = "Recording cancelled.".into();
            return;
        };

        // Webcam PiP feeder (optional).
        let pip = if self.pip_enabled {
            match self.selected_webcam() {
                Some(cam) => match crate::webcam::start_feeder(cam.index) {
                    Ok(feeder) => {
                        let params = crate::recorder::PipParams {
                            frames: feeder.latest.clone(),
                            circle: self.pip_circle,
                            size_frac: self.pip_size,
                            corner: 0,
                        };
                        self.pip_feeder = Some(feeder);
                        Some(params)
                    }
                    Err(e) => {
                        self.status = format!("Webcam PiP unavailable: {e}");
                        return;
                    }
                },
                None => {
                    self.status = "No webcam selected for PiP. Refresh the camera list first."
                        .into();
                    return;
                }
            }
        } else {
            None
        };

        // Microphone (optional).
        if self.mic_enabled
            && let Err(e) = self.start_mic()
        {
            self.status = format!("Microphone unavailable, continuing without audio: {e}");
            self.mic_enabled = false;
        }

        let params = crate::recorder::RecordParams {
            area,
            scale: ctx.pixels_per_point(),
            fps: self.rec_fps,
            highlight_cursor: self.rec_highlight,
            ripple_clicks: self.rec_ripple,
            max_width: 960,
            format_mp4: self.rec_mp4,
            pip,
        };
        self.recording = Some(crate::recorder::start_recording(params, path));
        self.status = "Recording… (Esc or Stop ends it)".into();
        ctx.request_repaint();
    }

    fn selected_webcam(&self) -> Option<crate::webcam::CamInfo> {
        self.webcam_list.get(self.webcam_sel).cloned()
    }

    fn start_mic(&mut self) -> Result<(), String> {
        self.mic_capture = Some(crate::audio::start_mic()?);
        Ok(())
    }

    fn finish_audio(&mut self, video_path: &std::path::Path, mp4: bool) {
        if let Some(feeder) = &mut self.pip_feeder {
            feeder.stop();
        }
        self.pip_feeder = None;
        let Some(mic) = self.mic_capture.take() else {
            return;
        };
        let rate = mic.sample_rate;
        let samples = mic.finish();
        if samples.is_empty() {
            return;
        }
        let wav = video_path.with_extension("wav");
        match crate::audio::write_wav(&samples, rate, &wav) {
            Ok(_) => {
                self.last_audio_wav = Some(wav.clone());
                if mp4 && crate::recorder::ffmpeg_available() {
                    match crate::recorder::mux_audio(video_path, &wav) {
                        Ok(_) => {
                            self.status =
                                format!("Recording saved with audio to {}", video_path.display());
                        }
                        Err(e) => {
                            self.status = format!(
                                "Video saved; audio kept separately ({e}): {}",
                                wav.display()
                            );
                        }
                    }
                }
            }
            Err(e) => self.status = format!("Audio could not be saved: {e}"),
        }
    }

    fn stop_recording_gif(&mut self) {
        if let Some(rec) = &self.recording {
            rec.stop.store(true, std::sync::atomic::Ordering::Relaxed);
            self.status = "Finishing recording…".into();
        }
    }

    fn recording_tick(&mut self, ctx: &egui::Context) {
        let Some(rec) = &mut self.recording else { return };
        ctx.request_repaint_after(Duration::from_millis(300));
        let finished = rec
            .thread
            .as_ref()
            .is_some_and(|t| t.is_finished());
        if finished {
            let rec = self.recording.take().unwrap();
            let handle = rec.thread.unwrap();
            match handle.join() {
                Ok(Ok(path)) => {
                    let mp4 = rec.mp4;
                    self.finish_audio(&path, mp4);
                    if self.status.starts_with("Recording") || self.mic_capture.is_none() {
                        // finish_audio may have set a more specific message.
                        if !self.status.contains("saved") {
                            self.status = format!("Recording saved to {}", path.display());
                        }
                    }
                }
                Ok(Err(e)) => {
                    if let Some(feeder) = &mut self.pip_feeder {
                        feeder.stop();
                    }
                    self.pip_feeder = None;
                    self.mic_capture = None;
                    self.status = format!("Recording failed: {e}");
                }
                Err(_) => self.status = "Recording thread panicked.".into(),
            }
            ctx.request_repaint();
        }
    }

    /// Make an animated GIF slideshow from all tray pages.
    fn gif_from_pages(&mut self) {
        let mut frames: Vec<(RgbaImage, Duration)> = Vec::new();
        let dur = Duration::from_secs_f32(self.gif_slide_secs.clamp(0.2, 10.0));
        for (i, page) in self.pages.iter().enumerate() {
            let img = if i == self.active_page {
                if self.doc.is_empty() { continue; }
                self.doc.flatten()
            } else if let Some(d) = &page.doc {
                d.flatten()
            } else {
                continue;
            };
            let img = if img.width() > 1000 {
                let nh = ((img.height() as u64 * 1000) / img.width() as u64).max(1) as u32;
                image::imageops::resize(&img, 1000, nh, image::imageops::FilterType::Triangle)
            } else {
                img
            };
            frames.push((img, dur));
        }
        if frames.is_empty() {
            self.status = "Nothing to turn into a GIF yet.".into();
            return;
        }
        let Some(path) = rfd::FileDialog::new()
            .add_filter("GIF animation", &["gif"])
            .set_file_name("pages.gif")
            .save_file()
        else {
            return;
        };
        match crate::recorder::encode_gif_delays(&frames, &path) {
            Ok(_) => self.status = format!("GIF saved to {}", path.display()),
            Err(e) => self.status = e,
        }
    }

    fn open_gif_trim(&mut self, combined: bool) {
        let picked = if combined {
            rfd::FileDialog::new()
                .add_filter("GIF animation", &["gif"])
                .pick_files()
        } else {
            rfd::FileDialog::new()
                .add_filter("GIF animation", &["gif"])
                .pick_file()
                .map(|p| vec![p])
        };
        let Some(paths) = picked.filter(|p| !p.is_empty()) else {
            return;
        };
        let mut frames = Vec::new();
        for p in &paths {
            match crate::recorder::decode_gif(p) {
                Ok(mut f) => frames.append(&mut f),
                Err(e) => {
                    self.status = e;
                    return;
                }
            }
        }
        let n = frames.len();
        let name = paths
            .first()
            .and_then(|p| p.file_name())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "combined.gif".into());
        self.gif_trim = Some(GifTrim {
            frames,
            start: 0,
            end: n,
            name: if combined { format!("Combined ({})", paths.len()) } else { name },
            preview: None,
        });
        self.status = format!("Loaded {n} frame(s).");
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        if self.check_hotkeys(ctx) {
            return;
        }
        let (undo, redo, delete, copy, cut, save, print, open, paste, close_page, esc, enter) = ctx.input(|i| {
            let cmd = i.modifiers.command;
            let z = i.key_pressed(egui::Key::Z);
            (
                cmd && z && !i.modifiers.shift,
                cmd && (i.key_pressed(egui::Key::Y) || (z && i.modifiers.shift)),
                i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace),
                cmd && i.key_pressed(egui::Key::C),
                cmd && i.key_pressed(egui::Key::X),
                cmd && i.key_pressed(egui::Key::S),
                cmd && i.key_pressed(egui::Key::P),
                cmd && i.key_pressed(egui::Key::O),
                cmd && i.key_pressed(egui::Key::V),
                cmd && i.key_pressed(egui::Key::W),
                i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::Enter),
            )
        });
        if undo {
            self.doc.undo();
        }
        if redo {
            self.doc.redo();
        }
        if copy {
            if self.sel_region.is_some() {
                self.copy_selection();
            } else {
                self.copy_image();
            }
        }
        if cut && self.sel_region.is_some() {
            if self.copy_selection() {
                self.cut_selection();
            }
        }
        if paste {
            self.paste_image();
        }
        // On macOS save/print/open/close live in the native menu bar (see mac_menu.rs).
        if !cfg!(target_os = "macos") {
            if save {
                self.save_image(false);
            }
            if print {
                self.print_image();
            }
            if open {
                self.open_image();
            }
            if close_page {
                self.request_close_page(self.active_page);
            }
        }
        if delete {
            if self.sel_region.is_some() {
                self.cut_selection();
            } else {
                self.doc.remove_selected();
            }
        }
        if esc {
            if self.recording.is_some() {
                self.stop_recording_gif();
            }
            self.draft = None;
            self.crop_pending = None;
            self.poly_points.clear();
            self.sel_region = None;
            if self.scrolling.is_some() {
                self.scrolling = None;
                if let Some(sc) = self.scrolling.as_ref() {
                    let _ = sc;
                }
                self.status = "Scrolling capture cancelled.".into();
            }
            self.capture = None;
        }
        if enter {
            if self.scrolling.is_some() {
                self.finish_scrolling(ctx);
            } else if self.capture.is_some() {
                self.apply_capture(false, ctx);
            } else if let Some(r) = self.crop_pending.take() {
                self.doc.crop(r);
                self.needs_fit = true;
            }
        }
    }

    // ------------------------------------------------------------ panels

    fn top_bar(&mut self, ui: &mut Ui) {
        egui::Panel::top("topbar")
            .frame(
                egui::Frame::new()
                    .fill(self.palette.header)
                    .inner_margin(Margin::symmetric(12, 6)),
            )
            .show(ui, |ui| {
                // MenuBar coordinates its menu buttons so hovering another
                // title while a menu is open switches straight to it.
                egui::MenuBar::new().ui(ui, |ui| {
                    draw_logo(ui);
                    ui.add_space(2.0);
                    ui.label(RichText::new("SnagCraft").strong().size(15.0).color(self.palette.text));
                    ui.add_space(10.0);

                    #[cfg(not(target_os = "macos"))]
                    ui.menu_button("File", |ui| {
                        if ui.button("Open image…   Ctrl+O").clicked() {
                            self.open_image();
                            ui.close();
                        }
                        if ui.button("Save   Ctrl+S").clicked() {
                            self.save_image(false);
                            ui.close();
                        }
                        if ui.button("Save as…").clicked() {
                            self.save_image(true);
                            ui.close();
                        }
                        if ui.button("Save project (.snagx)…").clicked() {
                            self.save_project(false);
                            ui.close();
                        }
                        if ui.button("Save project as…").clicked() {
                            self.save_project(true);
                            ui.close();
                        }
                        if ui.button("Save page to library…").clicked() {
                            self.save_to_library();
                            ui.close();
                        }
                        if ui.button("Open library…").clicked() {
                            self.show_library = true;
                            ui.close();
                        }
                        if ui.button("Preferences…").clicked() {
                            self.show_settings = true;
                            ui.close();
                        }
                        if ui.button("Print…   Ctrl+P").clicked() {
                            self.print_image();
                            ui.close();
                        }
                        if ui.button("Send copy to folder…").clicked() {
                            self.send_copy_to_folder();
                            ui.close();
                        }
                        if ui.button("Email image (.eml)…").clicked() {
                            self.email_image();
                            ui.close();
                        }
                        if ui.button("Publish share link (GitHub)…").clicked() {
                            self.show_publish = true;
                            ui.close();
                        }
                        ui.separator();
                        if ui.button("Copy to clipboard   Ctrl+C").clicked() {
                            self.copy_image();
                            ui.close();
                        }
                        if ui.button("Paste image   Ctrl+V").clicked() {
                            self.paste_image();
                            ui.close();
                        }
                        ui.separator();
                        if crate::printer::supported() {
                            if ui.button("Install printer…").clicked() {
                                self.status = match crate::printer::install() {
                                    Ok(m) => m,
                                    Err(e) => e,
                                };
                                ui.close();
                            }
                            if ui.button("Remove printer").clicked() {
                                self.status = match crate::printer::uninstall() {
                                    Ok(m) => m,
                                    Err(e) => e,
                                };
                                ui.close();
                            }
                        } else {
                            ui.add_enabled(false, egui::Button::new("Install printer…"))
                                .on_hover_text("Printer setup is Windows-only for now.");
                        }
                        ui.separator();
                        if ui.button("Close page   Ctrl+W").clicked() {
                            self.request_close_page(self.active_page);
                            ui.close();
                        }
                        ui.separator();
                        if ui.button("Exit").clicked() {
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });

                    #[cfg(not(target_os = "macos"))]
                    ui.menu_button("Edit", |ui| {
                        if ui.add_enabled(self.doc.can_undo(), egui::Button::new("Undo   Ctrl+Z")).clicked() {
                            self.doc.undo();
                            ui.close();
                        }
                        if ui.add_enabled(self.doc.can_redo(), egui::Button::new("Redo   Ctrl+Y")).clicked() {
                            self.doc.redo();
                            ui.close();
                        }
                        ui.separator();
                        if ui.add_enabled(!self.doc.selected.is_empty(), egui::Button::new("Delete selected")).clicked() {
                            self.doc.remove_selected();
                            ui.close();
                        }
                        if ui.add_enabled(!self.doc.selected.is_empty(), egui::Button::new("Copy selected")).clicked() {
                            self.doc.copy_selected();
                            ui.close();
                        }
                    });

                    #[cfg(not(target_os = "macos"))]
                    ui.menu_button("View", |ui| {
                        if ui.button("Zoom in").clicked() {
                            self.zoom = (self.zoom * 1.25).min(24.0);
                            ui.close();
                        }
                        if ui.button("Zoom out").clicked() {
                            self.zoom = (self.zoom / 1.25).max(0.05);
                            ui.close();
                        }
                        if ui.button("Fit to window").clicked() {
                            self.needs_fit = true;
                            self.pan = Vec2::ZERO;
                            ui.close();
                        }
                        if ui.button("100%").clicked() {
                            self.zoom = 1.0;
                            self.pan = Vec2::ZERO;
                            ui.close();
                        }
                        ui.separator();
                        if ui
                            .selectable_label(self.theme_mode == "dark", "Dark mode")
                            .clicked()
                        {
                            let ctx = ui.ctx().clone();
                            self.set_theme_mode("dark", &ctx);
                            ui.close();
                        }
                        if ui
                            .selectable_label(self.theme_mode == "light", "Light mode")
                            .clicked()
                        {
                            let ctx = ui.ctx().clone();
                            self.set_theme_mode("light", &ctx);
                            ui.close();
                        }
                        if ui
                            .selectable_label(self.theme_mode == "system", "Follow system")
                            .clicked()
                        {
                            let ctx = ui.ctx().clone();
                            self.set_theme_mode("system", &ctx);
                            ui.close();
                        }
                    });

                    #[cfg(not(target_os = "macos"))]
                    ui.menu_button("Capture", |ui| {
                        if ui.button("Region…").clicked() {
                            self.start_capture(ui.ctx());
                            ui.close();
                        }
                        if ui.button("Scrolling capture…").clicked() {
                            self.start_scrolling_capture(ui.ctx());
                            ui.close();
                        }
                        if ui.button("Window capture…").clicked() {
                            self.window_list = capture::list_windows();
                            self.show_window_picker = true;
                            ui.close();
                        }
                        if ui.button("Interval capture on/off").clicked() {
                            self.interval_active = !self.interval_active;
                            self.next_shot = if self.interval_active {
                                Some(Instant::now() + Duration::from_secs(self.interval_secs.max(1) as u64))
                            } else {
                                None
                            };
                            ui.close();
                        }
                    });

                    #[cfg(not(target_os = "macos"))]
                    ui.menu_button("Help", |ui| {
                        if ui.button("About SnagCraft").clicked() {
                            self.show_about = true;
                            ui.close();
                        }
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let theme_label = if self.is_light_theme() {
                            "Dark mode"
                        } else {
                            "Light mode"
                        };
                        let theme_btn = ui
                            .button(theme_label)
                            .on_hover_text("Switch the app theme (View menu has System too)");
                        if theme_btn.clicked() {
                            let next = if self.is_light_theme() { "dark" } else { "light" };
                            let ctx = ui.ctx().clone();
                            self.set_theme_mode(next, &ctx);
                            ui.close();
                        }
                        ui.add_space(6.0);
                        let capture_btn = ui.add(
                            egui::Button::new(
                                RichText::new("Capture")
                                    .strong()
                                    .color(Color32::BLACK),
                            )
                            .fill(ACCENT)
                            .corner_radius(CornerRadius::same(6))
                            .min_size(Vec2::new(86.0, 26.0)),
                        );
                        if capture_btn.clicked() {
                            self.start_capture(ui.ctx());
                        }
                        ui.add_space(6.0);
                        if ui.add(egui::Button::new("Save")).clicked() {
                            self.save_image(false);
                        }
                        if ui.add(egui::Button::new("Copy")).clicked() {
                            self.copy_image();
                        }
                        if ui
                            .add(egui::Button::new("Share Link"))
                            .on_hover_text("Serve this page at a local link and copy it")
                            .clicked()
                        {
                            self.share_link();
                        }
                        ui.add_space(6.0);
                        if ui
                            .add_enabled(self.doc.can_redo(), egui::Button::new("↷"))
                            .on_hover_text("Redo")
                            .clicked()
                        {
                            self.doc.redo();
                        }
                        if ui
                            .add_enabled(self.doc.can_undo(), egui::Button::new("↶"))
                            .on_hover_text("Undo")
                            .clicked()
                        {
                            self.doc.undo();
                        }
                    });
                });
            });
    }

    fn status_bar(&mut self, ui: &mut Ui) {
        egui::Panel::bottom("statusbar")
            .frame(
                egui::Frame::new()
                    .fill(self.palette.header)
                    .inner_margin(Margin::symmetric(12, 4)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if !self.doc.is_empty() {
                        ui.label(
                            RichText::new(format!(
                                "{} × {} px",
                                self.doc.base.width(),
                                self.doc.base.height()
                            ))
                            .size(12.0)
                            .color(self.palette.subtle),
                        );
                        ui.separator();
                        ui.label(
                            RichText::new(format!("{:.0}%", self.zoom * 100.0))
                                .size(12.0)
                                .color(self.palette.subtle),
                        );
                        ui.separator();
                    }
                    ui.label(RichText::new(self.tool.name()).size(12.0).color(self.palette.text));
                    ui.separator();
                    ui.label(
                        RichText::new(format!(
                            "Page {}/{} · {}",
                            self.active_page + 1,
                            self.pages.len(),
                            self.pages[self.active_page].title
                        ))
                        .size(12.0)
                        .color(self.palette.text),
                    );
                    ui.separator();
                    ui.label(RichText::new(&self.status).size(12.0).color(self.palette.subtle));
                });
            });
    }

    fn tool_strip(&mut self, ui: &mut Ui) {
        egui::Panel::top("toolstrip")
            .frame(
                egui::Frame::new()
                    .fill(self.palette.rail)
                    .inner_margin(Margin::symmetric(8, 3)),
            )
            .show(ui, |ui| {
                egui::ScrollArea::horizontal()
                    .id_salt("tool-strip-scroll")
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for tool in Tool::all() {
                                let resp = tool_tab(ui, tool, self.tool == tool, self.palette);
                                if resp.clicked() {
                                    self.tool = tool;
                                    self.draft = None;
                                    self.crop_pending = None;
                                    self.panning = false;
                                    self.moving = false;
                                }
                                if resp.hovered() {
                                    tool_tip(ui, tool, resp.rect, self.palette);
                                }
                            }
                        });
                    });
            });
    }

    fn properties_panel(&mut self, ui: &mut Ui) {
        egui::Panel::right("properties")
            .resizable(false)
            .exact_size(284.0)
            .frame(
                egui::Frame::new()
                    .fill(self.palette.panel)
                    .inner_margin(Margin::symmetric(8, 10)),
            )
            .show(ui, |ui| {
                let avail = ui.available_width();
                ui.set_max_width(avail);
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                egui::ScrollArea::vertical()
                    .id_salt("properties-scroll")
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.set_max_width(avail);
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                if self.capture.is_some() {
                    self.capture_panel(ui);
                    return;
                }

                ui.horizontal(|ui| {
                    ui.label(RichText::new("Properties").strong().size(14.0).color(self.palette.text));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(self.tool.name())
                                .size(12.0)
                                .color(ACCENT),
                        );
                    });
                });
                ui.separator();

                self.tool_options(ui);
                self.style_section(ui);
                self.selection_section(ui);
                self.capture_settings_section(ui);
                self.image_edit_section(ui);

                if let Some(r) = self.crop_pending {
                    ui.separator();
                    ui.label(RichText::new("Crop").strong().color(self.palette.text));
                    ui.label(
                        RichText::new(format!("{} × {} px", r.width(), r.height()))
                            .size(12.0)
                            .color(self.palette.subtle),
                    );
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(RichText::new("Apply").color(Color32::BLACK))
                                    .fill(ACCENT),
                            )
                            .clicked()
                        {
                            self.crop_pending = None;
                            self.doc.crop(r);
                            self.needs_fit = true;
                        }
                        if ui.button("Cancel").clicked() {
                            self.crop_pending = None;
                        }
                    });
                }
                    });
            });
    }

    fn style_section(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("Color").size(12.0).color(self.palette.subtle));
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            for c in PALETTE {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(24.0, 20.0), Sense::click());
                ui.painter().rect_filled(rect, CornerRadius::same(4), c);
                if self.style.color == c {
                    ui.painter().rect_stroke(
                        rect.expand(1.5),
                        CornerRadius::same(5),
                        Stroke::new(1.2, Color32::WHITE),
                        StrokeKind::Outside,
                    );
                }
                if resp.clicked() {
                    self.style.color = c;
                    self.apply_color_to_selected(c);
                }
            }
            let mut custom = self.style.color;
            let resp = ui.color_edit_button_srgba(&mut custom);
            if resp.changed() {
                self.style.color = custom;
                self.apply_color_to_selected(custom);
            }
        });

        ui.add_space(8.0);
        ui.label(RichText::new("Stroke width").size(12.0).color(self.palette.subtle));
        let resp = ui.add(egui::Slider::new(&mut self.style.width, 1.0..=24.0));
        if resp.changed() {
            self.apply_width_to_selected(self.style.width);
        }

        match self.tool {
            Tool::BoxShape | Tool::Ellipse => {
                ui.checkbox(&mut self.style.fill, "Filled");
            }
            Tool::Text => {
                ui.label(RichText::new("Font size").size(12.0).color(self.palette.subtle));
                ui.add(egui::Slider::new(&mut self.style.font_size, 8.0..=96.0));
                ui.label(RichText::new("Font family").size(12.0).color(self.palette.subtle));
                egui::ComboBox::from_id_salt("style_text_font")
                    .selected_text(if self.style.font_family.is_empty() {
                        "Default"
                    } else {
                        self.style.font_family.as_str()
                    })
                    .show_ui(ui, |ui| {
                        for name in crate::annotation::FONT_FAMILIES {
                            let val = if *name == "Default" { "" } else { *name };
                            if ui
                                .selectable_label(self.style.font_family.as_str() == val, *name)
                                .clicked()
                            {
                                self.style.font_family = val.to_string();
                            }
                        }
                    });
            }
            Tool::Highlight => {
                ui.label(RichText::new("Highlight opacity").size(12.0).color(self.palette.subtle));
                ui.add(egui::Slider::new(&mut self.style.highlight_alpha, 20..=200));
            }
            Tool::Step => {
                ui.label(RichText::new("Step size").size(12.0).color(self.palette.subtle));
                ui.add(egui::Slider::new(&mut self.style.step_radius, 8.0..=40.0));
            }
            Tool::Blur => {
                ui.label(RichText::new("Blur strength").size(12.0).color(self.palette.subtle));
                ui.add(egui::Slider::new(&mut self.style.blur_strength, 2.0..=40.0));
                ui.checkbox(&mut self.style.pixelate, "Pixelate instead of blur");
            }
            Tool::Callout => {
                ui.label(RichText::new("Callout text size").size(12.0).color(self.palette.subtle));
                ui.add(egui::Slider::new(&mut self.style.font_size, 10.0..=64.0));
                ui.label(RichText::new("Font family").size(12.0).color(self.palette.subtle));
                egui::ComboBox::from_id_salt("style_callout_font")
                    .selected_text(if self.style.font_family.is_empty() {
                        "Default"
                    } else {
                        self.style.font_family.as_str()
                    })
                    .show_ui(ui, |ui| {
                        for name in crate::annotation::FONT_FAMILIES {
                            let val = if *name == "Default" { "" } else { *name };
                            if ui
                                .selectable_label(self.style.font_family.as_str() == val, *name)
                                .clicked()
                            {
                                self.style.font_family = val.to_string();
                            }
                        }
                    });
            }
            Tool::Stamp => {
                ui.label(RichText::new("Stamp mark").size(12.0).color(self.palette.subtle));
                ui.horizontal_wrapped(|ui| {
                    for g in ["✓", "!", "?", "★", "♥", "OK", "NO", "→"] {
                        if ui.button(g).clicked() {
                            self.style.stamp_glyph = g.to_string();
                        }
                    }
                });
                ui.add(egui::Slider::new(&mut self.style.step_radius, 10.0..=60.0).text("Stamp size"));
            }
            Tool::Spotlight => {
                ui.label(RichText::new("Dim amount").size(12.0).color(self.palette.subtle));
                ui.add(egui::Slider::new(&mut self.style.spotlight_alpha, 40..=240));
            }
            Tool::Magnify => {
                ui.label(RichText::new("Lens radius").size(12.0).color(self.palette.subtle));
                ui.add(egui::Slider::new(&mut self.style.magnify_radius, 30.0..=260.0));
            }
            _ => {}
        }

        ui.separator();
        ui.label(RichText::new("Quick styles").size(12.0).color(self.palette.subtle));
        let mut apply_style: Option<usize> = None;
        let mut remove_style: Option<usize> = None;
        for (i, qs) in self.quick_styles.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(18.0, 14.0), Sense::click());
                ui.painter().rect_filled(rect, CornerRadius::same(3), qs.color);
                if resp.clicked() {
                    apply_style = Some(i);
                }
                ui.label(RichText::new(&qs.name).size(12.0).color(self.palette.text));
                if ui.small_button("use").clicked() {
                    apply_style = Some(i);
                }
                if ui.small_button("×").clicked() {
                    remove_style = Some(i);
                }
            });
        }
        if let Some(i) = apply_style
            && let Some(qs) = self.quick_styles.get(i).cloned()
        {
            self.style.color = qs.color;
            self.style.width = qs.width;
            self.style.font_size = qs.font_size;
            self.style.font_family = qs.font_family;
            self.style.fill = qs.fill;
            self.apply_color_to_selected(qs.color);
            self.apply_width_to_selected(qs.width);
        }
        if let Some(i) = remove_style
            && i < self.quick_styles.len()
        {
            self.quick_styles.remove(i);
            self.save_config();
        }
        if ui.button("Save current style").clicked() {
            let n = self.quick_styles.len() + 1;
            self.quick_styles.push(QuickStyle {
                name: format!("Style {n}"),
                color: self.style.color,
                width: self.style.width,
                font_size: self.style.font_size,
                font_family: self.style.font_family.clone(),
                fill: self.style.fill,
            });
            self.save_config();
        }

        ui.label(RichText::new("Canvas background").size(12.0).color(self.palette.subtle));
        let mut theme_changed = false;
        ui.horizontal(|ui| {
            theme_changed |= ui
                .radio_value(&mut self.canvas_theme, "dark".to_string(), "Dark")
                .changed();
            theme_changed |= ui
                .radio_value(&mut self.canvas_theme, "light".to_string(), "Light")
                .changed();
            theme_changed |= ui
                .radio_value(&mut self.canvas_theme, "checker".to_string(), "Checker")
                .changed();
        });
        if theme_changed {
            self.save_config();
        }
    }

    fn apply_color_to_selected(&mut self, c: Color32) {
        if self.doc.selected.is_empty() {
            return;
        }
        self.doc.push_undo();
        for &i in &self.doc.selected {
            if i < self.doc.annotations.len() {
                self.doc.annotations[i].set_color(c);
            }
        }
    }

    fn apply_width_to_selected(&mut self, w: f32) {
        if self.doc.selected.is_empty() {
            return;
        }
        self.doc.push_undo();
        for &i in &self.doc.selected {
            if i < self.doc.annotations.len() {
                self.doc.annotations[i].set_width(w);
            }
        }
    }

    fn selection_section(&mut self, ui: &mut Ui) {
        if self.doc.selected.is_empty() {
            return;
        }
        if self
            .doc
            .selected
            .iter()
            .any(|&i| i >= self.doc.annotations.len())
        {
            self.doc.selected.retain(|&i| i < self.doc.annotations.len());
            if self.doc.selected.is_empty() {
                return;
            }
        }
        let Some(i) = self.doc.selected.first().copied() else {
            return;
        };
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!(
                    "Selected: {} ({} total)",
                    self.doc.annotations[i].kind_name(),
                    self.doc.selected.len()
                ))
                .strong()
                .color(self.palette.text),
            );
        });
        {
            let ann = &self.doc.annotations[i];
            let c = ann.color();
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), Sense::hover());
                ui.painter().rect_filled(rect, CornerRadius::same(3), c);
                if let Some(w) = ann.width() {
                    ui.label(
                        RichText::new(format!("width {w:.0} px"))
                            .size(12.0)
                            .color(self.palette.subtle),
                    );
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Delete").clicked() {
                self.doc.remove_selected();
            }
            if ui.button("Bring front").clicked() {
                self.doc.raise_selected();
            }
            if ui.button("Send back").clicked() {
                self.doc.lower_selected();
            }
            if ui.button("Copy").clicked() {
                self.doc.copy_selected();
            }
        });

        let mut text_edited = false;
        if let Annotation::Text {
            text,
            size,
            font_family,
            ..
        } = &mut self.doc.annotations[i]
        {
            ui.add_space(4.0);
            ui.label(RichText::new("Text").size(12.0).color(self.palette.subtle));
            let typed = ui
                .add(
                    egui::TextEdit::multiline(text)
                        .desired_rows(3)
                        .desired_width(ui.available_width())
                        .hint_text("Type text here…"),
                )
                .changed();
            let resized = ui
                .add(egui::Slider::new(size, 6.0..=120.0).text("Size"))
                .changed();
            let mut family_changed = false;
            egui::ComboBox::from_label("Font")
                .selected_text(if font_family.is_empty() {
                    "Default"
                } else {
                    font_family.as_str()
                })
                .show_ui(ui, |ui| {
                    for name in crate::annotation::FONT_FAMILIES {
                        let val = if *name == "Default" { "" } else { *name };
                        if ui.selectable_label(font_family.as_str() == val, *name).clicked() {
                            *font_family = val.to_string();
                            family_changed = true;
                        }
                    }
                });
            text_edited = typed || resized || family_changed;
        }
        if text_edited {
            self.doc.mark_edited();
        }

        match &mut self.doc.annotations[i] {
            Annotation::Callout {
                text,
                font_size,
                font_family,
                ..
            } => {
                ui.add_space(4.0);
                ui.label(RichText::new("Callout text").size(12.0).color(self.palette.subtle));
                let t = ui
                    .add(
                        egui::TextEdit::multiline(text)
                            .desired_rows(2)
                            .desired_width(ui.available_width())
                            .hint_text("Callout text"),
                    )
                    .changed();
                let s = ui
                    .add(egui::Slider::new(font_size, 8.0..=96.0).text("Size"))
                    .changed();
                let mut family_changed = false;
                egui::ComboBox::from_label("Font")
                    .selected_text(if font_family.is_empty() {
                        "Default"
                    } else {
                        font_family.as_str()
                    })
                    .show_ui(ui, |ui| {
                        for name in crate::annotation::FONT_FAMILIES {
                            let val = if *name == "Default" { "" } else { *name };
                            if ui.selectable_label(font_family.as_str() == val, *name).clicked() {
                                *font_family = val.to_string();
                                family_changed = true;
                            }
                        }
                    });
                if t || s || family_changed {
                    self.doc.mark_edited();
                }
            }
            Annotation::Stamp { glyph, size, .. } => {
                ui.add_space(4.0);
                let t = ui
                    .add(
                        egui::TextEdit::singleline(glyph)
                            .desired_width(90.0)
                            .hint_text("Mark"),
                    )
                    .changed();
                let s = ui
                    .add(egui::Slider::new(size, 14.0..=120.0).text("Size"))
                    .changed();
                if t || s {
                    self.doc.mark_edited();
                }
            }
            Annotation::Spotlight { alpha, .. } => {
                ui.add_space(4.0);
                if ui
                    .add(egui::Slider::new(alpha, 20..=250).text("Dim"))
                    .changed()
                {
                    self.doc.mark_edited();
                }
            }
            Annotation::Magnify { radius, .. } => {
                ui.add_space(4.0);
                if ui
                    .add(egui::Slider::new(radius, 24.0..=300.0).text("Lens radius"))
                    .changed()
                {
                    self.doc.mark_edited();
                    self.magnify_cache = None;
                }
            }
            _ => {}
        }
    }

    fn tool_options(&mut self, ui: &mut Ui) {
        ui.separator();
        ui.label(
            RichText::new(self.tool.hint())
                .size(12.0)
                .color(self.palette.subtle),
        );
        if self.tool == Tool::Select {
            self.selection_tool_options(ui);
        }
    }

    fn selection_tool_options(&mut self, ui: &mut Ui) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            for shape in [
                SelShape::Rect,
                SelShape::Ellipse,
                SelShape::Polygon,
                SelShape::Freehand,
            ] {
                let active = self.sel_shape == shape;
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(30.0, 26.0), Sense::click());
                let painter = ui.painter();
                if active {
                    painter.rect_filled(rect, CornerRadius::same(4), self.palette.accent_soft);
                    painter.rect_stroke(
                        rect,
                        CornerRadius::same(4),
                        Stroke::new(1.0, ACCENT),
                        StrokeKind::Inside,
                    );
                } else if resp.hovered() {
                    painter.rect_filled(rect, CornerRadius::same(4), self.palette.hover);
                }
                draw_sel_shape_icon(
                    painter,
                    rect,
                    shape,
                    if active { ACCENT } else { self.palette.subtle },
                );
                if resp.clicked() {
                    self.sel_shape = shape;
                    self.poly_points.clear();
                }
            }
        });
        ui.checkbox(&mut self.snap_to_object, "Snap to Object");
        ui.label(
            RichText::new("Background Fill")
                .size(12.0)
                .color(self.palette.subtle),
        );
        ui.horizontal(|ui| {
            if ui.selectable_label(!self.sel_autofill, "Transparent").clicked() {
                self.sel_autofill = false;
            }
            if ui.selectable_label(self.sel_autofill, "Auto-Fill").clicked() {
                self.sel_autofill = true;
            }
        });
        if let Some(region) = self.sel_region.clone() {
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!(
                    "Selection: {} × {} px",
                    region.bounds.width().round() as i32,
                    region.bounds.height().round() as i32
                ))
                .size(12.0)
                .color(self.palette.text),
            );
            ui.horizontal_wrapped(|ui| {
                if ui.button("Cut").clicked() {
                    if self.copy_selection() {
                        self.cut_selection();
                    }
                }
                if ui.button("Copy").clicked() {
                    self.copy_selection();
                }
                if ui.button("Delete").clicked() {
                    self.cut_selection();
                }
                if ui.button("Deselect").clicked() {
                    self.sel_region = None;
                }
            });
        }
        ui.separator();
    }

    fn cut_selection(&mut self) {
        let Some(region) = self.sel_region.clone() else {
            return;
        };
        let poly: Vec<(f32, f32)> = region.points.iter().map(|p| (p.x, p.y)).collect();
        if self.doc.clear_region(&poly, region.bounds, self.sel_autofill) {
            self.sel_region = None;
            self.status = "Selection deleted.".into();
        }
    }

    /// Put the selected pixels on the clipboard.
    fn copy_selection(&mut self) -> bool {
        let Some(region) = self.sel_region.clone() else {
            return false;
        };
        let poly: Vec<(f32, f32)> = region.points.iter().map(|p| (p.x, p.y)).collect();
        let Some(patch) = self.doc.region_patch(&poly, region.bounds) else {
            return false;
        };
        let (w, h) = patch.dimensions();
        let hash = clip_hash(&patch);
        match arboard::Clipboard::new() {
            Ok(mut cb) => {
                let data = arboard::ImageData {
                    width: w as usize,
                    height: h as usize,
                    bytes: std::borrow::Cow::Owned(patch.into_raw()),
                };
                match cb.set_image(data) {
                    Ok(_) => {
                        // Our own copy is not a "system screenshot" to prompt about.
                        self.clip_last = Some(hash);
                        self.status = "Selection copied to clipboard.".into();
                        true
                    }
                    Err(e) => {
                        self.status = format!("Copy failed: {e}");
                        false
                    }
                }
            }
            Err(e) => {
                self.status = format!("Clipboard unavailable: {e}");
                false
            }
        }
    }

    fn capture_settings_section(&mut self, ui: &mut Ui) {
        ui.separator();
        ui.label(RichText::new("Capture").strong().color(self.palette.text));

        ui.label(RichText::new("Time delay").size(12.0).color(self.palette.subtle));
        let mut delay = self.capture_delay as i32;
        let delay_text = format!("{delay} s");
        if ui
            .add(egui::Slider::new(&mut delay, 0..=15).text(delay_text))
            .changed()
        {
            self.capture_delay = delay.max(0) as u32;
        }

        ui.label(RichText::new("Cursor in capture").size(12.0).color(self.palette.subtle));
        ui.horizontal(|ui| {
            ui.radio_value(&mut self.capture_cursor, capture::CursorShape::Hide, "Hide");
            ui.radio_value(&mut self.capture_cursor, capture::CursorShape::Include, "Include");
            ui.radio_value(&mut self.capture_cursor, capture::CursorShape::Arrow, "Arrow");
        });
        if self.capture_cursor == capture::CursorShape::Arrow {
            ui.add(egui::Slider::new(&mut self.cursor_size, 0.5..=2.5).text("Cursor size"));
        }

        ui.checkbox(&mut self.multiple_areas, "Multiple areas per capture");

        ui.label(RichText::new("Exact size").size(12.0).color(self.palette.subtle));
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::DragValue::new(&mut self.capture_exact_w).range(16..=8192));
            ui.label("×");
            ui.add(egui::DragValue::new(&mut self.capture_exact_h).range(16..=8192));
            let ctx = ui.ctx().clone();
            if ui.button("Capture").clicked() {
                let size = (self.capture_exact_w.max(16), self.capture_exact_h.max(16));
                self.start_capture_opts(&ctx, None, Some(size));
            }
        });

        ui.label(RichText::new("Presets").size(12.0).color(self.palette.subtle));
        let mut run_preset: Option<CapturePreset> = None;
        let mut remove_preset: Option<usize> = None;
        let mut hotkey_changed = false;
        for i in 0..self.capture_presets.len() {
            let preset = self.capture_presets[i].clone();
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("⌷").on_hover_text("Capture this preset").clicked() {
                    run_preset = Some(preset.clone());
                }
                ui.label(format!("{} ({}×{})", preset.name, preset.width, preset.height));
                let mut hk = preset.hotkey.clone();
                let changed = ui
                    .add(
                        egui::TextEdit::singleline(&mut hk)
                            .desired_width(92.0)
                            .hint_text("ctrl+shift+1"),
                    )
                    .changed();
                if changed {
                    self.capture_presets[i].hotkey = hk;
                    hotkey_changed = true;
                }
                if ui.small_button("×").clicked() {
                    remove_preset = Some(i);
                }
            });
        }
        if hotkey_changed {
            self.save_config();
        }
        if let Some(preset) = run_preset {
            let ctx = ui.ctx().clone();
            self.start_capture_opts(&ctx, Some(preset), None);
        }
        if let Some(i) = remove_preset {
            if i < self.capture_presets.len() {
                self.capture_presets.remove(i);
                self.save_config();
            }
        }
        ui.horizontal(|ui| {
            let mut hk = self.capture_hotkey.clone();
            ui.label(RichText::new("Capture hotkey:").size(12.0).color(self.palette.subtle));
            if ui
                .add(
                    egui::TextEdit::singleline(&mut hk)
                        .desired_width(110.0)
                        .hint_text("ctrl+shift+c"),
                )
                .changed()
            {
                self.capture_hotkey = hk;
                self.save_config();
            }
        });
        ui.horizontal(|ui| {
            if ui.button("Save exact size as preset").clicked() {
                let (w, h) = (self.capture_exact_w, self.capture_exact_h);
                self.capture_presets.push(CapturePreset {
                    name: format!("{w} × {h}"),
                    width: w,
                    height: h,
                    hotkey: String::new(),
                });
                self.save_config();
            }
        });

        ui.separator();
        ui.label(RichText::new("Scrolling & interval").size(12.0).color(self.palette.subtle));
        let ctx = ui.ctx().clone();
        if ui.button("Scrolling capture…").clicked() {
            self.start_scrolling_capture(&ctx);
        }
        if ui.button("Capture a window…").clicked() {
            self.window_list = capture::list_windows();
            self.show_window_picker = true;
        }
        ui.add(egui::Slider::new(&mut self.interval_secs, 1..=30).text("Every (s)"));
        let was_active = self.interval_active;
        ui.checkbox(&mut self.interval_active, "Interval capture (same area, repeated)");
        if self.interval_active && !was_active {
            self.next_shot = Some(Instant::now() + Duration::from_secs(self.interval_secs.max(1) as u64));
            self.status = "Interval capture on.".into();
        }
        if !self.interval_active && was_active {
            self.next_shot = None;
            self.status = "Interval capture off.".into();
        }

        ui.separator();
        ui.label(RichText::new("Text recognition").size(12.0).color(self.palette.subtle));
        if ui.button("Grab text from page (OCR)").clicked() {
            self.grab_text();
        }
        if ui.button("Smart redact page").clicked() {
            self.smart_redact();
        }
        if ui.button("Simplify (posterize, 16 colours)").clicked() {
            self.simplify_page();
        }
        if ui.button("Add capture info strip").clicked() {
            self.add_capture_info();
        }
        if ui.button("Build step guide from pages").clicked() {
            self.build_step_guide();
        }

        ui.separator();
        ui.label(RichText::new("Step recorder").size(12.0).color(self.palette.subtle));
        if self.recorder.is_some() {
            ui.label(
                RichText::new(format!("Recording… {} steps. Click anywhere outside this window.", self.step_count))
                    .size(12.0)
                    .color(ACCENT),
            );
            if ui.button("Stop recording").clicked() {
                self.stop_recording();
            }
        } else if ui.button("Start step recorder").clicked() {
            self.start_recording();
        }

        ui.separator();
        ui.label(RichText::new("Screen recording (GIF)").size(12.0).color(self.palette.subtle));
        let mut fps = self.rec_fps as i32;
        if ui.add(egui::Slider::new(&mut fps, 5..=30).text("FPS")).changed() {
            self.rec_fps = fps as u32;
        }
        ui.checkbox(&mut self.rec_highlight, "Highlight cursor");
        ui.checkbox(&mut self.rec_ripple, "Animate clicks");
        if let Some(rec) = &self.recording {
            ui.label(
                RichText::new(format!(
                    "Recording {}s - Esc or the button stops it.",
                    rec.started.elapsed().as_secs()
                ))
                .size(12.0)
                .color(Color32::from_rgb(255, 90, 90)),
            );
            if ui.button("Stop recording").clicked() {
                self.stop_recording_gif();
            }
        } else {
            let ctx = ui.ctx().clone();
            if ui.button("Record full screen…").clicked() {
                let center = ctx.input(|i| i.viewport().outer_rect.map(|r| r.center()));
                let area = capture::monitor_logical_rect(center, ctx.pixels_per_point());
                self.begin_recording(area, &ctx);
            }
            if ui.button("Record area…").clicked() {
                self.record_after_pick = true;
                self.start_capture(&ctx);
                self.status = "Drag to choose the recording area.".into();
            }
        }
        if ui.button("Trim / combine GIF…").clicked() {
            self.open_gif_trim(false);
        }
        if ui.button("Combine GIFs…").clicked() {
            self.open_gif_trim(true);
        }
        ui.add(egui::Slider::new(&mut self.gif_slide_secs, 0.3..=5.0).text("Slide seconds"));
        if ui.button("Make GIF from pages…").clicked() {
            self.gif_from_pages();
        }

        ui.separator();
        ui.label(RichText::new("Format, webcam & audio").size(12.0).color(self.palette.subtle));
        ui.horizontal(|ui| {
            ui.radio_value(&mut self.rec_mp4, false, "GIF");
            ui.radio_value(&mut self.rec_mp4, true, "MP4 (needs ffmpeg)");
        });

        let names: Vec<String> = self.webcam_list.iter().map(|c| c.name.clone()).collect();
        let mut sel = self.webcam_sel;
        egui::ComboBox::from_id_salt("webcam-combo")
            .selected_text(if names.is_empty() {
                "No cameras listed".to_string()
            } else {
                names.get(sel).cloned().unwrap_or_default()
            })
            .show_ui(ui, |ui| {
                for (i, name) in names.iter().enumerate() {
                    ui.selectable_value(&mut sel, i, name.clone());
                }
            });
        self.webcam_sel = sel;
        ui.horizontal(|ui| {
            if ui.button("Refresh cameras").clicked() {
                self.webcam_list = crate::webcam::list();
                if self.webcam_list.is_empty() {
                    self.status = "No webcam found.".into();
                } else {
                    self.status = format!("Found {} camera(s).", self.webcam_list.len());
                }
            }
            if ui.button("Webcam photo").clicked() {
                match self.selected_webcam() {
                    Some(cam) => match crate::webcam::grab_photo(cam.index) {
                        Ok(img) => {
                            let (w, h) = (img.width(), img.height());
                            self.push_page(Document::new(img), format!("Webcam {w}×{h}"));
                            self.status = "Webcam photo captured.".into();
                        }
                        Err(e) => self.status = e,
                    },
                    None => self.status = "Refresh the camera list first.".into(),
                }
            }
        });
        ui.checkbox(&mut self.pip_enabled, "Webcam picture-in-picture while recording");
        if self.pip_enabled {
            ui.checkbox(&mut self.pip_circle, "Circular PiP (unchecked = square)");
            ui.add(egui::Slider::new(&mut self.pip_size, 0.15..=0.9).text("PiP size"));
        }
        ui.checkbox(&mut self.mic_enabled, "Record microphone audio");
        if self.last_audio_wav.is_some()
            && ui.button("Clean last recording's audio…").clicked()
        {
            if let Some(wav) = self.last_audio_wav.clone() {
                match crate::audio::clean_file(&wav) {
                    Ok(out) => self.status = format!("Cleaned audio written to {}", out.display()),
                    Err(e) => self.status = e,
                }
            }
        }
        if ui.button("Transcribe last audio (captions)…").clicked() {
            self.transcribe_last_audio();
        }
        if ui.button("Transcribe via cloud AI…").clicked() {
            self.transcribe_cloud_audio();
        }
        if ui.button("AI provider settings…").clicked() {
            self.show_settings = true;
            self.prefs_tab = 1;
        }
        if ui.button("Chapters from pages…").clicked() {
            self.chapters_from_pages();
        }
    }

    fn start_recording(&mut self) {
        match crate::steprec::start() {
            Ok(rec) => {
                self.recorder = Some(rec);
                self.step_count = 0;
                self.status = "Step recorder on — click through your workflow.".into();
            }
            Err(e) => self.status = e,
        }
    }

    fn stop_recording(&mut self) {
        if let Some(mut rec) = self.recorder.take() {
            rec.stop();
        }
        self.status = format!("Step recording stopped ({} steps).", self.step_count);
    }

    /// Turn recorded clicks into numbered step pages.
    fn recorder_tick(&mut self, ctx: &egui::Context) {
        if self.recorder.is_none() {
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(120));
        let clicks = self.recorder.as_ref().unwrap().drain();
        if clicks.is_empty() {
            return;
        }
        let ppp = ctx.pixels_per_point().max(0.01);
        let own_rect_phys = ctx.input(|i| {
            i.viewport().outer_rect.map(|r| {
                Rect::from_min_max(r.min * ppp, r.max * ppp)
            })
        });
        let mut last_point: Option<Pos2> = None;
        for (px, py) in clicks {
            let point_phys = Pos2::new(px as f32, py as f32);
            if own_rect_phys.is_some_and(|r| r.contains(point_phys)) {
                continue;
            }
            let point = point_phys / ppp;
            if last_point.is_some_and(|l| l.distance(point) < 6.0) {
                continue;
            }
            last_point = Some(point);

            let region = Rect::from_center_size(point, Vec2::new(960.0, 600.0));
            match capture::grab_region(region, Some(point), ppp) {
                Ok(mut img) => {
                    // Click position inside the (possibly clamped) region.
                    let rel = point - region.min;
                    let rel = Pos2::new(
                        rel.x.clamp(0.0, img.width() as f32),
                        rel.y.clamp(0.0, img.height() as f32),
                    );
                    let _ = &mut img;
                    self.step_count += 1;
                    let n = self.step_count;
                    let mut doc = Document::new(img);
                    doc.annotations.push(Annotation::Step {
                        center: rel,
                        number: n,
                        color: PALETTE[0],
                        radius: 18.0,
                    });
                    doc.annotations.push(Annotation::Box {
                        rect: Rect::from_center_size(rel, Vec2::splat(56.0)),
                        color: PALETTE[0],
                        width: 4.0,
                        filled: false,
                    });
                    self.push_page(doc, format!("Step {n}"));
                    self.status = format!("Recorded step {n}.");
                }
                Err(e) => {
                    self.status = format!("Step capture failed: {e}");
                    self.stop_recording();
                    break;
                }
            }
        }
    }

    fn grab_text(&mut self) {
        if self.doc.is_empty() {
            self.status = "Nothing to recognize yet.".into();
            return;
        }
        let flat = self.doc.flatten();
        match crate::ocr::recognize(&flat) {
            Ok(text) if !text.trim().is_empty() => {
                self.ocr_text = Some(text);
                self.show_ocr = true;
                self.status = "Text recognized.".into();
            }
            Ok(_) => self.status = "No text found in the page.".into(),
            Err(e) => self.status = e,
        }
    }

    /// Hide emails / phone / card-like numbers found by OCR (undoable).
    fn smart_redact(&mut self) {
        if self.doc.is_empty() {
            self.status = "Nothing to redact yet.".into();
            return;
        }
        let flat = self.doc.flatten();
        let words = match crate::ocr::recognize_words(&flat) {
            Ok(w) => w,
            Err(e) => {
                self.status = e;
                return;
            }
        };
        let found = crate::redact::detect(&words);
        if found.is_empty() {
            self.status = "No emails, phone numbers or card-like numbers found.".into();
            return;
        }
        let kinds: Vec<&str> = found.iter().map(|f| f.kind).collect();
        let chars: usize = found.iter().map(|f| f.text.chars().count()).sum();
        self.doc.push_undo();
        let rects: Vec<Rect> = found.iter().map(|f| f.rect).collect();
        crate::redact::apply_black_boxes(&mut self.doc.base, &rects);
        self.doc.touch();
        self.status = format!(
            "Redacted {} item(s) ({chars} chars): {} (undo with Ctrl+Z).",
            found.len(),
            kinds.join(", ")
        );
    }

    /// Posterize the page to a flat-colour graphic (undoable).
    fn simplify_page(&mut self) {
        if self.doc.is_empty() {
            self.status = "Nothing to simplify yet.".into();
            return;
        }
        self.doc.push_undo();
        self.doc.base = crate::redact::simplify(&self.doc.base, 16);
        self.doc.touch();
        self.status = "Simplified to 16 colours (undo with Ctrl+Z).".into();
    }

    /// Append a metadata strip (OS, date/time, page, size) to the page bottom.
    fn add_capture_info(&mut self) {
        if self.doc.is_empty() {
            self.status = "Nothing to annotate yet.".into();
            return;
        }
        use imageproc::drawing::draw_filled_rect_mut;
        use imageproc::rect::Rect as ImgRect;

        self.doc.push_undo();
        let (w, h) = (self.doc.base.width(), self.doc.base.height());
        let strip = 54u32;
        let mut img = RgbaImage::new(w, h + strip);
        image::imageops::replace(&mut img, &self.doc.base, 0, 0);
        draw_filled_rect_mut(
            &mut img,
            ImgRect::at(0, h as i32).of_size(w, strip),
            image::Rgba([34, 37, 43, 255]),
        );
        let title = self.pages[self.active_page].title.clone();
        let text = format!(
            "SnagCraft · {} · {} · {} · {}×{}",
            date_time_now(),
            title,
            std::env::consts::OS,
            w,
            h
        );
        if let Some(font) = crate::flatten::load_font() {
            use ab_glyph::PxScale;
            use imageproc::drawing::draw_text_mut;
            draw_text_mut(
                &mut img,
                image::Rgba([235, 236, 239, 255]),
                14,
                (h + 16) as i32,
                PxScale::from(21.0),
                &font,
                &text,
            );
        }
        self.doc.base = img;
        self.doc.touch();
        self.status = "Capture info added.".into();
    }

    /// Compose every tray page into one tall step-guide image (new page).
    fn build_step_guide(&mut self) {
        let mut images: Vec<(String, RgbaImage)> = Vec::new();
        for (i, page) in self.pages.iter().enumerate() {
            if i == self.active_page {
                if !self.doc.is_empty() {
                    images.push((page.title.clone(), self.doc.flatten()));
                }
            } else if let Some(d) = &page.doc {
                images.push((page.title.clone(), d.flatten()));
            }
        }
        if images.is_empty() {
            self.status = "No pages to compose yet.".into();
            return;
        }
        use imageproc::drawing::{draw_filled_rect_mut, draw_text_mut};
        use imageproc::rect::Rect as ImgRect;

        let target_w = 1000u32;
        let heading_h = 46u32;
        let gap = 18u32;
        let font = crate::flatten::load_font();
        let scaled: Vec<(String, RgbaImage)> = images
            .into_iter()
            .map(|(title, img)| {
                let (w, h) = (img.width(), img.height());
                let nh = ((h as u64 * target_w as u64) / w.max(1) as u64).max(1) as u32;
                let s = image::imageops::resize(&img, target_w, nh, image::imageops::FilterType::Triangle);
                (title, s)
            })
            .collect();
        let total_h: u64 = scaled
            .iter()
            .map(|(_, i)| heading_h as u64 + i.height() as u64 + gap as u64)
            .sum::<u64>()
            + gap as u64;
        let mut out = RgbaImage::from_pixel(target_w, total_h as u32, image::Rgba([250, 250, 251, 255]));
        let mut y = gap as i64;
        for (idx, (title, img)) in scaled.iter().enumerate() {
            draw_filled_rect_mut(
                &mut out,
                ImgRect::at(0, y as i32).of_size(target_w, heading_h),
                image::Rgba([34, 37, 43, 255]),
            );
            if let Some(font) = &font {
                use ab_glyph::PxScale;
                draw_text_mut(
                    &mut out,
                    image::Rgba([240, 241, 245, 255]),
                    14,
                    (y + 11) as i32,
                    PxScale::from(24.0),
                    font,
                    &format!("Step {} — {title}", idx + 1),
                );
            }
            y += heading_h as i64;
            image::imageops::replace(&mut out, img, 0, y);
            y += img.height() as i64 + gap as i64;
        }
        let n = scaled.len();
        self.push_page(
            Document::new(out),
            format!("Step guide ({n} steps)"),
        );
        self.status = format!("Step guide built from {n} page(s).");
    }

    fn image_edit_section(&mut self, ui: &mut Ui) {
        ui.separator();
        ui.label(RichText::new("Image").strong().color(self.palette.text));
        if !self.doc.is_empty() {
            ui.label(
                RichText::new(format!(
                    "Now: {} × {} px",
                    self.doc.base.width(),
                    self.doc.base.height()
                ))
                .size(12.0)
                .color(self.palette.subtle),
            );
        }
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::DragValue::new(&mut self.resize_w).range(16..=12000));
            ui.label("×");
            ui.add(egui::DragValue::new(&mut self.resize_h).range(16..=12000));
            if ui.button("Resize").clicked() {
                let (w, h) = (self.resize_w, self.resize_h);
                self.doc.resize_canvas(w, h);
                self.needs_fit = true;
                self.status = format!("Resized to {w}×{h}.");
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button("Rotate CCW").clicked() {
                self.doc.rotate_quarter(false);
                self.needs_fit = true;
            }
            if ui.button("Rotate 180°").clicked() {
                self.doc.rotate_half();
                self.needs_fit = true;
            }
            if ui.button("Rotate CW").clicked() {
                self.doc.rotate_quarter(true);
                self.needs_fit = true;
            }
        });

        ui.label(RichText::new("Border").size(12.0).color(self.palette.subtle));
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::DragValue::new(&mut self.border_thickness).range(1..=120).prefix("px "));
            ui.add(egui::Slider::new(&mut self.border_alpha, 20..=255).text("opacity"));
            if ui.button("Add border").clicked() {
                let c = self.style.color;
                let color = image::Rgba([c.r(), c.g(), c.b(), self.border_alpha]);
                let t = self.border_thickness;
                self.doc.add_border(t, color);
                self.needs_fit = true;
                self.status = "Border added.".into();
            }
        });

        ui.checkbox(&mut self.torn_edges, "Torn edge on cut-out seam");
        ui.label(
            RichText::new("Cut out: use the Cut out tool and drag a band.")
                .size(12.0)
                .color(self.palette.subtle),
        );

        ui.label(RichText::new("Background remover").size(12.0).color(self.palette.subtle));
        ui.add(egui::Slider::new(&mut self.bg_tolerance, 5.0..=150.0).text("Tolerance"));
        if ui.button("Remove background").clicked() {
            let t = self.bg_tolerance;
            self.doc.remove_background(t);
            self.status = "Background made transparent (undo with Ctrl+Z).".into();
        }

        if ui.button("Batch export…").clicked() {
            self.show_batch = true;
        }
    }

    fn batch_export(&mut self) {
        let Some(folder) = self.batch_folder.clone() else {
            self.status = "Choose an export folder first.".into();
            return;
        };
        let mut saved = 0usize;
        let mut used_names = std::collections::HashSet::new();
        for i in 0..self.pages.len() {
            let (title, mut img) = if i == self.active_page {
                if self.doc.is_empty() {
                    continue;
                }
                (self.pages[i].title.clone(), self.doc.flatten())
            } else if let Some(d) = &self.pages[i].doc {
                (self.pages[i].title.clone(), d.flatten())
            } else {
                continue;
            };
            if self.batch_simplify {
                img = crate::redact::simplify(&img, 16);
            }
            if self.batch_redact
                && let Ok(words) = crate::ocr::recognize_words(&img)
            {
                let found = crate::redact::detect(&words);
                let rects: Vec<Rect> = found.iter().map(|f| f.rect).collect();
                crate::redact::apply_black_boxes(&mut img, &rects);
            }
            let base: String = title
                .chars()
                .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
                .collect();
            let mut name = format!("{base}.png");
            let mut n = 2;
            while !used_names.insert(name.clone()) {
                name = format!("{base}_{n}.png");
                n += 1;
            }
            if img.save(folder.join(&name)).is_ok() {
                saved += 1;
            }
        }
        self.status = format!("Batch export: saved {saved} image(s) to {}", folder.display());
    }

    fn capture_panel(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("Screen capture").strong().size(14.0).color(self.palette.text));
        ui.separator();
        let size_text = self
            .capture
            .as_ref()
            .and_then(|c| c.selection())
            .map(|r| format!("Selection: {} × {} px", r.width().round(), r.height().round()))
            .unwrap_or_else(|| "Drag on the screenshot to select a region.".to_string());
        ui.label(RichText::new(size_text).size(12.0).color(self.palette.subtle));
        if self.multiple_areas {
            let n = self.capture.as_ref().map(|c| c.extras.len()).unwrap_or(0);
            ui.label(
                RichText::new(format!(
                    "Multiple areas: drag each one; {n} stored. Enter captures all."
                ))
                .size(12.0)
                .color(self.palette.subtle),
            );
        }
        ui.add_space(8.0);
        if ui
            .add(
                egui::Button::new(RichText::new("Capture selection").strong().color(Color32::BLACK))
                    .fill(ACCENT)
                    .min_size(Vec2::new(ui.available_width(), 28.0)),
            )
            .clicked()
        {
            self.apply_capture(false, ui.ctx());
        }
        if ui.button("Capture full screen").clicked() {
            self.apply_capture(true, ui.ctx());
        }
        if ui.button("Cancel").clicked() {
            self.capture = None;
            self.status = "Capture cancelled.".into();
        }
        ui.separator();
        ui.label(
            RichText::new("Enter applies the selection · Esc cancels")
                .size(12.0)
                .color(self.palette.subtle),
        );
    }

    // ------------------------------------------------------------ canvas

    fn canvas(&mut self, ui: &mut Ui) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(self.palette.canvas_bg))
            .show(ui, |ui| {
                if self.capture.is_some()
                    || self
                        .scrolling
                        .as_ref()
                        .is_some_and(|s| s.screen.is_some() && s.area.is_none())
                {
                    self.capture_canvas(ui);
                    return;
                }
                if self.doc.is_empty() {
                    self.empty_state(ui);
                    return;
                }
                self.editor_canvas(ui);
            });
    }

    fn empty_state(&mut self, ui: &mut Ui) {
        let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        let card = Rect::from_center_size(rect.center(), Vec2::new(460.0, 220.0));
        let painter = ui.painter();
        painter.rect_filled(card, CornerRadius::same(10), self.palette.panel);
        painter.rect_stroke(
            card,
            CornerRadius::same(10),
            Stroke::new(1.0, self.palette.border),
            StrokeKind::Inside,
        );
        painter.text(
            card.center() - Vec2::new(0.0, 62.0),
            Align2::CENTER_CENTER,
            "Nothing to edit yet",
            FontId::proportional(20.0),
            self.palette.text,
        );
        painter.text(
            card.center() - Vec2::new(0.0, 34.0),
            Align2::CENTER_CENTER,
            "Capture your screen, paste an image, or open a file.",
            FontId::proportional(13.0),
            self.palette.subtle,
        );

        let capture_rect =
            Rect::from_center_size(card.center() + Vec2::new(-92.0, 26.0), Vec2::new(170.0, 34.0));
        if ui
            .put(
                capture_rect,
                egui::Button::new(RichText::new("Capture screen").color(Color32::BLACK))
                    .fill(ACCENT),
            )
            .clicked()
        {
            self.start_capture(ui.ctx());
        }
        let open_rect =
            Rect::from_center_size(card.center() + Vec2::new(92.0, 26.0), Vec2::new(170.0, 34.0));
        if ui.put(open_rect, egui::Button::new("Open image…")).clicked() {
            self.open_image();
        }
    }

    fn editor_canvas(&mut self, ui: &mut Ui) {
        let img_size = self.doc.size();
        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let canvas = response.rect;

        match self.canvas_theme.as_str() {
            "light" => {
                painter.rect_filled(canvas, 0.0, Color32::from_rgb(232, 234, 238));
            }
            "checker" => {
                let cell = 18.0;
                let mut row = 0;
                let mut y = canvas.min.y;
                while y < canvas.max.y {
                    let mut col = 0;
                    let mut x = canvas.min.x;
                    while x < canvas.max.x {
                        let c = if (row + col) % 2 == 0 {
                            Color32::from_rgb(205, 208, 214)
                        } else {
                            Color32::from_rgb(238, 240, 244)
                        };
                        painter.rect_filled(
                            Rect::from_min_size(Pos2::new(x, y), Vec2::splat(cell)),
                            0.0,
                            c,
                        );
                        x += cell;
                        col += 1;
                    }
                    y += cell;
                    row += 1;
                }
            }
            _ => {}
        }

        if self.needs_fit {
            let scale = ((canvas.width() - 48.0) / img_size.x)
                .min((canvas.height() - 48.0) / img_size.y)
                .min(1.0)
                .max(0.05);
            self.zoom = scale;
            self.pan = Vec2::ZERO;
            self.needs_fit = false;
        }

        // wheel zoom, anchored under the pointer
        if response.hovered() {
            let scroll = ui.ctx().input(|i| i.smooth_scroll_delta.y);
            if scroll.abs() > 0.1 {
                let pointer = ui
                    .ctx()
                    .input(|i| i.pointer.hover_pos())
                    .unwrap_or(canvas.center());
                let view = self.view(canvas, img_size);
                let img_pt = view.to_image(pointer);
                let new_zoom = (self.zoom * (scroll * 0.0015).exp()).clamp(0.05, 24.0);
                self.zoom = new_zoom;
                let base_origin = canvas.center() - img_size * new_zoom / 2.0;
                self.pan = pointer - img_pt.to_vec2() * new_zoom - base_origin;
            }
        }

        let mut view = self.view(canvas, img_size);
        let pointer_img = response.interact_pointer_pos().map(|p| view.to_image(p));

        // ---- interactions
        if response.drag_started()
            && let Some(p) = pointer_img
        {
            match self.tool {
                Tool::Select => {
                    let alt = ui.input(|i| i.modifiers.alt);
                    self.moving = false;
                    self.panning = false;
                    if alt {
                        self.panning = true;
                    } else if let Some(region) = &self.sel_region
                        && region.bounds.contains(p)
                    {
                        self.sel_moving = true;
                        self.sel_move_from = Some(p);
                        self.sel_move_to = Some(p);
                    } else if self.snap_to_object
                        && let Some(i) = self.doc.hit(p, view.len_to_image(8.0))
                    {
                        // Snap to Object: grab the annotation instead of pixels.
                        if !self.doc.selected.contains(&i) {
                            self.doc.selected = vec![i];
                            self.doc.push_undo();
                        }
                        self.moving = true;
                    } else {
                        self.sel_region = None;
                        match self.sel_shape {
                            SelShape::Rect | SelShape::Ellipse => {
                                self.draft = Some(Draft::SelRect { start: p, current: p })
                            }
                            SelShape::Freehand => {
                                self.draft = Some(Draft::SelFree { points: vec![p] })
                            }
                            SelShape::Polygon => {}
                        }
                    }
                }
                Tool::Crop => self.draft = Some(Draft::Crop { start: p, current: p }),
                Tool::Callout | Tool::Spotlight | Tool::Magnify | Tool::CutOut => {
                    self.draft = Some(Draft::Crop { start: p, current: p })
                }
                Tool::Blur => self.draft = Some(Draft::Blur { start: p, current: p }),
                Tool::MoveRegion => {
                    if self.move_area.is_some_and(|a| a.contains(p)) {
                        self.move_from = Some(p);
                        self.move_to = Some(p);
                    } else {
                        self.draft = Some(Draft::Crop { start: p, current: p });
                    }
                }
                Tool::Pen => self.draft = Some(Draft::Pen { points: vec![p] }),
                Tool::Lasso => self.draft = Some(Draft::Lasso { points: vec![p] }),
                Tool::Arrow | Tool::Line | Tool::BoxShape | Tool::Ellipse | Tool::Highlight => {
                    self.draft = Some(Draft::Shape { start: p, current: p })
                }
                _ => {}
            }
        }

        if response.dragged() {
            if self.panning {
                self.pan += response.drag_delta();
            } else if let Some(p) = pointer_img {
                match &mut self.draft {
                    Some(Draft::Shape { current, .. })
                    | Some(Draft::Crop { current, .. })
                    | Some(Draft::Blur { current, .. }) => *current = p,
                    Some(Draft::Pen { points }) => {
                        if points
                            .last()
                            .is_none_or(|l| l.distance(p) > view.len_to_image(2.5))
                        {
                            points.push(p);
                        }
                    }
                    Some(Draft::Lasso { points }) => {
                        if points
                            .last()
                            .is_none_or(|l| l.distance(p) > view.len_to_image(2.5))
                        {
                            points.push(p);
                        }
                    }
                    Some(Draft::SelRect { current, .. }) => *current = p,
                    Some(Draft::SelFree { points }) => {
                        if points
                            .last()
                            .is_none_or(|l| l.distance(p) > view.len_to_image(2.5))
                        {
                            points.push(p);
                        }
                    }
                    None => {}
                }
                if self.moving
                    && self.tool == Tool::Select
                {
                    let idxs: Vec<usize> = self.doc.selected.clone();
                    if !idxs.is_empty() {
                        let d = view.screen_vec_to_image(response.drag_delta());
                        for i in idxs {
                            if i < self.doc.annotations.len() {
                                self.doc.annotations[i].translate(d);
                            }
                        }
                    }
                }
                if self.move_from.is_some() {
                    self.move_to = Some(p);
                }
                if self.sel_moving {
                    self.sel_move_to = Some(p);
                }
            }
        }

        if response.drag_stopped() {
            if self.tool == Tool::MoveRegion {
                if let (Some(area), Some(from), Some(to)) = (self.move_area, self.move_from, self.move_to) {
                    let offset = to - from;
                    if offset.length() > 2.0 {
                        self.doc.move_region(area, offset);
                        self.move_area = Some(area.translate(offset));
                        self.status = "Area moved.".into();
                    }
                }
                self.move_from = None;
                self.move_to = None;
                match self.draft.take() {
                    Some(Draft::Crop { start, current }) => {
                        let r = Rect::from_two_pos(start, current)
                            .intersect(Rect::from_min_size(Pos2::ZERO, img_size));
                        if r.width() > 8.0 && r.height() > 8.0 {
                            self.move_area = Some(r);
                            self.status = "Area selected — drag inside it to move it.".into();
                        }
                    }
                    _ => {}
                }
                self.moving = false;
                self.panning = false;
            } else {
            match self.draft.take() {
                Some(Draft::Shape { start, current }) => {
                    if start.distance(current) > view.len_to_image(4.0) {
                        let ann = self.make_shape(start, current);
                        self.doc.push_undo();
                        self.doc.annotations.push(ann);
                        self.doc.selected = vec![self.doc.annotations.len() - 1];
                    }
                }
                Some(Draft::Pen { points }) => {
                    if points.len() >= 2 {
                        self.doc.push_undo();
                        self.doc.annotations.push(Annotation::Pen {
                            points,
                            color: self.style.color,
                            width: self.style.width,
                        });
                        self.doc.selected = vec![self.doc.annotations.len() - 1];
                    }
                }
                Some(Draft::Lasso { points }) => {
                    if points.len() >= 3 {
                        let poly: Vec<(f32, f32)> = points.iter().map(|p| (p.x, p.y)).collect();
                        let idxs = crate::document::lasso_select_indices(&self.doc.annotations, &poly);
                        if idxs.is_empty() {
                            self.status = "Lasso: nothing inside the shape.".into();
                        } else {
                            self.doc.selected = idxs.clone();
                            self.status = format!("Lasso: {} item(s) selected.", idxs.len()).into();
                        }
                    }
                }
                Some(Draft::SelRect { start, current }) => {
                    let r = Rect::from_two_pos(start, current)
                        .intersect(Rect::from_min_size(Pos2::ZERO, img_size));
                    if r.width() > 3.0 && r.height() > 3.0 {
                        let pts = match self.sel_shape {
                            SelShape::Ellipse => sel_ellipse_points(r, 48),
                            _ => vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()],
                        };
                        self.sel_region = Some(SelRegion { points: pts, bounds: r });
                        self.status = format!(
                            "Selection: {} × {} px",
                            r.width().round() as i32,
                            r.height().round() as i32
                        )
                        .into();
                    }
                }
                Some(Draft::SelFree { points }) => {
                    if points.len() >= 3 {
                        let bounds = points_bounds(&points);
                        if bounds.width() > 3.0 && bounds.height() > 3.0 {
                            self.sel_region = Some(SelRegion { points, bounds });
                            self.status = format!(
                                "Selection: {} × {} px",
                                bounds.width().round() as i32,
                                bounds.height().round() as i32
                            )
                            .into();
                        }
                    }
                }
                Some(Draft::Crop { start, current }) => {
                    let r = Rect::from_two_pos(start, current)
                        .intersect(Rect::from_min_size(Pos2::ZERO, img_size));
                    if r.width() > 3.0 && r.height() > 3.0 {
                        match self.tool {
                            Tool::Callout => {
                                self.doc.push_undo();
                                self.doc.annotations.push(Annotation::Callout {
                                    tail_to: Pos2::new(
                                        r.center().x,
                                        (r.max.y + 48.0).min(img_size.y),
                                    ),
                                    rect: r,
                                    text: "Callout".into(),
                                    color: self.style.color,
                                    font_size: self.style.font_size,
                                    font_family: self.style.font_family.clone(),
                                });
                                self.doc.selected = vec![self.doc.annotations.len() - 1];
                            }
                            Tool::Spotlight => {
                                self.doc.push_undo();
                                self.doc.annotations.push(Annotation::Spotlight {
                                    rect: r,
                                    alpha: self.style.spotlight_alpha,
                                });
                                self.doc.selected = vec![self.doc.annotations.len() - 1];
                            }
                            Tool::Magnify => {
                                let rad = self.style.magnify_radius;
                                let cx = if img_size.x > rad * 2.0 {
                                    (r.max.x + rad).clamp(rad, img_size.x - rad)
                                } else {
                                    img_size.x / 2.0
                                };
                                self.doc.push_undo();
                                self.doc.annotations.push(Annotation::Magnify {
                                    source: r,
                                    dest_center: Pos2::new(cx, r.center().y),
                                    radius: rad,
                                    color: self.style.color,
                                });
                                self.doc.selected = vec![self.doc.annotations.len() - 1];
                            }
                            Tool::CutOut => {
                                let horizontal = r.width() >= r.height();
                                self.doc
                                    .cut_out_band(r, horizontal, self.torn_edges);
                                self.status = "Band cut out.".into();
                            }
                            _ => self.crop_pending = Some(r),
                        }
                    }
                }
                Some(Draft::Blur { start, current }) => {
                    let r = Rect::from_two_pos(start, current)
                        .intersect(Rect::from_min_size(Pos2::ZERO, img_size));
                    if r.width() > 3.0 && r.height() > 3.0 {
                        self.doc
                            .blur_region(r, self.style.blur_strength, self.style.pixelate);
                    }
                }
                None => {}
            }
            if self
                .doc
                .selected
                .iter()
                .filter_map(|&i| self.doc.annotations.get(i))
                .any(|a| matches!(a, Annotation::Magnify { .. }))
            {
                self.magnify_cache = None;
            }
            if self.sel_moving {
                if let (Some(region), Some(from), Some(to)) =
                    (self.sel_region.clone(), self.sel_move_from, self.sel_move_to)
                {
                    let offset = to - from;
                    if offset.length() > 2.0 {
                        let poly: Vec<(f32, f32)> =
                            region.points.iter().map(|p| (p.x, p.y)).collect();
                        if self
                            .doc
                            .move_region_masked(&poly, region.bounds, offset, self.sel_autofill)
                        {
                            let points: Vec<Pos2> =
                                region.points.iter().map(|p| *p + offset).collect();
                            self.sel_region = Some(SelRegion {
                                points,
                                bounds: region.bounds.translate(offset),
                            });
                            self.status = "Selection moved.".into();
                        }
                    }
                }
                self.sel_moving = false;
                self.sel_move_from = None;
                self.sel_move_to = None;
            }
            self.moving = false;
            self.panning = false;
            }
        }

        if response.clicked()
            && let Some(p) = pointer_img
        {
            match self.tool {
                Tool::Text => {
                    self.doc.push_undo();
                    self.doc.annotations.push(Annotation::Text {
                        pos: p,
                        text: "Text".into(),
                        color: self.style.color,
                        size: self.style.font_size,
                        font_family: self.style.font_family.clone(),
                    });
                    let idx = self.doc.annotations.len() - 1;
                    self.doc.selected = vec![idx];
                    self.text_edit_target = Some(idx);
                }
                Tool::Step => {
                    self.doc.push_undo();
                    self.doc.annotations.push(Annotation::Step {
                        center: p,
                        number: self.step_next,
                        color: self.style.color,
                        radius: self.style.step_radius,
                    });
                    self.step_next += 1;
                    self.doc.selected = vec![self.doc.annotations.len() - 1];
                }
                Tool::Stamp => {
                    self.doc.push_undo();
                    self.doc.annotations.push(Annotation::Stamp {
                        center: p,
                        glyph: self.style.stamp_glyph.clone(),
                        color: self.style.color,
                        size: self.style.step_radius * 2.2,
                    });
                    self.doc.selected = vec![self.doc.annotations.len() - 1];
                }
                Tool::Select => {
                    if self.sel_shape == SelShape::Polygon {
                        if response.double_clicked() {
                            if self.poly_points.len() >= 3 {
                                let bounds = points_bounds(&self.poly_points);
                                self.sel_region = Some(SelRegion {
                                    points: self.poly_points.clone(),
                                    bounds,
                                });
                                self.status = format!(
                                    "Selection: {} × {} px",
                                    bounds.width().round() as i32,
                                    bounds.height().round() as i32
                                )
                                .into();
                            }
                            self.poly_points.clear();
                        } else {
                            self.poly_points.push(p);
                        }
                    } else {
                        let hit = self.doc.hit(p, view.len_to_image(6.0));
                        self.doc.selected = hit.into_iter().collect();
                        if hit.is_none() {
                            self.sel_region = None;
                        }
                    }
                }
                _ => {}
            }
        }

        if response.double_clicked()
            && let Some(p) = pointer_img
            && !(self.tool == Tool::Select && self.sel_shape == SelShape::Polygon)
        {
            let hit = self.doc.hit(p, view.len_to_image(6.0));
            self.doc.selected = hit.into_iter().collect();
            if self.tool == Tool::Select {
                if let Some(idx) = hit {
                    if matches!(
                        self.doc.annotations.get(idx),
                        Some(Annotation::Text { .. }) | Some(Annotation::Callout { .. })
                    ) {
                        self.text_edit_target = Some(idx);
                    }
                }
            }
        }

        if response.hovered() {
            ui.ctx().set_cursor_icon(match self.tool {
                Tool::Select => {
                    if self.moving {
                        CursorIcon::Grabbing
                    } else {
                        CursorIcon::Default
                    }
                }
                _ => CursorIcon::Crosshair,
            });
        }

        // ---- drawing
        view = self.view(canvas, img_size);
        let img_rect = view.rect_to_screen(Rect::from_min_size(Pos2::ZERO, img_size));
        painter.rect_filled(
            img_rect.translate(Vec2::new(0.0, 5.0)).expand(2.0),
            CornerRadius::same(2),
            Color32::from_black_alpha(90),
        );
        if let Some(tex) = &self.texture {
            painter.image(
                tex.id(),
                img_rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        painter.rect_stroke(
            img_rect,
            CornerRadius::ZERO,
            Stroke::new(1.0, Color32::from_gray(70)),
            StrokeKind::Outside,
        );

        for a in &self.doc.annotations {
            a.draw(&painter, &view);
        }

        // Magnifier lens previews (cached textures, circular alpha).
        let has_magnify = self
            .doc
            .annotations
            .iter()
            .any(|a| matches!(a, Annotation::Magnify { .. }));
        if has_magnify && !self.moving {
            if self.magnify_cache.is_none() {
                let mut built = Vec::new();
                for a in &self.doc.annotations {
                    if let Annotation::Magnify {
                        source,
                        dest_center,
                        radius,
                        color,
                    } = a
                    {
                        let preview = crate::flatten::magnify_preview(
                            &self.doc.base,
                            *source,
                            *dest_center,
                            *radius,
                            *color,
                        );
                        let tex = ui.ctx().load_texture(
                            format!(
                                "magnify-{}-{}-{}",
                                source.min.x.round(),
                                dest_center.x.round(),
                                radius.round()
                            ),
                            capture::color_image(&preview),
                            TextureOptions::LINEAR,
                        );
                        built.push((tex, *dest_center, *radius));
                    }
                }
                self.magnify_cache = Some(built);
            }
            if let Some(cache) = &self.magnify_cache {
                for (tex, center, radius) in cache {
                    let rect_img = Rect::from_center_size(*center, Vec2::splat(radius * 2.0));
                    let rect_screen = view.rect_to_screen(rect_img);
                    painter.image(
                        tex.id(),
                        rect_screen,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
            }
        }

        for &i in &self.doc.selected {
            if let Some(a) = self.doc.annotations.get(i) {
                let r = view.rect_to_screen(a.bounds()).expand(4.0);
                painter.rect_stroke(
                    r,
                    CornerRadius::same(2),
                    Stroke::new(1.2, ACCENT),
                    StrokeKind::Outside,
                );
                for corner in [r.left_top(), r.right_top(), r.left_bottom(), r.right_bottom()] {
                    painter.rect_filled(
                        Rect::from_center_size(corner, Vec2::splat(6.0)),
                        CornerRadius::same(1),
                        ACCENT,
                    );
                }
            }
        }

        match &self.draft {
            Some(Draft::Shape { start, current }) => {
                self.make_shape(*start, *current).draw(&painter, &view);
            }
            Some(Draft::Pen { points }) => {
                if points.len() >= 2 {
                    let pts: Vec<Pos2> = points.iter().map(|p| view.to_screen(*p)).collect();
                    painter.add(Shape::line(
                        pts,
                        Stroke::new((self.style.width * view.scale).max(1.0), self.style.color),
                    ));
                }
            }
            Some(Draft::Lasso { points }) => {
                if points.len() >= 2 {
                    let pts: Vec<Pos2> = points.iter().map(|p| view.to_screen(*p)).collect();
                    painter.add(Shape::line(
                        pts,
                        Stroke::new((self.style.width * view.scale).max(1.0), self.style.color),
                    ));
                }
            }
            Some(Draft::SelRect { start, current }) => {
                let r = view.rect_to_screen(Rect::from_two_pos(*start, *current));
                match self.sel_shape {
                    SelShape::Ellipse => {
                        let pts: Vec<Pos2> = sel_ellipse_points(r, 48);
                        painter.extend(Shape::dashed_line(&pts, Stroke::new(1.5, ACCENT), 6.0, 4.0));
                    }
                    _ => dashed_rect(&painter, r),
                }
            }
            Some(Draft::SelFree { points }) => {
                if points.len() >= 2 {
                    let pts: Vec<Pos2> = points.iter().map(|p| view.to_screen(*p)).collect();
                    painter.add(Shape::line(pts, Stroke::new(1.5, ACCENT)));
                }
            }
            Some(Draft::Crop { start, current }) | Some(Draft::Blur { start, current }) => {
                let r = view.rect_to_screen(Rect::from_two_pos(*start, *current));
                dim_outside(&painter, canvas, r);
                painter.rect_stroke(
                    r,
                    CornerRadius::ZERO,
                    Stroke::new(1.5, ACCENT),
                    StrokeKind::Inside,
                );
            }
            None => {}
        }

        if let Some(region) = &self.sel_region {
            let mut pts: Vec<Pos2> = region.points.iter().map(|p| view.to_screen(*p)).collect();
            if pts.len() >= 3 {
                pts.push(pts[0]);
                painter.extend(Shape::dashed_line(&pts, Stroke::new(1.5, ACCENT), 6.0, 4.0));
            }
            if self.sel_moving
                && let (Some(from), Some(to)) = (self.sel_move_from, self.sel_move_to)
            {
                let off = to - from;
                let mut ghost: Vec<Pos2> =
                    region.points.iter().map(|p| view.to_screen(*p + off)).collect();
                if ghost.len() >= 3 {
                    ghost.push(ghost[0]);
                    painter.extend(Shape::dashed_line(
                        &ghost,
                        Stroke::new(1.5, Color32::from_rgba_unmultiplied(242, 123, 27, 200)),
                        6.0,
                        4.0,
                    ));
                }
            }
        }
        if self.tool == Tool::Select && !self.poly_points.is_empty() {
            let pts: Vec<Pos2> = self.poly_points.iter().map(|p| view.to_screen(*p)).collect();
            if pts.len() >= 2 {
                painter.add(Shape::line(pts.clone(), Stroke::new(1.5, ACCENT)));
            }
            for p in &pts {
                painter.circle_filled(*p, 3.0, ACCENT);
            }
        }

        if self.tool == Tool::MoveRegion
            && let Some(area) = self.move_area
        {
            let src = view.rect_to_screen(area);
            painter.rect_stroke(
                src,
                CornerRadius::ZERO,
                Stroke::new(1.5, ACCENT),
                StrokeKind::Inside,
            );
            if let (Some(from), Some(to)) = (self.move_from, self.move_to) {
                let off = to - from;
                let dst = view.rect_to_screen(area.translate(off));
                painter.rect_filled(dst, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(242, 123, 27, 70));
                painter.rect_stroke(
                    dst,
                    CornerRadius::ZERO,
                    Stroke::new(1.5, ACCENT),
                    StrokeKind::Inside,
                );
            }
        }

        if let Some(r) = self.crop_pending {
            let rs = view.rect_to_screen(r);
            dim_outside(&painter, canvas, rs);
            painter.rect_stroke(
                rs,
                CornerRadius::ZERO,
                Stroke::new(1.5, ACCENT),
                StrokeKind::Inside,
            );
            painter.text(
                rs.left_top() + Vec2::new(4.0, -18.0),
                Align2::LEFT_BOTTOM,
                format!("{} × {}", r.width().round(), r.height().round()),
                FontId::proportional(12.0),
                ACCENT,
            );
        }
    }

    fn capture_canvas(&mut self, ui: &mut Ui) {
        // Scrolling capture, phase 1: pick the area on the frozen screen.
        if self.scrolling.is_some() && self.capture.is_none() {
            let picking = self
                .scrolling
                .as_ref()
                .is_some_and(|s| s.screen.is_some() && s.area.is_none());
            if picking {
                let (response, painter) =
                    ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
                let canvas = response.rect;
                let (screen_size, tex_id) = {
                    let sc = self.scrolling.as_ref().unwrap();
                    let screen = sc.screen.as_ref().unwrap();
                    (
                        Vec2::new(screen.width() as f32, screen.height() as f32),
                        sc.texture.as_ref().unwrap().id(),
                    )
                };
                let scale = ((canvas.width() - 32.0) / screen_size.x)
                    .min((canvas.height() - 32.0) / screen_size.y)
                    .min(1.0);
                let view = View {
                    origin: canvas.center() - screen_size * scale / 2.0,
                    scale,
                };
                let img_rect =
                    view.rect_to_screen(Rect::from_min_size(Pos2::ZERO, screen_size));
                painter.image(
                    tex_id,
                    img_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
                let pointer_img = response.interact_pointer_pos().map(|p| {
                    view.to_image(p)
                        .clamp(Pos2::ZERO, Pos2::new(screen_size.x, screen_size.y))
                });
                let sc = self.scrolling.as_mut().unwrap();
                if response.drag_started() {
                    sc.drag_start = pointer_img;
                    sc.drag_end = pointer_img;
                }
                if response.dragged() {
                    sc.drag_end = pointer_img;
                }
                if response.drag_stopped()
                    && let Some(sel) = sc.selection()
                {
                    // `sel` is in image pixels; grab_region wants logical points.
                    let ppp = ui.ctx().pixels_per_point().max(0.01);
                    sc.area = Some(Rect::from_min_max(
                        sel.min / ppp,
                        sel.max / ppp,
                    ));
                    self.status =
                        "Area chosen — scroll the content underneath, then press Enter.".into();
                }
                if let (Some(a), Some(b)) = (sc.drag_start, sc.drag_end) {
                    let sel = view.rect_to_screen(Rect::from_two_pos(a, b));
                    dim_outside(&painter, img_rect, sel);
                    painter.rect_stroke(
                        sel,
                        CornerRadius::ZERO,
                        Stroke::new(1.5, ACCENT),
                        StrokeKind::Inside,
                    );
                } else {
                    painter.text(
                        img_rect.center_top() + Vec2::new(0.0, 18.0),
                        Align2::CENTER_TOP,
                        "Scrolling capture: drag to choose the area",
                        FontId::proportional(14.0),
                        Color32::WHITE,
                    );
                }
                return;
            }
            return;
        }

        let Some(cap) = &mut self.capture else {
            return;
        };
        let screen_size = Vec2::new(cap.screen.width() as f32, cap.screen.height() as f32);
        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let canvas = response.rect;
        let scale = ((canvas.width() - 32.0) / screen_size.x)
            .min((canvas.height() - 32.0) / screen_size.y)
            .min(1.0);
        let view = View {
            origin: canvas.center() - screen_size * scale / 2.0,
            scale,
        };
        let img_rect = view.rect_to_screen(Rect::from_min_size(Pos2::ZERO, screen_size));
        painter.image(
            cap.texture.id(),
            img_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );

        let pointer_img = response.interact_pointer_pos().map(|p| {
            view.to_image(p)
                .clamp(Pos2::ZERO, Pos2::new(screen_size.x, screen_size.y))
        });
        if response.drag_started() {
            cap.drag_start = pointer_img;
            cap.drag_end = pointer_img;
        }
        if response.dragged() {
            cap.drag_end = pointer_img;
        }
        if response.drag_stopped() && self.multiple_areas {
            if let Some(sel) = cap.selection() {
                cap.extras.push(sel);
                cap.last_extra = Some(sel);
                cap.drag_start = None;
                cap.drag_end = None;
            }
        }

        // Previously chosen multiple areas.
        for er in &cap.extras {
            let sel = view.rect_to_screen(*er);
            painter.rect_stroke(
                sel,
                CornerRadius::ZERO,
                Stroke::new(1.5, ACCENT),
                StrokeKind::Inside,
            );
            painter.text(
                sel.left_top() + Vec2::new(4.0, -18.0),
                Align2::LEFT_BOTTOM,
                format!("{} × {}", er.width().round(), er.height().round()),
                FontId::proportional(12.0),
                ACCENT,
            );
        }

        if let (Some(a), Some(b)) = (cap.drag_start, cap.drag_end) {
            let sel = view.rect_to_screen(Rect::from_two_pos(a, b));
            dim_outside(&painter, img_rect, sel);
            painter.rect_stroke(
                sel,
                CornerRadius::ZERO,
                Stroke::new(1.5, ACCENT),
                StrokeKind::Inside,
            );
            painter.text(
                sel.left_top() + Vec2::new(4.0, -18.0),
                Align2::LEFT_BOTTOM,
                format!("{} × {}", (b.x - a.x).abs().round(), (b.y - a.y).abs().round()),
                FontId::proportional(12.0),
                ACCENT,
            );
        } else {
            painter.text(
                img_rect.center_top() + Vec2::new(0.0, 18.0),
                Align2::CENTER_TOP,
                "Drag to select a region · Enter captures · Esc cancels",
                FontId::proportional(14.0),
                Color32::WHITE,
            );
        }
    }
}

impl eframe::App for SnagApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.theme_mode == "system" {
            let want_light = ctx.theme() == egui::Theme::Light;
            if want_light != self.is_light_theme() {
                self.palette = setup_theme(&ctx, "system");
            }
        }
        self.screenshot_tick(&ctx);
        self.pending_tick(&ctx);
        self.scrolling_tick(&ctx);
        self.interval_tick(&ctx);
        self.recording_tick(&ctx);
        self.recorder_tick(&ctx);
        self.poll_printer(&ctx);
        self.clipboard_tick(&ctx);
        self.update_tick(&ctx);

        let dropped: Option<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .first()
                .map(|f| f.path().to_path_buf())
                .filter(|p| !p.as_os_str().is_empty())
        });
        if let Some(path) = dropped {
            self.open_path(path);
        }

        self.shortcuts(&ctx);
        #[cfg(target_os = "macos")]
        self.poll_mac_menu(&ctx);
        self.top_bar(ui);
        self.tool_strip(ui);

        if self.doc.take_dirty() {
            self.texture_dirty = true;
            self.pages[self.active_page].thumb_dirty = true;
            self.magnify_cache = None;
        }
        self.ensure_texture(&ctx);

        self.status_bar(ui);
        self.filmstrip(ui);
        self.properties_panel(ui);
        self.canvas(ui);

        if let Some(i) = self.confirm_close {
            let mut choice = 0u8; // 0 = nothing, 1 = save, 2 = discard, 3 = cancel
            egui::Window::new("Close page?")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(&ctx, |ui| {
                    ui.label(format!("Page {} has unsaved changes.", i + 1));
                    ui.label("Save them before closing?");
                    ui.horizontal(|ui| {
                        if ui.button("Save").clicked() {
                            choice = 1;
                        }
                        if ui.button("Don't save").clicked() {
                            choice = 2;
                        }
                        if ui.button("Cancel").clicked() {
                            choice = 3;
                        }
                    });
                });
            match choice {
                1 => {
                    self.switch_page(i);
                    if self.save_image(false) {
                        self.close_page(i);
                    }
                    self.confirm_close = None;
                }
                2 => {
                    self.close_page(i);
                    self.confirm_close = None;
                }
                3 => self.confirm_close = None,
                _ => {}
            }
        }

        if self.gif_trim.is_some() {
            let mut trim = self.gif_trim.take().unwrap();
            let n = trim.frames.len();
            let total: Duration = trim.frames.iter().map(|f| f.1).sum();
            let mut close_trim = false;
            let mut save_trim = false;
            let mut save_frame = false;
            egui::Window::new("Trim GIF")
                .collapsible(false)
                .resizable(true)
                .default_width(480.0)
                .show(&ctx, |ui| {
                    ui.label(format!("{} — {} frames, {:.1}s total", trim.name, n, total.as_secs_f32()));
                    ui.add(egui::Slider::new(&mut trim.start, 0..=n.saturating_sub(1)).text("Start frame"));
                    if trim.end <= trim.start {
                        trim.end = trim.start + 1;
                    }
                    ui.add(egui::Slider::new(&mut trim.end, 1..=n).text("End frame (exclusive)"));
                    let need_preview = trim.preview.as_ref().is_none_or(|(i, _)| *i != trim.start);
                    if need_preview && trim.start < n {
                        let img = &trim.frames[trim.start].0;
                        let tex = ctx.load_texture(
                            format!("gif-preview-{}", trim.start),
                            capture::color_image(img),
                            TextureOptions::LINEAR,
                        );
                        trim.preview = Some((trim.start, tex));
                    }
                    if let Some((_, tex)) = &trim.preview {
                        let size = tex.resolution_vec2();
                        let scale = (420.0 / size.x).min(260.0 / size.y).min(1.0);
                        ui.image((tex.id(), size * scale));
                    }
                    ui.horizontal(|ui| {
                        if ui.button("Save trimmed GIF…").clicked() {
                            save_trim = true;
                        }
                        if ui.button("Save frame as image").clicked() {
                            save_frame = true;
                        }
                        if ui.button("Close").clicked() {
                            close_trim = true;
                        }
                    });
                });
            if save_trim {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("GIF animation", &["gif"])
                    .set_file_name("trimmed.gif")
                    .save_file()
                {
                    let slice = &trim.frames[trim.start.min(n)..trim.end.max(trim.start).min(n)];
                    match crate::recorder::encode_gif_delays(slice, &path) {
                        Ok(_) => self.status = format!("Trimmed GIF saved to {}", path.display()),
                        Err(e) => self.status = e,
                    }
                }
            }
            if save_frame && trim.start < n {
                let img = trim.frames[trim.start].0.clone();
                self.push_page(Document::new(img), format!("Frame {}", trim.start + 1));
                self.status = format!("Frame {} saved as a page.", trim.start + 1);
            }
            if !close_trim {
                self.gif_trim = Some(trim);
            }
        }

        if self.show_library {
            self.library_window(ui);
        }
        if self.show_settings {
            self.settings_window(ui);
        }

        if let Some(idx) = self.text_edit_target {
            let kind = match self.doc.annotations.get(idx) {
                Some(Annotation::Text { .. }) => 1,
                Some(Annotation::Callout { .. }) => 2,
                _ => 0,
            };
            if kind == 0 {
                self.text_edit_target = None;
            } else {
                let mut open = true;
                let mut changed = false;
                let mut close = false;
                let title = if kind == 1 { "Edit text" } else { "Edit callout" };
                egui::Window::new(title)
                    .collapsible(false)
                    .resizable(true)
                    .default_width(340.0)
                    .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                    .open(&mut open)
                    .show(&ctx, |ui| {
                        if kind == 1 {
                            if let Some(Annotation::Text { text, size, font_family, .. }) = self.doc.annotations.get_mut(idx) {
                                changed |= ui.add(egui::TextEdit::multiline(text).desired_rows(5).desired_width(f32::INFINITY).hint_text("Type text here…")).changed();
                                changed |= ui.add(egui::Slider::new(size, 6.0..=120.0).text("Size")).changed();
                                egui::ComboBox::from_id_salt("popup_text_font")
                                    .selected_text(if font_family.is_empty() { "Default" } else { font_family.as_str() })
                                    .show_ui(ui, |ui| {
                                        for name in crate::annotation::FONT_FAMILIES {
                                            let val = if *name == "Default" { "" } else { *name };
                                            if ui.selectable_label(font_family.as_str() == val, *name).clicked() {
                                                *font_family = val.to_string();
                                                changed = true;
                                            }
                                        }
                                    });
                            }
                        } else if let Some(Annotation::Callout { text, font_size, font_family, .. }) = self.doc.annotations.get_mut(idx) {
                            changed |= ui.add(egui::TextEdit::multiline(text).desired_rows(4).desired_width(f32::INFINITY).hint_text("Callout text…")).changed();
                            changed |= ui.add(egui::Slider::new(font_size, 8.0..=96.0).text("Size")).changed();
                            egui::ComboBox::from_id_salt("popup_callout_font")
                                .selected_text(if font_family.is_empty() { "Default" } else { font_family.as_str() })
                                .show_ui(ui, |ui| {
                                    for name in crate::annotation::FONT_FAMILIES {
                                        let val = if *name == "Default" { "" } else { *name };
                                        if ui.selectable_label(font_family.as_str() == val, *name).clicked() {
                                            *font_family = val.to_string();
                                            changed = true;
                                        }
                                    }
                                });
                        }
                        if ui.button("Done").clicked() { close = true; }
                    });
                if changed { self.doc.mark_edited(); }
                if !open || close { self.text_edit_target = None; }
            }
        }

        if self.show_publish {
            let mut close_publish = false;
            let mut do_publish = false;
            egui::Window::new("Publish share link (GitHub)")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(&ctx, |ui| {
                    ui.label("Publishes the current page as a PNG into your GitHub repo and copies its raw link.");
                    ui.label(RichText::new("Requires the GitHub CLI (gh), signed in.").size(12.0).color(self.palette.subtle));
                    ui.horizontal(|ui| {
                        ui.label("Repo");
                        ui.add(egui::TextEdit::singleline(&mut self.publish_repo).desired_width(180.0));
                    });
                    ui.horizontal(|ui| {
                        ui.label("Branch");
                        ui.add(egui::TextEdit::singleline(&mut self.publish_branch).desired_width(110.0));
                    });
                    ui.horizontal(|ui| {
                        if ui.button("Publish").clicked() {
                            do_publish = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close_publish = true;
                        }
                    });
                });
            if do_publish {
                self.publish_github();
                self.show_publish = false;
            }
            if close_publish {
                self.show_publish = false;
            }
        }

        if self.show_batch {
            let mut close_batch = false;
            let mut do_export = false;
            let mut choose_folder = false;
            egui::Window::new("Batch export")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(&ctx, |ui| {
                    ui.label(format!("Pages: {}", self.pages.len()));
                    ui.horizontal(|ui| {
                        if ui.button("Choose folder…").clicked() {
                            choose_folder = true;
                        }
                        ui.label(
                            self.batch_folder
                                .as_ref()
                                .map(|p| p.display().to_string())
                                .unwrap_or_else(|| "(none chosen)".into()),
                        );
                    });
                    ui.checkbox(&mut self.batch_simplify, "Simplify (posterize) every page");
                    ui.checkbox(&mut self.batch_redact, "Smart-redact every page");
                    ui.horizontal(|ui| {
                        if ui.button("Export all pages").clicked() {
                            do_export = true;
                        }
                        if ui.button("Close").clicked() {
                            close_batch = true;
                        }
                    });
                });
            if choose_folder
                && let Some(p) = rfd::FileDialog::new().pick_folder()
            {
                self.batch_folder = Some(p);
            }
            if do_export {
                self.batch_export();
            }
            if close_batch {
                self.show_batch = false;
            }
        }

        if self.show_ocr {
            let mut window_open = true;
            let mut close_clicked = false;
            let mut copy_ocr = false;
            let mut insert_ocr = false;
            egui::Window::new("Recognized text")
                .collapsible(false)
                .resizable(true)
                .default_width(420.0)
                .open(&mut window_open)
                .show(&ctx, |ui| {
                    if let Some(text) = &self.ocr_text {
                        ui.add(
                            egui::TextEdit::multiline(&mut text.clone())
                                .desired_width(400.0)
                                .desired_rows(10),
                        );
                        ui.horizontal(|ui| {
                            if ui.button("Copy").clicked() {
                                copy_ocr = true;
                            }
                            if ui.button("Insert as text").clicked() {
                                insert_ocr = true;
                            }
                            if ui.button("Close").clicked() {
                                close_clicked = true;
                            }
                        });
                    }
                });
            if copy_ocr
                && let Some(text) = &self.ocr_text
                && let Ok(mut cb) = arboard::Clipboard::new()
            {
                let _ = cb.set_text(text.clone());
                self.status = "Recognized text copied.".into();
            }
            if insert_ocr
                && let Some(text) = self.ocr_text.clone()
            {
                self.doc.push_undo();
                self.doc.annotations.push(Annotation::Text {
                    pos: Pos2::new(24.0, 24.0),
                    text,
                    color: self.style.color,
                    size: self.style.font_size,
                    font_family: self.style.font_family.clone(),
                });
                self.doc.selected = vec![self.doc.annotations.len() - 1];
                self.status = "Recognized text inserted.".into();
                close_clicked = true;
            }
            if !window_open || close_clicked {
                self.show_ocr = false;
            }
        }

        if self.show_window_picker {
            let mut close_picker = false;
            let mut picked: Option<usize> = None;
            let mut refresh = false;
            egui::Window::new("Capture a window")
                .collapsible(false)
                .resizable(true)
                .default_width(440.0)
                .open(&mut self.show_window_picker)
                .show(&ctx, |ui| {
                    if ui.button("Refresh list").clicked() {
                        refresh = true;
                    }
                    ui.separator();
                    egui::ScrollArea::vertical()
                        .max_height(320.0)
                        .show(ui, |ui| {
                            if self.window_list.is_empty() {
                                ui.label("No capturable windows found.");
                            }
                            for (i, w) in self.window_list.iter().enumerate() {
                                if ui
                                    .button(format!("{}  ({}×{})", w.title, w.width, w.height))
                                    .clicked()
                                {
                                    picked = Some(i);
                                }
                            }
                        });
                    if ui.button("Close").clicked() {
                        close_picker = true;
                    }
                });
            if refresh {
                self.window_list = capture::list_windows();
            }
            if let Some(i) = picked {
                match capture::grab_window(i) {
                    Ok(mut img) => {
                        if self.capture_cursor == capture::CursorShape::Arrow {
                            let (w, h) = (img.width(), img.height());
                            capture::draw_cursor(
                                &mut img,
                                Pos2::new(w as f32 / 2.0, h as f32 / 2.0),
                                self.cursor_size,
                            );
                        }
                        let title = self
                            .window_list
                            .get(i)
                            .map(|w| w.title.clone())
                            .unwrap_or_else(|| "Window".into());
                        let (w, h) = (img.width(), img.height());
                        self.push_page(Document::new(img), format!("{title} {w}×{h}"));
                        self.status = format!("Captured window: {title}.");
                        self.show_window_picker = false;
                    }
                    Err(e) => self.status = e,
                }
            }
            if close_picker {
                self.show_window_picker = false;
            }
        }

        if self.show_about {
            egui::Window::new("About SnagCraft")
                .collapsible(false)
                .resizable(false)
                .open(&mut self.show_about)
                .show(&ctx, |ui| {
                    ui.label(RichText::new("SnagCraft").strong().size(16.0));
                    ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
                    ui.label("A Snagit-style screenshot and annotation editor.");
                    ui.label(RichText::new("Built from scratch with Rust + egui.").size(12.0).color(self.palette.subtle));
                });
        }

        self.clipboard_prompt(&ctx);
    }
}

impl SnagApp {
    #[cfg(target_os = "macos")]
    fn poll_mac_menu(&mut self, ctx: &egui::Context) {
        loop {
            let action = self.mac_menu.as_ref().and_then(|m| m.poll());
            let Some(action) = action else {
                break;
            };
            self.handle_mac_action(action, ctx);
        }
    }

    #[cfg(target_os = "macos")]
    fn handle_mac_action(&mut self, action: crate::mac_menu::MacAction, ctx: &egui::Context) {
        use crate::mac_menu::MacAction as A;
        match action {
            A::Open => self.open_image(),
            A::Save => {
                self.save_image(false);
            }
            A::SaveAs => {
                self.save_image(true);
            }
            A::Print => self.print_image(),
            A::ClosePage => self.request_close_page(self.active_page),
            A::Undo => {
                self.doc.undo();
            }
            A::Redo => {
                self.doc.redo();
            }
            A::Copy => self.copy_image(),
            A::Paste => self.paste_image(),
            A::DeleteSelected => {
                self.doc.remove_selected();
            }
            A::ZoomIn => self.zoom = (self.zoom * 1.25).min(24.0),
            A::ZoomOut => self.zoom = (self.zoom / 1.25).max(0.05),
            A::Zoom100 => {
                self.zoom = 1.0;
                self.pan = Vec2::ZERO;
            }
            A::Fit => {
                self.needs_fit = true;
                self.pan = Vec2::ZERO;
            }
            A::Capture => self.start_capture(ctx),
            A::About => self.show_about = true,
            A::Settings => self.show_settings = true,
            A::ThemeDark => self.set_theme_mode("dark", ctx),
            A::ThemeLight => self.set_theme_mode("light", ctx),
            A::ThemeSystem => self.set_theme_mode("system", ctx),
        }
    }

    fn screenshot_tick(&mut self, ctx: &egui::Context) {
        let Some(shot) = &mut self.screenshot else {
            return;
        };
        shot.frames += 1;
        ctx.request_repaint();
        if shot.frames >= 120 && !shot.requested {
            shot.requested = true;
            let path = shot.path.clone();
            let ctx = ctx.clone();
            let ctx2 = ctx.clone();
            ctx.request_screenshot(move |image| {
                save_color_image(&image, &path);
                ctx2.send_viewport_cmd(egui::ViewportCommand::Close);
                ctx2.request_repaint();
            });
        }
    }
}

// ---------------------------------------------------------------- widgets

fn draw_logo(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(6), Color32::from_rgb(0x6e, 0xbb, 0xe8));
    let inner = Rect::from_center_size(rect.center(), Vec2::new(12.0, 9.0));
    p.rect_stroke(
        inner,
        CornerRadius::same(2),
        Stroke::new(1.6, Color32::WHITE),
        StrokeKind::Inside,
    );
    p.circle_filled(inner.center(), 2.2, Color32::WHITE);
}

fn tool_tab(ui: &mut Ui, tool: Tool, active: bool, palette: ThemePalette) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(56.0, 44.0), Sense::click());
    let painter = ui.painter();
    if active {
        painter.rect_filled(rect, CornerRadius::same(5), palette.accent_soft);
        painter.rect_stroke(
            rect,
            CornerRadius::same(5),
            Stroke::new(1.0, ACCENT),
            StrokeKind::Inside,
        );
    } else if resp.hovered() {
        painter.rect_filled(rect, CornerRadius::same(5), palette.hover);
    }
    let icon_color = if active {
        ACCENT
    } else if resp.hovered() {
        palette.text
    } else {
        palette.subtle
    };
    draw_tool_icon(
        painter,
        Rect::from_center_size(rect.center() - Vec2::new(0.0, 7.0), Vec2::new(18.0, 16.0)),
        tool,
        icon_color,
    );
    painter.text(
        rect.center_bottom() - Vec2::new(0.0, 6.0),
        Align2::CENTER_CENTER,
        tool.short_name(),
        FontId::proportional(9.0),
        icon_color,
    );
    resp
}

/// Animated tool tip shown below a hovered tool tab.
fn tool_tip(ui: &mut Ui, tool: Tool, anchor: Rect, palette: ThemePalette) {
    let now = ui.input(|i| i.time);
    // Track hover start per tool; reset when the pointer left for a while.
    let state_id = egui::Id::unique(("tool-tip-state", tool.name()));
    let (since, _last) = ui.ctx().data_mut(|d| {
        let v = d.get_temp_mut_or_insert_with(state_id, || (now, now));
        if now - v.1 > 0.15 {
            *v = (now, now);
        } else {
            v.1 = now;
        }
        *v
    });
    if now - since < 0.30 {
        return;
    }
    ui.ctx().request_repaint();

    let width = 240.0;
    let screen = ui.ctx().content_rect();
    let x = (anchor.center().x - width / 2.0)
        .clamp(screen.left() + 6.0, (screen.right() - width - 6.0).max(screen.left() + 6.0));
    let pos = Pos2::new(x, anchor.bottom() + 6.0);

    egui::Area::new(egui::Id::unique(("tool-tip", tool.name())))
        .order(egui::Order::Tooltip)
        .fixed_pos(pos)
        .interactable(false)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(palette.panel)
                .stroke(Stroke::new(1.0, palette.border))
                .corner_radius(CornerRadius::same(8))
                .show(ui, |ui| {
                    ui.set_width(width);
                    let (preview, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 116.0),
                        Sense::hover(),
                    );
                    draw_tool_demo(ui.painter(), preview, tool, now as f32);
                    egui::Frame::new()
                        .inner_margin(Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(tool.name())
                                    .strong()
                                    .size(15.0)
                                    .color(palette.text),
                            );
                            ui.add_space(3.0);
                            ui.label(
                                RichText::new(tool.hint()).size(12.0).color(palette.subtle),
                            );
                        });
                });
        });
}

fn ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A small animated demonstration of what `tool` does.
fn draw_tool_demo(painter: &egui::Painter, rect: Rect, tool: Tool, time: f32) {
    let bg = Color32::from_rgb(0xa6, 0x8f, 0xd8);
    painter.rect_filled(
        rect,
        CornerRadius {
            nw: 8,
            ne: 8,
            sw: 0,
            se: 0,
        },
        bg,
    );
    // Ghost icon behind the animation.
    draw_tool_icon(
        painter,
        Rect::from_center_size(rect.center() + Vec2::new(0.0, -2.0), Vec2::splat(46.0)),
        tool,
        Color32::from_white_alpha(70),
    );

    let white = Color32::WHITE;
    let cycle = 2.8;
    let p = (time % cycle) / cycle;
    let travel = ease_in_out((p / 0.55).min(1.0));
    let start = rect.left_top() + rect.size() * Vec2::new(0.20, 0.28);
    let end = rect.left_top() + rect.size() * Vec2::new(0.74, 0.66);
    let cursor = start + (end - start) * travel;
    let draft = Rect::from_two_pos(start, cursor);

    match tool {
        Tool::Pen | Tool::Lasso => {
            let mut pts = Vec::new();
            let n = 48;
            for i in 0..=n {
                let t = i as f32 / n as f32;
                if t > travel {
                    break;
                }
                pts.push(start + (end - start) * t + Vec2::new(0.0, (t * 10.0).sin() * 10.0));
            }
            if pts.len() >= 2 {
                painter.add(Shape::line(pts, Stroke::new(2.5, white)));
            }
            if travel >= 1.0 {
                let phase = ((p - 0.55) / 0.45).clamp(0.0, 1.0);
                painter.circle_stroke(
                    end,
                    3.0 + phase * 14.0,
                    Stroke::new(2.0, Color32::from_white_alpha((180.0 * (1.0 - phase)) as u8)),
                );
            }
        }
        Tool::Text | Tool::Step | Tool::Stamp => {
            if travel >= 1.0 {
                let phase = ((p - 0.55) / 0.45).clamp(0.0, 1.0);
                painter.circle_stroke(
                    end,
                    4.0 + phase * 18.0,
                    Stroke::new(2.0, Color32::from_white_alpha((200.0 * (1.0 - phase)) as u8)),
                );
                let badge = Rect::from_center_size(end + Vec2::new(16.0, -18.0), Vec2::splat(18.0));
                painter.rect_filled(badge, CornerRadius::same(3), white);
                draw_tool_icon(painter, badge.shrink(3.0), tool, bg);
            }
        }
        Tool::Blur => {
            painter.rect_stroke(draft, CornerRadius::ZERO, Stroke::new(1.5, white), StrokeKind::Inside);
            for y in 0..3 {
                for x in 0..3 {
                    let c = Pos2::new(
                        draft.min.x + draft.width() * (x as f32 + 0.5) / 3.0,
                        draft.min.y + draft.height() * (y as f32 + 0.5) / 3.0,
                    );
                    if draft.contains(c) {
                        painter.rect_filled(
                            Rect::from_center_size(c, Vec2::splat(8.0)),
                            CornerRadius::same(2),
                            Color32::from_white_alpha(120),
                        );
                    }
                }
            }
        }
        Tool::MoveRegion => {
            let base = Rect::from_two_pos(start, end);
            painter.rect_stroke(
                base,
                CornerRadius::ZERO,
                Stroke::new(1.5, Color32::from_white_alpha(120)),
                StrokeKind::Inside,
            );
            let moved = base.translate(Vec2::new(travel * 20.0, travel * 12.0));
            painter.rect_filled(moved, CornerRadius::ZERO, Color32::from_white_alpha(50));
            painter.rect_stroke(moved, CornerRadius::ZERO, Stroke::new(1.5, white), StrokeKind::Inside);
        }
        Tool::Select => {
            let path = [
                draft.left_top(),
                draft.right_top(),
                draft.right_bottom(),
                draft.left_bottom(),
                draft.left_top(),
            ];
            painter.extend(Shape::dashed_line(&path, Stroke::new(1.5, white), 6.0, 4.0));
        }
        Tool::Arrow => {
            if start.distance(cursor) > 4.0 {
                painter.arrow(start, cursor - start, Stroke::new(2.0, white));
            }
        }
        Tool::Line => {
            painter.line_segment([start, cursor], Stroke::new(2.0, white));
        }
        Tool::Highlight => {
            painter.line_segment([start, cursor], Stroke::new(9.0, white.gamma_multiply(0.6)));
        }
        Tool::Ellipse => {
            painter.add(Shape::ellipse_stroke(
                draft.center(),
                draft.size() / 2.0,
                Stroke::new(2.0, white),
            ));
        }
        Tool::Magnify => {
            painter.rect_stroke(draft, CornerRadius::ZERO, Stroke::new(1.5, white), StrokeKind::Inside);
            let lens = Pos2::new(draft.max.x + 6.0, draft.center().y);
            painter.circle_stroke(lens, 13.0, Stroke::new(2.0, white));
            painter.line_segment(
                [lens + Vec2::new(9.0, 9.0), lens + Vec2::new(17.0, 17.0)],
                Stroke::new(2.5, white),
            );
        }
        _ => {
            painter.rect_stroke(draft, CornerRadius::ZERO, Stroke::new(2.0, white), StrokeKind::Inside);
            for c in [
                draft.left_top(),
                draft.right_top(),
                draft.left_bottom(),
                draft.right_bottom(),
            ] {
                painter.rect_filled(
                    Rect::from_center_size(c, Vec2::splat(5.0)),
                    CornerRadius::same(1),
                    white,
                );
            }
        }
    }

    draw_cursor_arrow(painter, cursor, Color32::from_rgb(0x1c, 0x1d, 0x20));
}

fn draw_cursor_arrow(painter: &egui::Painter, p: Pos2, fill: Color32) {
    let pts = vec![
        p,
        p + Vec2::new(0.0, 15.0),
        p + Vec2::new(4.2, 11.2),
        p + Vec2::new(7.3, 17.6),
        p + Vec2::new(10.0, 16.4),
        p + Vec2::new(7.0, 10.2),
        p + Vec2::new(12.3, 9.8),
    ];
    painter.add(Shape::convex_polygon(
        pts,
        fill,
        Stroke::new(1.2, Color32::WHITE),
    ));
}

fn draw_tool_icon(painter: &egui::Painter, rect: Rect, tool: Tool, color: Color32) {
    let stroke = Stroke::new(1.6, color);
    match tool {
        Tool::Select => {
            let r = rect.shrink(2.0);
            let path = [
                r.left_top(),
                r.right_top(),
                r.right_bottom(),
                r.left_bottom(),
                r.left_top(),
            ];
            painter.extend(Shape::dashed_line(&path, stroke, 3.5, 2.5));
        }
        Tool::Crop => {
            let r = rect.shrink(2.0);
            painter.line_segment([r.left_top(), r.left_bottom() + Vec2::new(0.0, 0.0)], stroke);
            painter.line_segment([r.left_top(), r.right_top()], stroke);
            painter.line_segment(
                [r.right_bottom(), r.right_top()],
                stroke,
            );
            painter.line_segment([r.right_bottom(), r.left_bottom()], stroke);
            painter.line_segment(
                [r.left_top() - Vec2::new(0.0, 3.0), r.left_top() + Vec2::new(0.0, 2.0)],
                stroke,
            );
        }
        Tool::Arrow => {
            let a = rect.left_bottom() + Vec2::new(1.0, -1.0);
            let b = rect.right_top() + Vec2::new(-1.0, 1.0);
            painter.line_segment([a, b], stroke);
            let d = (b - a).normalized();
            let perp = Vec2::new(-d.y, d.x);
            painter.line_segment([b, b - d * 5.0 + perp * 3.0], stroke);
            painter.line_segment([b, b - d * 5.0 - perp * 3.0], stroke);
        }
        Tool::Line => {
            painter.line_segment(
                [rect.left_bottom() + Vec2::new(1.0, -1.0), rect.right_top() + Vec2::new(-1.0, 1.0)],
                stroke,
            );
        }
        Tool::BoxShape => {
            painter.rect_stroke(rect.shrink(2.0), CornerRadius::same(1), stroke, StrokeKind::Inside);
        }
        Tool::Ellipse => {
            painter.circle_stroke(rect.center(), rect.width().min(rect.height()) / 2.0 - 1.0, stroke);
        }
        Tool::Highlight => {
            painter.line_segment(
                [rect.left_bottom() + Vec2::new(1.0, -2.0), rect.right_top() + Vec2::new(-1.0, 2.0)],
                Stroke::new(7.0, color.gamma_multiply(0.55)),
            );
        }
        Tool::Pen => {
            let o = rect.left_top();
            let pts = vec![
                o + Vec2::new(1.0, 12.0),
                o + Vec2::new(4.0, 6.0),
                o + Vec2::new(7.0, 12.0),
                o + Vec2::new(10.0, 4.0),
                o + Vec2::new(14.0, 9.0),
            ];
            painter.add(Shape::line(pts, stroke));
        }
        Tool::Text => {
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "T",
                FontId::proportional(17.0),
                color,
            );
        }
        Tool::Step => {
            painter.circle_filled(rect.center(), 8.0, color);
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "1",
                FontId::proportional(11.0),
                crate::annotation::contrast_text(color),
            );
        }
        Tool::Blur => {
            for y in 0..3 {
                for x in 0..3 {
                    let p = rect.left_top()
                        + Vec2::new(2.0 + x as f32 * 6.0, 2.0 + y as f32 * 6.0);
                    painter.circle_filled(p, 2.0, color.gamma_multiply(0.35 + 0.2 * (x + y) as f32));
                }
            }
        }
        Tool::MoveRegion => {
            let c = rect.center();
            let l = 7.0;
            for (dx, dy) in [(1.0f32, 0.0f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                let tip = c + Vec2::new(dx * l, dy * l);
                painter.line_segment([c, tip], stroke);
                let perp = Vec2::new(-dy, dx);
                painter.line_segment([tip, tip - Vec2::new(dx, dy) * 3.5 + perp * 2.2], stroke);
                painter.line_segment([tip, tip - Vec2::new(dx, dy) * 3.5 - perp * 2.2], stroke);
            }
        }
        Tool::Callout => {
            let r = rect.shrink(3.0);
            painter.rect_stroke(r, CornerRadius::same(3), stroke, StrokeKind::Inside);
            painter.line_segment(
                [
                    Pos2::new(r.center().x, r.max.y),
                    Pos2::new(r.center().x - 2.0, r.max.y + 4.0),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(r.center().x + 4.0, r.max.y),
                    Pos2::new(r.center().x - 2.0, r.max.y + 4.0),
                ],
                stroke,
            );
        }
        Tool::Stamp => {
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "✓",
                FontId::proportional(17.0),
                color,
            );
        }
        Tool::Spotlight => {
            let r = rect.shrink(1.0);
            painter.rect_filled(r, CornerRadius::same(2), color.gamma_multiply(0.45));
            painter.rect_stroke(
                r.shrink(4.0),
                CornerRadius::same(2),
                Stroke::new(1.8, color),
                StrokeKind::Inside,
            );
        }
        Tool::Magnify => {
            let c = rect.center() - Vec2::new(1.5, 1.5);
            painter.circle_stroke(c, 5.5, stroke);
            painter.line_segment([c + Vec2::new(4.0, 4.0), c + Vec2::new(8.5, 8.5)], stroke);
        }
        Tool::CutOut => {
            let a = rect.left_top() + Vec2::new(4.0, 3.0);
            let b = rect.left_bottom() + Vec2::new(4.0, -3.0);
            painter.circle_stroke(a, 2.6, stroke);
            painter.circle_stroke(b, 2.6, stroke);
            painter.line_segment([a + Vec2::new(2.0, 1.0), rect.right_top() + Vec2::new(-2.0, 4.0)], stroke);
            painter.line_segment([b + Vec2::new(2.0, -1.0), rect.right_bottom() + Vec2::new(-2.0, -4.0)], stroke);
        }
        Tool::Lasso => {
            // A lasso: a loop with a dangling handle.
            let c = rect.center();
            painter.circle_stroke(c, 5.0, stroke);
            painter.line_segment([c - Vec2::new(5.0, 0.0), c + Vec2::new(6.0, 2.0)], stroke);
        }
    }
}

fn sel_ellipse_points(r: Rect, n: usize) -> Vec<Pos2> {
    let c = r.center();
    let rad = r.size() / 2.0;
    (0..n)
        .map(|i| {
            let t = i as f32 / n as f32 * std::f32::consts::TAU;
            c + Vec2::new(rad.x * t.cos(), rad.y * t.sin())
        })
        .collect()
}

fn points_bounds(points: &[Pos2]) -> Rect {
    let mut min = points[0];
    let mut max = points[0];
    for p in points {
        min.x = min.x.min(p.x);
        min.y = min.y.min(p.y);
        max.x = max.x.max(p.x);
        max.y = max.y.max(p.y);
    }
    Rect::from_min_max(min, max)
}

fn dashed_rect(painter: &egui::Painter, r: Rect) {
    let path = [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
        r.left_top(),
    ];
    painter.extend(Shape::dashed_line(&path, Stroke::new(1.5, ACCENT), 6.0, 4.0));
}

/// Small dashed icon used by the Selection shape buttons.
fn draw_sel_shape_icon(painter: &egui::Painter, rect: Rect, shape: SelShape, color: Color32) {
    let stroke = Stroke::new(1.3, color);
    let r = rect.shrink(7.0);
    match shape {
        SelShape::Rect => {
            let path = [
                r.left_top(),
                r.right_top(),
                r.right_bottom(),
                r.left_bottom(),
                r.left_top(),
            ];
            painter.extend(Shape::dashed_line(&path, stroke, 2.5, 2.0));
        }
        SelShape::Ellipse => {
            let pts = sel_ellipse_points(r, 40);
            painter.extend(Shape::dashed_line(&pts, stroke, 2.5, 2.0));
        }
        SelShape::Polygon => {
            let pts = vec![
                r.left_top() + Vec2::new(3.0, 0.0),
                r.right_top() + Vec2::new(-1.0, 4.0),
                r.right_bottom() + Vec2::new(-3.0, -2.0),
                Pos2::new(r.center().x, r.bottom()),
                r.left_bottom() + Vec2::new(1.0, -3.0),
                r.left_top() + Vec2::new(3.0, 0.0),
            ];
            painter.extend(Shape::dashed_line(&pts, stroke, 2.5, 2.0));
        }
        SelShape::Freehand => {
            let mut pts = Vec::new();
            for i in 0..=24 {
                let t = i as f32 / 24.0 * std::f32::consts::TAU;
                let wobble = 0.82 + 0.18 * (t * 3.0).sin();
                pts.push(
                    r.center()
                        + Vec2::new(
                            r.width() / 2.0 * t.cos() * wobble,
                            r.height() / 2.0 * t.sin() * wobble,
                        ),
                );
            }
            painter.add(Shape::line(pts, stroke));
        }
    }
}

fn dim_outside(painter: &egui::Painter, outer: Rect, inner: Rect) {
    let shade = Color32::from_black_alpha(120);
    let inner = inner.intersect(outer);
    painter.rect_filled(
        Rect::from_min_max(outer.min, Pos2::new(outer.max.x, inner.min.y)),
        0.0,
        shade,
    );
    painter.rect_filled(
        Rect::from_min_max(Pos2::new(outer.min.x, inner.max.y), outer.max),
        0.0,
        shade,
    );
    painter.rect_filled(
        Rect::from_min_max(Pos2::new(outer.min.x, inner.min.y), Pos2::new(inner.min.x, inner.max.y)),
        0.0,
        shade,
    );
    painter.rect_filled(
        Rect::from_min_max(Pos2::new(inner.max.x, inner.min.y), Pos2::new(outer.max.x, inner.max.y)),
        0.0,
        shade,
    );
}

// ---------------------------------------------------------------- misc

fn register_text_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    // Keep a default sans fallback we can reference.
    for family in crate::annotation::FONT_FAMILIES {
        if *family == "Default" {
            continue;
        }
        let Some(bytes) = load_font_bytes_for_family(family) else {
            continue;
        };
        let key = format!("snag_{}", family.to_ascii_lowercase().replace(' ', "_"));
        fonts
            .font_data
            .insert(key.clone(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
        fonts
            .families
            .insert(egui::FontFamily::Name(family.to_string().into()), vec![key]);
    }
    ctx.set_fonts(fonts);
}

fn load_font_bytes_for_family(family: &str) -> Option<Vec<u8>> {
    let candidates = crate::annotation::font_file_candidates(family);
    if candidates.is_empty() {
        return None;
    }
    let mut dirs: Vec<std::path::PathBuf> = Vec::new();
    #[cfg(target_os = "windows")]
    {
        dirs.push(std::path::PathBuf::from("C:\\Windows\\Fonts"));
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
    for dir in &dirs {
        for name in candidates {
            let path = dir.join(name);
            if let Ok(bytes) = std::fs::read(&path) {
                return Some(bytes);
            }
        }
    }
    None
}

fn setup_theme(ctx: &egui::Context, mode: &str) -> ThemePalette {
    let preference = match mode {
        "light" => egui::ThemePreference::Light,
        "system" => egui::ThemePreference::System,
        _ => egui::ThemePreference::Dark,
    };
    ctx.set_theme(preference);
    let light = ctx.theme() == egui::Theme::Light;
    let pal = palette_for(light);

    let mut visuals = if light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    visuals.panel_fill = pal.bg;
    visuals.window_fill = pal.panel;
    visuals.window_stroke = Stroke::new(1.0, pal.border);
    visuals.widgets.noninteractive.bg_fill = pal.panel;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, pal.text);
    if light {
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(0xff, 0xff, 0xff);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, pal.text);
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(0xe8, 0xea, 0xed);
        visuals.widgets.active.bg_fill = Color32::from_rgb(0xd8, 0xdc, 0xe2);
    } else {
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(0x31, 0x34, 0x38);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, pal.text);
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(0x3d, 0x41, 0x46);
        visuals.widgets.active.bg_fill = Color32::from_rgb(0x48, 0x4c, 0x52);
    }
    visuals.selection.bg_fill = ACCENT.gamma_multiply(0.45);
    visuals.selection.stroke = Stroke::new(1.0, ACCENT);
    visuals.hyperlink_color = ACCENT;
    ctx.set_visuals(visuals);

    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = Vec2::new(8.0, 6.0);
        style.spacing.button_padding = Vec2::new(10.0, 5.0);
    });
    pal
}

/// Run one update operation (check, download, install) off the UI thread.
fn run_update(job: &std::sync::Arc<std::sync::Mutex<UpdateJob>>) -> Result<(), String> {
    let release = crate::github::latest_release(crate::github::DEFAULT_REPO)?;
    if !crate::github::update_available(&release.tag) {
        update_lock(job)?.phase = UpdatePhase::UpToDate;
        return Ok(());
    }
    let version = release.tag.trim_start_matches('v').to_string();
    let asset = crate::github::platform_binary_asset(&release)
        .ok_or_else(|| format!("release {} has no SnagCraft build for this system", release.tag))?
        .clone();
    {
        let mut state = update_lock(job)?;
        state.phase = UpdatePhase::Downloading;
        state.version = version.clone();
        state.total = asset.size;
    }
    let dest = crate::config::config_dir()
        .join("updates")
        .join(format!(
            "snagcraft-{version}-update{}",
            std::env::consts::EXE_SUFFIX
        ));
    crate::github::download(&asset.url, &dest, |done, total| {
        if let Ok(mut state) = job.lock() {
            state.downloaded = done;
            if total > 0 {
                state.total = total;
            }
        }
    })?;
    update_lock(job)?.phase = UpdatePhase::Installing;
    let exe = crate::github::install_update(&dest);
    let _ = std::fs::remove_file(&dest);
    let exe = exe?;
    {
        let mut state = update_lock(job)?;
        state.phase = UpdatePhase::Ready;
        state.exe = Some(exe);
    }
    Ok(())
}

/// Lock the shared update state, turning a poisoned lock into a message.
fn update_lock(
    job: &std::sync::Arc<std::sync::Mutex<UpdateJob>>,
) -> Result<std::sync::MutexGuard<'_, UpdateJob>, String> {
    job.lock()
        .map_err(|_| "the update state is unavailable".to_string())
}

/// Read an image from the clipboard, if there is one.
fn clipboard_image() -> Option<RgbaImage> {
    let mut cb = arboard::Clipboard::new().ok()?;
    let img = cb.get_image().ok()?;
    RgbaImage::from_raw(img.width as u32, img.height as u32, img.bytes.into_owned())
}

/// Stable fingerprint of a clipboard image (dimensions + pixels).
fn clip_hash(img: &RgbaImage) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    img.width().hash(&mut hasher);
    img.height().hash(&mut hasher);
    img.as_raw().hash(&mut hasher);
    hasher.finish()
}

/// Load an image file, or render the first page when it is a PDF.
fn load_image_or_pdf(path: &std::path::Path) -> Result<RgbaImage, String> {
    match image::open(path) {
        Ok(img) => Ok(img.to_rgba8()),
        Err(img_err) => {
            let is_pdf = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("pdf"))
                .unwrap_or(false);
            if is_pdf {
                crate::pdf::first_page(std::fs::read(path).map_err(|e| e.to_string())?)
            } else {
                Err(img_err.to_string())
            }
        }
    }
}

/// Local time as "YYYY-MM-DD HH:MM:SS" (UTC-based civil conversion).
fn date_time_now() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    format_unix(secs)
}

fn format_unix(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let sod = secs.rem_euclid(86_400);
    let (hh, mm, ss) = (sod / 3600, (sod % 3600) / 60, sod % 60);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    if m <= 2 {
        y += 1;
    }
    format!("{y:04}-{m:02}-{d:02} {hh:02}:{mm:02}:{ss:02}")
}

fn save_color_image(img: &egui::ColorImage, path: &std::path::Path) {    let (w, h) = (img.resolution()[0] as u32, img.resolution()[1] as u32);
    let mut buf = Vec::with_capacity((w * h * 4) as usize);
    for c in img.pixels() {
        let [r, g, b, a] = c.to_array();
        buf.extend_from_slice(&[r, g, b, a]);
    }
    if let Some(rgba) = RgbaImage::from_raw(w, h, buf) {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = rgba.save(path);
    }
}

/// Standard base64 encoding (for the .eml attachment).
pub(crate) fn base64_encode(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(TABLE[(n >> 18) as usize & 63] as char);
        out.push(TABLE[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { TABLE[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[n as usize & 63] as char } else { '=' });
    }
    out
}

fn open_path_with_shell(path: &std::path::Path) {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        let verb: Vec<u16> = "open\0".encode_utf16().collect();
        let file: Vec<u16> = path
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1,
            );
        }
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(path).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
}

#[cfg(target_os = "windows")]
fn print_file_with_shell(path: &std::path::Path) -> bool {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    let verb: Vec<u16> = "print\0".encode_utf16().collect();
    let file: Vec<u16> = path
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        )
    };
    result as isize > 32
}

/// A page that looks like a printed document, for the demo tray.
fn paper_page(seed: u32) -> Document {
    use imageproc::drawing::draw_filled_rect_mut;
    use imageproc::rect::Rect as ImgRect;

    let (w, h) = (595u32, 842u32);
    let mut img = RgbaImage::from_pixel(w, h, Rgba([252, 252, 253, 255]));
    draw_filled_rect_mut(&mut img, ImgRect::at(40, 42).of_size(220, 20), Rgba([45, 49, 56, 255]));
    draw_filled_rect_mut(&mut img, ImgRect::at(40, 72).of_size(120, 10), Rgba([150, 155, 163, 255]));
    for i in 0..16u32 {
        let y = 110 + i * 36;
        let line_w = 200 + ((i * 97 + seed * 131) % 300);
        draw_filled_rect_mut(
            &mut img,
            ImgRect::at(40, y as i32).of_size(line_w, 9),
            Rgba([214, 217, 222, 255]),
        );
    }
    draw_filled_rect_mut(&mut img, ImgRect::at(40, 720).of_size(160, 40), Rgba([242, 123, 27, 255]));
    Document::new(img)
}

fn demo_document() -> Document {
    use imageproc::drawing::{draw_filled_circle_mut, draw_filled_rect_mut};
    use imageproc::rect::Rect as ImgRect;

    let (w, h) = (1040u32, 640u32);
    let mut img = RgbaImage::new(w, h);
    for (x, y, px) in img.enumerate_pixels_mut() {
        let fx = x as f32 / w as f32;
        let fy = y as f32 / h as f32;
        let r = (30.0 + 42.0 * fx + 16.0 * fy) as u8;
        let g = (34.0 + 24.0 * fy) as u8;
        let b = (52.0 + 68.0 * (1.0 - fx)) as u8;
        *px = Rgba([r, g, b, 255]);
    }
    draw_filled_rect_mut(
        &mut img,
        ImgRect::at(80, 70).of_size(880, 500),
        Rgba([246, 247, 249, 255]),
    );
    draw_filled_rect_mut(
        &mut img,
        ImgRect::at(80, 70).of_size(880, 46),
        Rgba([228, 231, 236, 255]),
    );
    for (i, c) in [[255u8, 95, 86], [255, 189, 46], [39, 201, 63]]
        .iter()
        .enumerate()
    {
        draw_filled_circle_mut(
            &mut img,
            (108 + i as i32 * 24, 93),
            7,
            Rgba([c[0], c[1], c[2], 255]),
        );
    }
    draw_filled_rect_mut(&mut img, ImgRect::at(120, 250).of_size(540, 120), Rgba([232, 235, 240, 255]));
    draw_filled_rect_mut(&mut img, ImgRect::at(120, 404).of_size(300, 12), Rgba([220, 224, 230, 255]));
    draw_filled_rect_mut(&mut img, ImgRect::at(700, 470).of_size(200, 52), Rgba([242, 123, 27, 255]));

    let mut doc = Document::new(img);
    doc.annotations.push(Annotation::Text {
        pos: egui::pos2(120.0, 140.0),
        text: "Click the button to finish setup".into(),
        color: Color32::from_rgb(40, 44, 52),
        size: 26.0,
        font_family: "Default".into(),
    });
    doc.annotations.push(Annotation::Arrow {
        start: egui::pos2(520.0, 330.0),
        end: egui::pos2(700.0, 480.0),
        color: ACCENT,
        width: 6.0,
    });
    doc.annotations.push(Annotation::Box {
        rect: Rect::from_min_size(egui::pos2(676.0, 450.0), Vec2::new(248.0, 96.0)),
        color: Color32::from_rgb(235, 80, 70),
        width: 4.0,
        filled: false,
    });
    doc.annotations.push(Annotation::Step {
        center: egui::pos2(560.0, 350.0),
        number: 1,
        color: ACCENT,
        radius: 20.0,
    });
    doc.annotations.push(Annotation::Highlight {
        rect: Rect::from_min_size(egui::pos2(110.0, 244.0), Vec2::new(560.0, 132.0)),
        color: Color32::from_rgba_unmultiplied(255, 214, 0, 80),
    });
    doc.selected = vec![2];
    doc
}
