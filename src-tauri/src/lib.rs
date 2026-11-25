mod commands;
pub mod engine;
mod paths;

use std::sync::Arc;

use engine::{Engine, EngineConfig, EngineStatus};
use tauri::{Emitter, Manager};

pub const STATUS_EVENT: &str = "engine-status";

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let paths = paths::resolve(app.handle());
            let config = EngineConfig::new(paths.model, paths.mmproj);

            let handle = app.handle().clone();
            let on_status = Arc::new(move |status: &EngineStatus| {
                let _ = handle.emit(STATUS_EVENT, status);
            });

            app.manage(Engine::spawn(config, on_status));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::engine_status,
            commands::analyze,
            commands::cancel_analysis,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Gemma Lens");
}
