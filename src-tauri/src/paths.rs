//! 同梱ファイル（モデル・llama.cpp のバックエンド）の場所を解決する。
//!
//! モデルの探索順:
//! 1. 環境変数 `GEMMA_LENS_MODEL_DIR`
//! 2. インストール先のリソースディレクトリ `<resource>/models`（配布版）
//! 3. 実行ファイルと同じ場所の `models`（ポータブル配布）
//! 4. 開発時のみ `src-tauri/models`

use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

pub const MODEL_FILE: &str = "gemma-4-E4B-it-Q4_0.gguf";
pub const MMPROJ_FILE: &str = "mmproj-gemma-4-E4B-it-Q8_0.gguf";

pub struct ModelPaths {
    pub model: PathBuf,
    pub mmproj: Option<PathBuf>,
}

pub fn resolve(app: &AppHandle) -> ModelPaths {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(dir) = std::env::var_os("GEMMA_LENS_MODEL_DIR") {
        candidates.push(PathBuf::from(dir));
    }
    if let Ok(resource) = app.path().resource_dir() {
        candidates.push(resource.join("models"));
    }
    // ポータブル配布（zip 展開）用: 実行ファイルと同じ場所の models
    if let Some(exe_dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
        candidates.push(exe_dir.join("models"));
    }
    if cfg!(debug_assertions) {
        candidates.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("models"));
    }

    // 見つからない場合も、エラー表示用に最初の候補を返す
    let dir = candidates
        .iter()
        .find(|d| d.join(MODEL_FILE).is_file())
        .or(candidates.first())
        .cloned()
        .unwrap_or_else(|| PathBuf::from("models"));

    let mmproj = dir.join(MMPROJ_FILE);
    ModelPaths {
        model: dir.join(MODEL_FILE),
        mmproj: mmproj.is_file().then_some(mmproj),
    }
}

/// llama.cpp のバックエンド（`ggml-cpu-*` / `ggml-vulkan` / `ggml-cuda` などの共有ライブラリ）の場所。
///
/// 探索順:
/// 1. 環境変数 `GEMMA_LENS_BACKENDS_DIR`
/// 2. インストール先のリソースディレクトリ `<resource>/backends`（配布版）
/// 3. 実行ファイルと同じ場所の `backends`（ポータブル配布）
/// 4. 開発時のみ、ビルドで出力された場所
pub fn resolve_backends(app: &AppHandle) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(dir) = std::env::var_os("GEMMA_LENS_BACKENDS_DIR") {
        candidates.push(PathBuf::from(dir));
    }
    if let Ok(resource) = app.path().resource_dir() {
        candidates.push(resource.join("backends"));
    }
    if let Some(exe_dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
        candidates.push(exe_dir.join("backends"));
    }
    if cfg!(debug_assertions) {
        if let Some(dir) = llama_cpp_sys_2::BACKENDS_DIR {
            candidates.push(PathBuf::from(dir));
        }
    }
    candidates.into_iter().find(|d| has_backend(d))
}

/// CPU バックエンドがあれば、そのフォルダを使える（GPU は無くても CPU で動く）。
fn has_backend(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|entries| {
        entries
            .filter_map(Result::ok)
            .any(|e| e.file_name().to_string_lossy().contains("ggml-cpu"))
    })
}
