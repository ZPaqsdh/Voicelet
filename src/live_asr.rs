//! 实时预览用的流式 ASR（sherpa-onnx C API）。
//!
//! 只负责“说话中出字”的 raw partial；最终上屏仍走原有离线模型。
//! 模型：sherpa-onnx-x-asr-160ms-streaming-zipformer-transducer-zh-en-int8（int8 三件套 + tokens）；旧 Zipformer 保留回退。

use std::ffi::{c_char, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::mpsc::{self, Receiver, Sender, SyncSender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context};
use libloading::Library;
use serde_json::{json, Value};

use crate::audio::AudioChunk;

#[derive(Default, Debug, Clone)]
pub struct PartialResult {
    pub text: String,
    pub tokens: Vec<String>,
    pub timestamps: Vec<f32>,
}

/// 流式终稿槽的条目：录音段 seq + 终稿（text/tokens/ts）。
pub type StreamFinal = (u64, PartialResult);

/// 当前推荐的低延迟中英预览模型（X-ASR 160ms，int8，约 134MB）。
pub const PREVIEW_MODEL_MARKER: &str = "x-asr-160ms-streaming-zipformer-transducer-zh-en-int8";
pub const PREVIEW_REQUIRED: &[&str] = &[
    "encoder.int8.onnx",
    "decoder.onnx",
    "joiner.int8.onnx",
    "tokens.txt",
];
/// 0.2.1 之前的旧预览模型；只做回退，不再默认下载。
const LEGACY_PREVIEW_MODEL_MARKER: &str = "streaming-zipformer-small-bilingual";
const LEGACY_PREVIEW_REQUIRED: &[&str] = &[
    "encoder-epoch-99-avg-1.int8.onnx",
    "decoder-epoch-99-avg-1.onnx",
    "joiner-epoch-99-avg-1.int8.onnx",
    "tokens.txt",
];

#[repr(C)]
struct OnlineTransducerModelConfig {
    encoder: *const c_char,
    decoder: *const c_char,
    joiner: *const c_char,
}

#[repr(C)]
struct OnlineParaformerModelConfig {
    encoder: *const c_char,
    decoder: *const c_char,
}

#[repr(C)]
struct OnlineZipformer2CtcModelConfig {
    model: *const c_char,
}

#[repr(C)]
struct OnlineNemoCtcModelConfig {
    model: *const c_char,
}

#[repr(C)]
struct OnlineToneCtcModelConfig {
    model: *const c_char,
}

#[repr(C)]
struct OnlineModelConfig {
    transducer: OnlineTransducerModelConfig,
    paraformer: OnlineParaformerModelConfig,
    zipformer2_ctc: OnlineZipformer2CtcModelConfig,
    tokens: *const c_char,
    num_threads: i32,
    provider: *const c_char,
    debug: i32,
    model_type: *const c_char,
    modeling_unit: *const c_char,
    bpe_vocab: *const c_char,
    tokens_buf: *const c_char,
    tokens_buf_size: i32,
    nemo_ctc: OnlineNemoCtcModelConfig,
    t_one_ctc: OnlineToneCtcModelConfig,
}

#[repr(C)]
struct FeatureConfig {
    sample_rate: i32,
    feature_dim: i32,
}

#[repr(C)]
struct OnlineCtcFstDecoderConfig {
    graph: *const c_char,
    max_active: i32,
}

#[repr(C)]
struct HomophoneReplacerConfig {
    dict_dir: *const c_char,
    lexicon: *const c_char,
    rule_fsts: *const c_char,
}

#[repr(C)]
struct OnlineRecognizerConfig {
    feat_config: FeatureConfig,
    model_config: OnlineModelConfig,
    decoding_method: *const c_char,
    max_active_paths: i32,
    enable_endpoint: i32,
    rule1_min_trailing_silence: f32,
    rule2_min_trailing_silence: f32,
    rule3_min_utterance_length: f32,
    hotwords_file: *const c_char,
    hotwords_score: f32,
    ctc_fst_decoder_config: OnlineCtcFstDecoderConfig,
    rule_fsts: *const c_char,
    rule_fars: *const c_char,
    blank_penalty: f32,
    hotwords_buf: *const c_char,
    hotwords_buf_size: i32,
    hr: HomophoneReplacerConfig,
}

type CreateRecognizer = unsafe extern "C" fn(*const OnlineRecognizerConfig) -> *const c_void;
type DestroyRecognizer = unsafe extern "C" fn(*const c_void);
type CreateStream = unsafe extern "C" fn(*const c_void) -> *const c_void;
type DestroyStream = unsafe extern "C" fn(*const c_void);
type AcceptWaveform = unsafe extern "C" fn(*const c_void, i32, *const f32, i32);
type IsReady = unsafe extern "C" fn(*const c_void, *const c_void) -> i32;
type DecodeStream = unsafe extern "C" fn(*const c_void, *const c_void);
type ResultJson = unsafe extern "C" fn(*const c_void, *const c_void) -> *const c_char;
type DestroyResultJson = unsafe extern "C" fn(*const c_char);
type InputFinished = unsafe extern "C" fn(*const c_void);

pub struct LiveAsr {
    /// onnxruntime 必须先于 C API 载入，否则后者的依赖会在应用目录而不是 runtime 下搜索。
    _deps: Vec<Library>,
    _lib: Library,
    /// 防止识别器内部仍引用配置字符串（不同 C API 版本行为不同）。
    _cfg_strings: Vec<CString>,
    destroy_recognizer: DestroyRecognizer,
    create_stream: CreateStream,
    destroy_stream: DestroyStream,
    accept_waveform: AcceptWaveform,
    is_ready: IsReady,
    decode_stream: DecodeStream,
    result_json: ResultJson,
    destroy_result_json: DestroyResultJson,
    input_finished: InputFinished,
    recognizer: *const c_void,
}

pub struct LiveStream {
    ptr: *const c_void,
    destroy: DestroyStream,
}

impl LiveAsr {
    /// 加载 DLL + 在线识别器。必须在持有线程内创建；raw pointer 不跨线程。
    pub fn load(root: &Path, model_dir: &Path) -> anyhow::Result<Self> {
        let dir = find_preview_model(model_dir)
            .ok_or_else(|| anyhow!("未找到流式预览模型（需要 {}）", PREVIEW_REQUIRED.join("、")))?;
        let runtime = root.join("runtime");
        let dll = runtime.join("sherpa-onnx-c-api.dll");
        if !dll.exists() {
            bail!("缺少运行时 sherpa-onnx-c-api.dll");
        }
        let mut deps = Vec::new();
        for name in ["onnxruntime.dll", "onnxruntime_providers_shared.dll"] {
            let p = runtime.join(name);
            if p.exists() {
                deps.push(
                    unsafe { Library::new(&p) }.with_context(|| format!("加载 {}", p.display()))?,
                );
            }
        }
        let lib =
            unsafe { Library::new(&dll) }.with_context(|| format!("加载 {}", dll.display()))?;
        unsafe {
            let create_recognizer = *lib
                .get::<CreateRecognizer>(b"SherpaOnnxCreateOnlineRecognizer\0")
                .context("缺少 SherpaOnnxCreateOnlineRecognizer")?;
            let destroy_recognizer = *lib
                .get::<DestroyRecognizer>(b"SherpaOnnxDestroyOnlineRecognizer\0")
                .context("缺少 SherpaOnnxDestroyOnlineRecognizer")?;
            let create_stream = *lib
                .get::<CreateStream>(b"SherpaOnnxCreateOnlineStream\0")
                .context("缺少 SherpaOnnxCreateOnlineStream")?;
            let destroy_stream = *lib
                .get::<DestroyStream>(b"SherpaOnnxDestroyOnlineStream\0")
                .context("缺少 SherpaOnnxDestroyOnlineStream")?;
            let accept_waveform = *lib
                .get::<AcceptWaveform>(b"SherpaOnnxOnlineStreamAcceptWaveform\0")
                .context("缺少 SherpaOnnxOnlineStreamAcceptWaveform")?;
            let is_ready = *lib
                .get::<IsReady>(b"SherpaOnnxIsOnlineStreamReady\0")
                .context("缺少 SherpaOnnxIsOnlineStreamReady")?;
            let decode_stream = *lib
                .get::<DecodeStream>(b"SherpaOnnxDecodeOnlineStream\0")
                .context("缺少 SherpaOnnxDecodeOnlineStream")?;
            let result_json = *lib
                .get::<ResultJson>(b"SherpaOnnxGetOnlineStreamResultAsJson\0")
                .context("缺少 SherpaOnnxGetOnlineStreamResultAsJson")?;
            let destroy_result_json = *lib
                .get::<DestroyResultJson>(b"SherpaOnnxDestroyOnlineStreamResultJson\0")
                .context("缺少 SherpaOnnxDestroyOnlineStreamResultJson")?;
            let input_finished = *lib
                .get::<InputFinished>(b"SherpaOnnxOnlineStreamInputFinished\0")
                .context("缺少 SherpaOnnxOnlineStreamInputFinished")?;

            let (encoder_name, decoder_name, joiner_name) = if is_current_preview_model(&dir) {
                ("encoder.int8.onnx", "decoder.onnx", "joiner.int8.onnx")
            } else {
                (
                    "encoder-epoch-99-avg-1.int8.onnx",
                    "decoder-epoch-99-avg-1.onnx",
                    "joiner-epoch-99-avg-1.int8.onnx",
                )
            };
            let encoder = cstr_path(&dir.join(encoder_name))?;
            let decoder = cstr_path(&dir.join(decoder_name))?;
            let joiner = cstr_path(&dir.join(joiner_name))?;
            let tokens = cstr_path(&dir.join("tokens.txt"))?;
            let provider = CString::new("cpu")?;
            let decoding = CString::new("greedy_search")?;
            let zero_paraformer = OnlineParaformerModelConfig {
                encoder: ptr::null(),
                decoder: ptr::null(),
            };
            let zero_ctc = OnlineZipformer2CtcModelConfig { model: ptr::null() };
            let zero_nemo = OnlineNemoCtcModelConfig { model: ptr::null() };
            let zero_tone = OnlineToneCtcModelConfig { model: ptr::null() };
            let model_config = OnlineModelConfig {
                transducer: OnlineTransducerModelConfig {
                    encoder: encoder.as_ptr(),
                    decoder: decoder.as_ptr(),
                    joiner: joiner.as_ptr(),
                },
                paraformer: zero_paraformer,
                zipformer2_ctc: zero_ctc,
                tokens: tokens.as_ptr(),
                num_threads: 2,
                provider: provider.as_ptr(),
                debug: 0,
                model_type: ptr::null(),
                modeling_unit: ptr::null(),
                bpe_vocab: ptr::null(),
                tokens_buf: ptr::null(),
                tokens_buf_size: 0,
                nemo_ctc: zero_nemo,
                t_one_ctc: zero_tone,
            };
            let mut cfg: OnlineRecognizerConfig = std::mem::zeroed();
            cfg.feat_config = FeatureConfig {
                sample_rate: 16000,
                feature_dim: 80,
            };
            cfg.model_config = model_config;
            cfg.decoding_method = decoding.as_ptr();
            cfg.max_active_paths = 4;
            cfg.enable_endpoint = 0;
            cfg.hotwords_score = 1.5;
            cfg.rule1_min_trailing_silence = 2.4;
            cfg.rule2_min_trailing_silence = 1.2;
            cfg.rule3_min_utterance_length = 20.0;

            let recognizer = create_recognizer(&cfg);
            if recognizer.is_null() {
                bail!("创建流式识别器失败（模型/配置不兼容）");
            }
            let asr = Self {
                _deps: deps,
                _lib: lib,
                _cfg_strings: vec![encoder, decoder, joiner, tokens, provider, decoding],
                destroy_recognizer,
                create_stream,
                destroy_stream,
                accept_waveform,
                is_ready,
                decode_stream,
                result_json,
                destroy_result_json,
                input_finished,
                recognizer,
            };
            // 0.3s 静音预热，降低首个 partial 的冷启动延迟。
            if let Ok(warm) = asr.start() {
                let silence = vec![0.0f32; 4800];
                asr.push(&warm, 16000, &silence);
                let _ = asr.partial(&warm);
            }
            Ok(asr)
        }
    }

    pub fn start(&self) -> anyhow::Result<LiveStream> {
        let ptr = unsafe { (self.create_stream)(self.recognizer) };
        if ptr.is_null() {
            bail!("创建流式 stream 失败");
        }
        Ok(LiveStream {
            ptr,
            destroy: self.destroy_stream,
        })
    }

    pub fn push(&self, stream: &LiveStream, sample_rate: u32, samples: &[f32]) {
        if samples.is_empty() {
            return;
        }
        unsafe {
            (self.accept_waveform)(
                stream.ptr,
                sample_rate as i32,
                samples.as_ptr(),
                samples.len() as i32,
            );
            while (self.is_ready)(self.recognizer, stream.ptr) != 0 {
                (self.decode_stream)(self.recognizer, stream.ptr);
            }
        }
    }

    /// 流式结果同时带回 tokens/timestamps，预览层可用停顿生成标点。
    pub fn partial_result(&self, stream: &LiveStream) -> PartialResult {
        unsafe {
            let p = (self.result_json)(self.recognizer, stream.ptr);
            if p.is_null() {
                return PartialResult::default();
            }
            let s = CStr::from_ptr(p).to_string_lossy().to_string();
            (self.destroy_result_json)(p);
            let v = serde_json::from_str::<Value>(&s).unwrap_or(Value::Null);
            let text = v
                .get("text")
                .and_then(|t| t.as_str())
                .unwrap_or("")
                .to_string();
            let tokens = v
                .get("tokens")
                .and_then(|t| t.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            let timestamps = v
                .get("timestamps")
                .and_then(|t| t.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_f64().map(|v| v as f32))
                        .collect()
                })
                .unwrap_or_default();
            PartialResult {
                text,
                tokens,
                timestamps,
            }
        }
    }

    pub fn partial(&self, stream: &LiveStream) -> String {
        self.partial_result(stream).text
    }

    pub fn finish(&self, stream: &LiveStream) -> PartialResult {
        unsafe {
            (self.input_finished)(stream.ptr);
            while (self.is_ready)(self.recognizer, stream.ptr) != 0 {
                (self.decode_stream)(self.recognizer, stream.ptr);
            }
        }
        self.partial_result(stream)
    }
}

