# SnagCraft — mechanics sheet

A Snagit-style screenshot + annotation editor written from scratch in Rust with
eframe/egui. Values marked with a source file are implemented in this app; they are
our own design choices, not values extracted from TechSmith's binary.

## Capture
- Capture grabs the monitor containing the window (falls back to the primary monitor).
- The window is moved off-screen for ~200 ms while grabbing so it is not in the shot.
- Region selection is confirmed with Enter or the "Capture selection" button; Esc cancels.
- Full-screen capture uses the whole monitor image.

## Canvas
- Zoom range: 0.05× – 24× (mouse wheel, anchored under the pointer).
- Fit-to-window on load: min(available/image, 1.0), with a 48 px margin.
- Select tool: drag an object to move it, drag empty space to pan.
- Exported image is always full resolution: annotations are rasterized at 1:1.

## Annotation tools
- Arrow, Line, Rectangle, Ellipse, Highlight, Pen, Text, Step (numbered), Blur.
- Default stroke width 5 px (range 1–24), default text size 24 px (range 8–96).
- Highlight is semi-transparent (alpha 90 of 255 by default, range 20–200).
- Step markers auto-increment: 1, 2, 3 … and reset when a new image is loaded.
- Blur is destructive on the base image (undoable): Gaussian blur, or pixelation with
  block size ≈ strength/2, strength range 2–40.
- Crop: drag a region, then Enter or "Apply"; annotations shift with the image.

## History
- Undo/redo keeps up to 40 full snapshots (image + annotations).

## Capture extras
- **Time delay**: 0–15 s before a capture grabs the screen.
- **Exact size / presets**: capture a fixed W×H area (centred), or a saved preset.
  Presets persist (with optional hotkeys like `ctrl+shift+1`) in
  `%LOCALAPPDATA%\SnagCraft\config.json`; the capture-region hotkey is configurable too.
- **Cursor**: Hide (default in frozen shots), Include, or draw an arrow cursor
  (0.5×–2.5×) at the centre of the capture.
- **Multiple areas**: tick the box, drag several regions on the frozen screen;
  each becomes its own page.
- **Scrolling capture**: choose an area, then scroll the content underneath;
  frames are stitched by best vertical overlap. Enter finishes, Esc cancels.
- **Interval capture**: grab the whole screen every N seconds as new pages.
- **Window capture**: pick a window by title instead of dragging a region.
- **System screenshots**: while SnagCraft runs it watches the clipboard (every
  500 ms) for images copied by system tools (Snipping Tool, Snip & Sketch, the
  macOS screenshot tool). A prompt offers to open them, with a
  "Remember my choice" checkbox. The remembered choice lives in `config.json`
  as `clip_screenshot_action` (`ask` / `open` / `ignore`) and in
  Preferences → General. Images SnagCraft itself copied or that you pasted
  never prompt, and images smaller than 8×8 px are ignored.

## Image editing
- **Resize / rotate**: resample to exact W×H (annotations scale along),
  rotate 90°/180° (annotations remap).
- **Borders**: framed padding with colour (style colour), thickness and opacity.
- **Cut out** (tool): drag a band to remove it and join the pieces; wide drags
  cut horizontally, tall drags vertically, with an optional torn transparent seam.
- **Background remover**: tolerance-based flood fill from the edges makes the
  border-connected background transparent (magic-wand style, not ML subject cuts).
- **Batch export**: writes every tray page as PNG to a chosen folder, optionally
  applying Simplify and/or Smart redact to each.

## Library & .snagx
- **Library**: persistent store in `%LOCALAPPDATA%\SnagCraft\library\` with
  `library.json` index (title, tags, date, kind, size). Save the current page,
  import files, search by title/tag, filter by kind, sort by date/name/size,
  edit tags inline, open (double-click) or delete items.
- **.snagx**: Snagit ZIP container. Opening a real Snagit file picks the
  annotated `thumbnail.png` unless the full-res `{GUID}.png` is much larger
  (then annotations are lost — noted in the status bar). SnagCraft saves its
  own editable `.snagx` (capture.png + thumbnail.png + project.json with live
  annotations) which reopens fully editable in SnagCraft.

## Exporting & sharing
- **Formats**: Save As supports PNG, JPG, BMP, WebP, GIF, TIFF and PDF
  (minimal single-page PDF writer embedding the image as JPEG).
- **Send to folder**: copies a PNG to any chosen folder — the practical route
  to OneDrive / Dropbox / Google Drive synced folders.
- **Email (.eml)**: generates a mail draft with the PNG attached and opens it
  in the default mail app.
- **Share Link**: a localhost HTTP server (std-only thread) serves the current
  page at `http://127.0.0.1:<port>/` and copies the URL; stops with the app.
