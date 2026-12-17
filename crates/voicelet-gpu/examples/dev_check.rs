use std::fs;
use std::path::Path;

use voicelet_gpu::mel::WhisperMel;
use voicelet_gpu::onnx::OnnxFile;
use voicelet_gpu::tokenizer::Tokenizer;

fn read_wav16(path: &Path) -> Vec<f32> {
    let data = fs::read(path).expect("read wav");
    assert_eq!(&data[0..4], b"RIFF");
    // find fmt and data chunks
    let mut pos = 12usize;
    let mut channels = 1usize;
    let mut bits = 16usize;
    let mut rate = 16000usize;
    let mut pcm: &[u8] = &[];
    while pos + 8 <= data.len() {
        let id = &data[pos..pos + 4];
        let sz = u32::from_le_bytes(data[pos + 4..pos + 8].try_into().unwrap()) as usize;
        let body = &data[pos + 8..pos + 8 + sz.min(data.len() - pos - 8)];
        if id == b"fmt " {
            channels = u16::from_le_bytes(body[2..4].try_into().unwrap()) as usize;
            rate = u32::from_le_bytes(body[4..8].try_into().unwrap()) as usize;
            bits = u16::from_le_bytes(body[14..16].try_into().unwrap()) as usize;
        } else if id == b"data" {
            pcm = body;
            break;
        }
        pos += 8 + sz + (sz & 1);
    }
    assert_eq!(channels, 1);
    assert_eq!(rate, 16000);
    assert_eq!(bits, 16);
    pcm.chunks_exact(2)
        .map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0)
        .collect()
}

fn max_abs_diff(a: &[f32], b: &[f32]) -> (f32, f32) {
    let mut d = 0f32;
    let mut rel = 0f32;
    for (x, y) in a.iter().zip(b.iter()) {
        let e = (x - y).abs();
        d = d.max(e);
        rel = rel.max(e / (y.abs().max(1e-6)));
    }
    (d, rel)
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let model_dir = root.join("models/sherpa-onnx-qwen3-asr-0.6B-int8-2026-03-25");
    let golden = root.join("_tmp/qwen3-golden");

    // 1) tokenizer prompt check against python golden
    let mut tok = Tokenizer::load(&model_dir.join("tokenizer")).expect("tokenizer");
    let before = "<|im_start|>system\n<|im_end|>\n<|im_start|>user\n<|audio_start|>";
    let after = "<|audio_end|><|im_end|>\n<|im_start|>assistant\n";
    let before_ids = tok.encode(before).unwrap();
    let after_ids = tok.encode(after).unwrap();
    println!("before ids: {before_ids:?}");
    println!("after ids: {after_ids:?}");
    for name in ["zh1s", "zh2s", "en1s", "last"] {
        let meta: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(golden.join(format!("{name}.json"))).unwrap())
                .unwrap();
        let audio_len = meta["audio_len"].as_u64().unwrap() as usize;
        let prompt: Vec<u32> = meta["prompt_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap() as u32)
            .collect();
        let mut mine = before_ids.clone();
        let pad = tok.token_id("<|audio_pad|>").unwrap();
        mine.extend(std::iter::repeat(pad).take(audio_len));
        mine.extend_from_slice(&after_ids);
        let ok = mine == prompt;
        println!(
            "{name} prompt_len mine={} golden={} match={ok}",
            mine.len(),
            prompt.len()
        );
        if !ok {
            for (i, (a, b)) in mine.iter().zip(prompt.iter()).enumerate() {
                if a != b {
                    println!("  first diff at {i}: mine={a} golden={b}");
                    break;
                }
            }
        }
        let text = meta["text"].as_str().unwrap();
        println!(
            "  decode golden text check: {:?} vs {:?}",
            tok.decode(&prompt).chars().take(40).collect::<String>(),
            text
        );
    }

    // 2) mel features check
    let extractor = WhisperMel::new();
    for name in ["zh1s", "zh2s", "en1s", "last"] {
        let meta: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(golden.join(format!("{name}.json"))).unwrap())
                .unwrap();
        let wav = match meta["wav"].as_str() {
            Some(p) if !p.is_empty() => root.join(p),
            _ => match name {
                "last" => root.join("_tmp/qwen3-golden/fixtures/last.wav"),
                _ => root
                    .join("_tmp/preview-reliability")
                    .join(format!("{name}.wav")),
            },
        };
        let samples = read_wav16(&wav);
        let t0 = std::time::Instant::now();
        let feats = extractor.compute(&samples);
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        let gold_bytes = fs::read(golden.join(format!("{name}.feats.bin"))).unwrap();
        let gold: Vec<f32> = gold_bytes
            .chunks_exact(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect();
        let (d, rel) = max_abs_diff(&feats, &gold);
        println!(
            "mel {name}: frames mine={} gold={} max_abs={d:.3e} rel={rel:.3e} time={ms:.1}ms",
            feats.len() / 128,
            gold.len() / 128
        );
    }

    // 3) onnx parsing check
    let t0 = std::time::Instant::now();
    let conv = OnnxFile::open(&model_dir.join("conv_frontend.onnx")).unwrap();
    let enc = OnnxFile::open(&model_dir.join("encoder.int8.onnx")).unwrap();
    let dec = OnnxFile::open(&model_dir.join("decoder.int8.onnx")).unwrap();
    println!(
        "onnx parse: conv nodes={} tensors={}; enc nodes={} tensors={}; dec nodes={} tensors={} in {:.1}ms",
        conv.nodes.len(), conv.tensors.len(), enc.nodes.len(), enc.tensors.len(), dec.nodes.len(), dec.tensors.len(),
        t0.elapsed().as_secs_f64() * 1000.0
    );
    // find positional embedding constant [1500, 896]
    let mut found = 0;
    for (name, t) in &enc.tensors {
        if t.dims == vec![1500, 896] {
            found += 1;
            let f = enc.open_file().unwrap();
            let mut f = f;
            let vals = voicelet_gpu::onnx::read_f32_tensor(t, &mut f).unwrap();
            println!(
                "pos emb tensor {name} dtype={} len={} first={:?}",
                t.dtype,
                vals.len(),
                &vals[..4]
            );
        }
    }
    println!("pos emb matches: {found}");
}
