//! エンジンとフロントエンドの間でやり取りするデータ型（Model 層のドメイン型）。

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// エンジン起動時の設定。
#[derive(Debug, Clone)]
pub struct EngineConfig {
    /// 言語モデル本体 (GGUF)
    pub model_path: PathBuf,
    /// 画像エンコーダ (mmproj GGUF)。None なら画像解析は無効。
    pub mmproj_path: Option<PathBuf>,
    /// コンテキスト長（トークン数）
    pub n_ctx: u32,
    /// バッチサイズ。Gemma 4 の画像は最大 1120 トークンなのでそれ以上にする。
    pub n_batch: u32,
    /// GPU にオフロードするレイヤー数（CPU ビルドでは無視される）
    pub n_gpu_layers: u32,
}

impl EngineConfig {
    pub fn new(model_path: PathBuf, mmproj_path: Option<PathBuf>) -> Self {
        Self {
            model_path,
            mmproj_path,
            n_ctx: 8192,
            n_batch: 2048,
            n_gpu_layers: 999,
        }
    }
}

/// エンジンの状態。`engine-status` イベントとしてフロントへ通知する。
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "state", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum EngineStatus {
    Loading { message: String },
    Ready { model_name: String, vision: bool },
    Error { message: String },
}

/// 解析リクエスト。
#[derive(Debug, Clone)]
pub struct AnalyzeRequest {
    pub system: Option<String>,
    pub prompt: String,
    /// 添付テキスト文書 (ファイル名, 本文)
    pub documents: Vec<(String, String)>,
    /// 画像ファイルのバイト列 (png / jpg / webp / bmp / gif など)
    pub images: Vec<Vec<u8>>,
    pub max_tokens: u32,
    pub temperature: f32,
}

/// 生成中にストリーミングで送るイベント。
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum StreamEvent {
    /// 画像エンコード・プロンプト評価が終わり、生成を開始した
    Started { prompt_tokens: u32 },
    Token { text: String },
    Done { generated_tokens: u32, elapsed_ms: u64, cancelled: bool },
    Error { message: String },
}

/// フロントから受け取る解析リクエスト（IPC 用 DTO）。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyzeRequestDto {
    pub system: Option<String>,
    pub prompt: String,
    #[serde(default)]
    pub documents: Vec<DocumentDto>,
    /// Base64 エンコードされた画像
    #[serde(default)]
    pub images: Vec<String>,
    pub max_tokens: Option<u32>,
    pub temperature: Option<f32>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DocumentDto {
    pub name: String,
    pub content: String,
}
