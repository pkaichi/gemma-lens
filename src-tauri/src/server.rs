//! ブラウザから利用するためのローカル HTTP サーバー。
//!
//! 127.0.0.1 のみで待ち受け、外部ネットワークからは接続できない。
//! - `GET  /api/status`         エンジンの状態 (JSON)
//! - `GET  /api/status/stream`  状態変化の通知 (Server-Sent Events)
//! - `POST /api/analyze`        解析。結果を NDJSON (1 行 1 イベント) でストリーミング
//! - `POST /api/cancel`         実行中の生成を中断
//! - `GET|PUT|DELETE /api/settings`  設定の取得・保存・初期化（`/config` ページ用）
//! - `GET  /api/hardware`       使える GPU
//! - それ以外                   画面 (アプリに埋め込まれたフロントエンド。`/config` なども index.html)
//!
//! ポートは配布版 1420 / 開発時 1430（1420 は Vite が使い、`/api` をここへ転送する）。
//! 環境変数 `GEMMA_LENS_PORT` で変更できる。

use std::convert::Infallible;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;

use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Request, State};
use axum::http::{header, StatusCode, Uri};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use tauri::AppHandle;
use tokio::sync::{broadcast, mpsc};
use tokio_stream::wrappers::{BroadcastStream, UnboundedReceiverStream};
use tokio_stream::{Stream, StreamExt};

use crate::engine::types::AnalyzeRequestDto;
use crate::engine::{Engine, EngineStatus, Hardware, StreamEvent};
use crate::settings::{Settings, SettingsStore};

const RELEASE_PORT: u16 = 1420;
const DEV_PORT: u16 = 1430;
/// 画像 (Base64) を複数添付しても収まる上限
const MAX_BODY_BYTES: usize = 128 * 1024 * 1024;
/// ブラウザ向けの CSP。pdf.js の画像デコーダ (wasm) のため 'wasm-unsafe-eval' を許可する。
const PAGE_CSP: &str = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; \
    img-src 'self' data: blob:; style-src 'self' 'unsafe-inline'; worker-src 'self' blob:";

#[derive(Clone)]
struct AppState {
    app: AppHandle,
    engine: Engine,
    settings: Arc<SettingsStore>,
    status_tx: broadcast::Sender<EngineStatus>,
}

pub fn port() -> u16 {
    std::env::var("GEMMA_LENS_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(if cfg!(debug_assertions) { DEV_PORT } else { RELEASE_PORT })
}

/// ブラウザで開く画面のポート。開発時は Vite (1420) が画面を配信し `/api` を転送する。
pub fn page_port() -> u16 {
    if cfg!(debug_assertions) {
        RELEASE_PORT
    } else {
        port()
    }
}

/// サーバーをバックグラウンドで起動する。ポートが使えなくてもアプリ本体は動き続ける。
pub fn start(
    app: AppHandle,
    engine: Engine,
    settings: Arc<SettingsStore>,
    status_tx: broadcast::Sender<EngineStatus>,
) {
    let state = AppState { app, engine, settings, status_tx };
    tauri::async_runtime::spawn(async move {
        let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port()));
        let listener = match tokio::net::TcpListener::bind(addr).await {
            Ok(l) => l,
            Err(e) => {
                eprintln!("[gemma-lens] HTTP サーバーを {addr} で起動できません: {e}");
                return;
            }
        };
        eprintln!("[gemma-lens] ブラウザ用サーバー: http://{addr}");
        if let Err(e) = axum::serve(listener, router(state)).await {
            eprintln!("[gemma-lens] HTTP サーバーが停止しました: {e}");
        }
    });
}

fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/status", get(status))
        .route("/api/status/stream", get(status_stream))
        .route("/api/analyze", post(analyze))
        .route("/api/cancel", post(cancel))
        .route("/api/settings", put(save_settings).get(get_settings).delete(reset_settings))
        .route("/api/hardware", get(hardware))
        .fallback(get(page_asset))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(middleware::from_fn(local_host_only))
        .with_state(state)
}

/// DNS リバインディング対策: Host ヘッダーがローカル以外のリクエストは拒否する。
async fn local_host_only(req: Request, next: Next) -> Response {
    let host = req
        .headers()
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if is_local_host(host) {
        next.run(req).await
    } else {
        (StatusCode::FORBIDDEN, "localhost 以外からはアクセスできません").into_response()
    }
}

fn is_local_host(host: &str) -> bool {
    let name = match host.rsplit_once(':') {
        // "[::1]:1420" のような IPv6 表記はポート部だけ取り除く
        Some((name, port)) if port.bytes().all(|b| b.is_ascii_digit()) => name,
        _ => host,
    };
    matches!(name, "localhost" | "127.0.0.1" | "[::1]")
}

