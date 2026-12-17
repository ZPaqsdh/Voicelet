use std::fs;
use std::path::Path;
use std::time::Instant;

use voicelet_gpu::engine::Engine;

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

fn max_diff(a: &[f32], b: &[f32]) -> (f32, f32, f32) {
    assert_eq!(a.len(), b.len(), "len {} vs {}", a.len(), b.len());
    let mut d = 0f32;
    let mut rel = 0f32;
    let mut sum = 0f64;
    for (x, y) in a.iter().zip(b.iter()) {
        let e = (x - y).abs();
        d = d.max(e);
        rel = rel.max(e / y.abs().max(1e-6));
        sum += (*x as f64 - *y as f64).powi(2);
    }
    let rmse = (sum / a.len() as f64).sqrt() as f32;
    (d, rel, rmse)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let name = args.get(1).map(|s| s.as_str()).unwrap_or("zh1s");
    let stages = args.get(2).map(|s| s.as_str()).unwrap_or("all");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let model_dir = root.join("models/sherpa-onnx-qwen3-asr-0.6B-int8-2026-03-25");
    let golden = root.join("_tmp/qwen3-golden");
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

    let mut eng = Engine::load(&model_dir).expect("engine load");
    println!("adapter: {}", eng.adapter_info());
    println!("load_ms: {:.1}", eng.load_elapsed_ms);
    let samples = read_wav16(&wav);
    let frames = meta["frames"].as_u64().unwrap() as usize;
    let t_conv = meta["conv_tokens"].as_u64().unwrap() as usize;
    let valid = meta["valid_frames"].as_u64().unwrap() as usize;
    let alen = meta["audio_len"].as_u64().unwrap() as usize;

    if stages == "all" || stages == "conv" {
        let feats = eng.debug_features(&samples);
        let gf = read_f32(&golden.join(format!("{name}.feats.bin")));
        let (d, rel, rmse) = max_diff(&feats, &gf);
        println!(
            "feats frames={} len={} diff max={:.3e} rel={:.3e} rmse={:.3e}",
            frames,
            feats.len() / 128,
            d,
            rel,
            rmse
        );
        let t0 = Instant::now();
        let conv = eng.debug_conv(&feats, frames).expect("debug_conv");
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        let t0b = Instant::now();
        let conv_again = eng.debug_conv(&feats, frames).expect("debug_conv2");
        let ms2 = t0b.elapsed().as_secs_f64() * 1000.0;
        println!(
            "conv second run time={:.1}ms same={}",
            ms2,
            conv == conv_again
        );
        let gc = read_f32(&golden.join(format!("{name}.conv.bin")));
        let (d2, rel2, rmse2) = max_diff(&conv, &gc);
        println!(
            "conv len={} gold_len={} max={:.3e} rel={:.3e} rmse={:.3e} time={:.1}ms",
            conv.len(),
            gc.len(),
            d2,
            rel2,
            rmse2,
            ms
        );
        println!(
            "  conv sample[0..4] mine={:?} gold={:?}",
            &conv[..4],
            &gc[..4]
        );
        if stages == "conv" {
            return;
        }
    }

    if stages == "all" || stages == "encoder" {
        // Feed golden conv output to isolate encoder correctness.
        let gc = read_f32(&golden.join(format!("{name}.conv.bin")));
        let t0 = Instant::now();
        let (feat, a) = eng
            .debug_encoder_from_conv(&gc, t_conv, valid)
            .expect("debug_encoder");
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        println!(
            "encoder valid={} trimmed_a={} (golden a={}) time={:.1}ms",
            valid, a, alen, ms
        );
        let ga = read_f32(&golden.join(format!("{name}.audio.bin")));
        let n = a.min(alen) * 1024;
        let (d, rel, rmse) = max_diff(&feat[..n], &ga[..n]);
        println!(
            "  audio feat[n={}] max={:.3e} rel={:.3e} rmse={:.3e}",
            n, d, rel, rmse
        );
        println!("  mine sample={:?} gold sample={:?}", &feat[..4], &ga[..4]);
        if stages == "encoder" {
            return;
        }
    }

    if stages == "all" || stages == "decoder" {
        let ga = read_f32(&golden.join(format!("{name}.audio.bin")));
        let prompt: Vec<u32> = meta["prompt_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap() as u32)
            .collect();
        let t0 = Instant::now();
        let logits = eng
            .debug_prefill(&prompt, &ga, alen)
            .expect("debug_prefill");
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        let gl = read_f32(&golden.join(format!("{name}.logits0.bin")));
        let (d, rel, rmse) = max_diff(&logits, &gl);
        let mut top = logits.iter().enumerate().collect::<Vec<_>>();
        top.sort_by(|a, b| b.1.partial_cmp(a.1).unwrap());
        let mut gtop = gl.iter().enumerate().collect::<Vec<_>>();
        gtop.sort_by(|a, b| b.1.partial_cmp(a.1).unwrap());
        println!(
            "prefill logits len={} max={:.3e} rel={:.3e} rmse={:.3e} time={:.1}ms",
            logits.len(),
            d,
            rel,
            rmse,
            ms
        );
        println!("  top mine={:?} gold={:?}", &top[..5], &gtop[..5]);
        if stages == "decoder" {
            return;
        }
    }

    if stages == "decdebug" {
        let ga = read_f32(&golden.join(format!("{name}.audio.bin")));
        let prompt: Vec<u32> = meta["prompt_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap() as u32)
            .collect();
        let check = |label: &str, mine: &[f32], file: &str| {
            let g = read_f32(&golden.join(format!("{name}.dec.{file}.bin")));
            let (d, _rel, rmse) = max_diff(mine, &g);
            let grms =
                (g.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / g.len() as f64).sqrt() as f32;
            println!("{label}: max={d:.3e} rmse={rmse:.3e} gold_rms={grms:.3e} rel_rmse={:.3e} mine[0]={:?} gold[0]={:?}", rmse / grms.max(1e-9), &mine[mine.len()-1024..mine.len()-1020], &g[g.len()-1024..g.len()-1020]);
        };
        let x0 = eng
            .debug_prefill_until(&prompt, &ga, alen, 0)
            .expect("embed");
        check("embed", &x0, "_Where_1");
        let a0 = eng
            .debug_prefill_layer0_attn(&prompt, &ga, alen)
            .expect("attn0");
        check("layer0-attn-res", &a0, "_Add_5");
        let l1 = eng.debug_prefill_until(&prompt, &ga, alen, 1).expect("l1");
        check("layer0-res-full", &l1, "_Add_6");
        let l2 = eng.debug_prefill_until(&prompt, &ga, alen, 2).expect("l2");
        check("layer1-res-full", &l2, "_Add_13");
        let a1 = eng
            .debug_prefill_attn_res(&prompt, &ga, alen, 1)
            .expect("attn1");
        check("layer1-attn-res", &a1, "_Add_12");
        let l28 = eng
            .debug_prefill_until(&prompt, &ga, alen, 28)
            .expect("l28");
        check("layer27-res-full", &l28, "_Add_195");

        let st = eng
            .debug_layer_state(&prompt, &ga, alen, 2)
            .expect("layer1 state");
        let l1 = golden.clone();
        let chk = |label: &str, mine: &[f32], file: &str| {
            let fnm = l1.join(format!("{name}.l1.{file}.bin"));
            if !fnm.exists() {
                println!("{label}: missing {}", fnm.display());
                return;
            }
            let g = read_f32(&fnm);
            let n = mine.len().min(g.len());
            let (d, _, rmse) = max_diff(&mine[..n], &g[..n]);
            let grms =
                (g[..n].iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / n as f64).sqrt() as f32;
            println!(
                "{label}: max={d:.3e} rmse={rmse:.3e} rel={:.3e} len={n}/{}",
                rmse / grms.max(1e-9),
                g.len()
            );
        };
        // qkv split check: ORT q/k/v outputs are [1,S,2048]/[1,S,1024]
        let gq = read_f32(&l1.join(format!("{name}.l1._q_proj_1_MatMul.bin")));
        let gk = read_f32(&l1.join(format!("{name}.l1._k_proj_1_MatMul.bin")));
        let gv = read_f32(&l1.join(format!("{name}.l1._v_proj_1_MatMul.bin")));
        let srow = prompt.len();
        let mut gqkv = Vec::with_capacity(srow * 4096);
        for i in 0..srow {
            gqkv.extend_from_slice(&gq[i * 2048..(i + 1) * 2048]);
            gqkv.extend_from_slice(&gk[i * 1024..(i + 1) * 1024]);
            gqkv.extend_from_slice(&gv[i * 1024..(i + 1) * 1024]);
        }
        let (d, _, rmse) = max_diff(&st.dec_qkv, &gqkv);
        println!("layer1 qkv: max={d:.3e} rmse={rmse:.3e}");
        chk(
            "layer1 postln h",
            &st.dec_h,
            "_post_attention_layernorm_1_Mul_1",
        );
        let gq2 = fs::read(l1.join(format!(
            "{name}.l1._post_attention_layernorm_1_Mul_1_quantized.bin"
        )))
        .unwrap();
        let neq = st
            .q_bytes
            .iter()
            .zip(gq2.iter())
            .filter(|(a, b)| a != b)
            .count();
        let (qm_sc, qm_zp) = (st.qmeta[16], st.qmeta[17]);
        println!("layer1 postln quant: scale mine={qm_sc:.9} gold=0.19952473 zp mine={qm_zp} gold=160 differing_bytes={neq}/{}", st.q_bytes.len());
        chk("layer1 attn_raw", &st.dec_attn, "_Reshape_17");
        let gaq = fs::read(l1.join(format!("{name}.l1._Reshape_17_quantized.bin"))).unwrap();
        let neq2 = st
            .attn_q_bytes
            .iter()
            .zip(gaq.iter())
            .filter(|(a, b)| a != b)
            .count();
        println!("layer1 attn quant: scale mine={:.9} gold=0.004972623 zp mine={} gold=128 differing_bytes={neq2}/{}", st.qmeta[8], st.qmeta[9], st.attn_q_bytes.len());
        // gate/up concat: ORT gate/up outputs [1,S,3072]
        let gg = read_f32(&l1.join(format!("{name}.l1._gate_proj_1_MatMul.bin")));
        let gu = read_f32(&l1.join(format!("{name}.l1._up_proj_1_MatMul.bin")));
        let mut ggu = Vec::with_capacity(srow * 6144);
        for i in 0..srow {
            ggu.extend_from_slice(&gg[i * 3072..(i + 1) * 3072]);
            ggu.extend_from_slice(&gu[i * 3072..(i + 1) * 3072]);
        }
        let (d, _, rmse) = max_diff(&st.dec_gate_up, &ggu);
        println!("layer1 gate_up: max={d:.3e} rmse={rmse:.3e}");

        // quant semantics spot check from the ORT probe: [-1,0,1,0] -> scale 2/255, zp 127, bytes [0,127,254,127]
        let (sc, zp, qb) = eng
            .debug_quant(&[-1.0, 0.0, 1.0, 0.0], 1, 4)
            .expect("quant");
        println!("quant probe: scale={sc:.9} zp={zp} bytes={qb:?}");
        return;
    }

    if stages == "hold" {
        let tr = eng.transcribe(&samples).expect("warm transcribe");
        println!("HOLD pid={} ready text={:?}", std::process::id(), tr.text);
        let mut line = String::new();
        let _ = std::io::stdin().read_line(&mut line);
        return;
    }

    if stages == "bench" {
        let golden_text = meta["text"].as_str().unwrap_or("");
        let cpu_text = meta["cpu_text"].as_str().unwrap_or("");
        let cold = eng.transcribe(&samples).expect("cold transcribe");
        let mut runs = Vec::new();
        for _ in 0..11 {
            let tr = eng.transcribe(&samples).expect("warm transcribe");
            assert_eq!(tr.text, cold.text, "warm text drift");
            runs.push(tr);
        }
        runs.sort_by(|a, b| a.total_ms.partial_cmp(&b.total_ms).unwrap());
        let med = &runs[runs.len() / 2];
        let p90 = &runs[(runs.len() * 9 + 9) / 10 - 1];
        println!(
            "bench {name}: cold={:.1}ms warm n={} min={:.1} p50={:.1} p90={:.1} max={:.1} text={:?} golden={:?} cpu={:?}",
            cold.total_ms, runs.len(), runs[0].total_ms, med.total_ms, p90.total_ms, runs.last().unwrap().total_ms, cold.text, golden_text, cpu_text
        );
        println!(
            "  p50 breakdown: mel={:.1} conv={:.1} enc={:.1} prefill={:.1} decode={:.1}",
            med.mel_ms, med.conv_ms, med.encoder_ms, med.prefill_ms, med.decode_ms
        );
        return;
    }

    if stages == "all" || stages == "e2e" {
        let tr = eng.transcribe(&samples).expect("transcribe");
        println!("E2E total={:.1}ms mel={:.1} conv={:.1} enc={:.1} prefill={:.1} decode={:.1} audio_tokens={} prompt={}",
            tr.total_ms, tr.mel_ms, tr.conv_ms, tr.encoder_ms, tr.prefill_ms, tr.decode_ms, tr.audio_tokens, tr.prompt_tokens);
        println!(
            "  text={:?} ids={:?} tokens={:?}",
            tr.text, tr.token_ids, tr.tokens
        );
        println!(
            "  cpu_text={:?} golden_text={:?}",
            meta["cpu_text"].as_str().unwrap_or(""),
            meta["text"].as_str().unwrap_or("")
        );
        let mut times = vec![];
        for i in 0..3 {
            let tr = eng.transcribe(&samples).expect("warm transcribe");
            println!("WARM{} total={:.1} mel={:.1} conv={:.1} enc={:.1} prefill={:.1} decode={:.1} text={:?}", i, tr.total_ms, tr.mel_ms, tr.conv_ms, tr.encoder_ms, tr.prefill_ms, tr.decode_ms, tr.text);
            times.push(tr.total_ms);
        }
    }
}
