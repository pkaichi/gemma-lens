# Gemma Lens

English | [日本語](README.ja.md)

A tray-resident app that analyzes images, PDFs and text **completely offline** with a local Gemma 4 E4B model.
Built on Rust + Tauri 2, with llama.cpp embedded in the process (no external server, no Ollama).
It has no window: it sits in the system tray and serves a LINE-style chat UI to your browser at `http://localhost:1420`.

## Quick start

### 1. Clone

```bash
git clone https://github.com/pkaichi/gemma-lens.git
cd gemma-lens
```

### 2. Set up

<details open>
<summary><b>Linux / WSL (Ubuntu)</b></summary>

```bash
# Build tools (once)
sudo apt update
sudo apt install -y libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev \
  libayatana-appindicator3-dev libssl-dev clang libclang-dev patchelf file
# Vulkan backend (for --features vulkan)
sudo apt install -y libvulkan-dev glslc spirv-headers
# Rust: https://rustup.rs   Node.js 22+ and pnpm: corepack enable

# JS dependencies
pnpm install

# Models (~5GB, once) → models/ in the repository
pnpm fetch-models
```

</details>

<details open>
<summary><b>Windows (PowerShell)</b></summary>

```powershell
# Build tools (once). In the Build Tools installer, select "Desktop development with C++"
winget install Rustlang.Rustup OpenJS.NodeJS.LTS Kitware.CMake LLVM.LLVM Microsoft.VisualStudio.2022.BuildTools
winget install KhronosGroup.VulkanSDK   # for --features vulkan
corepack enable                         # pnpm

# JS dependencies
pnpm install

# Models (~5GB, once) → models\ in the repository
pnpm fetch-models:win
```

</details>

### 3. Build and run

```bash
pnpm app:dev                              # run in development (CPU only)
pnpm tauri dev --features vulkan          # run in development + Vulkan GPU

pnpm app:build --features vulkan          # installer → src-tauri/target/release/bundle/
                                          #   Linux: deb/, appimage/   Windows: nsis/*-setup.exe
```

The first build compiles llama.cpp and takes several minutes.
On WSL, building under `/mnt/c` is slow; move the build output to the Linux side with
`export CARGO_TARGET_DIR=$HOME/.cache/gemma-lens-target`.

Tests: `cd src-tauri && cargo test` (Rust), `pnpm check` (Svelte / TypeScript)

## Installing (users)