impl Drop for LiveAsr {
    fn drop(&mut self) {
        unsafe {
            if !self.recognizer.is_null() {
                (self.destroy_recognizer)(self.recognizer);
            }
        }
    }
}

impl Drop for LiveStream {
    fn drop(&mut self) {
        unsafe {
            if !self.ptr.is_null() {
                (self.destroy)(self.ptr);
            }
        }
    }
}

enum LiveCmd {
    Start {
        seq: u64,
        rate: u32,
        preroll: Vec<f32>,
    },
    Stop {
        seq: u64,
    },
    Shutdown,
}

/// 长驻流式预览 worker：模型加载/识别都在独立线程，UI 线程只收命令。
pub struct LivePreview {
    audio_tx: SyncSender<AudioChunk>,
    ctrl_tx: Sender<LiveCmd>,
    _join: Option<JoinHandle<()>>,
}

impl LivePreview {
    pub fn spawn(
        root: PathBuf,
        model_dir: PathBuf,
        tx: Sender<crate::Cmd>,
        final_slot: Arc<Mutex<Option<StreamFinal>>>,
    ) -> Self {
        let (audio_tx, audio_rx) = mpsc::sync_channel::<AudioChunk>(1024);
        let (ctrl_tx, ctrl_rx) = mpsc::channel::<LiveCmd>();
        let join = std::thread::Builder::new()
            .name("minivoco-live-asr".into())
            .spawn(move || live_worker(root, model_dir, tx, audio_rx, ctrl_rx, final_slot))
            .ok();
        Self {
            audio_tx,
            ctrl_tx,
            _join: join,
        }
    }

