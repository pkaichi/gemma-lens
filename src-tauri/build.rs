//! ビルドスクリプト。
//!
//! llama.cpp は dynamic-backends で共有ライブラリとして作られるので、配布物に同梱するファイルを
//! `bundle-libs/` に集める（tauri.bundle.conf.json の resources から参照する）。
//! - `bundle-libs/lib/`      実行ファイルが起動時に読み込む llama.cpp 本体（libllama など）
//! - `bundle-libs/backends/` 起動後に読み込む CPU（命令セット別）・GPU のバックエンド

use std::fs;
use std::path::{Path, PathBuf};

/// 配布物の Linux でのリソースディレクトリ（`/usr/lib/<productName>`）。tauri.conf.json と揃える
const LINUX_RESOURCE_DIR: &str = "$ORIGIN/../lib/Gemma Lens";

fn main() {
    set_library_search_path();
    if let Err(e) = stage_bundle_libs() {
        println!("cargo:warning=llama.cpp のライブラリを bundle-libs に集められません: {e}");
    }
    remove_dangling_library_links();
    tauri_build::build()
}

/// llama-cpp-sys-2 の不具合の回避。
/// 同クレートは `libllama.so -> libllama.so.0` という相対シンボリックリンクを target/<profile>/ に
/// ハードリンクするが、そこには libllama.so.0 が無いのでリンク切れになる。次に feature を変えて
/// ビルドすると「存在しない」と判定して同名のリンクを作ろうとし、AlreadyExists で panic する。
/// リンク切れを片付けておけば、次のビルドで作り直される（実行時は cargo が設定する元の場所から読む）。
fn remove_dangling_library_links() {
    let Ok(out_dir) = std::env::var("OUT_DIR") else { return };
    let Some(profile_dir) = Path::new(&out_dir).ancestors().nth(3) else { return };
    for dir in [profile_dir.to_path_buf(), profile_dir.join("deps"), profile_dir.join("examples")] {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_llama_lib = ["libllama", "libggml", "libmtmd"].iter().any(|p| name.starts_with(p));
            let is_dangling = path.is_symlink() && !path.exists();
            if is_llama_lib && is_dangling {
                let _ = fs::remove_file(&path);
            }
        }
    }
}

/// 実行ファイルが llama.cpp 本体（共有ライブラリ）を見つけられるようにする。
/// Windows は実行ファイルと同じフォルダを自動で探すので不要。
fn set_library_search_path() {
    match std::env::var("CARGO_CFG_TARGET_OS").as_deref() {
        // 開発時は実行ファイルと同じ場所、配布物はリソースディレクトリ
        Ok("linux") => {
            println!("cargo:rustc-link-arg-bins=-Wl,-rpath,$ORIGIN");
            println!("cargo:rustc-link-arg-bins=-Wl,-rpath,{LINUX_RESOURCE_DIR}");
        }
        Ok("macos") => {
            println!("cargo:rustc-link-arg-bins=-Wl,-rpath,@executable_path");
            println!("cargo:rustc-link-arg-bins=-Wl,-rpath,@executable_path/../Resources");
        }
        _ => {}
    }
}

fn stage_bundle_libs() -> Result<(), String> {
    println!("cargo:rerun-if-env-changed=DEP_LLAMA_BACKENDS_DIR");
    let backends = PathBuf::from(std::env::var("DEP_LLAMA_BACKENDS_DIR").map_err(|_| "DEP_LLAMA_BACKENDS_DIR が未設定")?);
    let out = backends.parent().ok_or("バックエンドの出力先が不正")?;
    let stage = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").map_err(|e| e.to_string())?).join("bundle-libs");
    let stamp = stage.join(".source");
    let source = backends.to_string_lossy().into_owned();
    println!("cargo:rerun-if-changed={}", stamp.display());

    // すでに同じ場所から集めてあれば何もしない（記録ファイルを書き換えると毎回再ビルドになる）
    if fs::read_to_string(&stamp).is_ok_and(|s| s == source) {
        return Ok(());
    }

    // 前回のビルドの残り（別の feature で作ったバックエンドなど）を混ぜない
    let _ = fs::remove_dir_all(&stage);
    let lib_dst = stage.join("lib");
    let backends_dst = stage.join("backends");
    fs::create_dir_all(&lib_dst).map_err(|e| e.to_string())?;
    fs::create_dir_all(&backends_dst).map_err(|e| e.to_string())?;

    for dir in ["lib", "lib64", "bin"] {
        copy_matching(&out.join(dir), &lib_dst, is_runtime_library)?;
    }
    copy_matching(&backends, &backends_dst, |_| true)?;
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        set_rpath(&lib_dst, "$ORIGIN")?;
        set_rpath(&backends_dst, "$ORIGIN/..")?;
    }

    // cargo は以前ビルドした feature の組み合わせに戻すと、このスクリプトを実行せず前回の結果を使う。
    // その間に別の組み合わせで bundle-libs が書き換わっていると中身が食い違うので、
    // 集めた元の場所を記録したファイルを監視し、書き換わっていれば実行し直させる。
    fs::write(&stamp, source).map_err(|e| e.to_string())?;
    Ok(())
}

/// `dir` 内の共有ライブラリに、依存ライブラリを探す場所 (RUNPATH) を書き込む。
/// llama.cpp のインストール時に RUNPATH が消えるため、`backends/libggml-cpu-*.so` などが
/// 1 つ上の `libggml-base.so.0` を見つけられず、AppImage を作る linuxdeploy が失敗する。
/// （実行時はアプリが先に読み込んだ libggml-base を使うので、RUNPATH が無くても動く）
fn set_rpath(dir: &Path, rpath: &str) -> Result<(), String> {
    let Ok(entries) = fs::read_dir(dir) else { return Ok(()) };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        let status = std::process::Command::new("patchelf")
            .arg("--set-rpath")
            .arg(rpath)
            .arg(&path)
            .status()
            .map_err(|e| format!("patchelf を実行できません（sudo apt install patchelf）: {e}"))?;
        if !status.success() {
            return Err(format!("patchelf が失敗しました: {}", path.display()));
        }
    }
    Ok(())
}

/// 実行ファイルが起動時に必要とする共有ライブラリか。
/// Linux はバージョン番号付きの名前（soname: libllama.so.0）で読み込まれるので、その名前で同梱する。
/// libllama-common は llama.cpp のツール用で、このアプリでは使わない。
fn is_runtime_library(name: &str) -> bool {
    if name.contains("common") {
        return false;
    }
    let is_soname = name
        .rsplit_once(".so.")
        .is_some_and(|(_, ver)| !ver.is_empty() && ver.bytes().all(|b| b.is_ascii_digit()));
    let is_dylib = name.ends_with(".dylib") && name.matches('.').count() == 2; // libllama.0.dylib
    is_soname || is_dylib || name.ends_with(".dll")
}

/// `src` 内の条件に合うファイルを、シンボリックリンクをたどった中身で `dst` にコピーする。
fn copy_matching(src: &Path, dst: &Path, filter: impl Fn(&str) -> bool) -> Result<(), String> {
    let Ok(entries) = fs::read_dir(src) else { return Ok(()) };
    for entry in entries.filter_map(Result::ok) {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        if path.is_file() && filter(&name) {
            fs::copy(&path, dst.join(&name)).map_err(|e| format!("{name}: {e}"))?;
        }
    }
    Ok(())
}
