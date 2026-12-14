use std::fs::File;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use crate::download;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// 离线识别是外部进程；必须有硬超时，否则一次挂起会让 busy 永久不释放。
const ASR_TIMEOUT: Duration = Duration::from_secs(30);
const ASR_POLL_INTERVAL: Duration = Duration::from_millis(100);

enum AsrModel {
    SenseVoice {
        model: PathBuf,
        tokens: PathBuf,
    },
    Qwen {
        conv_frontend: PathBuf,
        encoder: PathBuf,
        decoder: PathBuf,
        tokenizer: PathBuf,
    },
    FireRed {
        model: PathBuf,
        tokens: PathBuf,
    },
}

pub struct Asr {
    pub exe: PathBuf,
    pub engine: String,
    model: AsrModel,
    pub threads: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caps {
    pub target_ms: u32,
    pub max_ms: u32,
}

/// 长音频能力来自唯一的模型注册表；未知引擎按“不分块”处理。
pub fn caps(engine: &str) -> Caps {
    download::spec(engine)
        .map(|s| Caps {
            target_ms: s.segment_target_ms,
            max_ms: s.segment_max_ms,
        })
        .unwrap_or(Caps {
            target_ms: 0,
            max_ms: 0,
        })
}

impl Asr {
    /// 按引擎定位运行时与模型；模型目录取 config.model_dir 下满足该引擎必需文件的子目录。
    pub fn locate(root: &Path, model_dir: &Path, engine: &str) -> anyhow::Result<Self> {
        let exe = root.join("runtime").join("sherpa-onnx-offline.exe");
        if !exe.exists() {
            anyhow::bail!("缺少运行时 sherpa-onnx-offline.exe");
        }
        let spec =
            download::spec(engine).ok_or_else(|| anyhow::anyhow!("未知识别引擎：{engine}"))?;
        let dir = download::find_model(engine, model_dir).ok_or_else(|| {
            anyhow::anyhow!(
                "未找到 {} 模型（缺少 {}）：{}",
                spec.name,
                spec.required.join("、"),
                model_dir.display()
            )
        })?;
        let model = match engine {
            "sensevoice" => AsrModel::SenseVoice {
                model: dir.join("model.int8.onnx"),
                tokens: dir.join("tokens.txt"),
            },
            "qwen" => AsrModel::Qwen {
                conv_frontend: dir.join("conv_frontend.onnx"),
                encoder: dir.join("encoder.int8.onnx"),
                decoder: dir.join("decoder.int8.onnx"),
                tokenizer: dir.join("tokenizer"),
            },
            "firered" => AsrModel::FireRed {
                model: dir.join("model.int8.onnx"),
                tokens: dir.join("tokens.txt"),
            },
            _ => unreachable!(),
        };
        Ok(Self {
            exe,
            engine: engine.to_string(),
            model,
            threads: 4,
        })
    }

    /// 构造 sherpa-onnx-offline 参数；单独暴露便于回归测试。
    pub fn command_args(&self, wav: &Path) -> Vec<String> {
        let mut args = Vec::new();
        match &self.model {
            AsrModel::SenseVoice { model, tokens } => {
                args.push(format!("--sense-voice-model={}", model.display()));
                args.push(format!("--tokens={}", tokens.display()));
                args.push("--sense-voice-language=zh".into());
                args.push("--sense-voice-use-itn=0".into());
            }
            AsrModel::Qwen {
                conv_frontend,
                encoder,
                decoder,
                tokenizer,
            } => {
                args.push(format!(
                    "--qwen3-asr-conv-frontend={}",
                    conv_frontend.display()
                ));
                args.push(format!("--qwen3-asr-encoder={}", encoder.display()));
                args.push(format!("--qwen3-asr-decoder={}", decoder.display()));
                args.push(format!("--qwen3-asr-tokenizer={}", tokenizer.display()));
                args.push("--qwen3-asr-max-new-tokens=512".into());
            }
            AsrModel::FireRed { model, tokens } => {
                args.push(format!("--fire-red-asr-ctc={}", model.display()));
                args.push(format!("--tokens={}", tokens.display()));
            }
        }
        args.push(format!("--num-threads={}", self.threads));
        args.push(wav.display().to_string());
        args
    }

