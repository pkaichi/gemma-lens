# Third-Party Notices

Gemma Lens itself is released under the MIT License (see `LICENSE`).
It includes or uses the following third-party software. Each component is the property of its respective authors
and is distributed under its own license.

## Bundled in the application

| Component | License | Notes |
|---|---|---|
| [llama.cpp / ggml](https://github.com/ggml-org/llama.cpp) | MIT | Inference engine (`llama`, `ggml*`, `mtmd` libraries and `backends/`). Full text below |
| [llama-cpp-2 / llama-cpp-sys-2](https://github.com/utilityai/llama-cpp-rs) | MIT OR Apache-2.0 | Rust bindings for llama.cpp |
| [Tauri](https://github.com/tauri-apps/tauri) | MIT OR Apache-2.0 | Application framework |
| [axum](https://github.com/tokio-rs/axum), [tokio](https://github.com/tokio-rs/tokio), [serde](https://github.com/serde-rs/serde) | MIT (axum, tokio), MIT OR Apache-2.0 (serde) | HTTP server and runtime |
| [Svelte](https://github.com/sveltejs/svelte) | MIT | UI framework (compiled into the UI) |
| [PDF.js (pdfjs-dist)](https://github.com/mozilla/pdf.js) | Apache-2.0 | PDF reading in the UI |
| PDF.js CMaps (Adobe) | BSD-3-Clause | `pdfjs/cmaps/LICENSE` |
| PDF.js standard fonts (Foxit, Liberation) | BSD-style (Foxit), SIL OFL 1.1 (Liberation) | `pdfjs/standard_fonts/LICENSE_*` |
| PDF.js image decoders and helpers (PDFium JBIG2, OpenJPEG, qcms, QuickJS) | BSD-3-Clause, BSD-2-Clause, MIT | `pdfjs/wasm/LICENSE_*` |
| PDF.js ICC profiles | CC0 1.0 | `pdfjs/iccs/LICENSE` |

The PDF.js license files listed above are shipped next to the corresponding files in the UI assets (`/pdfjs/...`).
Other Rust crates and npm packages used at build time are distributed under permissive licenses
(mainly MIT and/or Apache-2.0); see `src-tauri/Cargo.lock` and `pnpm-lock.yaml` for the full list.

## Downloaded separately (not bundled)

| Component | License | Notes |
|---|---|---|
| [Gemma 4 E4B (GGUF, ggml-org/gemma-4-E4B-it-GGUF)](https://huggingface.co/ggml-org/gemma-4-E4B-it-GGUF) | Apache-2.0 | Downloaded by `fetch-models.ps1` / `fetch-models.sh` from Hugging Face |

---

## llama.cpp / ggml

```
MIT License

Copyright (c) 2023-2026 The ggml authors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Apache License 2.0

PDF.js, Gemma 4 and (optionally) llama-cpp-2, Tauri and serde are licensed under the Apache License, Version 2.0.
You may obtain a copy of the License at <https://www.apache.org/licenses/LICENSE-2.0>.
The PDF.js copy is included as `pdfjs/LICENSE` in the UI assets.
