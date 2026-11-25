//! 推論ワーカースレッド本体。llama.cpp のオブジェクトはすべてこのスレッド内で生成・破棄する。

use std::ffi::CString;
use std::num::NonZeroU32;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::thread;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::context::LlamaContext;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::mtmd::{
    mtmd_default_marker, MtmdBitmap, MtmdContext, MtmdContextParams, MtmdInputText,
};
use llama_cpp_2::sampling::LlamaSampler;

use super::prompt;
use super::types::{AnalyzeRequest, EngineConfig, EngineStatus, StreamEvent};
use super::{EventSink, Job};

pub(super) fn run(
    config: EngineConfig,
    rx: Receiver<Job>,
    cancel: Arc<AtomicBool>,
    publish: impl Fn(EngineStatus),
) {
    if let Err(message) = load_and_serve(&config, &rx, &cancel, &publish) {
        publish(EngineStatus::Error { message: message.clone() });
        // 読み込みに失敗しても、送られてきたリクエストにはエラーを返し続ける
        for mut job in rx.iter() {
            (job.sink)(StreamEvent::Error { message: message.clone() });
        }
    }
}

fn load_and_serve(
    config: &EngineConfig,
    rx: &Receiver<Job>,
    cancel: &AtomicBool,
    publish: &impl Fn(EngineStatus),
) -> Result<(), String> {
    ensure_file(&config.model_path)?;
    let threads = thread::available_parallelism()
        .map(|n| i32::try_from(n.get()).unwrap_or(4))
        .unwrap_or(4);

    let backend = LlamaBackend::init().map_err(|e| format!("llama.cpp の初期化に失敗しました: {e}"))?;

    publish(EngineStatus::Loading { message: "言語モデルを読み込んでいます…".into() });
    let model_params = LlamaModelParams::default().with_n_gpu_layers(config.n_gpu_layers);
    let model = LlamaModel::load_from_file(&backend, &config.model_path, &model_params)
        .map_err(|e| format!("モデルの読み込みに失敗しました: {e}"))?;

    let mut mtmd = match &config.mmproj_path {
        Some(path) => {
            ensure_file(path)?;
            publish(EngineStatus::Loading { message: "画像エンコーダを読み込んでいます…".into() });
            let path_str = path.to_str().ok_or("mmproj のパスに UTF-8 以外の文字が含まれています")?;
            let params = MtmdContextParams {
                use_gpu: true,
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
        .new_context(&backend, ctx_params)
        .map_err(|e| format!("推論コンテキストの作成に失敗しました: {e}"))?;

    let model_name = config
        .model_path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let vision = mtmd.as_ref().is_some_and(MtmdContext::support_vision);
    publish(EngineStatus::Ready { model_name, vision });

    for mut job in rx.iter() {
        let result = generate(&model, &mut ctx, mtmd.as_mut(), &job.req, cancel, &mut job.sink, config.n_batch);
        if let Err(message) = result {
            (job.sink)(StreamEvent::Error { message });
        }
    }
    Ok(())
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
                .images
                .iter()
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
            if !req.images.is_empty() {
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
            "入力が長すぎます（{needed} トークン / 上限 {n_ctx}）。文書や画像を減らしてください。"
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
