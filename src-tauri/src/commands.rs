//! フロントエンドから呼ばれる Tauri コマンド（View ↔ Model の境界）。

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine as _;
use tauri::ipc::Channel;
use tauri::State;

use crate::engine::types::AnalyzeRequestDto;
use crate::engine::{AnalyzeRequest, Engine, EngineStatus, StreamEvent};

const DEFAULT_MAX_TOKENS: u32 = 1024;
const MAX_TOKENS_LIMIT: u32 = 8192;

#[tauri::command]
pub fn engine_status(engine: State<'_, Engine>) -> EngineStatus {
    engine.status()
}

/// 解析を開始する。結果は `on_event` チャネルにストリーミングされる。
#[tauri::command]
pub async fn analyze(
    engine: State<'_, Engine>,
    request: AnalyzeRequestDto,
    on_event: Channel<StreamEvent>,
) -> Result<(), String> {
    let images = request
        .images
        .iter()
        .enumerate()
        .map(|(i, b64)| {
            BASE64
                .decode(strip_data_url(b64))
                .map_err(|e| format!("画像 {} のデコードに失敗しました: {e}", i + 1))
        })
        .collect::<Result<Vec<_>, _>>()?;

    let req = AnalyzeRequest {
        system: request.system,
        prompt: request.prompt,
        documents: request.documents.into_iter().map(|d| (d.name, d.content)).collect(),
        images,
        max_tokens: request.max_tokens.unwrap_or(DEFAULT_MAX_TOKENS).clamp(1, MAX_TOKENS_LIMIT),
        temperature: request.temperature.unwrap_or(1.0).clamp(0.0, 2.0),
    };

    engine.submit(
        req,
        Box::new(move |event| {
            let _ = on_event.send(event);
        }),
    )
}

#[tauri::command]
pub fn cancel_analysis(engine: State<'_, Engine>) {
    engine.cancel();
}

/// `data:image/png;base64,....` 形式でも素の Base64 でも受け付ける。
fn strip_data_url(s: &str) -> &str {
    match s.split_once(";base64,") {
        Some((head, body)) if head.starts_with("data:") => body,
        _ => s,
    }
}

#[cfg(test)]
mod tests {
    use super::strip_data_url;

    #[test]
    fn strips_data_url_prefix() {
        assert_eq!(strip_data_url("data:image/png;base64,QUJD"), "QUJD");
        assert_eq!(strip_data_url("QUJD"), "QUJD");
    }
}