    /// 识别 16k 单声道 wav，返回文本 + tokens + 时间戳。
    /// tokens/timestamps 用于本地按停顿自动标点；缺失时后处理会自动退化为文本规则。
    pub fn recognize_full(&self, wav: &Path) -> anyhow::Result<Recognition> {
        let mut cmd = Command::new(&self.exe);
        cmd.creation_flags(CREATE_NO_WINDOW)
            .args(self.command_args(wav));
        let (status, stdout, stderr, ms) = run_child_with_timeout(cmd, ASR_TIMEOUT)?;
        let stdout = String::from_utf8_lossy(&stdout);
        // 取最后一个以 { 开头的行作为 JSON 结果
        let line = stdout
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with('{'))
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "{} 识别无输出（exit={:?}）: {}",
                    self.engine,
                    status.code(),
                    String::from_utf8_lossy(&stderr)
                        .chars()
                        .take(300)
                        .collect::<String>()
                )
            })?;
        let mut rec = parse_result_line(line)?;
        rec.ms = ms;
        Ok(rec)
    }

    /// 兼容旧调用：只取文本和耗时。
    pub fn recognize(&self, wav: &Path) -> anyhow::Result<(String, u64)> {
        let r = self.recognize_full(wav)?;
        Ok((r.text, r.ms))
    }
}

/// 运行外部识别子进程并强制超时。
/// stdout/stderr 落到临时文件，避免管道未读导致子进程写满阻塞。
fn run_child_with_timeout(
    mut cmd: Command,
    timeout: Duration,
) -> anyhow::Result<(ExitStatus, Vec<u8>, Vec<u8>, u64)> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let base = format!("minivoco-asr-{}-{stamp}", std::process::id());
    let out_path = std::env::temp_dir().join(format!("{base}.stdout"));
    let err_path = std::env::temp_dir().join(format!("{base}.stderr"));
    let out_file = File::create(&out_path)
        .map_err(|e| anyhow::anyhow!("创建 ASR stdout 临时文件失败：{e}"))?;
    let err_file = File::create(&err_path)
        .map_err(|e| anyhow::anyhow!("创建 ASR stderr 临时文件失败：{e}"))?;
    cmd.stdout(Stdio::from(out_file))
        .stderr(Stdio::from(err_file));
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let _ = std::fs::remove_file(&out_path);
            let _ = std::fs::remove_file(&err_path);
            return Err(anyhow::anyhow!("启动识别子进程失败：{e}"));
        }
    };
    let start = Instant::now();
    let status = loop {
        if let Some(st) = child.try_wait()? {
            break st;
        }
        if start.elapsed() >= timeout {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(&out_path);
            let _ = std::fs::remove_file(&err_path);
            anyhow::bail!("识别超时（{}秒）· 已停止，未上屏", timeout.as_secs());
        }
        std::thread::sleep(ASR_POLL_INTERVAL);
    };
    let elapsed = start.elapsed().as_millis() as u64;
    let stdout = std::fs::read(&out_path).unwrap_or_default();
    let stderr = std::fs::read(&err_path).unwrap_or_default();
    let _ = std::fs::remove_file(&out_path);
    let _ = std::fs::remove_file(&err_path);
    Ok((status, stdout, stderr, elapsed))
}

#[derive(Clone, Debug, Default)]
pub struct Recognition {
    pub text: String,
    pub tokens: Vec<String>,
    pub ts: Vec<f32>,
    pub ms: u64,
}

pub struct Part {
    pub rec: Recognition,
    pub offset_ms: u64,
}