- **Publish to GitHub**: via the `gh` CLI, uploads the PNG to
  `owner/repo` at `images/<title>-<ts>.png` and copies the raw URL as the
  share link. The repo slug lives in `src/github.rs` (`DEFAULT_REPO`).
- **Updates**: Preferences → Updates queries the GitHub Releases API (ureq),
  compares with the build version, and when a newer release exists downloads
  the matching standalone build for the OS (progress bar) into
  `%LOCALAPPDATA%\SnagCraft\updates\`, replaces the running executable
  (Windows renames the old one aside and cleans it on next start; Unix swaps
  it with one atomic rename), and offers "Restart now". Read-only installs
  (system packages, flatpak) report an error pointing at Releases.

## Optional local AI
- **Captions**: `whisper-cli` if on PATH + a ggml model in
  `%LOCALAPPDATA%\SnagCraft\models\` (or `SNAGCRAFT_WHISPER_MODEL`) transcribes
  the last recording's WAV to `.srt`. Clear guidance otherwise; nothing bundled.
- **Chapters**: from OCR first-lines per page; polished by a local Ollama
  model (`localhost:11434`) when reachable, offline titles otherwise.

## BYOK AI providers (Settings…)
- File → Settings (or Cmd+, on macOS): pick **Ollama**, **LM Studio**,
  **llama.cpp server**, **LocalAI**, **vLLM** (all local, key optional),
  **OpenAI**, **Anthropic**, **Google Gemini**, **OpenRouter**,
  **Abacus AI RouteLLM** (`https://routellm.abacus.ai/v1`, enterprise hosts
  override via the endpoint field; default model `route-llm` auto-routes),
  or a **custom OpenAI-compatible endpoint** (e.g. LM Studio `http://localhost:1234/v1`,
  Groq, Together, DeepSeek…), set the model (presets offered; local
  OpenAI-compatible servers auto-discover their loaded model when blank),
  paste your API key, and **Save key** — it goes to the OS keychain (`keyring` crate:
  Windows Credential Manager / macOS Keychain / Linux secret-service) under
  service `snagcraft`, user `ai:<provider>`. Keys are never written to
  `config.json` (which holds only provider/model/endpoint). Ollama needs no
  key locally, but accepts one (sent as Bearer) plus a custom endpoint such
  as `https://ollama.com` for Ollama Cloud or auth-proxied instances.
- Uses: chapter-title polishing (chat) and cloud transcription
  (OpenAI-compatible `/audio/transcriptions`, SRT out). Requests go directly
  from the app to your provider via `ureq`+rustls; nothing passes through us.
- "Test connection" does a cheap models-list call per provider.

## Hosting on GitHub
- `.github/workflows/build.yml` (repo root): builds Windows/macOS/Linux on
  every push; on `v*` tags it publishes binaries to a GitHub Release.
- `.github/workflows/pages.yml` + `site/`: landing page deployed to GitHub
  Pages (enable Pages = "GitHub Actions" in repo settings).
- Workflows live at the repo root (`.github/`) with the app in `app/` and the
  site in `site/`; releases publish on `v*` tags.

## Text & smart features
- **Grab text (OCR)**: Windows uses the built-in `Windows.Media.Ocr` engine;
  other platforms shell out to `tesseract` if installed. Results can be copied
  or inserted as editable text.
- **Smart redact**: OCR word boxes are checked for email addresses, phone
  numbers, card-like digit sequences and ID-like patterns; matches are blacked
  out on the base image (undoable). Heuristic, not ML — false positives possible.
- **Simplify**: median-cut posterization to 16 flat colours (undoable).
- **Move area (tool)**: select a region, drag it elsewhere; the gap is filled
  with the surrounding border-average colour (smart-move lite, undoable).
- **Step recorder** (Windows): a low-level mouse hook records clicks outside
  the app window; each click becomes a new page with a numbered marker.
  Clicks inside the app window are ignored so buttons still work.

