# Gemma Lens

A tray-resident app that analyzes images and text **completely offline** with a local Gemma 4 E4B model.
Built on Rust + Tauri 2, with llama.cpp embedded in the process (no external server, no Ollama).
It has no window: it sits in the system tray and serves a LINE-style chat UI to your browser at `http://localhost:1420`.

## Architecture

```
┌──────────── Tauri app (single process, tray only) ──────────┐
│  Tray menu ── open chat / settings / quit                    │
│                                                              │
│  server.rs (axum, 127.0.0.1) ──▶ engine/ (worker thread)     │
│    UI assets + /api/*              llama.cpp + mtmd          │
└──────▲───────────────────────────────────────────▲──────────┘
       │ HTTP (fetch / SSE / NDJSON)                │
  Browser: Svelte 5 (View / ViewModel / Model)     models/*.gguf
```

| Layer | Location |
|---|---|
| View | `src/App.svelte` (routing), `src/lib/views/chat/` (chat UI), `src/lib/views/config/` (`/config`) |
| ViewModel | `src/lib/viewmodels/chatViewModel.svelte.ts`, `configViewModel.svelte.ts` |
| Model (frontend) | `src/lib/models/` (HTTP API client, settings client, attachment loading, types) |
| Model (Rust) | `src-tauri/src/engine/` (inference engine, prompt building) |
| HTTP server (Rust) | `src-tauri/src/server.rs` (UI + API on localhost) |
| Tray (Rust) | `src-tauri/src/tray.rs` (tray menu, opening the browser) |
| Settings (Rust) | `src-tauri/src/settings.rs` (generation settings, persisted as JSON) |

- Model: `gemma-4-E4B-it-Q4_0.gguf` (4.6GB) + image encoder `mmproj-gemma-4-E4B-it-Q8_0.gguf` (0.56GB)
- Gemma 4 is Apache-2.0, so bundling it with the installer is fine (include the license text in the distribution)

## Setup (WSL / Ubuntu)

```bash
# 1. System packages (once)
sudo apt update
sudo apt install -y libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev \
  libayatana-appindicator3-dev libssl-dev clang libclang-dev patchelf file
# for the Vulkan backend (--features vulkan)
sudo apt install -y libvulkan-dev glslc spirv-headers

# 2. JS dependencies
pnpm install

# 3. Download the models (once, needs network)
pnpm fetch-models
```

On Windows (PowerShell), use `pnpm fetch-models:win` instead (`scripts/fetch-models.ps1`: same files and SHA256 check,
resumes interrupted downloads with the built-in `curl.exe`). Keep the file list/hashes in both scripts in sync.

## Development

```bash
pnpm app:dev                              # CPU only
pnpm tauri dev --features vulkan          # + Vulkan (NVIDIA / AMD / Intel)
pnpm tauri dev --features vulkan,cuda     # + CUDA (NVIDIA, fastest)
```

### llama.cpp backends (dynamic loading)

llama.cpp is built with `dynamic-backends`: the CPU code (one library per instruction set, from SSE4.2 to AVX-512/Zen 4)
and each GPU backend are separate shared libraries, and the app loads them at startup, so one build runs on any PC
and picks what it can use (CUDA > ROCm > Metal > Vulkan > CPU). A missing driver just means that backend isn't used.
Only one GPU is used, even if the same card is visible via both CUDA and Vulkan.

- Vulkan build deps (Ubuntu): `sudo apt install libvulkan-dev glslc spirv-headers` (Windows: LunarG Vulkan SDK)
- CUDA build deps: CUDA Toolkit 12.8+ (needed for RTX 50 series)
- `build.rs` collects the libraries into `src-tauri/bundle-libs/` (git-ignored) for bundling:
  `lib/` (libllama, libggml, … loaded at process start) → resource root, `backends/` → `backends/`
