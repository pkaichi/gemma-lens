//! 推論ワーカースレッド本体。llama.cpp のオブジェクトはすべてこのスレッド内で生成・破棄する。

use std::ffi::CString;
use std::num::NonZeroU32;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::context::LlamaContext;
use llama_cpp_2::llama_backend::{load_backends_from_path, LlamaBackend};
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::mtmd::{
    mtmd_default_marker, MtmdBitmap, MtmdContext, MtmdContextParams, MtmdInputText,
};
use llama_cpp_2::sampling::LlamaSampler;
use llama_cpp_2::{list_llama_ggml_backend_devices, LlamaBackendDevice, LlamaBackendDeviceType};

use super::prompt;
use super::types::{AnalyzeRequest, EngineConfig, EngineStatus, Hardware, StreamEvent};
use super::{EventSink, Message};

/// GPU に載せる層数。モデルの層数より大きければ全層を載せる。
const ALL_LAYERS: u32 = 999;

/// モデルが置かれるのを待つ間、ファイルを確認する間隔
const MODEL_POLL_INTERVAL: Duration = Duration::from_secs(3);

/// モデルを載せる GPU
struct GpuDevice {
    /// ggml のデバイス番号（`LlamaModelParams::with_devices` に渡す）
    index: usize,
    /// 表示名 例: "NVIDIA GeForce RTX 5080 (CUDA)"
    label: String,
}

/// 読み込んだモデルでの処理を終えた理由
enum Next {
    /// GPU 設定が変わって GPU / CPU が切り替わるので、読み込み直す
    Reload,
    /// エンジンが破棄された
    Exit,
}

pub(super) fn run(
    mut config: EngineConfig,
    rx: Receiver<Message>,
    cancel: Arc<AtomicBool>,
    hardware: Arc<Mutex<Hardware>>,
    publish: impl Fn(EngineStatus),
) {
    // CPU（命令セット別）・GPU のバックエンドを読み込む。初期化より前に行う必要がある
    if let Err(message) = load_backends(config.backends_dir.as_deref()) {
        return serve_errors(&message, &rx, &mut config, &publish);
    }
    // バックエンドはプロセスで 1 度しか初期化できないので、読み込み直しても使い回す
    let backend = match LlamaBackend::init() {
        Ok(b) => b,
        Err(e) => return serve_errors(&format!("llama.cpp の初期化に失敗しました: {e}"), &rx, &mut config, &publish),
    };
    let devices = list_llama_ggml_backend_devices();
    let gpu = pick_gpu(&devices);
    let labels: Vec<String> = devices.iter().map(device_label).collect();
    eprintln!("[gemma-lens] デバイス: {}", labels.join(", "));
    *hardware.lock().unwrap_or_else(|e| e.into_inner()) = Hardware {
        gpu: gpu.as_ref().map(|g| g.label.clone()),
        devices: labels,
    };

    loop {
        // モデルが無ければ、ダウンロードされて置かれるまで待つ
        if !config.model_path.is_file() && !wait_for_model(&rx, &mut config, &publish) {
            return;
        }
        let on_gpu = config.use_gpu && gpu.is_some();
        let mut result = load_and_serve(&backend, &mut config, gpu.as_ref(), on_gpu, &rx, &cancel, &publish);
        // GPU に載らなかった（メモリ不足など）場合は CPU で読み込み直す
        if let (Err(message), true) = (&result, on_gpu) {
            eprintln!("[gemma-lens] GPU での読み込みに失敗したため CPU で読み込みます: {message}");
            result = load_and_serve(&backend, &mut config, gpu.as_ref(), false, &rx, &cancel, &publish);
        }
        match result {
            Ok(Next::Reload) => {}
            Ok(Next::Exit) => return,
            Err(message) => {
                // 読み込みに失敗しても、GPU 設定が変わればもう一度試す
                if !wait_for_reload(&message, &rx, &mut config, &publish) {
                    return;
                }
            }
        }
    }
}

fn load_backends(dir: Option<&Path>) -> Result<(), String> {
    let dir = dir.ok_or("llama.cpp のバックエンド (backends フォルダ) が見つかりません。アプリを入れ直してください。")?;
    if dir.to_str().is_none() {
        return Err(format!("バックエンドのパスに UTF-8 以外の文字が含まれています: {}", dir.display()));
    }
    load_backends_from_path(dir);
    Ok(())
}

fn device_label(d: &LlamaBackendDevice) -> String {
    format!("{} ({})", d.description, d.backend)
}

