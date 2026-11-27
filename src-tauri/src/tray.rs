//! タスクトレイ常駐とブラウザ起動。
//!
//! ウィンドウは持たず、UI はブラウザで `http://localhost:1420` を開いて使う。
//! トレイのメニューからチャット・設定を開いたり、アプリを終了したりする。

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Wry};
use tauri_plugin_opener::OpenerExt;

use crate::engine::EngineStatus;
use crate::server;

const MENU_OPEN: &str = "open";
const MENU_CONFIG: &str = "config";
const MENU_QUIT: &str = "quit";

/// トレイアイコンを作り、状態表示用のメニュー項目を返す。
pub fn create(app: &AppHandle) -> tauri::Result<MenuItem<Wry>> {
    let status = MenuItem::with_id(app, "status", "起動しています…", false, None::<&str>)?;
    let open = MenuItem::with_id(app, MENU_OPEN, "チャットを開く", true, None::<&str>)?;
    let config = MenuItem::with_id(app, MENU_CONFIG, "設定を開く", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, MENU_QUIT, "Gemma Lens を終了", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &status,
            &PredefinedMenuItem::separator(app)?,
            &open,
            &config,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;

    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("Gemma Lens")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            MENU_OPEN => open_page(app, "/"),
            MENU_CONFIG => open_page(app, "/config"),
            MENU_QUIT => app.exit(0),
            _ => {}
        })
        // 左クリックでチャットを開く（Linux のトレイはクリックを通知しないのでメニューから開く）
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                open_page(tray.app_handle(), "/");
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(status)
}

/// トレイメニューに出す状態表示。
pub fn status_label(status: &EngineStatus) -> String {
    match status {
        EngineStatus::Loading { message } => message.clone(),
        EngineStatus::Ready { vision, gpu, .. } => format!(
            "準備完了（{} ・ {}）",
            if gpu.is_some() { "GPU" } else { "CPU" },
            if *vision { "画像とテキスト" } else { "テキストのみ" }
        ),
        EngineStatus::MissingModel { .. } => "モデルが見つかりません（チャット画面に手順があります）".into(),
        EngineStatus::Error { message } => format!("エラー: {message}"),
    }
}

/// 既定のブラウザで画面を開く。
pub fn open_page(app: &AppHandle, path: &str) {
    let url = format!("http://localhost:{}{path}", server::page_port());
    let result = if is_wsl() {
        // WSL には既定ブラウザの仕組みがないので Windows 側のブラウザで開く。
        // 終了を待って回収しないとゾンビプロセスが残る。
        std::process::Command::new("explorer.exe")
            .arg(&url)
            .spawn()
            .map(|mut child| {
                std::thread::spawn(move || child.wait());
            })
            .map_err(|e| e.to_string())
    } else {
        app.opener().open_url(&url, None::<&str>).map_err(|e| e.to_string())
    };
    if let Err(e) = result {
        eprintln!("[gemma-lens] ブラウザを開けません（{url} を手動で開いてください）: {e}");
    }
}

fn is_wsl() -> bool {
    cfg!(target_os = "linux") && std::env::var_os("WSL_DISTRO_NAME").is_some()
}
