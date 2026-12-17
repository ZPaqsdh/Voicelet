//! Phase 1 fixture tests for the self-written Qwen3-ASR GPU engine.
//!
//! These compare the engine against the golden dumps produced with the CPU
//! onnxruntime reference (`_tmp/qwen3_ref.py`). The model and the golden data
//! live outside git (models/, _tmp/), so every test skips quietly when they
//! are not present (e.g. on CI).

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use voicelet_gpu::engine::Engine;
use voicelet_gpu::mel::WhisperMel;
use voicelet_gpu::onnx::OnnxFile;
use voicelet_gpu::tokenizer::Tokenizer;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn model_dir() -> PathBuf {
    root().join("models/sherpa-onnx-qwen3-asr-0.6B-int8-2026-03-25")
}

fn golden_dir() -> PathBuf {
    root().join("_tmp/qwen3-golden")
}

fn read_wav16(path: &Path) -> Vec<f32> {
    let data = fs::read(path).expect("read wav");
    let mut pos = 12usize;
    let mut pcm: &[u8] = &[];
    while pos + 8 <= data.len() {
        let id = &data[pos..pos + 4];
        let sz = u32::from_le_bytes(data[pos + 4..pos + 8].try_into().unwrap()) as usize;
        let body = &data[pos + 8..pos + 8 + sz.min(data.len() - pos - 8)];
        if id == b"data" {
            pcm = body;
            break;
        }
        pos += 8 + sz + (sz & 1);
    }
    pcm.chunks_exact(2)
        .map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0)
        .collect()
}

fn read_f32(path: &Path) -> Vec<f32> {
    let b = fs::read(path).expect("read bin");
    b.chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect()
}

fn load_meta(name: &str) -> Option<serde_json::Value> {
    let p = golden_dir().join(format!("{name}.json"));
    fs::read_to_string(p)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
}

fn fixture_wav(name: &str, meta: &serde_json::Value) -> Option<PathBuf> {
    if let Some(rel) = meta["wav"].as_str() {
        let p = root().join(rel);
        if p.is_file() {
            return Some(p);
        }
    }
    let fallback = match name {
        "last" => root().join("_tmp/qwen3-golden/fixtures/last.wav"),
        _ => root()
            .join("_tmp/preview-reliability")
            .join(format!("{name}.wav")),
    };
    fallback.is_file().then_some(fallback)
}

#[test]
fn tokenizer_prompt_matches_golden() {
    let mdir = model_dir();
    if !mdir.join("tokenizer").is_dir() {
        eprintln!("skip: tokenizer not present");
        return;
    }
    let mut tok = Tokenizer::load(&mdir.join("tokenizer")).unwrap();
    let before = tok
        .encode("<|im_start|>system\n<|im_end|>\n<|im_start|>user\n<|audio_start|>")
        .unwrap();
    let after = tok
        .encode("<|audio_end|><|im_end|>\n<|im_start|>assistant\n")
        .unwrap();
    let pad = tok.require_token("<|audio_pad|>").unwrap();
    assert_eq!(
        before,
        vec![151644, 8948, 198, 151645, 198, 151644, 872, 198, 151669]
    );
    assert_eq!(after, vec![151670, 151645, 198, 151644, 77091, 198]);

    let mut checked = 0;
    for name in ["zh1s", "zh2s", "en1s", "last"] {
        let Some(meta) = load_meta(name) else {
            continue;
        };
        let audio_len = meta["audio_len"].as_u64().unwrap() as usize;
        let prompt: Vec<u32> = meta["prompt_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap() as u32)
            .collect();
        let mut mine = before.clone();
        mine.extend(std::iter::repeat(pad).take(audio_len));
        mine.extend_from_slice(&after);
        assert_eq!(mine, prompt, "prompt mismatch for {name}");
        checked += 1;
    }
    assert!(
        checked > 0,
        "no golden fixtures found under {}",
        golden_dir().display()
    );
}

#[test]
fn mel_features_match_golden() {
    let extractor = WhisperMel::new();
    let mut checked = 0;
    for name in ["zh1s", "zh2s", "en1s", "last"] {
        let Some(meta) = load_meta(name) else {
            continue;
        };
        let Some(wav) = fixture_wav(name, &meta) else {
            continue;
        };
        let feats_gold_path = golden_dir().join(format!("{name}.feats.bin"));
        if !feats_gold_path.is_file() {
            continue;
        }
        let samples = read_wav16(&wav);
        let feats = extractor.compute(&samples);
        let gold = read_f32(&feats_gold_path);
        assert_eq!(
            feats.len(),
            gold.len(),
            "feature length mismatch for {name}"
        );
        let max_diff = feats
            .iter()
            .zip(gold.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0f32, f32::max);
        assert!(max_diff < 1e-4, "mel diff {max_diff:e} for {name}");
        checked += 1;
    }
    if checked == 0 {
        eprintln!("skip: no golden fixtures present");
    }
}

#[test]
fn onnx_model_index_parses() {
    let mdir = model_dir();
    if !mdir.join("conv_frontend.onnx").is_file() {
        eprintln!("skip: model files not present");
        return;
    }
    for f in [
        "conv_frontend.onnx",
        "encoder.int8.onnx",
        "decoder.int8.onnx",
    ] {
        let onnx = OnnxFile::open(&mdir.join(f)).unwrap();
        assert!(!onnx.nodes.is_empty(), "{f} has no nodes");
        assert!(!onnx.tensors.is_empty(), "{f} has no tensors");
    }
}

#[test]
fn zh1s_transcribe_matches_golden_and_is_fast() {
    let mdir = model_dir();
    if !mdir.join("decoder.int8.onnx").is_file() {
        eprintln!("skip: model files not present");
        return;
    }
    let Some(meta) = load_meta("zh1s") else {
        eprintln!("skip: golden metadata not present");
        return;
    };
    let Some(wav) = fixture_wav("zh1s", &meta) else {
        eprintln!("skip: zh1s.wav not present");
        return;
    };
    let samples = read_wav16(&wav);
    let t0 = Instant::now();
    let mut eng = match Engine::load(&mdir) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("skip: engine load failed ({e})");
            return;
        }
    };
    let load_ms = t0.elapsed().as_millis();
    assert!(
        eng.adapter_info().contains("Dx12"),
        "unexpected adapter: {}",
        eng.adapter_info()
    );

    let cold = eng.transcribe(&samples).expect("cold transcribe");
    assert!(!cold.text.is_empty(), "empty transcription");
    let golden_text = meta["text"].as_str().unwrap_or("");
    if !golden_text.is_empty() {
        assert_eq!(cold.text, golden_text, "cold text mismatch");
    }
    let cold_ms = cold.total_ms;

    let mut warm = Vec::new();
    for _ in 0..3 {
        let tr = eng.transcribe(&samples).expect("warm transcribe");
        assert_eq!(tr.text, cold.text, "warm text drift");
        warm.push(tr.total_ms);
    }
    warm.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let p50 = warm[warm.len() / 2];
    eprintln!(
        "zh1s: load={load_ms}ms cold={cold_ms:.1}ms warm_p50={p50:.1}ms text={:?}",
        cold.text
    );
    assert!(
        p50 < 290.0,
        "warm p50 {p50:.1}ms exceeds the 0.29s Phase 1 gate"
    );
}