/// 把同一句的多个块按顺序拼成一次 Recognition；时间戳按块起点偏移。
/// 任一块缺少 tokens/ts 或长度不一致时，整句放弃时间戳，让 textnorm 走文本标点降级。
pub fn stitch(parts: &[Part]) -> Recognition {
    let mut out = Recognition::default();
    let mut keep_ts = true;
    for part in parts {
        if !out.text.is_empty() {
            let prev = out.text.chars().last();
            let next = part.rec.text.chars().next();
            if let (Some(a), Some(b)) = (prev, next) {
                if a.is_ascii_alphanumeric() && b.is_ascii_alphanumeric() {
                    out.text.push(' ');
                }
            }
        }
        out.text.push_str(part.rec.text.trim());
        out.ms = out.ms.saturating_add(part.rec.ms);
        if part.rec.tokens.len() != part.rec.ts.len() {
            keep_ts = false;
        }
        let offset = part.offset_ms as f32 / 1000.0;
        out.tokens.extend(part.rec.tokens.iter().cloned());
        out.ts.extend(part.rec.ts.iter().map(|t| t + offset));
    }
    if !keep_ts {
        out.tokens.clear();
        out.ts.clear();
    }
    out
}

impl Asr {
    /// 无预览文本时对超长音频串行分块识别；块在停顿处切，结果按时间偏移拼接。
    pub fn recognize_segmented(
        &self,
        samples16: &[f32],
        temp_dir: &Path,
        caps: Caps,
    ) -> anyhow::Result<Recognition> {
        if caps.max_ms == 0 || samples16.len() <= caps.max_ms as usize * 16 {
            return Ok(Recognition::default());
        }
        std::fs::create_dir_all(temp_dir)?;
        let rate = 16000u32;
        let mut parts = Vec::new();
        let mut from = 0usize;
        let mut idx = 0usize;
        while from < samples16.len() {
            let remaining = samples16.len() - from;
            if remaining <= caps.max_ms as usize * 16 {
                let path = temp_dir.join(format!("seg-{}-{idx}.wav", std::process::id()));
                write_wav(&path, &samples16[from..], rate)?;
                if let Ok(rec) = self.recognize_full(&path) {
                    if !rec.text.trim().is_empty() && !degenerate(&rec.text) {
                        parts.push(Part {
                            rec,
                            offset_ms: from as u64 * 1000 / rate as u64,
                        });
                    }
                }
                let _ = std::fs::remove_file(&path);
                break;
            }
            let cut = crate::vad::find_cut(samples16, rate, from, caps.target_ms, caps.max_ms, 300)
                .unwrap_or(crate::vad::Cut {
                    at: samples16.len(),
                    forced: true,
                });
            let at = cut.at.min(samples16.len());
            if at <= from {
                break;
            }
            let path = temp_dir.join(format!("seg-{}-{idx}.wav", std::process::id()));
            write_wav(&path, &samples16[from..at], rate)?;
            if let Ok(rec) = self.recognize_full(&path) {
                if !rec.text.trim().is_empty() && !degenerate(&rec.text) {
                    parts.push(Part {
                        rec,
                        offset_ms: from as u64 * 1000 / rate as u64,
                    });
                }
            }
            let _ = std::fs::remove_file(&path);
            from = at;
            idx += 1;
        }
        let out = stitch(&parts);
        if out.text.trim().is_empty() {
            anyhow::bail!("分段识别无有效结果");
        }
        Ok(out)
    }
}

/// 模型在超长/异常音频上可能只吐语言标签；这类文本不能进入上屏链路。
pub fn degenerate(text: &str) -> bool {
    let t = text
        .trim()
        .trim_end_matches(|c| c == '.' || c == '。' || c == ':' || c == '：')
        .trim()
        .to_ascii_lowercase();
    t == "language" || t == "lang" || t == "languages"
}

/// Qwen 长音频的退化判定：只有 language、输出过短，或明显短于预览。
pub fn long_audio_degenerate(engine: &str, audio_ms: u64, raw: &str, preview_chars: usize) -> bool {
    if engine != "qwen" || audio_ms < 28_000 {
        return false;
    }
    if degenerate(raw) {
        return true;
    }
    let chars = raw.trim().chars().filter(|c| !c.is_whitespace()).count();
    chars < 12 || (preview_chars >= 20 && chars * 4 < preview_chars * 3)
}

