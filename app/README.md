# SnagCraft

![Build](https://github.com/scorpionlegend/snagcraft/actions/workflows/build.yml/badge.svg)
![Latest release](https://img.shields.io/github/v/release/scorpionlegend/snagcraft)
![Downloads](https://img.shields.io/github/downloads/scorpionlegend/snagcraft/total)

> The included GitHub Actions workflows build Windows,
> macOS and Linux binaries, publish them to Releases on every `v*` tag, and
> deploy the `site/` folder to GitHub Pages.

A Snagit-style screenshot and annotation editor built from scratch with Rust + egui.
Runs on Windows, macOS and Linux.

## Features

- **Capture** the screen and pick a region (or take the whole monitor)
- **Annotate** with arrow, line, rectangle, ellipse, highlight, pen, text,
  numbered step markers, and blur/pixelate
- **Crop** the image; move and edit annotation objects
- **Undo / redo** (40 steps), zoom 5%–2400%, pan
- **Copy to clipboard**, save as PNG, print
- **Page tray** (like Snagit's capture tray): every capture, print, open or paste
  becomes its own page at the bottom; click a thumbnail to switch, × to close
- **More capture modes**: time delay, exact W×H sizes, named presets with
  hotkeys, cursor include/hide/draw, multiple areas in one capture, scrolling
  (full-page) capture, interval/time-lapse, and capture-by-window
- **Text & smart tools**: OCR grab-text (copy or insert), smart redact
  (auto-hide emails/phone/card-like numbers), Simplify (posterize), a
  Move-area tool, and a Windows step recorder (clicks become numbered pages)
- **More annotations**: callouts, stamps, spotlight (dim surroundings),
  magnify lenses, capture-info strips, quick-style presets + canvas themes,
  and one-click step-guide composition from tray pages
- **Screen recording**: area or full-screen to GIF (built-in) or MP4 (needs
  ffmpeg), with cursor highlight, click ripples, webcam picture-in-picture
  (square/circle), microphone audio (muxed or sidecar WAV, with basic noise
  cleanup), GIF trim/combine, save-frame-as-page, and GIF-from-pages slideshows
- **Export & share**: PNG/JPG/BMP/WebP/GIF/TIFF/PDF/SNAGX, send-a-copy to any
  folder (OneDrive/Dropbox/Drive), email drafts (.eml), a local Share Link
  server, and publish-a-share-link to GitHub via the `gh` CLI
- **Optional local AI**: captions via whisper.cpp when installed, chapter
  titles from OCR with optional local Ollama polishing — no paid APIs,
  no bundled models
- **Bring your own key**: connect OpenAI, Anthropic, Gemini, OpenRouter,
  Ollama, or any OpenAI-compatible endpoint in Settings — keys live in your
  OS keychain, requests go straight from the app to your provider
- **Image editing**: resize, rotate, borders, cut-out bands with torn seams,
  tolerance background remover, and batch export of all pages
- **Library**: persistent store with search, tags, kind filters and sorting;
  save/import/open/delete items
- **.snagx support**: open real Snagit captures, and save editable SnagCraft
  projects in the same ZIP container (reopens here with live annotations)
- **Virtual printer** (Windows): print from any application to the "SnagCraft"
  printer and the document opens here as a new page for annotation
- Open images from disk, drag & drop, paste from clipboard, or pass a file path
  (PDFs open their first page too)
- **System screenshots**: screenshots copied by system tools (Snipping Tool,
  Snip & Sketch, macOS screenshot) prompt to open in SnagCraft, with a
  "Remember my choice" checkbox (ask / always open / ignore; changeable in
  Preferences → General) — like Snagit's "Open screenshots copied from system tools"

## Build & run

```sh
cargo build --release
cargo run --release
```

Open an image directly:

```sh
cargo run --release -- path/to/image.png
```

Headless screenshot (draws the window and saves a PNG, then exits):

```sh
cargo run --release -- --screenshot shots/editor.png
```

## Platform notes

- **Windows**: uses the native print dialog for printing.
- **macOS**: uses the native macOS menu bar (File / Edit / View / Capture / Help)
  instead of the in-app menu row. Printing opens the image in Preview. Screen
  capture needs the Screen Recording permission (System Settings → Privacy & Security).
- **Linux**: printing uses `lp` (CUPS), falling back to the default image viewer.
  Screen capture uses X11; on Wayland it needs XWayland (window positioning is
  also not supported by Wayland, so the editor window may appear in the shot).
  You may need X11 dev packages (`libxcb`, `libx11`) to build.

## Known limits

- The Snagit virtual printer is a Windows printer driver; this app instead
  accepts printed output as an image (open/drop/paste).
- No video capture, scrolling capture, OCR, or a capture library yet.
- Annotations can be moved but not resized with handles yet.
