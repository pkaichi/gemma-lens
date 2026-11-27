//! エンジンとフロントエンドの間でやり取りするデータ型（Model 層のドメイン型）。

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// エンジン起動時の設定。
#[derive(Debug, Clone)]
pub struct EngineConfig {
    /// 言語モデル本体 (GGUF)
    pub model_path: PathBuf,
    /// 画像エンコーダ (mmproj GGUF)。None またはファイルが無ければ画像解析は無効。
    pub mmproj_path: Option<PathBuf>,
    /// コンテキスト長（トークン数）
    pub n_ctx: u32,
    /// バッチサイズ。Gemma 4 の画像は最大 1120 トークンなのでそれ以上にする。
    pub n_batch: u32,
    /// GPU が使える場合に使うか（GPU のバックエンドを同梱したビルドでのみ効く）
    pub use_gpu: bool,
    /// llama.cpp のバックエンド（共有ライブラリ）を読み込むフォルダ
    pub backends_dir: Option<PathBuf>,
}

impl EngineConfig {
    pub fn new(
        model_path: PathBuf,
        mmproj_path: Option<PathBuf>,
        use_gpu: bool,
        backends_dir: Option<PathBuf>,
    ) -> Self {
        Self {
            model_path,
            mmproj_path,
            n_ctx: 8192,
            n_batch: 2048,
            use_gpu,
            backends_dir,
        }
    }
}

/// エンジンの状態。トレイメニューとブラウザ (SSE) へ通知する。
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "state", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum EngineStatus {
    Loading { message: String },
    Ready {
        model_name: String,
        vision: bool,
        /// モデルを載せている GPU（CPU で動いている時は None）
        gpu: Option<String>,
    },
    /// モデルが置かれていない。`dir` に置くと自動で読み込む
    MissingModel { dir: String, file: String },
    Error { message: String },
}

/// このビルド・この PC で使える GPU と、読み込めたバックエンド。
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hardware {
    /// 例: "NVIDIA GeForce RTX 5080 (CUDA)"。GPU のバックエンドが無い・GPU が無い場合は None
    pub gpu: Option<String>,
    /// 読み込めたデバイスの一覧（例: "CPU (CPU)", "NVIDIA GeForce RTX 5080 (Vulkan)"）
    pub devices: Vec<String>,
}

/// 会話の話者。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Role {
    User,
    Model,
}

/// 会話の 1 発言。
#[derive(Debug, Clone)]
pub struct Turn {
    pub role: Role,
    pub text: String,
    /// 添付テキスト文書 (ファイル名, 本文)
    pub documents: Vec<(String, String)>,
    /// 画像ファイルのバイト列 (png / jpg / webp / bmp / gif など)
    pub images: Vec<Vec<u8>>,
}

/// 解析リクエスト（会話履歴 + 生成パラメータ）。
#[derive(Debug, Clone)]
pub struct AnalyzeRequest {
    pub system: Option<String>,
    /// 古い順。最後はユーザーの発言。
    pub turns: Vec<Turn>,
    pub max_tokens: u32,
    pub temperature: f32,
}

impl AnalyzeRequest {
    /// 会話全体の画像を出現順に返す（プロンプト中のメディアマーカーと同じ順）。
    pub fn images(&self) -> impl Iterator<Item = &[u8]> {
        self.turns.iter().flat_map(|t| t.images.iter().map(Vec::as_slice))
    }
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

/// 1 リクエストで受け付ける発言数の上限
const MAX_MESSAGES: usize = 200;

/// フロントから受け取る解析リクエスト（IPC / HTTP 共通の DTO）。
/// 生成パラメータはサーバー側の設定を使うので含まない。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyzeRequestDto {
    pub messages: Vec<MessageDto>,
    /// 生成トークン数をさらに絞りたい時だけ指定する（設定値を超える値は無視される）
    #[serde(default)]
    pub max_tokens: Option<u32>,
    /// 温度をさらに下げたい時だけ指定する（PDF の抜き出しなど、決定的にしたい処理用）
    #[serde(default)]
    pub temperature: Option<f32>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageDto {
    pub role: Role,
    #[serde(default)]
    pub text: String,
    /// Base64 エンコードされた画像（data URL 可）
    #[serde(default)]
    pub images: Vec<String>,
    #[serde(default)]
    pub documents: Vec<DocumentDto>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DocumentDto {
    pub name: String,
    pub content: String,
}

impl AnalyzeRequestDto {
    /// 画像をデコードし、会話として正しい形か検証する。
    pub fn into_turns(self) -> Result<Vec<Turn>, String> {
        match self.messages.last() {
            None => return Err("メッセージがありません".into()),
            Some(m) if m.role != Role::User => return Err("最後のメッセージはユーザーの発言にしてください".into()),
            Some(_) => {}
        }
        if MAX_MESSAGES < self.messages.len() {
            return Err(format!("会話が長すぎます（{MAX_MESSAGES} 件まで）。新しい会話を始めてください。"));
        }

        let mut image_no = 0;
        self.messages
            .into_iter()
            .map(|m| {
                let images = m
                    .images
                    .iter()
                    .map(|b64| {
                        image_no += 1;
                        BASE64
                            .decode(strip_data_url(b64))
                            .map_err(|e| format!("画像 {image_no} のデコードに失敗しました: {e}"))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(Turn {
                    role: m.role,
                    text: m.text,
                    documents: m.documents.into_iter().map(|d| (d.name, d.content)).collect(),
                    images,
                })
            })
            .collect()
    }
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
    use super::*;

    fn msg(role: Role, images: Vec<&str>) -> MessageDto {
        MessageDto {
            role,
            text: "t".into(),
            images: images.into_iter().map(String::from).collect(),
            documents: vec![],
        }
    }

    #[test]
    fn strips_data_url_prefix() {
        assert_eq!(strip_data_url("data:image/png;base64,QUJD"), "QUJD");
        assert_eq!(strip_data_url("QUJD"), "QUJD");
    }

    #[test]
    fn converts_conversation() {
        let dto = AnalyzeRequestDto {
            messages: vec![
                msg(Role::User, vec!["data:image/png;base64,QUJD"]),
                msg(Role::Model, vec![]),
                msg(Role::User, vec![]),
            ],
            max_tokens: None,
            temperature: None,
        };
        let turns = dto.into_turns().unwrap();
        assert_eq!(turns.len(), 3);
        assert_eq!(turns[0].images, vec![b"ABC".to_vec()]);
        assert_eq!(turns[1].role, Role::Model);
    }

    #[test]
    fn rejects_invalid_conversations() {
        assert!(AnalyzeRequestDto { messages: vec![], max_tokens: None, temperature: None }.into_turns().is_err());
        let ends_with_model = AnalyzeRequestDto { messages: vec![msg(Role::User, vec![]), msg(Role::Model, vec![])], max_tokens: None, temperature: None };
        assert!(ends_with_model.into_turns().is_err());
        let broken = AnalyzeRequestDto { messages: vec![msg(Role::User, vec!["!!!"])], max_tokens: None, temperature: None };
        assert!(broken.into_turns().is_err());
    }
}