/// 解析 sherpa-onnx 最后一行 JSON；tokens/timestamps 缺失时返回空数组。
pub fn parse_result_line(line: &str) -> anyhow::Result<Recognition> {
    let v: serde_json::Value = serde_json::from_str(line)?;
    let text = v
        .get("text")
        .and_then(|t| t.as_str())
        .unwrap_or("")
        .to_string();
    let mut tokens: Vec<String> = v
        .get("tokens")
        .and_then(|t| t.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let mut ts: Vec<f32> = v
        .get("timestamps")
        .and_then(|t| t.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_f64().map(|f| f as f32))
                .collect()
        })
        .unwrap_or_default();
    let n = tokens.len().min(ts.len());
    tokens.truncate(n);
    ts.truncate(n);
    Ok(Recognition {
        text,
        tokens,
        ts,
        ms: 0,
    })
}

/// 模型目录实际状态（给前端显示，不猜）
pub struct ModelCheck {
    pub dir: String,
    pub has_model: bool,
    pub has_tokens: bool,
}

pub fn check(engine: &str, model_dir: &Path) -> ModelCheck {
    if let Some(d) = download::find_model(engine, model_dir) {
        return ModelCheck {
            dir: d.display().to_string(),
            has_model: true,
            has_tokens: true,
        };
    }
    ModelCheck {
        dir: model_dir.display().to_string(),
        has_model: false,
        has_tokens: false,
    }
}

/// 写 16k 单声道 16bit PCM wav
pub fn write_wav(path: &Path, samples: &[f32], rate: u32) -> anyhow::Result<()> {
    let n = samples.len() as u32;
    let data_size = n * 2;
    let mut buf: Vec<u8> = Vec::with_capacity(44 + data_size as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36 + data_size).to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
    buf.extend_from_slice(&1u16.to_le_bytes()); // mono
    buf.extend_from_slice(&rate.to_le_bytes());
    buf.extend_from_slice(&(rate * 2).to_le_bytes());
    buf.extend_from_slice(&2u16.to_le_bytes());
    buf.extend_from_slice(&16u16.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_size.to_le_bytes());
    for s in samples {
        let v = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
        buf.extend_from_slice(&v.to_le_bytes());
    }
    std::fs::write(path, buf)?;
    Ok(())
}

