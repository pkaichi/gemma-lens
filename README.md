# Gemma Lens

A desktop app that analyzes images and text **completely offline** with a local Gemma 4 E4B model.
Built on Rust + Tauri 2, with llama.cpp embedded in the process (no external server, no Ollama).

## Architecture

```
┌──────────── Tauri app (single process) ─────────────────────┐
│  WebView (Svelte 5)              Rust                        │
│  ┌──────────────┐  invoke/Channel  ┌──────────────────────┐  │
│  │ View         │ ───────────────▶ │ commands.rs          │  │
│  │ ViewModel    │ ◀── token stream │ engine/ (worker      │  │
│  │ Model(service)│                 │  thread)             │  │
│  └──────────────┘                  │  llama.cpp + mtmd    │  │
│                                    └──────────┬───────────┘  │
│                       models/*.gguf (bundled in installer) ◀─┘│
└──────────────────────────────────────────────────────────────┘
```

| Layer | Location |
|---|---|
| View | `src/App.svelte`, `src/lib/views/*.svelte` |
| ViewModel | `src/lib/viewmodels/analyzerViewModel.svelte.ts` |
| Model (frontend) | `src/lib/models/` (IPC service, attachment loading, types) |
| Model (Rust) | `src-tauri/src/engine/` (inference engine, prompt building) |

- Model: `gemma-4-E4B-it-Q4_0.gguf` (4.6GB) + image encoder `mmproj-gemma-4-E4B-it-Q8_0.gguf` (0.56GB)
- Gemma 4 is Apache-2.0, so bundling it with the installer is fine (include the license text in the distribution)

## Setup (WSL / Ubuntu)

```bash
# 1. System packages (once)
sudo apt update
sudo apt install -y libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev \
  libayatana-appindicator3-dev libssl-dev clang libclang-dev patchelf file

# 2. JS dependencies
pnpm install

# 3. Download the models (once, needs network)
pnpm fetch-models
```

## Development

```bash
pnpm app:dev                         # CPU inference
pnpm tauri dev --features cuda       # NVIDIA GPU (needs CUDA Toolkit 12.8+)
pnpm tauri dev --features vulkan     # Vulkan (needs the Vulkan SDK)
```

The first build compiles llama.cpp, so it takes several minutes.
Building is slow on `/mnt/c`, so if it bothers you, move the build output to the Linux side:

```bash
export CARGO_TARGET_DIR=$HOME/.cache/gemma-lens-target
```

Rust unit tests: `cd src-tauri && cargo test`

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
