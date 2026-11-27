//! Gemma Lens: タスクトレイに常駐し、ブラウザ向けに UI と推論 API を提供する。

pub mod engine;
mod paths;
mod server;
mod settings;
mod tray;

use std::sync::Arc;

use engine::{Engine, EngineConfig, EngineStatus};
use tauri::{Manager, RunEvent};
use tokio::sync::broadcast;

pub fn run() {
    tauri::Builder::default()
        // 単一起動は最初に登録する必要がある
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| tray::open_page(app, "/")))
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let handle = app.handle().clone();

            // トレイが使えない環境（WSLg など）でもサーバーは動かす
            let status_item = tray::create(&handle)
                .map_err(|e| eprintln!("[gemma-lens] タスクトレイを作成できません: {e}"))
                .ok();

            // 状態変化はトレイメニューとブラウザ (SSE) の両方へ通知する
            let (status_tx, _) = broadcast::channel::<EngineStatus>(16);
            let http_tx = status_tx.clone();
            let on_status = Arc::new(move |status: &EngineStatus| {
                if let Some(item) = &status_item {
                    let _ = item.set_text(tray::status_label(status));
                }
                let _ = http_tx.send(status.clone());
            });

            let paths = paths::resolve(&handle);
            let settings_path = app.path().app_config_dir().ok().map(|d| d.join("settings.json"));
            let settings = Arc::new(settings::SettingsStore::load(settings_path));
            let backends = paths::resolve_backends(&handle);
            let config = EngineConfig::new(paths.model, Some(paths.mmproj), settings.get().use_gpu, backends);
            let engine = Engine::spawn(config, on_status);
            server::start(handle.clone(), engine, settings, status_tx);

            if std::env::var_os("GEMMA_LENS_NO_BROWSER").is_none() {
                tray::open_page(&handle, "/");
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building Gemma Lens")
        .run(|_app, event| {
            // ウィンドウを持たないので、明示的な終了 (トレイの「終了」) 以外では終わらない
            if let RunEvent::ExitRequested { code: None, api, .. } = event {
                api.prevent_exit();
            }
        });
}
