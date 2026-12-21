# SnagCraft

![Build](https://github.com/scorpionlegend/snagcraft/actions/workflows/build.yml/badge.svg)
![Latest release](https://img.shields.io/github/v/release/scorpionlegend/snagcraft)
![Downloads](https://img.shields.io/github/downloads/scorpionlegend/snagcraft/total)
![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-blue)

**Capture, annotate, record, and share anything on your screen — in one fast, free, open-source app.**

SnagCraft is a Snagit-style screenshot and screen-recording tool for Windows, macOS, and Linux,
written from scratch in Rust. Drag a region, draw on it, record it, redact the sensitive bits,
grab its text with OCR, and send it anywhere — without accounts, subscriptions, or upload queues.

![SnagCraft editor](site/screenshot.png)

*Dark mode — annotate, step guides, and the pages tray.*

![SnagCraft in light mode](site/screenshot-light.png)

*Light mode.*

![SnagCraft capture selection](site/screenshot-capture.png)

*Picking a capture region on a frozen screenshot.*

<p>
  <a href="https://github.com/scorpionlegend/snagcraft/releases/latest"><b>⬇ Download the latest release</b></a>
  &nbsp;·&nbsp;
  <a href="https://scorpionlegend.github.io/snagcraft/">Website</a>
</p>

---

## Screenshots made simple

### Capture anything, exactly how you need it
- **Region, full screen, window, scrolling, and multiple-area captures** — including content
  that extends beyond the screen, like full web pages
- **Exact dimensions & presets** (640×360, 1280×720, A4…), **time delay**, **interval /
  time-lapse** captures, and cursor include/hide/draw controls
- **Printer capture**: install the virtual “SnagCraft” printer once, then print from *any*
  app and the document lands in the editor as a new page
- **System screenshots**: screenshots copied by Snipping Tool, Snip & Sketch or the macOS
  screenshot tool prompt to open in SnagCraft — with a “Remember my choice” checkbox,
  just like Snagit’s “Open screenshots copied from system tools”

### Annotate like a pro
- **Arrows, lines, shapes, callouts, stamps, spotlight, magnify lenses, numbered step
  markers, pen, text, and highlight** — all fully editable after you draw them
- **Lasso selection**: drag a lasso over the canvas to select every overlapping item;
  then move the selection, cut it (delete all selected), or copy it (duplicate all selected)
- **Quick styles & themes**: save reusable looks and pick a canvas theme
- **Step recorder**: click through a workflow and SnagCraft builds a numbered visual guide
- **Capture info strips** and one-click **step-guide composition** from your tray pages

### Smart tools (your model, your key)
- **Text recognition (OCR)** — extract, copy, or insert editable text from any capture
- **Smart redact** — one click hides emails, phone numbers, card-like numbers, URLs & IPs
- **Simplify** posterizes busy screenshots into clean flat-colour graphics
- **Move area** repositions part of an image (smart-move lite)
- **Bring your own AI provider**: Ollama, LM Studio, llama.cpp, LocalAI, vLLM, OpenAI,
  Anthropic, Gemini, OpenRouter, Abacus RouteLLM, or any OpenAI-compatible endpoint —
  keys stay in your OS keychain

### Record your screen
- **GIF or MP4** recordings of a region or the full screen, with **cursor highlight** and
  **click ripple** effects
- **Webcam picture-in-picture** (square or circular) composited live, **microphone audio**
  (muxed into MP4 or saved as WAV with basic noise cleanup)
- **Trim and combine** clips, **save any frame as an image**, or turn tray pages into a
  **GIF slideshow**

### Edit without fuss
- **Crop, resize, and rotate**; **cut out** bands and join the pieces (torn-edge effect);
  **borders & edges**; tolerance **background remover**; gesture-free **blur/pixelate**
- **Batch export** every page at once, with consistent Simplify/Smart-redact applied

### Organize everything
- A persistent **Library** with thumbnails, **tags**, **search**, kind filters and sorting
- **Pages tray**: every capture, print, open, and paste becomes its own page — click between
  them, close what you’re done with (unsaved work is protected)
- **.snagx support**: opens real Snagit captures, and saves editable SnagCraft projects in
  the same format

### Share anywhere
- Export to **PNG, JPG, BMP, WebP, GIF, TIFF, PDF, MP4, or SNAGX**
- **Send a copy** to any folder (OneDrive / Dropbox / Google Drive synced folders work great),
  **email drafts** prepared for your mail app, a local **Share Link**, or **publish to GitHub**
  for a permanent public link

---

## Getting started

1. Download the build for your OS from [Releases](https://github.com/scorpionlegend/snagcraft/releases/latest).
2. Click **Capture**, drag a region, press **Enter**.
3. Annotate, then **Copy**, **Save**, or **Share Link**.

### Handy shortcuts
| Shortcut | Action |
|---|---|
| `Ctrl+O` / `Ctrl+S` / `Ctrl+P` | Open / Save / Print |
| `Ctrl+C` / `Ctrl+V` | Copy image / Paste image |
| `Ctrl+Z` / `Ctrl+Y` | Undo / Redo |
| `Ctrl+W` | Close current page (asks if unsaved) |
| `Enter` / `Esc` | Confirm capture or crop / Cancel |
| Your custom hotkeys | Capture presets (set in the Capture section of the sidebar) |

> Optional tools unlock more: **ffmpeg** for MP4, **whisper.cpp** for local captions,
> **Ollama** or your own API key for AI features, and the **GitHub CLI**
> for publish-to-GitHub links. Everything else works out of the box.

## System requirements
- **Windows 10/11**, **macOS 12+**, or **Linux** (X11; Wayland via XWayland)
- macOS screen recording requires the Screen Recording permission
  (System Settings → Privacy & Security)
- Linux screen capture uses X11; install `libxcb`/`libx11` if building from source

## Build from source
```bash
git clone https://github.com/scorpionlegend/snagcraft.git
cd snagcraft/app
cargo build --release
```
On Linux you may also need: `libasound2-dev libudev-dev libsecret-1-dev libwayland-dev pkg-config`.

## Honest limitations
SnagCraft is an independent re-creation built from scratch — it covers the workflow above with
original code, but a few things differ from TechSmith’s product:
- Real Snagit `.snagx` files open as flattened images; SnagCraft-saved `.snagx` files are fully
  editable *in SnagCraft* (Snagit may not reconstruct our annotations)
- Smart Move / Simplify / background removal are capable local heuristics, not ML models
- No Screencast-style hosted collaboration (use Share Link / GitHub publish instead),
  no webcam background blur, and no drawing-on-screen while recording yet

## License
MIT — see [LICENSE](LICENSE). Not affiliated with TechSmith.