    pub fn audio_tx(&self) -> SyncSender<AudioChunk> {
        self.audio_tx.clone()
    }

    pub fn start(&self, seq: u64, rate: u32) {
        self.start_with_preroll(seq, rate, &[]);
    }

    /// SayAll 模式：起录前已在环形缓冲里的预录先喂给新流，避免丢开头。
    pub fn start_with_preroll(&self, seq: u64, rate: u32, preroll: &[f32]) {
        let _ = self.ctrl_tx.send(LiveCmd::Start {
            seq,
            rate,
            preroll: preroll.to_vec(),
        });
    }

    pub fn stop(&self, seq: u64) {
        let _ = self.ctrl_tx.send(LiveCmd::Stop { seq });
    }
}

impl Drop for LivePreview {
    fn drop(&mut self) {
        let _ = self.ctrl_tx.send(LiveCmd::Shutdown);
    }
}

fn drain_audio(asr: &LiveAsr, stream: &LiveStream, seq: u64, rate: u32, rx: &Receiver<AudioChunk>) {
    while let Ok(chunk) = rx.try_recv() {
        if chunk.seq == seq {
            asr.push(stream, rate, &chunk.samples);
        }
    }
}

fn live_worker(
    root: PathBuf,
    model_dir: PathBuf,
    tx: Sender<crate::Cmd>,
    audio_rx: Receiver<AudioChunk>,
    ctrl_rx: Receiver<LiveCmd>,
    final_slot: Arc<Mutex<Option<StreamFinal>>>,
) {
    // 弹幕线程优先于普通后台工作，减少被系统调度/GPU收尾抢占导致的吐字停顿。
    unsafe {
        use windows::Win32::System::Threading::{
            GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL,
        };
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
    }
    let asr = match LiveAsr::load(&root, &model_dir) {
        Ok(a) => {
            let _ = tx.send(crate::Cmd::PreviewEngine {
                ok: true,
                msg: String::new(),
            });
            a
        }
        Err(e) => {
            let _ = tx.send(crate::Cmd::PreviewEngine {
                ok: false,
                msg: format!("{e}"),
            });
            return;
        }
    };
    let mut stream: Option<LiveStream> = None;
    let mut seq = 0u64;
    let mut rate = 16000u32;
    let mut last_text = String::new();
    let mut last_at = Instant::now() - Duration::from_secs(1);
    let mut pending: Option<LiveCmd> = None;
    // 首字延迟拆解：Start → 第一帧音频（声卡）→ 第一个字（模型）。
    let mut rec_start_at = Instant::now();
    let mut audio_ms: u64 = 0;
    let mut first_chunk_ms: Option<u128> = None;
    let mut first_text_ms: Option<u128> = None;
    let mut last_beat = Instant::now();
    let mut perf_push_max: u64 = 0;
    let mut perf_part_max: u64 = 0;
    loop {
        // 先处理 Start/Stop，再喂音频。快速“停-再按”时，新 seq 的
        // 音频只能进新 stream，不能把旧 stream 的尾巴和新句开头混在一起。
        loop {
            let cmd = match pending.take() {
                Some(c) => c,
                None => match ctrl_rx.try_recv() {
                    Ok(c) => c,
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return,
                },
            };
            match cmd {
                LiveCmd::Start {
                    seq: s,
                    rate: r,
                    preroll,
                } => {
                    if let Some(old) = stream.take() {
                        drain_audio(&asr, &old, seq, rate, &audio_rx);
                        let r = asr.finish(&old);
                        if let Ok(mut slot) = final_slot.lock() {
                            *slot = Some((seq, r.clone()));
                        }
                        let _ = tx.send(crate::Cmd::PreviewFinished { seq, text: r.text });
                    }
                    seq = s;
                    rate = r;
                    last_text.clear();
                    last_at = Instant::now() - Duration::from_secs(1);
                    rec_start_at = Instant::now();
                    audio_ms = 0;
                    first_chunk_ms = None;
                    first_text_ms = None;
                    last_beat = Instant::now();
                    match asr.start() {
                        Ok(st) => {
                            if !preroll.is_empty() {
                                asr.push(&st, rate, &preroll);
                            }
                            stream = Some(st);
                            if let Some(st) = stream.as_ref() {
                                drain_audio(&asr, st, seq, rate, &audio_rx);
                            }
                        }
                        Err(e) => {
                            stream = None;
                            let _ = tx.send(crate::Cmd::PreviewError {
                                seq: s,
                                msg: format!("{e}"),
                            });
                        }
                    }
                }
                LiveCmd::Stop { seq: s } => {
                    if s != seq {
                        continue;
                    }
                    if let Some(st) = stream.take() {
                        drain_audio(&asr, &st, seq, rate, &audio_rx);
                        let r = asr.finish(&st);
                        if let Ok(mut slot) = final_slot.lock() {
                            *slot = Some((seq, r.clone()));
                        }
                        let _ = tx.send(crate::Cmd::PreviewFinished { seq, text: r.text });
                    }
                }
                LiveCmd::Shutdown => return,
            }
        }
        if let Some(st) = stream.as_ref() {
            let mut got = false;
            loop {
                match audio_rx.try_recv() {
                    Ok(chunk) => {
                        if chunk.seq != seq {
                            continue;
                        }
                        got = true;
                        if first_chunk_ms.is_none() {
                            first_chunk_ms = Some(rec_start_at.elapsed().as_millis());
                            let _ = crate::append_log(
                                &root,
                                &format!(
                                    "[{}] [stream] seq={seq} 第一帧音频 {}ms（声卡到流）",
                                    crate::now_cn().0,
                                    first_chunk_ms.unwrap_or(0)
                                ),
                            );
                        }
                        audio_ms += (chunk.samples.len() as u64 * 1000) / u64::from(rate.max(1));
                        let t_push = Instant::now();
                        asr.push(st, rate, &chunk.samples);
                        perf_push_max = perf_push_max.max(t_push.elapsed().as_millis() as u64);
                    }
                    Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => break,
                }
            }
            // 首字前每次都取结果（保首字延迟）；首字后最多约 14 次/秒再解析 JSON，
            // 避免长句里每次都整段 result_json+serde 解析拖慢解码循环。
            if got && (first_text_ms.is_none() || last_at.elapsed() >= Duration::from_millis(70)) {
                let t_part = Instant::now();
                let part = asr.partial_result(st);
                perf_part_max = perf_part_max.max(t_part.elapsed().as_millis() as u64);
                if !part.text.is_empty() && part.text != last_text {
                    if first_text_ms.is_none() {
                        first_text_ms = Some(rec_start_at.elapsed().as_millis());
                        let _ = crate::append_log(
                            &root,
                            &format!(
                                "[{}] [stream] seq={seq} 首字 {}ms（声卡 {}ms + 模型 {}ms）",
                                crate::now_cn().0,
                                first_text_ms.unwrap_or(0),
                                first_chunk_ms.unwrap_or(0),
                                first_text_ms.unwrap_or(0) - first_chunk_ms.unwrap_or(0)
                            ),
                        );
                    }
                    let _ = tx.send(crate::Cmd::PreviewPartial {
                        seq,
                        text: part.text.clone(),
                        tokens: part.tokens.clone(),
                        ts: part.timestamps.clone(),
                    });
                    last_text = part.text;
                    last_at = Instant::now();
                }
            }
            // 心跳：每秒一行，录音还在但不出字时（2026-12-14 卡死）能直接看出
            // 是音频没到、还是模型不吐字。
            if last_beat.elapsed() >= Duration::from_millis(1000) {
                last_beat = Instant::now();
                let _ = crate::append_log(
                    &root,
                    &format!(
                        "[{}] [stream] heartbeat seq={seq} audio={}ms last_text={}ms ago push_max={}ms part_max={}ms",
                        crate::now_cn().0,
                        audio_ms,
                        last_at.elapsed().as_millis(),
                        perf_push_max,
                        perf_part_max
                    ),
                );
                perf_push_max = 0;
                perf_part_max = 0;
            }
        }
        let wait = if stream.is_some() {
            Duration::from_millis(20)
        } else {
            Duration::from_millis(120)
        };
        match ctrl_rx.recv_timeout(wait) {
            Ok(cmd) => pending = Some(cmd),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
}

fn find_model_dir(root: &Path, marker: &str, required: &[&str]) -> Option<PathBuf> {
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let name = dir.file_name().and_then(|s| s.to_str()).unwrap_or("");
        if name.contains(marker) && required.iter().all(|f| dir.join(f).exists()) {
            return Some(dir);
        }
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                }
            }
        }
    }
    None
}