/// 使う GPU を 1 つ選ぶ。同じ GPU が CUDA と Vulkan の両方から見えることがあるので、
/// 複数に分けて載せず、速いバックエンド（CUDA > ROCm > Metal > Vulkan）のものを使う。
fn pick_gpu(devices: &[LlamaBackendDevice]) -> Option<GpuDevice> {
    let backend_rank = |name: &str| match name.to_ascii_lowercase().as_str() {
        "cuda" => 0,
        "rocm" | "hip" => 1,
        "metal" | "mtl" => 2,
        "vulkan" => 3,
        _ => 4,
    };
    let type_rank = |kind: &LlamaBackendDeviceType| match kind {
        LlamaBackendDeviceType::Gpu => Some(0),
        LlamaBackendDeviceType::IntegratedGpu => Some(1),
        _ => None,
    };
    devices
        .iter()
        .filter_map(|d| type_rank(&d.device_type).map(|t| (t, backend_rank(&d.backend), d)))
        .min_by_key(|(t, b, _)| (*t, *b))
        .map(|(_, _, d)| GpuDevice { index: d.index, label: device_label(d) })
}

/// エラー状態で待機する。送られてきた解析にはエラーを返す。
/// GPU 設定の変更を受け取ったら true（読み込み直す）、エンジンが破棄されたら false。
fn wait_for_reload(
    message: &str,
    rx: &Receiver<Message>,
    config: &mut EngineConfig,
    publish: &impl Fn(EngineStatus),
) -> bool {
    publish(EngineStatus::Error { message: message.to_string() });
    for msg in rx.iter() {
        match msg {
            Message::Job(mut job) => (job.sink)(StreamEvent::Error { message: message.to_string() }),
            Message::SetGpu(use_gpu) => {
                config.use_gpu = use_gpu;
                return true;
            }
        }
    }
    false
}

/// モデルが置かれるまで待つ。送られてきた解析にはエラーを返す。
/// 置かれたら true（読み込む）、エンジンが破棄されたら false。
fn wait_for_model(rx: &Receiver<Message>, config: &mut EngineConfig, publish: &impl Fn(EngineStatus)) -> bool {
    let dir = config.model_path.parent().map(|d| d.display().to_string()).unwrap_or_default();
    let file = config
        .model_path
        .file_name()
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap_or_default();
    eprintln!("[gemma-lens] モデルが見つかりません: {}", config.model_path.display());
    publish(EngineStatus::MissingModel { dir, file });
    loop {
        match rx.recv_timeout(MODEL_POLL_INTERVAL) {
            Ok(Message::Job(mut job)) => (job.sink)(StreamEvent::Error {
                message: "モデルが置かれていないため解析できません".into(),
            }),
            Ok(Message::SetGpu(use_gpu)) => config.use_gpu = use_gpu,
            Err(RecvTimeoutError::Timeout) => {
                if config.model_path.is_file() {
                    return true;
                }
            }
            Err(RecvTimeoutError::Disconnected) => return false,
        }
    }
}

/// 回復できないエラー（バックエンド初期化失敗）。以降の解析にはすべてエラーを返す。
fn serve_errors(message: &str, rx: &Receiver<Message>, config: &mut EngineConfig, publish: &impl Fn(EngineStatus)) {
    while wait_for_reload(message, rx, config, publish) {}
}