async fn status(State(s): State<AppState>) -> Json<EngineStatus> {
    Json(s.engine.status())
}

/// 接続直後に現在の状態を送り、その後は変化のたびに送る。
async fn status_stream(
    State(s): State<AppState>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let updates = BroadcastStream::new(s.status_tx.subscribe()).filter_map(Result::ok);
    let stream = tokio_stream::once(s.engine.status())
        .chain(updates)
        .map(|status| Ok(Event::default().json_data(status).unwrap_or_default()));
    Sse::new(stream).keep_alive(KeepAlive::default())
}

async fn analyze(State(s): State<AppState>, Json(dto): Json<AnalyzeRequestDto>) -> Response {
    let (max_tokens, temperature) = (dto.max_tokens, dto.temperature);
    let req = match dto.into_turns() {
        Ok(turns) => s.settings.get().request(turns, max_tokens, temperature),
        Err(message) => return (StatusCode::BAD_REQUEST, message).into_response(),
    };

    let (tx, rx) = mpsc::unbounded_channel::<StreamEvent>();
    let engine = s.engine.clone();
    let submitted = s.engine.submit(
        req,
        Box::new(move |event| {
            // ブラウザが接続を切ったら生成も止める
            if tx.send(event).is_err() {
                engine.cancel();
            }
        }),
    );
    if let Err(message) = submitted {
        return (StatusCode::SERVICE_UNAVAILABLE, message).into_response();
    }

    // ジョブが終わると送信側が破棄され、ストリームも閉じる
    let lines = UnboundedReceiverStream::new(rx).map(|event| {
        let mut line = serde_json::to_vec(&event).unwrap_or_default();
        line.push(b'\n');
        Ok::<_, Infallible>(line)
    });
    (
        [
            (header::CONTENT_TYPE, "application/x-ndjson"),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        Body::from_stream(lines),
    )
        .into_response()
}

async fn cancel(State(s): State<AppState>) -> StatusCode {
    s.engine.cancel();
    StatusCode::NO_CONTENT
}

async fn get_settings(State(s): State<AppState>) -> Json<Settings> {
    Json(s.settings.get())
}

async fn save_settings(State(s): State<AppState>, Json(settings): Json<Settings>) -> Response {
    let result = s.settings.set(settings);
    settings_response(&s, result)
}

async fn reset_settings(State(s): State<AppState>) -> Response {
    let result = s.settings.reset();
    settings_response(&s, result)
}

/// 保存結果を返す。GPU 設定はエンジンにも伝える（変わっていなければ何もしない）。
fn settings_response(s: &AppState, result: Result<Settings, String>) -> Response {
    match result {
        Ok(saved) => {
            s.engine.set_gpu(saved.use_gpu);
            Json(saved).into_response()
        }
        Err(message) => (StatusCode::INTERNAL_SERVER_ERROR, message).into_response(),
    }
}

async fn hardware(State(s): State<AppState>) -> Json<Hardware> {
    Json(s.engine.hardware())
}

/// アプリに埋め込まれたフロントエンドを返す（開発時は dist/ を読む）。
async fn page_asset(State(s): State<AppState>, uri: Uri) -> Response {
    let path = page_path(uri.path());
    match s.app.asset_resolver().get(path.to_string()) {
        Some(asset) => (
            [
                (header::CONTENT_TYPE, asset.mime_type),
                (header::CONTENT_SECURITY_POLICY, PAGE_CSP.to_string()),
            ],
            asset.bytes,
        )
            .into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// `/config` のような画面のパス（拡張子なし）は index.html を返し、画面側で表示を切り替える。
fn page_path(path: &str) -> &str {
    let last = path.rsplit('/').next().unwrap_or("");
    if last.contains('.') {
        path
    } else {
        "/index.html"
    }
}

#[cfg(test)]
mod tests {
    use super::{is_local_host, page_path};

    #[test]
    fn routes_pages_to_index() {
        assert_eq!(page_path("/"), "/index.html");
        assert_eq!(page_path("/config"), "/index.html");
        assert_eq!(page_path("/assets/index-abc.js"), "/assets/index-abc.js");
    }

    #[test]
    fn accepts_only_local_hosts() {
        assert!(is_local_host("localhost:1420"));
        assert!(is_local_host("127.0.0.1:1430"));
        assert!(is_local_host("[::1]:1420"));
        assert!(is_local_host("localhost"));
        assert!(!is_local_host("evil.example.com:1420"));
        assert!(!is_local_host("localhost.evil.example.com"));
        assert!(!is_local_host(""));
    }
}