/// 递归查找预览模型目录；优先当前低延迟模型，旧模型只做回退。
pub fn find_preview_model(root: &Path) -> Option<PathBuf> {
    find_model_dir(root, PREVIEW_MODEL_MARKER, PREVIEW_REQUIRED)
        .or_else(|| find_model_dir(root, LEGACY_PREVIEW_MODEL_MARKER, LEGACY_PREVIEW_REQUIRED))
}

pub fn is_current_preview_model(dir: &Path) -> bool {
    dir.file_name()
        .and_then(|s| s.to_str())
        .map(|n| n.contains(PREVIEW_MODEL_MARKER))
        .unwrap_or(false)
}

fn cstr_path(p: &Path) -> anyhow::Result<CString> {
    let s = p
        .to_str()
        .ok_or_else(|| anyhow!("路径包含非 UTF-8: {}", p.display()))?;
    Ok(CString::new(s)?)
}

/// 只读 spike：按实时节奏喂 WAV，输出首 partial/RTF/最终文本。
pub fn spike(wav: &Path, root: &Path, model_dir: &Path, chunk_ms: u64) -> anyhow::Result<Value> {
    let (samples, rate) = read_wav_mono(wav)?;
    let asr = LiveAsr::load(root, model_dir)?;
    let stream = asr.start()?;
    let chunk = ((rate as u64 * chunk_ms.max(20)) / 1000).max(160) as usize;
    let audio_dur = samples.len() as f64 / rate as f64;
    let t0 = Instant::now();
    let mut next_at = Duration::ZERO;
    let mut first_partial_ms: Option<u128> = None;
    let mut last_text = String::new();
    let mut partials: Vec<Value> = Vec::new();
    let mut decode_ns: u128 = 0;
    let mut idx = 0usize;
    while idx < samples.len() {
        let end = (idx + chunk).min(samples.len());
        let target = Duration::from_secs_f64((end as f64) / rate as f64);
        if target > next_at {
            let now = t0.elapsed();
            if target > now {
                std::thread::sleep(target - now);
            }
            next_at = target;
        }
        let t_decode = Instant::now();
        asr.push(&stream, rate, &samples[idx..end]);
        decode_ns += t_decode.elapsed().as_nanos();
        let part = asr.partial_result(&stream);
        if part.text != last_text {
            if first_partial_ms.is_none() && !part.text.trim().is_empty() {
                first_partial_ms = Some(t0.elapsed().as_millis());
            }
            if partials.len() < 200 {
                partials.push(json!({
                    "ms": t0.elapsed().as_millis(),
                    "text": part.text,
                    "tokens": part.tokens,
                    "timestamps": part.timestamps,
                }));
            }
            last_text = part.text;
        }
        idx = end;
    }
    let final_res = asr.finish(&stream);
    let elapsed = t0.elapsed();
    let decode_s = decode_ns as f64 / 1_000_000_000.0;
    Ok(json!({
        "wav": wav.display().to_string(),
        "sample_rate": rate,
        "audio_sec": audio_dur,
        "chunk_ms": chunk_ms,
        "first_partial_ms": first_partial_ms,
        "partial_count": partials.len(),
        "partials": partials,
        "final": final_res.text,
        "elapsed_ms": elapsed.as_millis(),
        "decode_ms": (decode_ns / 1_000_000) as u64,
        "rtf": if audio_dur > 0.0 { decode_s / audio_dur } else { 0.0 },
    }))
}

