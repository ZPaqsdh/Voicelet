use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::time::Duration;

use crate::asr::{self, Part, Recognition};
use crate::audio::AudioChunk;
use crate::offline_worker::OfflineAsr;
use crate::vad;

pub enum LongMsg {
    Part(Part),
    Done,
    Error(String),
}

pub struct LongSession {
    pub audio_tx: SyncSender<AudioChunk>,
    pub stop_tx: Sender<()>,
    pub result_rx: Receiver<LongMsg>,
}

pub fn start(
    root: PathBuf,
    program_root: PathBuf,
    model_dir: PathBuf,
    engine: String,
    seq: u64,
    rate: u32,
) -> LongSession {
    let (audio_tx, audio_rx) = mpsc::sync_channel::<AudioChunk>(1024);
    let (stop_tx, stop_rx) = mpsc::channel::<()>();
    let (result_tx, result_rx) = mpsc::channel::<LongMsg>();
    let caps = asr::caps(&engine);
    let log_root = root;
    let thread_engine = engine.clone();
    std::thread::Builder::new()
        .name("voicelet-long-asr".into())
        .spawn(move || {
            // 长音频识别同样走进程内 C API，音频只留在内存里，不写临时文件。
            let recognizer = match OfflineAsr::load(&program_root, &model_dir, &thread_engine, 2) {
                Ok(a) => a,
                Err(e) => {
                    let _ = result_tx.send(LongMsg::Error(format!("长音频引擎不可用：{e}")));
                    return;
                }
            };
            if let Err(e) = run(
                &recognizer,
                &thread_engine,
                audio_rx,
                stop_rx,
                &result_tx,
                seq,
                rate,
                &log_root,
                caps,
            ) {
                let _ = result_tx.send(LongMsg::Error(format!("{e}")));
            }
        })
        .ok();
    LongSession {
        audio_tx,
        stop_tx,
        result_rx,
    }
}

#[allow(clippy::too_many_arguments)]
fn run(
    recognizer: &OfflineAsr,
    engine: &str,
    audio_rx: Receiver<AudioChunk>,
    stop_rx: Receiver<()>,
    result_tx: &Sender<LongMsg>,
    seq: u64,
    rate: u32,
    log_root: &PathBuf,
    caps: asr::Caps,
) -> anyhow::Result<()> {
    if caps.max_ms == 0 || rate == 0 {
        let _ = result_tx.send(LongMsg::Done);
        return Ok(());
    }
    let mut buf: Vec<f32> = Vec::new();
    let mut from = 0usize;
    let mut idx = 0usize;
    loop {
        let stopped = stop_rx.try_recv().is_ok();
        while let Ok(chunk) = audio_rx.try_recv() {
            if chunk.seq == seq {
                buf.extend_from_slice(&chunk.samples);
            }
        }
        while buf.len().saturating_sub(from) >= (caps.target_ms as usize * rate as usize / 1000) {
            let Some(cut) = vad::find_cut(&buf, rate, from, caps.target_ms, caps.max_ms, 300)
            else {
                break;
            };
            if cut.at <= from {
                break;
            }
            emit_part(
                recognizer,
                engine,
                &buf[from..cut.at],
                rate,
                from,
                idx,
                seq,
                log_root,
                result_tx,
            );
            from = cut.at;
            idx += 1;
        }
        if stopped {
            while let Ok(chunk) = audio_rx.try_recv() {
                if chunk.seq == seq {
                    buf.extend_from_slice(&chunk.samples);
                }
            }
            let max_samples = caps.max_ms as usize * rate as usize / 1000;
            while from < buf.len() {
                let at = if buf.len() - from <= max_samples {
                    buf.len()
                } else {
                    vad::find_cut(&buf, rate, from, caps.target_ms, caps.max_ms, 300)
                        .map(|c| c.at)
                        .unwrap_or(from + max_samples)
                        .min(buf.len())
                };
                if at <= from {
                    break;
                }
                emit_part(
                    recognizer,
                    engine,
                    &buf[from..at],
                    rate,
                    from,
                    idx,
                    seq,
                    log_root,
                    result_tx,
                );
                from = at;
                idx += 1;
            }
            let _ = result_tx.send(LongMsg::Done);
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_part(
    recognizer: &OfflineAsr,
    engine: &str,
    samples: &[f32],
    rate: u32,
    from: usize,
    idx: usize,
    seq: u64,
    log_root: &PathBuf,
    result_tx: &Sender<LongMsg>,
) {
    if samples.is_empty() {
        return;
    }
    let s16 = asr::resample_to_16k(samples, rate);
    let rec = recognizer
        .recognize(&s16, 16000, engine)
        .map(|o| Recognition {
            text: o.text,
            tokens: o.tokens,
            ts: o.timestamps,
            ms: o.ms,
        });
    if let Ok(rec) = rec {
        if !rec.text.trim().is_empty() && !asr::degenerate(&rec.text) {
            let _ = crate::append_log(
                log_root,
                &format!(
                    "[{}] [long] seg {} seq={} offset={}ms chars={} ms={}",
                    crate::now_cn().0,
                    idx,
                    seq,
                    from as u64 * 1000 / rate as u64,
                    rec.text.chars().filter(|c| !c.is_whitespace()).count(),
                    rec.ms
                ),
            );
            let _ = result_tx.send(LongMsg::Part(Part {
                rec,
                offset_ms: from as u64 * 1000 / rate as u64,
            }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caps_are_used_for_long_engines() {
        assert!(asr::caps("qwen").max_ms > 0);
        assert!(asr::caps("preview").max_ms == 0);
    }

    #[test]
    fn long_msg_is_send() {
        fn assert_send<T: Send>() {}
        assert_send::<LongMsg>();
        assert_send::<Recognition>();
    }
}
