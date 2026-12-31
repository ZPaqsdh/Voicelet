//! 进程内离线定稿识别（sherpa-onnx C API，常驻 worker）。
//!
//! 预览/长音频仍由流式 X-ASR 负责；松手定稿时用所选引擎（Qwen / SenseVoice / FireRed）
//! 在本进程内识别，模型只在首次加载一次，避免每次重启 sherpa-onnx-offline.exe 的几秒冷启动。

use std::ffi::{c_char, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Instant;

use anyhow::{anyhow, bail, Context};
use libloading::Library;
use serde_json::Value;

// ===== sherpa-onnx v2.0.2 C API：OfflineRecognizer（字段顺序与 c-api.h 一致） =====

#[repr(C)]
struct OfflineTransducerModelConfig {
    encoder: *const c_char,
    decoder: *const c_char,
    joiner: *const c_char,
}
#[repr(C)]
struct OfflineParaformerModelConfig {
    model: *const c_char,
}
#[repr(C)]
struct OfflineNemoEncDecCtcModelConfig {
    model: *const c_char,
}
#[repr(C)]
struct OfflineWhisperModelConfig {
    encoder: *const c_char,
    decoder: *const c_char,
    language: *const c_char,
    task: *const c_char,
    tail_paddings: i32,
    enable_token_timestamps: i32,
    enable_segment_timestamps: i32,
}
#[repr(C)]
struct OfflineCanaryModelConfig {
    encoder: *const c_char,
    decoder: *const c_char,
    src_lang: *const c_char,
    tgt_lang: *const c_char,
    use_pnc: i32,
}
#[repr(C)]
struct OfflineCohereTranscribeModelConfig {
    encoder: *const c_char,
    decoder: *const c_char,
    language: *const c_char,
    use_punct: i32,
    use_itn: i32,
}
#[repr(C)]
struct OfflineFireRedAsrModelConfig {
    encoder: *const c_char,
    decoder: *const c_char,
}
#[repr(C)]
struct OfflineFireRedAsrCtcModelConfig {
    model: *const c_char,
}
#[repr(C)]
struct OfflineMoonshineModelConfig {
    preprocessor: *const c_char,
    encoder: *const c_char,
    uncached_decoder: *const c_char,
    cached_decoder: *const c_char,
    merged_decoder: *const c_char,
}
#[repr(C)]
struct OfflineTdnnModelConfig {
    model: *const c_char,
}
#[repr(C)]
struct OfflineLmConfig {
    model: *const c_char,
    scale: f32,
}
#[repr(C)]
struct OfflineSenseVoiceModelConfig {
    model: *const c_char,
    language: *const c_char,
    use_itn: i32,
}
#[repr(C)]
struct OfflineDolphinModelConfig {
    model: *const c_char,
}
#[repr(C)]
struct OfflineZipformerCtcModelConfig {
    model: *const c_char,
}
#[repr(C)]
struct OfflineWenetCtcModelConfig {
    model: *const c_char,
}
#[repr(C)]
struct OfflineOmnilingualAsrCtcModelConfig {
    model: *const c_char,
}
#[repr(C)]
struct OfflineFunAsrNanoModelConfig {
    encoder_adaptor: *const c_char,
    llm: *const c_char,
    embedding: *const c_char,
    tokenizer: *const c_char,
    system_prompt: *const c_char,
    user_prompt: *const c_char,
    max_new_tokens: i32,
    temperature: f32,
    top_p: f32,
    seed: i32,
    language: *const c_char,
    itn: i32,
    hotwords: *const c_char,
}
#[repr(C)]
struct OfflineQwen3AsrModelConfig {
    conv_frontend: *const c_char,
    encoder: *const c_char,
    decoder: *const c_char,
    tokenizer: *const c_char,
    max_total_len: i32,
    max_new_tokens: i32,
    temperature: f32,
    top_p: f32,
    seed: i32,
    hotwords: *const c_char,
}
#[repr(C)]
struct OfflineMedAsrCtcModelConfig {
    model: *const c_char,
}

#[repr(C)]
struct OfflineModelConfig {
    transducer: OfflineTransducerModelConfig,
    paraformer: OfflineParaformerModelConfig,
    nemo_ctc: OfflineNemoEncDecCtcModelConfig,
    whisper: OfflineWhisperModelConfig,
    tdnn: OfflineTdnnModelConfig,
    tokens: *const c_char,
    num_threads: i32,
    debug: i32,
    provider: *const c_char,
    model_type: *const c_char,
    modeling_unit: *const c_char,
    bpe_vocab: *const c_char,
    telespeech_ctc: *const c_char,
    sense_voice: OfflineSenseVoiceModelConfig,
    moonshine: OfflineMoonshineModelConfig,
    fire_red_asr: OfflineFireRedAsrModelConfig,
    dolphin: OfflineDolphinModelConfig,
    zipformer_ctc: OfflineZipformerCtcModelConfig,
    canary: OfflineCanaryModelConfig,
    wenet_ctc: OfflineWenetCtcModelConfig,
    omnilingual: OfflineOmnilingualAsrCtcModelConfig,
    medasr: OfflineMedAsrCtcModelConfig,
    funasr_nano: OfflineFunAsrNanoModelConfig,
    fire_red_asr_ctc: OfflineFireRedAsrCtcModelConfig,
    qwen3_asr: OfflineQwen3AsrModelConfig,
    cohere_transcribe: OfflineCohereTranscribeModelConfig,
}

#[repr(C)]
struct FeatureConfig {
    sample_rate: i32,
    feature_dim: i32,
}

#[repr(C)]
struct OfflineCtcFstDecoderConfig {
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
struct OfflineRecognizerConfig {
    feat_config: FeatureConfig,
    model_config: OfflineModelConfig,
    lm_config: OfflineLmConfig,
    decoding_method: *const c_char,
    max_active_paths: i32,
    hotwords_file: *const c_char,
    hotwords_score: f32,
    rule_fsts: *const c_char,
    rule_fars: *const c_char,
    blank_penalty: f32,
    hr: HomophoneReplacerConfig,
    ctc_fst_decoder_config: OfflineCtcFstDecoderConfig,
}

type CreateRecognizer = unsafe extern "C" fn(*const OfflineRecognizerConfig) -> *const c_void;
type DestroyRecognizer = unsafe extern "C" fn(*const c_void);
type CreateStream = unsafe extern "C" fn(*const c_void) -> *const c_void;
type DestroyStream = unsafe extern "C" fn(*const c_void);
type AcceptWaveform = unsafe extern "C" fn(*const c_void, i32, *const f32, i32);
type DecodeStream = unsafe extern "C" fn(*const c_void, *const c_void);
type ResultJson = unsafe extern "C" fn(*const c_void) -> *const c_char;
type DestroyResultJson = unsafe extern "C" fn(*const c_char);

#[derive(Clone, Debug, Default)]
pub struct OfflineText {
    pub text: String,
    pub tokens: Vec<String>,
    pub timestamps: Vec<f32>,
    pub ms: u64,
    #[allow(dead_code)]
    pub engine: String,
}

pub(crate) struct OfflineAsr {
    _deps: Vec<Library>,
    _lib: Library,
    _cfg_strings: Vec<CString>,
    destroy_recognizer: DestroyRecognizer,
    create_stream: CreateStream,
    destroy_stream: DestroyStream,
    accept_waveform: AcceptWaveform,
    decode_stream: DecodeStream,
    result_json: ResultJson,
    destroy_result_json: DestroyResultJson,
    recognizer: *const c_void,
}

fn cstr_path(p: &Path) -> anyhow::Result<CString> {
    CString::new(p.to_string_lossy().as_bytes())
        .map_err(|_| anyhow!("路径包含 NUL：{}", p.display()))
}

fn cstr(s: &str) -> anyhow::Result<CString> {
    CString::new(s).map_err(|_| anyhow!("字符串包含 NUL"))
}

impl OfflineAsr {
    pub(crate) fn load(
        root: &Path,
        model_dir: &Path,
        engine: &str,
        threads: i32,
    ) -> anyhow::Result<Self> {
        let runtime = root.join("runtime");
        let dll = runtime.join("sherpa-onnx-c-api.dll");
        if !dll.exists() {
            bail!("缺少运行时 sherpa-onnx-c-api.dll");
        }
        let dir = crate::download::find_model(engine, model_dir)
            .ok_or_else(|| anyhow!("未找到 {engine} 模型：{}", model_dir.display()))?;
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
        let (
            create_recognizer,
            destroy_recognizer,
            create_stream,
            destroy_stream,
            accept_waveform,
            decode_stream,
            result_json,
            destroy_result_json,
        ) = unsafe {
            (
                *lib.get::<CreateRecognizer>(b"SherpaOnnxCreateOfflineRecognizer\0")
                    .context("缺少 SherpaOnnxCreateOfflineRecognizer")?,
                *lib.get::<DestroyRecognizer>(b"SherpaOnnxDestroyOfflineRecognizer\0")
                    .context("缺少 SherpaOnnxDestroyOfflineRecognizer")?,
                *lib.get::<CreateStream>(b"SherpaOnnxCreateOfflineStream\0")
                    .context("缺少 SherpaOnnxCreateOfflineStream")?,
                *lib.get::<DestroyStream>(b"SherpaOnnxDestroyOfflineStream\0")
                    .context("缺少 SherpaOnnxDestroyOfflineStream")?,
                *lib.get::<AcceptWaveform>(b"SherpaOnnxAcceptWaveformOffline\0")
                    .context("缺少 SherpaOnnxAcceptWaveformOffline")?,
                *lib.get::<DecodeStream>(b"SherpaOnnxDecodeOfflineStream\0")
                    .context("缺少 SherpaOnnxDecodeOfflineStream")?,
                *lib.get::<ResultJson>(b"SherpaOnnxGetOfflineStreamResultAsJson\0")
                    .context("缺少 SherpaOnnxGetOfflineStreamResultAsJson")?,
                *lib.get::<DestroyResultJson>(b"SherpaOnnxDestroyOfflineStreamResultJson\0")
                    .context("缺少 SherpaOnnxDestroyOfflineStreamResultJson")?,
            )
        };

        let mut strings: Vec<CString> = Vec::new();
        strings.push(cstr("cpu")?);
        strings.push(cstr("greedy_search")?);
        let provider_ptr = strings[0].as_ptr();
        let decoding_ptr = strings[1].as_ptr();
        let mut cfg: OfflineRecognizerConfig = unsafe { std::mem::zeroed() };
        cfg.feat_config = FeatureConfig {
            sample_rate: 16000,
            feature_dim: 80,
        };
        cfg.model_config.num_threads = threads.max(1);
        cfg.model_config.debug = 0;
        cfg.model_config.provider = provider_ptr;
        cfg.decoding_method = decoding_ptr;
        cfg.max_active_paths = 4;
        cfg.hotwords_score = 1.5;

        match engine {
            "sensevoice" => {
                strings.push(cstr_path(&dir.join("model.int8.onnx"))?);
                strings.push(cstr_path(&dir.join("tokens.txt"))?);
                strings.push(cstr("zh")?);
                let n = strings.len();
                cfg.model_config.tokens = strings[n - 2].as_ptr();
                cfg.model_config.sense_voice = OfflineSenseVoiceModelConfig {
                    model: strings[n - 3].as_ptr(),
                    language: strings[n - 1].as_ptr(),
                    use_itn: 0,
                };
            }
            "qwen" => {
                strings.push(cstr_path(&dir.join("conv_frontend.onnx"))?);
                strings.push(cstr_path(&dir.join("encoder.int8.onnx"))?);
                strings.push(cstr_path(&dir.join("decoder.int8.onnx"))?);
                strings.push(cstr_path(&dir.join("tokenizer"))?);
                let n = strings.len();
                cfg.model_config.qwen3_asr = OfflineQwen3AsrModelConfig {
                    conv_frontend: strings[n - 4].as_ptr(),
                    encoder: strings[n - 3].as_ptr(),
                    decoder: strings[n - 2].as_ptr(),
                    tokenizer: strings[n - 1].as_ptr(),
                    max_total_len: 512,
                    max_new_tokens: 512,
                    temperature: 1e-6,
                    top_p: 0.8,
                    seed: 42,
                    hotwords: ptr::null(),
                };
            }
            "firered" => {
                strings.push(cstr_path(&dir.join("model.int8.onnx"))?);
                strings.push(cstr_path(&dir.join("tokens.txt"))?);
                let n = strings.len();
                cfg.model_config.tokens = strings[n - 1].as_ptr();
                cfg.model_config.fire_red_asr_ctc = OfflineFireRedAsrCtcModelConfig {
                    model: strings[n - 2].as_ptr(),
                };
            }
            other => bail!("不支持的离线引擎：{other}"),
        }

        let recognizer = unsafe { create_recognizer(&cfg) };
        if recognizer.is_null() {
            bail!("创建进程内离线识别器失败（{engine}）");
        }
        Ok(Self {
            _deps: deps,
            _lib: lib,
            _cfg_strings: strings,
            destroy_recognizer,
            create_stream,
            destroy_stream,
            accept_waveform,
            decode_stream,
            result_json,
            destroy_result_json,
            recognizer,
        })
    }

    pub(crate) fn recognize(
        &self,
        samples: &[f32],
        rate: u32,
        engine: &str,
    ) -> anyhow::Result<OfflineText> {
        let t0 = Instant::now();
        if samples.is_empty() {
            bail!("空音频");
        }
        let stream = unsafe { (self.create_stream)(self.recognizer) };
        if stream.is_null() {
            bail!("创建离线 stream 失败");
        }
        unsafe {
            (self.accept_waveform)(stream, rate as i32, samples.as_ptr(), samples.len() as i32);
            (self.decode_stream)(self.recognizer, stream);
        }
        let p = unsafe { (self.result_json)(stream) };
        if p.is_null() {
            unsafe { (self.destroy_stream)(stream) };
            bail!("离线识别无结果");
        }
        let json_s = unsafe { CStr::from_ptr(p).to_string_lossy().to_string() };
        unsafe {
            (self.destroy_result_json)(p);
            (self.destroy_stream)(stream);
        }
        let v = serde_json::from_str::<Value>(&json_s).unwrap_or(Value::Null);
        let text = v
            .get("text")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        let tokens = v
            .get("tokens")
            .and_then(|x| x.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();
        let timestamps = v
            .get("timestamps")
            .and_then(|x| x.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_f64().map(|f| f as f32))
                    .collect()
            })
            .unwrap_or_default();
        Ok(OfflineText {
            text,
            tokens,
            timestamps,
            ms: t0.elapsed().as_millis() as u64,
            engine: engine.to_string(),
        })
    }
}

impl Drop for OfflineAsr {
    fn drop(&mut self) {
        unsafe { (self.destroy_recognizer)(self.recognizer) };
    }
}

#[derive(Clone)]
struct Spec {
    engine: String,
    root: PathBuf,
    model_dir: PathBuf,
    threads: i32,
}

enum Cmd {
    Load(Spec),
    Recognize {
        seq: u64,
        samples: Vec<f32>,
        rate: u32,
        spec: Spec,
        reply: Sender<Reply>,
    },
    Unload,
}

pub enum Reply {
    Ok {
        seq: u64,
        text: OfflineText,
        elapsed_ms: u64,
    },
    Err {
        seq: u64,
        msg: String,
        elapsed_ms: u64,
    },
}

#[derive(Clone)]
pub struct Client {
    tx: Sender<Cmd>,
}

fn log(root: &PathBuf, msg: &str) {
    let _ = crate::append_log(root, &format!("[{}] {msg}", crate::now_cn().0));
}

fn offline_loop(rx: Receiver<Cmd>, log_root: PathBuf) {
    let mut loaded: Option<(Spec, OfflineAsr)> = None;
    while let Ok(cmd) = rx.recv() {
        match cmd {
            Cmd::Load(spec) => {
                if loaded
                    .as_ref()
                    .map(|(s, _)| s.engine == spec.engine && s.model_dir == spec.model_dir)
                    .unwrap_or(false)
                {
                    continue;
                }
                loaded = None;
                let t0 = Instant::now();
                match OfflineAsr::load(&spec.root, &spec.model_dir, &spec.engine, spec.threads) {
                    Ok(a) => {
                        log(
                            &log_root,
                            &format!(
                                "[asr] offline preload ok engine={} threads={} ms={}",
                                spec.engine,
                                spec.threads,
                                t0.elapsed().as_millis()
                            ),
                        );
                        loaded = Some((spec, a));
                    }
                    Err(e) => {
                        log(
                            &log_root,
                            &format!("[asr] offline preload FAILED engine={}: {e}", spec.engine),
                        );
                    }
                }
            }
            Cmd::Recognize {
                seq,
                samples,
                rate,
                spec,
                reply,
            } => {
                let t0 = Instant::now();
                let same = loaded
                    .as_ref()
                    .map(|(s, _)| s.engine == spec.engine && s.model_dir == spec.model_dir)
                    .unwrap_or(false);
                if !same {
                    loaded = None;
                    let tl = Instant::now();
                    match OfflineAsr::load(&spec.root, &spec.model_dir, &spec.engine, spec.threads)
                    {
                        Ok(a) => {
                            log(
                                &log_root,
                                &format!(
                                    "[asr] offline lazy-load ok engine={} ms={}",
                                    spec.engine,
                                    tl.elapsed().as_millis()
                                ),
                            );
                            loaded = Some((spec.clone(), a));
                        }
                        Err(e) => {
                            let _ = reply.send(Reply::Err {
                                seq,
                                msg: format!("{e}"),
                                elapsed_ms: t0.elapsed().as_millis() as u64,
                            });
                            continue;
                        }
                    }
                }
                let res = loaded
                    .as_ref()
                    .map(|(_, a)| a.recognize(&samples, rate, &spec.engine));
                let elapsed_ms = t0.elapsed().as_millis() as u64;
                let _ = match res {
                    Some(Ok(text)) => reply.send(Reply::Ok {
                        seq,
                        text,
                        elapsed_ms,
                    }),
                    Some(Err(e)) => reply.send(Reply::Err {
                        seq,
                        msg: format!("{e}"),
                        elapsed_ms,
                    }),
                    None => reply.send(Reply::Err {
                        seq,
                        msg: "离线识别器未加载".into(),
                        elapsed_ms,
                    }),
                };
            }
            Cmd::Unload => {
                if loaded.take().is_some() {
                    log(&log_root, "[asr] offline unload ok");
                }
            }
        }
    }
}

impl Client {
    pub fn spawn(
        engine: &str,
        program_root: &Path,
        data_root: &Path,
        model_dir: &Path,
        threads: i32,
    ) -> Self {
        let (tx, rx) = mpsc::channel();
        let log_root = data_root.to_path_buf();
        let _ = std::thread::Builder::new()
            .name("voicelet-offline".into())
            .spawn(move || offline_loop(rx, log_root));
        let c = Self { tx };
        // 不在构造时立即加载：避免和流式预览模型启动抢 CPU；由调用方在预览就绪/开始录音时 preload。
        let _ = (engine, program_root, model_dir, threads);
        c
    }

    fn load(&self, spec: Spec) {
        let _ = self.tx.send(Cmd::Load(spec));
    }

    /// 卸载已加载的离线模型，释放内存（模型预启动关闭时用）。
    pub fn unload(&self) {
        let _ = self.tx.send(Cmd::Unload);
    }

    /// 后台预加载所选引擎（已有同引擎模型则跳过）。
    pub fn preload(&self, engine: &str, program_root: &Path, model_dir: &Path, threads: i32) {
        self.load(Spec {
            engine: engine.to_string(),
            root: program_root.to_path_buf(),
            model_dir: model_dir.to_path_buf(),
            threads,
        });
    }

    /// 发起一次异步定稿识别；调用方用 `recv_timeout` 控制预算，超时可直接丢弃 receiver。
    pub fn start_recognize(
        &self,
        seq: u64,
        samples: Vec<f32>,
        rate: u32,
        engine: &str,
        program_root: &Path,
        model_dir: &Path,
        threads: i32,
    ) -> Option<Receiver<Reply>> {
        let (tx, rx) = mpsc::channel();
        let spec = Spec {
            engine: engine.to_string(),
            root: program_root.to_path_buf(),
            model_dir: model_dir.to_path_buf(),
            threads,
        };
        self.tx
            .send(Cmd::Recognize {
                seq,
                samples,
                rate,
                spec,
                reply: tx,
            })
            .ok()?;
        Some(rx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 与 sherpa-onnx v2.0.2 c-api.h 用 gcc 打印的 sizeof/offsetof 对齐，防 FFI 字段顺序漂移。
    #[test]
    fn ffi_layout_matches_v202_header() {
        assert_eq!(std::mem::size_of::<OfflineModelConfig>(), 504);
        assert_eq!(std::mem::size_of::<OfflineRecognizerConfig>(), 624);
        assert_eq!(std::mem::size_of::<OfflineQwen3AsrModelConfig>(), 64);
        assert_eq!(std::mem::offset_of!(OfflineModelConfig, tokens), 96);
        assert_eq!(
            std::mem::offset_of!(OfflineModelConfig, fire_red_asr_ctc),
            400
        );
        assert_eq!(std::mem::offset_of!(OfflineModelConfig, qwen3_asr), 408);
        assert_eq!(
            std::mem::offset_of!(OfflineRecognizerConfig, decoding_method),
            528
        );
    }
}
