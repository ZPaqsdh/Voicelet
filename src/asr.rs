use std::path::{Path, PathBuf};

use crate::download;
use crate::offline_worker::OfflineAsr;

pub struct Asr {
    pub engine: String,
    root: PathBuf,
    model_dir: PathBuf,
    pub threads: i32,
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
    /// 按引擎定位模型；模型目录取 config.model_dir 下满足该引擎必需文件的子目录。
    pub fn locate(root: &Path, model_dir: &Path, engine: &str) -> anyhow::Result<Self> {
        let spec =
            download::spec(engine).ok_or_else(|| anyhow::anyhow!("未知识别引擎：{engine}"))?;
        if download::find_model(engine, model_dir).is_none() {
            anyhow::bail!(
                "未找到 {} 模型（缺少 {}）：{}",
                spec.name,
                spec.required.join("、"),
                model_dir.display()
            );
        }
        Ok(Self {
            engine: engine.to_string(),
            root: root.to_path_buf(),
            model_dir: model_dir.to_path_buf(),
            threads: 4,
        })
    }

    fn recognize_with(
        &self,
        recognizer: &OfflineAsr,
        samples16: &[f32],
    ) -> anyhow::Result<Recognition> {
        let out = recognizer.recognize(samples16, 16000, &self.engine)?;
        Ok(Recognition {
            text: out.text,
            tokens: out.tokens,
            ts: out.timestamps,
            ms: out.ms,
        })
    }

    /// 识别 16k 单声道内存采样，返回文本 + tokens + 时间戳。
    /// tokens/timestamps 用于本地按停顿自动标点；缺失时后处理会自动退化为文本规则。
    pub fn recognize_samples(&self, samples16: &[f32]) -> anyhow::Result<Recognition> {
        if samples16.is_empty() {
            anyhow::bail!("空音频");
        }
        let recognizer = OfflineAsr::load(&self.root, &self.model_dir, &self.engine, self.threads)?;
        self.recognize_with(&recognizer, samples16)
    }

    /// 无预览文本时对超长音频串行分块识别；块在停顿处切，结果按时间偏移拼接。
    /// 全程内存处理，不写临时 WAV。
    pub fn recognize_segmented_samples(
        &self,
        samples16: &[f32],
        caps: Caps,
    ) -> anyhow::Result<Recognition> {
        if caps.max_ms == 0 || samples16.len() <= caps.max_ms as usize * 16 {
            return Ok(Recognition::default());
        }
        let rate = 16000u32;
        let recognizer = OfflineAsr::load(&self.root, &self.model_dir, &self.engine, self.threads)?;
        let mut parts = Vec::new();
        let mut from = 0usize;
        while from < samples16.len() {
            let remaining = samples16.len() - from;
            let at = if remaining <= caps.max_ms as usize * 16 {
                samples16.len()
            } else {
                crate::vad::find_cut(samples16, rate, from, caps.target_ms, caps.max_ms, 300)
                    .map(|c| c.at)
                    .unwrap_or(samples16.len())
                    .min(samples16.len())
            };
            if at <= from {
                break;
            }
            if let Ok(rec) = self.recognize_with(&recognizer, &samples16[from..at]) {
                if !rec.text.trim().is_empty() && !degenerate(&rec.text) {
                    parts.push(Part {
                        rec,
                        offset_ms: from as u64 * 1000 / rate as u64,
                    });
                }
            }
            if at >= samples16.len() {
                break;
            }
            from = at;
        }
        let out = stitch(&parts);
        if out.text.trim().is_empty() {
            anyhow::bail!("分段识别无有效结果");
        }
        Ok(out)
    }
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

/// 模型在超长/异常音频上可能只吐语言标签；这类文本不能进入上屏链路。
pub fn degenerate(text: &str) -> bool {
    let t = text
        .trim()
        .trim_end_matches(['.', '。', ':', '：'])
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