1. Download the installer from [Releases](https://github.com/pkaichi/gemma-lens/releases/latest)
   - Windows: `Gemma Lens_<version>_x64-setup.exe` (per-user install, no admin rights needed)
   - Linux: `.deb` or `.AppImage`
2. Download the model script from the same page and run it once (about 5GB)
   - Windows: `powershell -ExecutionPolicy Bypass -File fetch-models.ps1`
   - Linux: `bash fetch-models.sh`
3. Start Gemma Lens. If the models aren't there yet, the chat page shows these steps and the folder to use;
   once the download finishes the app loads the model automatically (no restart needed)

The binaries aren't code-signed, so Windows SmartScreen warns on first run ("More info" → "Run anyway").

## How it works

```mermaid
flowchart LR
    subgraph App["Tauri app (single process, tray only)"]
        Tray["Tray menu<br/>open chat / settings / quit"]
        Server["server.rs<br/>axum on 127.0.0.1<br/>UI assets + /api/*"]
        Engine["engine/<br/>worker thread<br/>llama.cpp + mtmd"]
        Server -->|"jobs (channel)"| Engine
        Engine -->|"status / tokens"| Server
    end
    Browser["Browser<br/>Svelte 5 UI<br/>View / ViewModel / Model"]
    Models[("models/*.gguf")]
    Browser <-->|"HTTP<br/>fetch / SSE / NDJSON"| Server
    Tray -->|"opens"| Browser
    Models --> Engine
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

### Models

- `gemma-4-E4B-it-Q4_0.gguf` (4.6GB) + image encoder `mmproj-gemma-4-E4B-it-Q8_0.gguf` (0.56GB), Apache-2.0
- Not bundled with the installer (NSIS has a 2GB limit); downloaded once with `fetch-models.ps1` / `fetch-models.sh`
- Downloads resume if interrupted, are written as `*.part`, and are renamed only after the SHA256 matches.
  The image encoder is fetched first so the app never loads the model text-only by accident

Models live in a `models` folder **next to the app**, so you can find them in Explorer / a file manager
and add or replace `.gguf` files later.

| Where | Model folder |
|---|---|
| Windows (installer) | `models\` in the install folder (e.g. `%LOCALAPPDATA%\Gemma Lens\models`) |
| Linux (AppImage) | `models/` next to the `.AppImage` file |
| Linux (deb) | `~/.local/share/io.github.pkaichi.gemmalens/models` (the folder next to `/usr/bin` isn't writable) |
| Development | `models/` in the repository |

The scripts pick the same folder automatically (repository → installed app / AppImage next to the script → user folder).
To use another folder, pass it to the script (`-Dest <dir>` / `bash fetch-models.sh <dir>`) and point the app at it
with `GEMMA_LENS_MODEL_DIR`. When the model is missing, the chat page shows the exact command with the right folder.

At startup the model is looked up like this:

```mermaid
flowchart TD
    Start([App starts]) --> Search["Look for the model in order:<br/>1. GEMMA_LENS_MODEL_DIR<br/>2. models/ next to the app<br/>3. user folder (deb)"]
    Search -->|found| Load["Load model"]
    Search -->|not found| Place["Pick where to put it:<br/>GEMMA_LENS_MODEL_DIR, else models/ next to the app<br/>if writable, else the user folder"]
    Place --> Wait["Status: missingModel<br/>setup guide + command in the chat page<br/>check every 3 s"]
    Wait -->|file appears| Load
    Load --> Mmproj{"mmproj<br/>exists?"}
    Mmproj -->|yes| Vision([Ready: images + text])
    Mmproj -->|no| Text([Ready: text only])
```

### llama.cpp backends (dynamic loading)

llama.cpp is built with `dynamic-backends`: the CPU code (one library per instruction set, from SSE4.2 to AVX-512/Zen 4)
and each GPU backend are separate shared libraries that the app loads at startup, so one build runs on any PC
and picks what it can use. A missing driver just means that backend isn't used.

```mermaid
flowchart LR
    Start([Startup]) --> LoadAll["Load every library in backends/"]
    LoadAll --> Pick{"Usable GPU?"}
    Pick -->|"CUDA > ROCm > Metal > Vulkan"| GPU["Put all layers on that one GPU"]
    Pick -->|none, or GPU turned off in settings| CPU["CPU<br/>(best instruction set)"]
    GPU -->|"load fails (e.g. out of VRAM)"| CPU
```

- Only one GPU is used, even if the same card is visible via both CUDA and Vulkan
- Build deps: Vulkan → `libvulkan-dev glslc spirv-headers` (Ubuntu) / LunarG Vulkan SDK (Windows);
  CUDA → CUDA Toolkit 12.8+ (needed for RTX 50 series), `--features vulkan,cuda`
- `build.rs` collects the libraries into `src-tauri/bundle-libs/` (git-ignored) for bundling:
  `lib/` (libllama, libggml, … loaded at process start) → resource root, `backends/` → `backends/`
- Backends are searched in: `GEMMA_LENS_BACKENDS_DIR` → `<resource>/backends` → `backends/` next to the executable → (dev) build output
- WSL has no Vulkan driver for the GPU (NVIDIA only provides CUDA there), so Vulkan finds no device in WSL

### PDF

PDFs are read in the browser with pdf.js (bundled, including CMaps for Japanese text, so it works offline).

```mermaid
flowchart TD
    PDF[/PDF/] --> Extract["Per page: extract text (NFKC)<br/>pages with almost no text → render as image"]
    Extract --> Fits{"Fits in one pass?"}
    Fits -->|yes| Send["Send as-is with the question"]
    Fits -->|no| Split["Split into chunks<br/>~4,500 tokens / up to 3 page images"]
    Split --> Read["Read each chunk in turn<br/>extract what's relevant (temperature 0)"]
    Read --> Merge["Merge the notes and answer"]
```

- The notes stay in the conversation, so follow-up questions don't re-read the PDF
  (`src/lib/models/pdfChunker.ts`, `pdfReader.ts`)
- Up to 200 pages, 100MB per file

## Usage

Starting the app puts an icon in the system tray and opens `http://localhost:1420` in the default browser.

- Tray menu: status, **Open chat**, **Open settings**, **Quit Gemma Lens** (left click on Windows/macOS opens the chat)
- Launching it again doesn't start a second copy; it just opens the chat in the browser
- Set `GEMMA_LENS_NO_BROWSER=1` to skip opening the browser at startup
- WSL: the browser is opened on the Windows side via `explorer.exe`. WSLg has no system tray, so stop the app with Ctrl+C

### Settings page

Settings (system prompt, temperature, max tokens, GPU use) are edited at `http://localhost:1420/config` (alias: `/settings`).
The **"Use the GPU when available"** toggle reloads the model on the GPU or CPU
(only in a CUDA/Vulkan/Metal build with a GPU present; otherwise it always runs on the CPU and the toggle is disabled).
The chat UI deliberately has no link to it. Settings are saved to `settings.json` in the app config directory
(Linux: `~/.config/io.github.pkaichi.gemmalens/`).

### HTTP server and API

| | Port 1420 | Rust HTTP server |
|---|---|---|
| Distributable | served by Rust (UI + API) | `127.0.0.1:1420` |
| `pnpm app:dev` | Vite (proxies `/api` to Rust) | `127.0.0.1:1430` |

- Listens on `127.0.0.1` only and rejects non-localhost `Host` headers (DNS rebinding protection)
- Override the port with `GEMMA_LENS_PORT`
- API: `GET /api/status`, `GET /api/status/stream` (SSE), `POST /api/analyze` (conversation in, NDJSON stream out),
  `POST /api/cancel`, `GET|PUT|DELETE /api/settings`

## Building installers

`pnpm app:build` merges `src-tauri/tauri.bundle.conf.json`, which bundles the llama.cpp libraries, backends,
`LICENSE` and `THIRD_PARTY_NOTICES.md` (not the models).
Installer types are per OS: `tauri.linux.conf.json` (deb, AppImage) and `tauri.windows.conf.json` (NSIS, per-user install).

## Releasing

`.github/workflows/release.yml` (GitHub Actions) builds and publishes releases.

```mermaid
flowchart LR
    Bump["Bump version in<br/>package.json, Cargo.toml,<br/>tauri.conf.json"] --> Tag["git tag v0.1.0<br/>git push origin v0.1.0"]
    Tag --> Check["CI: check versions<br/>match the tag"]
    Check --> Draft["CI: create draft release<br/>+ fetch-models scripts"]
    Draft --> Win["CI: Windows build<br/>NSIS + Vulkan"]
    Draft --> Linux["CI: Linux build<br/>deb / AppImage + Vulkan"]
    Win --> Review["Check the draft<br/>and publish by hand"]
    Linux --> Review
```

- Running the workflow manually (Actions → Release → Run workflow) only builds and keeps the installers as artifacts,
  which is handy for testing before tagging
- CUDA isn't built in CI (the toolkit install and build take too long); NVIDIA GPUs use Vulkan
- macOS: Metal is enabled automatically; not in CI yet

## License

Gemma Lens is released under the [MIT License](LICENSE).
Bundled third-party software (llama.cpp, PDF.js, Tauri, …) and the separately downloaded Gemma 4 model are
listed with their licenses in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md); both files are installed with the app.