- Backends are searched in: `GEMMA_LENS_BACKENDS_DIR` → `<resource>/backends` → `backends/` next to the executable → (dev) build output
- Note: WSL has no Vulkan driver for the GPU (NVIDIA only provides CUDA there), so Vulkan finds no device in WSL

The first build compiles llama.cpp, so it takes several minutes.
Building is slow on `/mnt/c`, so if it bothers you, move the build output to the Linux side:

```bash
export CARGO_TARGET_DIR=$HOME/.cache/gemma-lens-target
```

Rust unit tests: `cd src-tauri && cargo test`

## Usage

Starting the app puts an icon in the system tray and opens `http://localhost:1420` in the default browser.

- Tray menu: status, **Open chat**, **Open settings**, **Quit Gemma Lens** (left click on Windows/macOS opens the chat)
- Launching it again doesn't start a second copy; it just opens the chat in the browser
- Set `GEMMA_LENS_NO_BROWSER=1` to skip opening the browser at startup
- WSL: the browser is opened on the Windows side via `explorer.exe`. WSLg has no system tray, so stop the app with Ctrl+C

| | Port 1420 | Rust HTTP server |
|---|---|---|
| Distributable | served by Rust (UI + API) | `127.0.0.1:1420` |
| `pnpm app:dev` | Vite (proxies `/api` to Rust) | `127.0.0.1:1430` |

- Listens on `127.0.0.1` only and rejects non-localhost `Host` headers (DNS rebinding protection)
- Override the port with `GEMMA_LENS_PORT`
- API: `GET /api/status`, `GET /api/status/stream` (SSE), `POST /api/analyze` (conversation in, NDJSON stream out), `POST /api/cancel`, `GET|PUT|DELETE /api/settings`

### PDF

PDFs are read in the browser with pdf.js (bundled, including CMaps for Japanese text, so it works offline).

- Text pages are extracted as text (NFKC-normalized); pages with almost no text (scans) are rendered as images
- A PDF that fits in one pass is sent as-is. A longer one is **split into chunks** (~4,500 tokens / up to 3 page images each),
  each chunk is read in turn to extract what's relevant to the question (temperature 0), and the notes are merged
  (`src/lib/models/pdfChunker.ts`, `pdfReader.ts`). The notes stay in the conversation, so follow-up questions don't re-read the PDF
- Up to 200 pages, 100MB per file

### Settings page

Settings (system prompt, temperature, max tokens, GPU use) are edited at `http://localhost:1420/config` (alias: `/settings`).
It also has a **"Use the GPU when available"** toggle: switching it reloads the model on the GPU or CPU
(only in a CUDA/Vulkan/Metal build with a GPU present; otherwise it always runs on the CPU and the toggle is disabled).
If loading onto the GPU fails (e.g. out of VRAM), the app falls back to the CPU.
The chat UI deliberately has no link to it. Settings are saved to `settings.json` in the app config directory
(Linux: `~/.config/dev.local.gemmalens/`) and apply to both the app window and the browser.

## Distributable build

```bash
pnpm app:build                       # → src-tauri/target/release/bundle/{deb,appimage}
pnpm app:build --features cuda
```

`app:build` merges `src-tauri/tauri.bundle.conf.json` and bundles the models as resources
(dev runs don't copy the models; they read `src-tauri/models` directly).

At startup, models are searched for in this order:
1. Environment variable `GEMMA_LENS_MODEL_DIR`
2. `models/` under the install location's resource directory
3. `models/` next to the executable (portable distribution)
4. (dev only) `src-tauri/models/`

## Windows / macOS support (later)

- **Windows**: build on Windows itself (Rust + Node + VS Build Tools). NSIS/MSI have a 2GB limit,
  so the models (5GB) can't go inside the installer → either a **zip that puts `models/` next to the exe**
  or a separate model installer.
- **macOS**: Metal is enabled automatically. `.dmg` has no size limit, so the models can be bundled as-is.
- CI builds for all three OSes are possible with a matrix on GitHub Actions (`tauri-apps/tauri-action`).
