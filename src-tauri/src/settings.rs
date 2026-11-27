//! アプリの設定（システムプロンプト・温度・最大トークン・GPU の使用）。
//!
//! アプリの設定ディレクトリの `settings.json` に保存し、Tauri のウィンドウと
//! ブラウザのどちらから推論しても同じ設定を使う。編集は `/config` ページから行う。

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::engine::{AnalyzeRequest, Turn};

pub const DEFAULT_SYSTEM_PROMPT: &str =
    "あなたは画像と文章を正確に解析するアシスタントです。日本語で、根拠に基づいて簡潔に回答してください。";

const MIN_TOKENS: u32 = 16;
const MAX_TOKENS: u32 = 8192;
const MAX_TEMPERATURE: f32 = 2.0;
const MAX_SYSTEM_PROMPT_CHARS: usize = 8000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub system_prompt: String,
    pub temperature: f32,
    pub max_tokens: u32,
    /// GPU が使える場合は使う
    pub use_gpu: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            system_prompt: DEFAULT_SYSTEM_PROMPT.into(),
            temperature: 1.0,
            max_tokens: 1024,
            use_gpu: true,
        }
    }
}

impl Settings {
    /// 範囲外の値を補正する。
    pub fn normalized(mut self) -> Self {
        self.temperature = if self.temperature.is_finite() {
            self.temperature.clamp(0.0, MAX_TEMPERATURE)
        } else {
            Settings::default().temperature
        };
        self.max_tokens = self.max_tokens.clamp(MIN_TOKENS, MAX_TOKENS);
        self.system_prompt = self.system_prompt.trim().chars().take(MAX_SYSTEM_PROMPT_CHARS).collect();
        self
    }

    /// 会話履歴にこの設定を適用して解析リクエストを作る。
    /// `max_tokens` と `temperature` は設定値より小さくする方向にだけ効く。
    pub fn request(&self, turns: Vec<Turn>, max_tokens: Option<u32>, temperature: Option<f32>) -> AnalyzeRequest {
        AnalyzeRequest {
            system: Some(self.system_prompt.clone()).filter(|s| !s.is_empty()),
            turns,
            max_tokens: max_tokens.map_or(self.max_tokens, |n| n.clamp(1, self.max_tokens)),
            temperature: temperature
                .filter(|t| t.is_finite())
                .map_or(self.temperature, |t| t.clamp(0.0, self.temperature)),
        }
    }
}

pub struct SettingsStore {
    /// None なら保存しない（設定ディレクトリが取得できない環境）
    path: Option<PathBuf>,
    current: Mutex<Settings>,
}

impl SettingsStore {
    /// 保存済みの設定を読み込む。無い・壊れている場合は初期値を使う。
    pub fn load(path: Option<PathBuf>) -> Self {
        let current = path
            .as_ref()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|json| serde_json::from_str::<Settings>(&json).ok())
            .map(Settings::normalized)
            .unwrap_or_default();
        Self { path, current: Mutex::new(current) }
    }

    pub fn get(&self) -> Settings {
        self.current.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// 補正してから保存し、実際に保存された値を返す。
    pub fn set(&self, settings: Settings) -> Result<Settings, String> {
        let settings = settings.normalized();
        if let Some(path) = &self.path {
            let json = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
            if let Some(dir) = path.parent() {
                fs::create_dir_all(dir).map_err(|e| format!("設定フォルダを作成できません: {e}"))?;
            }
            // 書き込み途中で落ちても壊れないよう、一時ファイルに書いてから置き換える
            let tmp = path.with_extension("json.tmp");
            fs::write(&tmp, json).map_err(|e| format!("設定を保存できません: {e}"))?;
            fs::rename(&tmp, path).map_err(|e| format!("設定を保存できません: {e}"))?;
        }
        *self.current.lock().unwrap_or_else(|e| e.into_inner()) = settings.clone();
        Ok(settings)
    }

    pub fn reset(&self) -> Result<Settings, String> {
        self.set(Settings::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!("gemma-lens-test-{name}-{nanos}")).join("settings.json")
    }

    #[test]
    fn normalizes_out_of_range_values() {
        let s = Settings { system_prompt: "  x  ".into(), temperature: 9.0, max_tokens: 1, use_gpu: false }.normalized();
        assert_eq!(s, Settings { system_prompt: "x".into(), temperature: 2.0, max_tokens: MIN_TOKENS, use_gpu: false });
        let nan = Settings { temperature: f32::NAN, ..Settings::default() }.normalized();
        assert_eq!(nan.temperature, 1.0);
    }

    #[test]
    fn empty_system_prompt_is_omitted() {
        let s = Settings { system_prompt: String::new(), ..Settings::default() };
        assert!(s.request(vec![], None, None).system.is_none());
    }

    #[test]
    fn max_tokens_override_only_lowers() {
        let s = Settings { max_tokens: 1024, ..Settings::default() };
        assert_eq!(s.request(vec![], None, None).max_tokens, 1024);
        assert_eq!(s.request(vec![], Some(256), None).max_tokens, 256);
        assert_eq!(s.request(vec![], Some(99_999), None).max_tokens, 1024);
    }

    #[test]
    fn temperature_override_only_lowers() {
        let s = Settings { temperature: 0.8, ..Settings::default() };
        assert_eq!(s.request(vec![], None, None).temperature, 0.8);
        assert_eq!(s.request(vec![], None, Some(0.0)).temperature, 0.0);
        assert_eq!(s.request(vec![], None, Some(1.5)).temperature, 0.8);
        assert_eq!(s.request(vec![], None, Some(f32::NAN)).temperature, 0.8);
    }

    #[test]
    fn old_settings_file_without_gpu_field_defaults_to_gpu_on() {
        let s: Settings = serde_json::from_str(r#"{"systemPrompt":"a","temperature":0.5,"maxTokens":256}"#).unwrap();
        assert!(s.use_gpu);
    }

    #[test]
    fn missing_or_broken_file_falls_back_to_default() {
        let path = temp_path("missing");
        assert_eq!(SettingsStore::load(Some(path.clone())).get(), Settings::default());
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "{ broken").unwrap();
        assert_eq!(SettingsStore::load(Some(path.clone())).get(), Settings::default());
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn saves_and_reloads() {
        let path = temp_path("roundtrip");
        let store = SettingsStore::load(Some(path.clone()));
        let saved = store
            .set(Settings { system_prompt: "short".into(), temperature: 0.3, max_tokens: 512, use_gpu: false })
            .unwrap();
        assert_eq!(SettingsStore::load(Some(path.clone())).get(), saved);
        assert_eq!(store.reset().unwrap(), Settings::default());
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
}
