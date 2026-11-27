//! 同梱ファイル（モデル・llama.cpp のバックエンド）の場所を解決する。
//!
//! モデルは、ユーザーがエクスプローラーなどから見つけて追加・入れ替えできるよう、
//! アプリの隣の `models` フォルダを基本にする。
//!
//! モデルの探索順:
//! 1. 環境変数 `GEMMA_LENS_MODEL_DIR`
//! 2. アプリの隣の `models`
//!    - 配布版: 実行ファイルと同じ場所（AppImage は AppImage ファイルと同じ場所）
//!    - 開発時: リポジトリ直下の `models`
//! 3. ユーザーのデータフォルダ `<app_local_data>/models`（2 に書き込めない deb 版など）
//!    Linux: `~/.local/share/io.github.pkaichi.gemmalens/models`
//!
//! どこにも無い場合は、1 → 2（書き込める場合）→ 3 の順で最初の場所に置くよう案内する。

use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

pub const MODEL_FILE: &str = "gemma-4-E4B-it-Q4_0.gguf";
pub const MMPROJ_FILE: &str = "mmproj-gemma-4-E4B-it-Q8_0.gguf";

pub struct ModelPaths {
    pub model: PathBuf,
    /// 画像エンコーダを置く場所（ファイルが無ければテキストのみで動く）
    pub mmproj: PathBuf,
}

pub fn resolve(app: &AppHandle) -> ModelPaths {
    let env_dir = std::env::var_os("GEMMA_LENS_MODEL_DIR").map(PathBuf::from);
    let app_dir = app_models_dir();
    let user_dir = app.path().app_local_data_dir().ok().map(|d| d.join("models"));
    let candidates: Vec<PathBuf> = [env_dir.clone(), app_dir.clone(), user_dir.clone()].into_iter().flatten().collect();

    let found = candidates.iter().find(|d| d.join(MODEL_FILE).is_file()).cloned();
    // 見つからない場合は、ユーザーが置ける場所を案内する
    let dir = found
        .or(env_dir)
        .or(app_dir.filter(|d| is_writable(d)))
        .or(user_dir)
        .unwrap_or_else(|| PathBuf::from("models"));

    ModelPaths { model: dir.join(MODEL_FILE), mmproj: dir.join(MMPROJ_FILE) }
}

/// アプリの隣の `models` フォルダ。
fn app_models_dir() -> Option<PathBuf> {
    if cfg!(debug_assertions) {
        // 開発時の実行ファイルは target/ の中にあり cargo clean で消えるので、リポジトリ直下を使う
        return Path::new(env!("CARGO_MANIFEST_DIR")).parent().map(|repo| repo.join("models"));
    }
    // AppImage の実行ファイルは読み取り専用の一時フォルダにあるので、AppImage ファイル自体の場所を使う
    let base = match std::env::var_os("APPIMAGE") {
        Some(appimage) => PathBuf::from(appimage),
        None => std::env::current_exe().ok()?,
    };
    base.parent().map(|dir| dir.join("models"))
}

/// フォルダを作ってファイルを書き込めるか（deb 版の /usr/bin などは書き込めない）。
fn is_writable(dir: &Path) -> bool {
    if fs::create_dir_all(dir).is_err() {
        return false;
    }
    let probe = dir.join(".write-test");
    let ok = fs::write(&probe, b"").is_ok();
    let _ = fs::remove_file(&probe);
    ok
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
