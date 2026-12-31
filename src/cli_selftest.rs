//! CLI 自检 / 批处理模式（自 main() 拆出，S1.3；行为不变）。
//! 命中某个模式时执行并返回 Ok(true)，由 main 提前返回。

use std::path::PathBuf;

use crate::{
    app_commands, asr, audio, compute, config, correct, live_asr, long_asr, now_cn, offline_worker,
    read_wav_mono, textnorm, vad, OFFLINE_FINAL_THREADS,
};

pub(crate) fn try_run(
    args: &[String],
    root: &PathBuf,
    program_root: &PathBuf,
) -> anyhow::Result<bool> {
    if let Some(wav) = args
        .iter()
        .find_map(|a| a.strip_prefix("--live-asr-test=").map(PathBuf::from))
    {
        // 只读 spike：不建窗/托盘/钩子，不写配置/历史。
        let cfg = config::Config::load(root);
        let model_dir = cfg.model_dir(root);
        let chunk_ms = args
            .iter()
            .find_map(|a| a.strip_prefix("--live-chunk-ms="))
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(100);
        let out = live_asr::spike(&wav, program_root, &model_dir, chunk_ms)?;
        let line = out.to_string();
        if let Some(p) = args
            .iter()
            .find_map(|a| a.strip_prefix("--live-asr-out=").map(PathBuf::from))
        {
            let _ = std::fs::write(p, &line);
        }
        println!("LIVE_ASR_TEST {line}");
        return Ok(true);
    }
    if let Some(dir) = args
        .iter()
        .find_map(|a| a.strip_prefix("--download-model="))
    {
        // 自测/修复入口：真实下载指定引擎到指定目录并校验；不启动 UI。
        let download_engine = args
            .iter()
            .find_map(|a| a.strip_prefix("--download-engine="))
            .unwrap_or("sensevoice")
            .to_string();
        let model_dir = PathBuf::from(dir);
        let logp = root.join("data").join("download-test.log");
        let _ = std::fs::create_dir_all(root.join("data"));
        let mut logf = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&logp)
            .ok();
        if let Some(f) = logf.as_mut() {
            use std::io::Write;
            let _ = writeln!(
                f,
                "[{}] download start -> {}",
                now_cn().0,
                model_dir.display()
            );
        }
        let mut last = 101u32;
        let mut cb = |done: u64, total: u64, msg: &str| {
            let pct = if total > 0 {
                ((done.min(total) * 100) / total) as u32
            } else {
                0
            };
            if pct != last {
                last = pct;
                if let Some(f) = logf.as_mut() {
                    use std::io::Write;
                    let _ = writeln!(f, "[{}] {} {}% {}/{}", now_cn().0, msg, pct, done, total);
                }
            }
        };
        let mut logf2 = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&logp)
            .ok();
        let mut lg = |m: &str| {
            if let Some(f) = logf2.as_mut() {
                use std::io::Write;
                let _ = writeln!(f, "[{}] {}", now_cn().0, m);
            }
        };
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let res = app_commands::install_model_with_resume(
            &download_engine,
            &model_dir,
            None,
            &cancel,
            &mut cb,
            &mut lg,
        );
        if let Some(f) = logf.as_mut() {
            use std::io::Write;
            let _ = writeln!(
                f,
                "[{}] download result: {:?}",
                now_cn().0,
                res.as_ref()
                    .map(|p| p.display().to_string())
                    .map_err(|e| e.to_string())
            );
        }
        res.map_err(|e| anyhow::anyhow!(e))?;
        return Ok(true);
    }
    if args.iter().any(|a| a == "--selftest-perf") {
        let text = "这种任务你自己把关我只看成品验收标准以大厂为主按照规则进行你按照规则进行但是创作者留有发挥空间但也有一定的限制今天天气不错我们出去玩吧";
        let bases = [
            "千问", "前文", "上班", "时间", "克里", "长大", "苹果", "香蕉", "语音", "输入", "识别",
            "测试", "项目", "规则", "标准", "创作", "设计", "模型", "数据", "系统",
        ];
        let suffix: Vec<char> = "甲乙丙丁戊己庚辛壬癸子丑寅卯辰巳午未申酉戌亥天地玄黄宇宙洪荒"
            .chars()
            .collect();
        for count in [100usize, 500, 2000] {
            let hotwords: Vec<config::Hotword> = (0..count)
                .map(|i| {
                    let base = bases[i % bases.len()];
                    let a = suffix[(i / bases.len()) % suffix.len()];
                    let b = suffix[(i / bases.len() / suffix.len()) % suffix.len()];
                    config::Hotword {
                        word: format!("{base}{a}{b}"),
                        wrong: String::new(),
                        py: String::new(),
                        src: "perf".into(),
                        ci: false,
                        fuzzy: true,
                    }
                })
                .collect();
            let rounds = if count <= 100 {
                20
            } else if count <= 500 {
                10
            } else {
                5
            };
            let mut ms = Vec::with_capacity(rounds);
            for _ in 0..rounds {
                let t = std::time::Instant::now();
                let _ = correct::apply(text, &hotwords, true);
                ms.push(t.elapsed().as_secs_f64() * 1000.0);
            }
            ms.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let p50 = ms[ms.len() / 2];
            let p95 = ms[ms.len().saturating_sub(1) * 95 / 100];
            println!(
                "PERF hotwords={} rounds={} p50_ms={:.3} p95_ms={:.3}",
                count, rounds, p50, p95
            );
        }
        return Ok(true);
    }
    if args.iter().any(|a| a == "--selftest-hotword") {
        // 端到端证明：真实 ASR 输出 + 热词（含正确词同音模糊）后处理。
        let model_dir = root.join("models");
        let asr = asr::Asr::locate(program_root, &model_dir, "sensevoice")?;
        let wav = model_dir
            .join("sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2025-09-09")
            .join("test_wavs")
            .join("zh.wav");
        let (samples, rate) = read_wav_mono(&wav)?;
        let rec = asr.recognize_samples(&asr::resample_to_16k(&samples, rate))?;
        let (raw, ms) = (rec.text, rec.ms);
        let hw = vec![config::Hotword {
            word: "上班时间".into(),
            wrong: "放时间".into(),
            py: String::new(),
            src: "自测".into(),
            ci: false,
            fuzzy: true,
        }];
        let (text, changes) = correct::apply(&raw, &hw, true);
        let logp = root.join("data").join("hotword-selftest.log");
        let _ = std::fs::create_dir_all(root.join("data"));
        let mut out = String::new();
        out.push_str(&format!(
            "raw={raw}
corrected={text}
changes={}
ms={ms}
",
            changes.len()
        ));
        for c in &changes {
            out.push_str(&format!(
                "[{}:{}]{}=>{}
",
                c.layer, c.src, c.from, c.to
            ));
        }
        let _ = std::fs::write(&logp, out);
        println!(
            "HOTWORD raw={raw}
HOTWORD corrected={text} changes={} ms={ms}",
            changes.len()
        );
        return Ok(true);
    }
    if args.iter().any(|a| a == "--selftest") {
        let model_dir = root.join("models");
        let asr = asr::Asr::locate(program_root, &model_dir, "sensevoice")?;
        let wav = model_dir
            .join("sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2025-09-09")
            .join("test_wavs")
            .join("zh.wav");
        let (samples, rate) = read_wav_mono(&wav)?;
        let rec = asr.recognize_samples(&asr::resample_to_16k(&samples, rate))?;
        let (raw, ms) = (rec.text, rec.ms);
        let cfg = config::Config::load(root);
        let (text, changes) = correct::apply(&raw, &cfg.hotwords, cfg.settings.fuzzy);
        println!("SELFTEST raw={raw}");
        println!(
            "SELFTEST corrected={text} changes={} ms={ms}",
            changes.len()
        );
        println!("SELFTEST devices={:?}", audio::list_input_devices());
        return Ok(true);
    }
    if args.iter().any(|a| a == "--selftest-pipeline") {
        let model_dir = root.join("models");
        let wav = model_dir
            .join("sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2025-09-09")
            .join("test_wavs")
            .join("zh.wav");
        let bytes = std::fs::read(&wav)?;
        let pcm: Vec<f32> = bytes[44..]
            .chunks(2)
            .map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0)
            .collect();
        let mut at48 = Vec::with_capacity(pcm.len() * 3);
        for i in 0..pcm.len() * 3 {
            let p = i as f64 / 3.0;
            let i0 = p.floor() as usize;
            let i1 = (i0 + 1).min(pcm.len() - 1);
            let f = (p - i0 as f64) as f32;
            at48.push(pcm[i0] * (1.0 - f) + pcm[i1] * f);
        }
        let back = asr::resample_to_16k(&at48, 48000);
        let asr = asr::Asr::locate(program_root, &model_dir, "sensevoice")?;
        let rec = asr.recognize_samples(&back)?;
        let (raw, ms) = (rec.text, rec.ms);
        let cfg = config::Config::load(root);
        let (text, ch) = correct::apply(&raw, &cfg.hotwords, cfg.settings.fuzzy);
        println!(
            "PIPELINE samples48={} back16={} raw={raw} corrected={text} changes={} ms={ms}",
            at48.len(),
            back.len(),
            ch.len()
        );
        return Ok(true);
    }
    let gate_out = args.iter().find_map(|a| a.strip_prefix("--gate-out="));
    if args.iter().any(|a| a == "--gate-selftest") {
        let (ok, report) = vad::selftest();
        let text = format!(
            "{report}GATE_SELFTEST {}
",
            if ok { "PASS" } else { "FAIL" }
        );
        if let Some(p) = gate_out {
            let _ = std::fs::write(p, &text);
        }
        print!("{text}");
        if !ok {
            std::process::exit(1);
        }
        return Ok(true);
    }
    if let Some(path) = args.iter().find_map(|a| a.strip_prefix("--gate-test=")) {
        let (samples, rate) = read_wav_mono(std::path::Path::new(path))?;
        let s16 = asr::resample_to_16k(&samples, rate);
        let g = vad::analyze(&s16, 16000);
        let line = format!(
            "GATE {}
",
            serde_json::json!({
                "wav": path,
                "rate": rate,
                "samples16": s16.len(),
                "peak": g.peak,
                "floor": g.floor,
                "threshold": g.threshold,
                "active_ms": g.active_ms,
                "voiced_ms": g.voiced_ms,
                "trim_start": g.trim_start,
                "trim_end": g.trim_end,
                "max_corr": g.max_corr,
                "accepted": g.accepted
            })
        );
        if let Some(p) = gate_out {
            let _ = std::fs::write(p, &line);
        }
        print!("{line}");
        return Ok(true);
    }
    let textnorm_out = args.iter().find_map(|a| a.strip_prefix("--textnorm-out="));
    if args.iter().any(|a| a == "--textnorm-selftest") {
        let (ok, report) = textnorm::selftest_report();
        if let Some(p) = textnorm_out {
            let _ = std::fs::write(p, &report);
        }
        print!("{report}");
        if !ok {
            std::process::exit(1);
        }
        return Ok(true);
    }
    if let Some(path) = args.iter().find_map(|a| a.strip_prefix("--textnorm-test=")) {
        let (samples, rate) = read_wav_mono(std::path::Path::new(path))?;
        let s16 = asr::resample_to_16k(&samples, rate);
        let g = vad::analyze(&s16, 16000);
        let cfg = std::fs::read_to_string(root.join("config.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<config::Config>(&t).ok())
            .map(|mut c| {
                c.normalize();
                c
            })
            .unwrap_or_default();
        let mut out = serde_json::json!({
            "wav": path,
            "gate": {
                "accepted": g.accepted,
                "voiced_ms": g.voiced_ms,
                "active_ms": g.active_ms,
                "peak": g.peak,
                "floor": g.floor
            },
        });
        if !g.accepted {
            out["rejected"] = serde_json::Value::Bool(true);
        } else {
            let trimmed = g.trim(&s16);
            let model_dir = cfg.model_dir(root);
            let asr = asr::Asr::locate(program_root, &model_dir, &cfg.settings.engine)?;
            let rec = asr.recognize_samples(trimmed)?;
            let opts = textnorm::Opts {
                auto_punc: cfg.settings.auto_punc,
                arabic_num: cfg.settings.arabic_num,
                en_cap: cfg.settings.en_cap,
                fuzzy: cfg.settings.fuzzy,
            };
            let (final_text, changes) =
                textnorm::normalize(&rec.text, &rec.tokens, &rec.ts, &opts, &cfg.hotwords);
            out["raw"] = serde_json::Value::String(rec.text);
            out["final"] = serde_json::Value::String(final_text);
            out["ms"] = serde_json::json!(rec.ms);
            out["tokens"] = serde_json::json!(rec.tokens);
            out["timestamps"] = serde_json::json!(rec.ts);
            out["changes"] = serde_json::json!(changes
                .iter()
                .map(|c| serde_json::json!({
                    "from": c.from,
                    "to": c.to,
                    "layer": c.layer,
                    "src": c.src
                }))
                .collect::<Vec<_>>());
        }
        let line = format!(
            "{}
",
            out
        );
        if let Some(p) = textnorm_out {
            let _ = std::fs::write(p, &line);
        }
        print!("{line}");
        return Ok(true);
    }
    if let Some(path) = args
        .iter()
        .find_map(|a| a.strip_prefix("--selftest-offline-inproc="))
    {
        let cfg = config::Config::load(root);
        let (samples, rate) = read_wav_mono(std::path::Path::new(path))?;
        let s16 = asr::resample_to_16k(&samples, rate);
        let engine = args
            .iter()
            .find_map(|a| a.strip_prefix("--engine="))
            .unwrap_or(&cfg.settings.engine)
            .to_string();
        let model_dir = cfg.model_dir(root);
        let client = offline_worker::Client::spawn(
            &engine,
            program_root,
            root,
            &model_dir,
            OFFLINE_FINAL_THREADS,
        );
        let mut times = Vec::new();
        let mut last_text = String::new();
        for i in 0..2u64 {
            let t0 = std::time::Instant::now();
            let rx = client
                .start_recognize(
                    900 + i,
                    s16.clone(),
                    16000,
                    &engine,
                    program_root,
                    &model_dir,
                    OFFLINE_FINAL_THREADS,
                )
                .ok_or_else(|| anyhow::anyhow!("offline client closed"))?;
            match rx.recv_timeout(std::time::Duration::from_secs(60)) {
                Ok(offline_worker::Reply::Ok {
                    text, elapsed_ms, ..
                }) => {
                    times.push((t0.elapsed().as_millis() as u64, elapsed_ms));
                    last_text = text.text;
                }
                Ok(offline_worker::Reply::Err { msg, .. }) => {
                    anyhow::bail!("offline inproc error: {msg}")
                }
                Err(e) => anyhow::bail!("offline inproc timeout: {e}"),
            }
        }
        let opts = textnorm::Opts {
            auto_punc: cfg.settings.auto_punc,
            arabic_num: cfg.settings.arabic_num,
            en_cap: cfg.settings.en_cap,
            fuzzy: cfg.settings.fuzzy,
        };
        let (final_text, norm_changes) =
            textnorm::normalize(&last_text, &[], &[], &opts, &cfg.hotwords);
        let out = serde_json::json!({
            "engine": engine,
            "audio_sec": s16.len() as f64 / 16000.0,
            "first_wait_ms": times.first().map(|x| x.0),
            "first_engine_ms": times.first().map(|x| x.1),
            "warm_wait_ms": times.get(1).map(|x| x.0),
            "warm_engine_ms": times.get(1).map(|x| x.1),
            "text": last_text,
            "final": final_text,
            "fix": norm_changes.len(),
            "changes": norm_changes.iter().map(|c| format!("[{}:{}]{} => {}", c.layer, c.src, c.from, c.to)).collect::<Vec<_>>(),
        });
        println!("{}", out);
        return Ok(true);
    }
    if let Some(path) = args.iter().find_map(|a| a.strip_prefix("--selftest-gpu=")) {
        let cfg = config::Config::load(root);
        let (samples, rate) = read_wav_mono(std::path::Path::new(path))?;
        let s16 = asr::resample_to_16k(&samples, rate);
        let engine = args
            .iter()
            .find_map(|a| a.strip_prefix("--engine="))
            .unwrap_or(&cfg.settings.engine)
            .to_string();
        let loop_n: u64 = args
            .iter()
            .find_map(|a| a.strip_prefix("--gpu-loop="))
            .and_then(|s| s.parse().ok())
            .unwrap_or(3)
            .max(1);
        let models_root = cfg.model_dir(root);
        let model_dir = crate::download::find_model(&engine, &models_root)
            .unwrap_or_else(|| models_root.clone());
        let gpu = compute::GpuPipeline::spawn();
        let t0 = std::time::Instant::now();
        gpu.preload(&engine, &model_dir);
        let mut st;
        let mut ready_ms = None;
        loop {
            st = gpu.status();
            if st.state == compute::GpuState::Ready {
                ready_ms = Some(t0.elapsed().as_millis() as u64);
                break;
            }
            if matches!(
                st.state,
                compute::GpuState::Disabled
                    | compute::GpuState::Degraded
                    | compute::GpuState::Unavailable
            ) || t0.elapsed() > std::time::Duration::from_secs(40)
            {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let mut results = Vec::new();
        let mut texts: std::collections::BTreeMap<String, u64> = std::collections::BTreeMap::new();
        let mut times: Vec<u64> = Vec::new();
        let mut errors = 0u64;
        if st.state == compute::GpuState::Ready {
            for i in 0..loop_n {
                let t = std::time::Instant::now();
                let res: Result<(), String> =
                    match gpu.start_recognize(900 + i, &engine, s16.clone(), 16000) {
                        Some(rx) => match rx.recv_timeout(std::time::Duration::from_secs(30)) {
                            Ok(voicelet_gpu::service::GpuReply::Result {
                                text,
                                tokens,
                                ms,
                                ..
                            }) => {
                                *texts.entry(text.clone()).or_insert(0) += 1;
                                times.push(t.elapsed().as_millis() as u64);
                                if results.len() < 3 {
                                    results.push(serde_json::json!({
                                        "i": i,
                                        "wait_ms": t.elapsed().as_millis() as u64,
                                        "ms": ms,
                                        "text": text,
                                        "tokens": tokens,
                                    }));
                                }
                                Ok(())
                            }
                            Ok(voicelet_gpu::service::GpuReply::Error { msg, .. }) => Err(msg),
                            Ok(other) => Err(format!("unexpected {other:?}")),
                            Err(e) => Err(format!("timeout {e}")),
                        },
                        None => Err("gpu worker gone".to_string()),
                    };
                if let Err(e) = res {
                    errors += 1;
                    if results.len() < 3 {
                        results.push(serde_json::json!({ "i": i, "error": e }));
                    }
                }
            }
        }
        let mut sorted = times.clone();
        sorted.sort_unstable();
        let pct = |p: usize| -> Option<u64> {
            if sorted.is_empty() {
                return None;
            }
            Some(sorted[((sorted.len() - 1) * p) / 100])
        };
        let out = serde_json::json!({
            "engine": engine,
            "state": st.state.as_str(),
            "adapter": st.adapter,
            "reason": st.reason,
            "ready_ms": ready_ms,
            "audio_sec": s16.len() as f64 / 16000.0,
            "loops": loop_n,
            "ok": times.len(),
            "errors": errors,
            "text_counts": texts,
            "ms_min": sorted.first(),
            "ms_p50": pct(50),
            "ms_p90": pct(90),
            "ms_max": sorted.last(),
            "results": results,
        });
        println!("{}", out);
        gpu.shutdown();
        return Ok(true);
    }
    let long_out = args.iter().find_map(|a| a.strip_prefix("--long-asr-out="));
    if let Some(path) = args
        .iter()
        .find_map(|a| a.strip_prefix("--long-session-test="))
    {
        let (samples, rate) = read_wav_mono(std::path::Path::new(path))?;
        let s16 = asr::resample_to_16k(&samples, rate);
        let cfg = std::fs::read_to_string(root.join("config.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<config::Config>(&t).ok())
            .map(|mut c| {
                c.normalize();
                c
            })
            .unwrap_or_default();
        let engine = args
            .iter()
            .find_map(|a| a.strip_prefix("--long-engine="))
            .unwrap_or(&cfg.settings.engine)
            .to_string();
        let model_dir = cfg.model_dir(root);
        let started = std::time::Instant::now();
        let session = long_asr::start(
            root.clone(),
            program_root.clone(),
            model_dir,
            engine.clone(),
            1,
            16000,
        );
        for chunk in s16.chunks(16000) {
            if session
                .audio_tx
                .send(audio::AudioChunk {
                    seq: 1,
                    samples: chunk.to_vec(),
                })
                .is_err()
            {
                break;
            }
        }
        let _ = session.stop_tx.send(());
        let mut parts = Vec::new();
        let mut done = false;
        let mut error = String::new();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
        while std::time::Instant::now() < deadline {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            match session.result_rx.recv_timeout(left) {
                Ok(long_asr::LongMsg::Part(p)) => parts.push(p),
                Ok(long_asr::LongMsg::Done) => {
                    done = true;
                    break;
                }
                Ok(long_asr::LongMsg::Error(e)) => {
                    error = e;
                    break;
                }
                Err(_) => break,
            }
        }
        let rec = asr::stitch(&parts);
        let out = serde_json::json!({
            "wav": path,
            "engine": engine,
            "audio_sec": s16.len() as f64 / 16000.0,
            "parts": parts.len(),
            "done": done,
            "error": error,
            "text": rec.text,
            "chars": rec.text.chars().filter(|c| !c.is_whitespace()).count(),
            "degenerate": asr::degenerate(&rec.text),
            "elapsed_ms": started.elapsed().as_millis() as u64,
        });
        let line = format!(
            "{}
",
            out
        );
        if let Some(p) = long_out {
            let _ = std::fs::write(p, &line);
        }
        print!("{line}");
        return Ok(true);
    }
    if let Some(path) = args.iter().find_map(|a| a.strip_prefix("--long-asr-test=")) {
        let (samples, rate) = read_wav_mono(std::path::Path::new(path))?;
        let s16 = asr::resample_to_16k(&samples, rate);
        let audio_ms = s16.len() as u64 * 1000 / 16000;
        let cfg = std::fs::read_to_string(root.join("config.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<config::Config>(&t).ok())
            .map(|mut c| {
                c.normalize();
                c
            })
            .unwrap_or_default();
        let engine = args
            .iter()
            .find_map(|a| a.strip_prefix("--long-engine="))
            .unwrap_or(&cfg.settings.engine)
            .to_string();
        let model_dir = cfg.model_dir(root);
        let asr = asr::Asr::locate(program_root, &model_dir, &engine)?;
        let caps = asr::caps(&engine);
        let started = std::time::Instant::now();
        let rec = if caps.max_ms > 0 && audio_ms > caps.max_ms as u64 {
            asr.recognize_segmented_samples(&s16, caps)?
        } else {
            asr.recognize_samples(&s16)?
        };
        let opts = textnorm::Opts {
            auto_punc: cfg.settings.auto_punc,
            arabic_num: cfg.settings.arabic_num,
            en_cap: cfg.settings.en_cap,
            fuzzy: cfg.settings.fuzzy,
        };
        let (final_text, _changes) =
            textnorm::normalize(&rec.text, &rec.tokens, &rec.ts, &opts, &cfg.hotwords);
        let out = serde_json::json!({
            "wav": path,
            "engine": engine,
            "audio_sec": audio_ms as f64 / 1000.0,
            "caps": {"target_ms": caps.target_ms, "max_ms": caps.max_ms},
            "raw": rec.text,
            "final": final_text,
            "ms": rec.ms,
            "elapsed_ms": started.elapsed().as_millis() as u64,
            "degenerate": asr::degenerate(&rec.text),
        });
        let line = format!(
            "{}
",
            out
        );
        if let Some(p) = long_out {
            let _ = std::fs::write(p, &line);
        }
        print!("{line}");
        return Ok(true);
    }
    Ok(false)
}
