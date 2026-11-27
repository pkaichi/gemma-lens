//! ローカル推論エンジン。
//!
//! llama.cpp のモデル・コンテキストは専用ワーカースレッドが所有し、
//! 解析リクエストはチャネル経由で 1 件ずつ順番に処理する。
//! Tauri には依存しないので、単体テストや CLI からも再利用できる。

pub mod prompt;
pub mod types;
mod worker;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;

pub use types::{AnalyzeRequest, EngineConfig, EngineStatus, Hardware, Role, StreamEvent, Turn};

/// 状態変化の通知先
pub type StatusSink = Arc<dyn Fn(&EngineStatus) + Send + Sync>;
/// 生成イベントの通知先（リクエストごと）
pub type EventSink = Box<dyn FnMut(StreamEvent) + Send>;

struct Job {
    req: AnalyzeRequest,
    sink: EventSink,
}

/// ワーカースレッドへの指示（届いた順に処理する）
enum Message {
    Job(Job),
    /// GPU を使うかを切り替えて、モデルを読み込み直す
    SetGpu(bool),
}

/// 複製しても同じワーカーを指す（Tauri コマンドと HTTP サーバーで共有する）。
#[derive(Clone)]
pub struct Engine {
    tx: mpsc::Sender<Message>,
    cancel: Arc<AtomicBool>,
    status: Arc<Mutex<EngineStatus>>,
    hardware: Arc<Mutex<Hardware>>,
}

impl Engine {
    /// ワーカースレッドを起動し、バックグラウンドでモデルを読み込む。
    pub fn spawn(config: EngineConfig, on_status: StatusSink) -> Self {
        let (tx, rx) = mpsc::channel::<Message>();
        let hardware = Arc::new(Mutex::new(Hardware::default()));
        let cancel = Arc::new(AtomicBool::new(false));
        let status = Arc::new(Mutex::new(EngineStatus::Loading {
            message: "起動しています…".into(),
        }));

        let publish = {
            let status = Arc::clone(&status);
            move |s: EngineStatus| {
                *status.lock().unwrap_or_else(|e| e.into_inner()) = s.clone();
                on_status(&s);
            }
        };

        let worker_cancel = Arc::clone(&cancel);
        let worker_hardware = Arc::clone(&hardware);
        thread::Builder::new()
            .name("gemma-engine".into())
            .spawn(move || worker::run(config, rx, worker_cancel, worker_hardware, publish))
            .expect("failed to spawn engine thread");

        Self { tx, cancel, status, hardware }
    }

    pub fn status(&self) -> EngineStatus {
        self.status.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// 解析をキューに積む。結果は `sink` にストリーミングされる。
    pub fn submit(&self, req: AnalyzeRequest, sink: EventSink) -> Result<(), String> {
        self.cancel.store(false, Ordering::SeqCst);
        self.tx
            .send(Message::Job(Job { req, sink }))
            .map_err(|_| "推論エンジンが停止しています".to_string())
    }

    /// GPU を使うかを切り替える。変わった場合は、実行中の解析が終わってからモデルを読み込み直す。
    pub fn set_gpu(&self, use_gpu: bool) {
        let _ = self.tx.send(Message::SetGpu(use_gpu));
    }

    /// このビルド・この PC で使える GPU。
    pub fn hardware(&self) -> Hardware {
        self.hardware.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// 実行中の生成を中断する。
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }
}