/// 线性重采样到 16k
pub fn resample_to_16k(src: &[f32], src_rate: u32) -> Vec<f32> {
    if src_rate == 16000 {
        return src.to_vec();
    }
    let ratio = src_rate as f64 / 16000.0;
    let out_len = (src.len() as f64 / ratio) as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let pos = i as f64 * ratio;
        let i0 = pos.floor() as usize;
        let i1 = (i0 + 1).min(src.len() - 1);
        let f = (pos - i0 as f64) as f32;
        out.push(src[i0] * (1.0 - f) + src[i1] * f);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let n = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let p = std::env::temp_dir().join(format!("minivoco-asr-{tag}-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    fn write_model_dir(root: &Path, name: &str, files: &[&str]) -> PathBuf {
        let d = root.join(name);
        for f in files {
            let p = d.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b"x").unwrap();
        }
        d
    }

    fn runtime(root: &Path) {
        let rt = root.join("runtime");
        std::fs::create_dir_all(&rt).unwrap();
        std::fs::write(rt.join("sherpa-onnx-offline.exe"), b"x").unwrap();
    }

    #[test]
    fn check_accepts_model_dir_itself() {
        let root = tmp("direct");
        let d = write_model_dir(
            &root,
            "sherpa-onnx-sense-voice-direct",
            &["model.int8.onnx", "tokens.txt"],
        );
        let c = check("sensevoice", &d);
        assert!(c.has_model && c.has_tokens, "{}", c.dir);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn check_finds_nested_model_dir() {
        let root = tmp("nested");
        let _ = write_model_dir(
            &root,
            "sherpa-onnx-sense-voice",
            &["model.int8.onnx", "tokens.txt"],
        );
        let c = check("sensevoice", &root);
        assert!(c.has_model && c.has_tokens, "{}", c.dir);
        assert!(c.dir.contains("sherpa-onnx-sense-voice"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn check_reports_missing() {
        let root = tmp("missing");
        let c = check("sensevoice", &root);
        assert!(!c.has_model && !c.has_tokens);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn check_qwen_requires_tokenizer_files() {
        let root = tmp("qwen");
        let d = write_model_dir(
            &root,
            "sherpa-onnx-qwen3-asr-test",
            &[
                "conv_frontend.onnx",
                "encoder.int8.onnx",
                "decoder.int8.onnx",
                "tokenizer/tokenizer_config.json",
                "tokenizer/vocab.json",
                "tokenizer/merges.txt",
            ],
        );
        let c = check("qwen", &d);
        assert!(c.has_model && c.has_tokens, "{}", c.dir);
        assert!(!check("sensevoice", &d).has_model);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn qwen_command_args_use_official_flags() {
        let root = tmp("qwen-args");
        runtime(&root);
        let models = root.join("models");
        let d = write_model_dir(
            &models,
            "sherpa-onnx-qwen3-asr-0.6B-int8-2026-03-25",
            &[
                "conv_frontend.onnx",
                "encoder.int8.onnx",
                "decoder.int8.onnx",
                "tokenizer/tokenizer_config.json",
                "tokenizer/vocab.json",
                "tokenizer/merges.txt",
            ],
        );
        let asr = Asr::locate(&root, &models, "qwen").unwrap();
        let args = asr.command_args(Path::new("x.wav"));
        let s = args.join("\n");
        assert!(s.contains("--qwen3-asr-conv-frontend="), "{s}");
        assert!(s.contains("--qwen3-asr-encoder="), "{s}");
        assert!(s.contains("--qwen3-asr-decoder="), "{s}");
        assert!(s.contains("--qwen3-asr-tokenizer="), "{s}");
        assert!(s.ends_with("x.wav"), "{s}");
        assert_eq!(asr.engine, "qwen");
        assert!(d.exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn firered_does_not_use_sensevoice_dir() {
        let root = tmp("fire-distinct");
        let sense = write_model_dir(
            &root,
            "sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2025-09-09",
            &["model.int8.onnx", "tokens.txt"],
        );
        assert!(!check("firered", &sense).has_model);
        let _ = write_model_dir(
            &root,
            "sherpa-onnx-fire-red-asr2-ctc-zh_en-int8-2026-02-25",
            &["model.int8.onnx", "tokens.txt"],
        );
        let c = check("firered", &root);
        assert!(c.has_model && c.dir.contains("fire-red"), "{}", c.dir);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn firered_command_args_use_ctc_flags() {
        let root = tmp("fire-args");
        runtime(&root);
        let models = root.join("models");
        let _ = write_model_dir(
            &models,
            "sherpa-onnx-fire-red-asr2-ctc-zh_en-int8-2026-02-25",
            &["model.int8.onnx", "tokens.txt"],
        );
        let asr = Asr::locate(&root, &models, "firered").unwrap();
        let args = asr.command_args(Path::new("x.wav"));
        let s = args.join("\n");
        assert!(s.contains("--fire-red-asr-ctc="), "{s}");
        assert!(s.contains("--tokens="), "{s}");
        assert!(s.ends_with("x.wav"), "{s}");
        assert_eq!(asr.engine, "firered");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn sensevoice_uses_itn_zero() {
        let root = tmp("sense-args");
        runtime(&root);
        let models = root.join("models");
        let _ = write_model_dir(
            &models,
            "sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2025-09-09",
            &["model.int8.onnx", "tokens.txt"],
        );
        let asr = Asr::locate(&root, &models, "sensevoice").unwrap();
        let args = asr.command_args(Path::new("x.wav"));
        let s = args.join(
            "
",
        );
        assert!(s.contains("--sense-voice-use-itn=0"), "{s}");
        assert!(!s.contains("--sense-voice-use-itn=1"), "{s}");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn parse_result_keeps_tokens_and_timestamps() {
        let line = r#"{"text":"开放时间早上九点","tokens":["开","放","时","间","早","上","九","点"],"timestamps":[0.1,0.2,0.3,0.4,0.5,0.6,0.7,0.8]}"#;
        let r = parse_result_line(line).unwrap();
        assert_eq!(r.text, "开放时间早上九点");
        assert_eq!(r.tokens.len(), 8);
        assert_eq!(r.ts.len(), 8);
        assert!((r.ts[7] - 0.8).abs() < 1e-6);
    }

    #[test]
    fn parse_result_tolerates_missing_arrays() {
        let r = parse_result_line(r#"{"text":"你好"}"#).unwrap();
        assert_eq!(r.text, "你好");
        assert!(r.tokens.is_empty());
        assert!(r.ts.is_empty());
    }

    #[test]
    fn child_timeout_kills_slow_process() {
        let mut cmd = Command::new("cmd.exe");
        cmd.creation_flags(CREATE_NO_WINDOW)
            .args(["/C", "ping", "-n", "10", "127.0.0.1"]);
        let t0 = Instant::now();
        let err = run_child_with_timeout(cmd, Duration::from_millis(200)).unwrap_err();
        assert!(t0.elapsed() < Duration::from_secs(5));
        assert!(err.to_string().contains("识别超时"), "{err}");
    }

    #[test]
    fn child_timeout_returns_normal_output() {
        let mut cmd = Command::new("cmd.exe");
        cmd.creation_flags(CREATE_NO_WINDOW)
            .args(["/C", "echo", "hello"]);
        let (st, out, _err, _ms) = run_child_with_timeout(cmd, Duration::from_secs(5)).unwrap();
        assert!(st.success());
        assert!(String::from_utf8_lossy(&out).contains("hello"));
    }

    #[test]
    fn caps_match_model_specs() {
        assert_eq!(
            caps("qwen"),
            Caps {
                target_ms: 15_000,
                max_ms: 20_000
            }
        );
        assert_eq!(caps("sensevoice").max_ms, 48_000);
        assert_eq!(caps("firered").max_ms, 48_000);
        assert_eq!(caps("preview").max_ms, 0);
        assert_eq!(caps("unknown").max_ms, 0);
    }

    #[test]
    fn stitch_offsets_timestamps_and_joins_text() {
        let a = Part {
            rec: Recognition {
                text: "你好".into(),
                tokens: vec!["你".into(), "好".into()],
                ts: vec![0.1, 0.3],
                ms: 500,
            },
            offset_ms: 0,
        };
        let b = Part {
            rec: Recognition {
                text: "世界".into(),
                tokens: vec!["世".into(), "界".into()],
                ts: vec![0.2, 0.4],
                ms: 700,
            },
            offset_ms: 1000,
        };
        let r = stitch(&[a, b]);
        assert_eq!(r.text, "你好世界");
        assert_eq!(r.ms, 1200);
        assert_eq!(r.ts.len(), 4);
        assert!((r.ts[2] - 1.2).abs() < 1e-6);
        assert!((r.ts[3] - 1.4).abs() < 1e-6);
    }

    #[test]
    fn stitch_adds_space_between_english_words_and_drops_bad_ts() {
        let a = Part {
            rec: Recognition {
                text: "hello".into(),
                tokens: vec!["hello".into()],
                ts: vec![0.1],
                ms: 100,
            },
            offset_ms: 0,
        };
        let b = Part {
            rec: Recognition {
                text: "world".into(),
                tokens: vec!["world".into()],
                ts: vec![],
                ms: 100,
            },
            offset_ms: 200,
        };
        let r = stitch(&[a, b]);
        assert_eq!(r.text, "hello world");
        assert!(r.tokens.is_empty());
        assert!(r.ts.is_empty());
    }

    #[test]
    fn language_token_is_degenerate() {
        assert!(degenerate("Language."));
        assert!(degenerate("language"));
        assert!(degenerate("Language:"));
        assert!(!degenerate("语言"));
        assert!(!degenerate("你好，Language 是什么"));
    }

    #[test]
    fn qwen_long_audio_guards_degenerate_and_short_output() {
        assert!(long_audio_degenerate("qwen", 59_710, "Language.", 170));
        assert!(long_audio_degenerate(
            "qwen",
            38_760,
            "这是一段被严重截断的结果",
            167
        ));
        assert!(!long_audio_degenerate(
            "qwen",
            20_000,
            "正常长度的识别结果",
            20
        ));
        assert!(!long_audio_degenerate(
            "sensevoice",
            59_710,
            "Language.",
            170
        ));
    }
}