/// モデルを読み込み、解析を処理し続ける。
/// `available_gpu` は使える GPU、`on_gpu` はそこへモデルを載せるか。
fn load_and_serve(
    backend: &LlamaBackend,
    config: &mut EngineConfig,
    available_gpu: Option<&GpuDevice>,
    on_gpu: bool,
    rx: &Receiver<Message>,
    cancel: &AtomicBool,
    publish: &impl Fn(EngineStatus),
) -> Result<Next, String> {
    ensure_file(&config.model_path)?;
    let threads = thread::available_parallelism()
        .map(|n| i32::try_from(n.get()).unwrap_or(4))
        .unwrap_or(4);
    let gpu = available_gpu.filter(|_| on_gpu);
    let target = gpu.map_or_else(|| "CPU".to_string(), |g| format!("GPU: {}", g.label));

    publish(EngineStatus::Loading { message: format!("言語モデルを読み込んでいます（{target}）…") });
    // GPU を使わない時は全層を CPU に置く。
    // （GPU 対応ビルドでは、llama.cpp が入力の一括処理だけ GPU を使うことがある）
    let model_params = match gpu {
        // 選んだ GPU だけに載せる（同じ GPU が別のバックエンドからも見えている場合に分割させない）
        Some(g) => LlamaModelParams::default()
            .with_n_gpu_layers(ALL_LAYERS)
            .with_devices(&[g.index])
            .map_err(|e| format!("GPU を選択できません: {e}"))?,
        None => LlamaModelParams::default().with_n_gpu_layers(0),
    };
    let model = LlamaModel::load_from_file(backend, &config.model_path, &model_params)
        .map_err(|e| format!("モデルの読み込みに失敗しました: {e}"))?;

    // 画像エンコーダが無ければテキストのみで動かす
    let mmproj_path = config.mmproj_path.as_ref().filter(|p| p.is_file());
    if mmproj_path.is_none() {
        eprintln!("[gemma-lens] 画像エンコーダ (mmproj) が無いため、テキストのみで動作します");
    }
    let mut mtmd = match mmproj_path {
        Some(path) => {
            publish(EngineStatus::Loading { message: format!("画像エンコーダを読み込んでいます（{target}）…") });
            let path_str = path.to_str().ok_or("mmproj のパスに UTF-8 以外の文字が含まれています")?;
            let params = MtmdContextParams {
                use_gpu: gpu.is_some(),
                print_timings: false,
                n_threads: threads,
                media_marker: CString::new(mtmd_default_marker()).expect("marker has no NUL"),
                image_min_tokens: -1,
                image_max_tokens: -1,
            };
            let ctx = MtmdContext::init_from_file(path_str, &model, &params)
                .map_err(|e| format!("画像エンコーダの読み込みに失敗しました: {e}"))?;
            Some(ctx)
        }
        None => None,
    };

    let n_ctx = config.n_ctx.min(model.n_ctx_train());
    let ctx_params = LlamaContextParams::default()
        .with_n_ctx(NonZeroU32::new(n_ctx))
        .with_n_batch(config.n_batch)
        .with_n_ubatch(config.n_batch)
        .with_n_threads(threads)
        .with_n_threads_batch(threads);
    let mut ctx = model
        .new_context(backend, ctx_params)
        .map_err(|e| format!("推論コンテキストの作成に失敗しました: {e}"))?;

    let model_name = config
        .model_path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let vision = mtmd.as_ref().is_some_and(MtmdContext::support_vision);
    publish(EngineStatus::Ready { model_name, vision, gpu: gpu.map(|g| g.label.clone()) });

    for msg in rx.iter() {
        match msg {
            Message::Job(mut job) => {
                let result = generate(&model, &mut ctx, mtmd.as_mut(), &job.req, cancel, &mut job.sink, config.n_batch);
                if let Err(message) = result {
                    (job.sink)(StreamEvent::Error { message });
                }
            }
            Message::SetGpu(use_gpu) => {
                config.use_gpu = use_gpu;
                // GPU / CPU が実際に切り替わる時だけ読み込み直す（GPU が無ければ常に CPU のまま）
                if (use_gpu && available_gpu.is_some()) != on_gpu {
                    return Ok(Next::Reload);
                }
            }
        }
    }
    Ok(Next::Exit)
}