## Annotations extras
- **Callout**: filled text box with a tail; edit text/size on the right.
- **Stamp**: click to place a glyph badge (✓ ! ? ★ ♥ OK NO →), editable.
- **Spotlight**: drag an area; everything outside dims (rendered, non-destructive).
- **Magnify**: drag a source area; a circular lens shows it enlarged elsewhere
  (drag the lens to reposition; radius slider on the right).
- **Quick styles & themes**: save/apply colour+stroke presets (persisted in
  config.json) and pick a canvas theme (Dark / Light / Checkerboard).
- **Capture info strip**: appends OS + date/time + page title + size bar to the page.
- **Step guide (templates-lite)**: composes all tray pages into one tall guide
  image with numbered headings.

## Screen recording (GIF / MP4)
- Record a picked area or the full monitor to animated **GIF** (built-in), or
  **MP4** when `ffmpeg` is on PATH (checked up front with a clear message).
- Options: FPS (5–30), cursor highlight, click ripple animations.
- **Webcam PiP**: pick a camera, composite it live into recordings
  (square or circular, size slider; corner is bottom-right).
- **Microphone audio**: recorded alongside; muxed into MP4 when ffmpeg is
  present, otherwise saved as a `.wav` next to the video. "Clean audio"
  applies a high-pass + RMS noise gate and writes `*_clean.wav`.
- **Trim/combine**: load GIF(s), drag start/end sliders, save the trimmed GIF,
  or save any frame as its own page.
- **GIF from pages**: slideshow of all tray pages at a chosen slide duration.

## Pages (capture tray)
- Every capture, print, open or paste becomes a new page in the tray at the bottom,
  like Snagit's recent-captures tray. Clicking a thumbnail switches to that page.
- Pages can be closed with the × (always shown on the active page, on hover for the
  others), right-click → Close page, middle-click on a thumbnail, the "Close page"
  button in the tray, or Ctrl+W.
- Each page keeps its own annotations and undo history (40 steps).
- The tray thumbnail is a 96×60 preview; switching pages clears the "save to" path
  so a save can never overwrite another page's file.
- Closing a page with unsaved edits asks first (Save / Don't save / Cancel);
  an untouched page closes straight away. There is no library, so a discarded
  page is gone.

## Output
- Copy to clipboard (Ctrl+C), save as PNG (Ctrl+S / Save as), print (Ctrl+P).
- Open images: File → Open, drag & drop, Ctrl+V paste, or pass a path on the command line.
- Supported input formats: PNG, JPEG, BMP, GIF, WebP, and the first page of PDF files.

## Virtual printer (Windows)
- File → "Install printer…" creates a "SnagCraft" printer queue (asks for
  administrator permission once, via UAC). It uses the inbox "Microsoft Print To PDF"
  driver and writes each job to `%LOCALAPPDATA%\SnagCraft\print-inbox\print.pdf`.
- The app watches that file: anything you print to "SnagCraft" from any program is
  rendered and opened in the editor (a small dialog asks first if you have unsaved
  annotations).
- File → "Remove printer" deletes the queue again.
- On macOS/Linux the equivalent would be a CUPS backend; not implemented yet.

## Keyboard
- Ctrl+Z undo, Ctrl+Y / Ctrl+Shift+Z redo, Delete remove selected object.
- Ctrl+O open, Ctrl+S save, Ctrl+C copy, Ctrl+V paste, Ctrl+P print.
- Enter applies a pending crop/capture; Esc cancels it.

## Headless screenshot mode
- `snagcraft.exe --screenshot out.png` starts without focus (always-on-bottom on
  Windows), draws 120 frames, saves the window picture and exits.

## Known limits vs. Snagit
- A real "Snagit printer" is a Windows printer driver; this app accepts printed
  output by opening/dropping the resulting image (or via paste) instead.
- Drawing on screen *while* recording, webcam background blur (needs person
  segmentation), and seamless screen↔webcam swap (PiP size approximates it)
  are not implemented. System audio capture is not included (microphone only).
- Smart move is region-based (select + drag), not Snagit's automatic UI-element
  detection; Simplify is posterization, not vector tracing. Background removal
  is a tolerance flood-fill, not ML subject segmentation, and webcam
  background blur/virtual backgrounds are not implemented.
- Snagit `.snagx` files open as flattened images (their editable layer data is
  TechSmith-internal); SnagCraft-written `.snagx` files are editable here but
  Snagit may not reconstruct our annotations from them.
- Custom shortcuts cover capture + presets while the app has focus; no global
  OS hotkeys yet.
- Annotation objects can be moved/edited but not resized with handles yet.