/// 自检用 WAV 读取（PCM 16/32-bit int 或 32-bit float），混合为单声道。
fn read_wav_mono(path: &Path) -> anyhow::Result<(Vec<f32>, u32)> {
    let b = std::fs::read(path).with_context(|| format!("读取 WAV 失败: {}", path.display()))?;
    if b.len() < 44 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        bail!("不是 RIFF/WAVE 文件");
    }
    let mut pos = 12usize;
    let mut fmt: Option<(u16, u16, u32, u16)> = None;
    while pos + 8 <= b.len() {
        let id = &b[pos..pos + 4];
        let size = u32::from_le_bytes([b[pos + 4], b[pos + 5], b[pos + 6], b[pos + 7]]) as usize;
        let body = pos + 8;
        let end = body.saturating_add(size).min(b.len());
        if id == b"fmt " && size >= 16 && body + 16 <= b.len() {
            let tag = u16::from_le_bytes([b[body], b[body + 1]]);
            let ch = u16::from_le_bytes([b[body + 2], b[body + 3]]);
            let rate = u32::from_le_bytes([b[body + 4], b[body + 5], b[body + 6], b[body + 7]]);
            let bits = u16::from_le_bytes([b[body + 14], b[body + 15]]);
            fmt = Some((tag, ch, rate, bits));
        } else if id == b"data" {
            let (tag, ch, rate, bits) = fmt.ok_or_else(|| anyhow!("WAV 缺少 fmt 块"))?;
            let ch = ch.max(1) as usize;
            let mut out = Vec::with_capacity((end - body) / 2);
            let frame = match (tag, bits) {
                (1, 16) => 2 * ch,
                (1, 32) => 4 * ch,
                (3, 32) => 4 * ch,
                _ => bail!("暂不支持 WAV 编码 tag={tag} bits={bits}"),
            };
            let mut i = body;
            while i + frame <= end {
                let mut acc = 0f32;
                for c in 0..ch {
                    let o = i + c * (frame / ch);
                    let v = match (tag, bits) {
                        (1, 16) => i16::from_le_bytes([b[o], b[o + 1]]) as f32 / 32768.0,
                        (1, 32) => {
                            i32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) as f32
                                / 2_147_483_648.0
                        }
                        (3, 32) => f32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]),
                        _ => 0.0,
                    };
                    acc += v;
                }
                out.push(acc / ch as f32);
                i += frame;
            }
            return Ok((out, rate));
        }
        pos = end.max(pos + 8);
    }
    bail!("WAV 缺少 data 块")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_current_preview_model_by_marker() {
        let root =
            std::env::temp_dir().join(format!("voicelet-live-current-{}", std::process::id()));
        let d = root.join(PREVIEW_MODEL_MARKER);
        std::fs::create_dir_all(&d).unwrap();
        for f in PREVIEW_REQUIRED {
            std::fs::write(d.join(f), b"x").unwrap();
        }
        assert_eq!(find_preview_model(&root).as_deref(), Some(d.as_path()));
        assert!(is_current_preview_model(&d));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn falls_back_to_legacy_preview_model() {
        let root =
            std::env::temp_dir().join(format!("voicelet-live-legacy-{}", std::process::id()));
        let d = root.join("sherpa-onnx-streaming-zipformer-small-bilingual-zh-en-2023-02-16");
        std::fs::create_dir_all(&d).unwrap();
        for f in LEGACY_PREVIEW_REQUIRED {
            std::fs::write(d.join(f), b"x").unwrap();
        }
        assert_eq!(find_preview_model(&root).as_deref(), Some(d.as_path()));
        assert!(!is_current_preview_model(&d));
        let _ = std::fs::remove_dir_all(root);
    }
}