fn generate(
    model: &LlamaModel,
    ctx: &mut LlamaContext<'_>,
    mtmd: Option<&mut MtmdContext>,
    req: &AnalyzeRequest,
    cancel: &AtomicBool,
    sink: &mut EventSink,
    n_batch: u32,
) -> Result<(), String> {
    let started = Instant::now();
    ctx.clear_kv_cache();

    let n_ctx = i32::try_from(ctx.n_ctx()).unwrap_or(i32::MAX);
    let prompt_text = prompt::build(req, mtmd_default_marker());

    // --- プロンプト（画像を含む）を評価 ---
    let n_past = match mtmd {
        Some(mtmd) => {
            let bitmaps = req
                .images()
                .enumerate()
                .map(|(i, bytes)| {
                    MtmdBitmap::from_buffer(mtmd, bytes, false)
                        .map_err(|e| format!("画像 {} を読み込めません: {e}", i + 1))
                })
                .collect::<Result<Vec<_>, _>>()?;
            let refs: Vec<&MtmdBitmap> = bitmaps.iter().collect();
            let chunks = mtmd
                .tokenize(
                    MtmdInputText { text: prompt_text, add_special: true, parse_special: true },
                    &refs,
                )
                .map_err(|e| format!("入力のトークン化に失敗しました: {e}"))?;
            ensure_fits(n_ctx, chunks.total_positions())?;
            chunks
                .eval_chunks(mtmd, ctx, 0, 0, i32::try_from(n_batch).unwrap_or(512), true)
                .map_err(|e| format!("入力の評価に失敗しました: {e}"))?
        }
        None => {
            if req.images().next().is_some() {
                return Err("画像エンコーダ (mmproj) が読み込まれていないため画像を解析できません".into());
            }
            eval_text(model, ctx, &prompt_text, n_batch, n_ctx)?
        }
    };

    sink(StreamEvent::Started { prompt_tokens: u32::try_from(n_past).unwrap_or(0) });

    // --- 生成 ---
    let budget = req.max_tokens.min(u32::try_from(n_ctx - n_past).unwrap_or(0));
    let mut sampler = make_sampler(req.temperature);
    let vocab = model.vocab();
    let mut batch = LlamaBatch::new(1, 1);
    let mut decoder = encoding_rs::UTF_8.new_decoder();
    let mut piece = Vec::with_capacity(32);
    let mut pos = n_past;
    let mut generated: u32 = 0;
    let mut cancelled = false;

    while generated < budget {
        if cancel.load(Ordering::SeqCst) {
            cancelled = true;
            break;
        }
        let token = sampler.sample(ctx, -1);
        if vocab.is_eog(token) {
            break;
        }
        generated += 1;

        piece.clear();
        vocab.token_to_piece_into(token, &mut piece, false, None);
        // マルチバイト文字がトークン境界で分割されても正しく復元する
        let mut text = String::with_capacity(decoder.max_utf8_buffer_length(piece.len()).unwrap_or(64));
        let _ = decoder.decode_to_string(&piece, &mut text, false);
        if !text.is_empty() {
            sink(StreamEvent::Token { text });
        }

        batch.clear();
        batch
            .add(token, pos, &[0], true)
            .map_err(|e| format!("バッチ追加に失敗しました: {e}"))?;
        ctx.decode(&mut batch).map_err(|e| format!("デコードに失敗しました: {e}"))?;
        pos += 1;
    }

    let mut tail = String::with_capacity(16);
    let _ = decoder.decode_to_string(&[], &mut tail, true);
    if !tail.is_empty() {
        sink(StreamEvent::Token { text: tail });
    }

    sink(StreamEvent::Done {
        generated_tokens: generated,
        elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        cancelled,
    });
    Ok(())
}

/// 画像なし（mmproj 未ロード）時のテキストのみ評価。
fn eval_text(
    model: &LlamaModel,
    ctx: &mut LlamaContext<'_>,
    prompt_text: &str,
    n_batch: u32,
    n_ctx: i32,
) -> Result<i32, String> {
    let tokens = model.vocab().tokenize(prompt_text.as_bytes(), true, true);
    let n_tokens = i32::try_from(tokens.len()).unwrap_or(i32::MAX);
    ensure_fits(n_ctx, n_tokens)?;

    let chunk_size = usize::try_from(n_batch).unwrap_or(512).max(1);
    let last = tokens.len().saturating_sub(1);
    let mut batch = LlamaBatch::new(chunk_size, 1);
    for (chunk_index, chunk) in tokens.chunks(chunk_size).enumerate() {
        batch.clear();
        for (offset, &token) in chunk.iter().enumerate() {
            let i = chunk_index * chunk_size + offset;
            let pos = i32::try_from(i).unwrap_or(i32::MAX);
            batch
                .add(token, pos, &[0], i == last)
                .map_err(|e| format!("バッチ追加に失敗しました: {e}"))?;
        }
        ctx.decode(&mut batch).map_err(|e| format!("入力の評価に失敗しました: {e}"))?;
    }
    Ok(n_tokens)
}

/// Gemma 4 推奨のサンプリング設定 (top_k=64, top_p=0.95)。温度 0 以下なら貪欲法。
fn make_sampler(temperature: f32) -> LlamaSampler {
    if temperature <= 0.0 {
        return LlamaSampler::greedy();
    }
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    LlamaSampler::chain_simple([
        LlamaSampler::top_k(64),
        LlamaSampler::top_p(0.95, 1),
        LlamaSampler::temp(temperature),
        LlamaSampler::dist(seed),
    ])
}

/// 生成の余地として最低 64 トークン残っているか確認する。
fn ensure_fits(n_ctx: i32, needed: i32) -> Result<(), String> {
    const MIN_ROOM: i32 = 64;
    if needed + MIN_ROOM <= n_ctx {
        Ok(())
    } else {
        Err(format!(
            "入力が長すぎます（{needed} トークン / 上限 {n_ctx}）。新しい会話を始めるか、文書や画像を減らしてください。"
        ))
    }
}

fn ensure_file(path: &Path) -> Result<(), String> {
    if path.is_file() {
        Ok(())
    } else {
        Err(format!("モデルファイルが見つかりません: {}", path.display()))
    }
}
