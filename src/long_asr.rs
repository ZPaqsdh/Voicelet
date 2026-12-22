use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::time::Duration;

#[cfg(test)]
use crate::asr::Recognition;
use crate::asr::{self, Asr, Part};
use crate::audio::AudioChunk;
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
    let temp_dir = root.join("data");
    std::thread::Builder::new()
        .name("voicelet-long-asr".into())
        .spawn(move || {
            let asr = match Asr::locate(&program_root, &model_dir, &engine) {
                Ok(mut a) => {
                    a.threads = 2;
                    a
                }
                Err(e) => {
                    let _ = result_tx.send(LongMsg::Error(format!("长音频引擎不可用：{e}")));
                    return;
                }
            };
            if let Err(e) = run(
                asr, audio_rx, stop_rx, &result_tx, seq, rate, &temp_dir, caps,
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
    asr: Asr,
    audio_rx: Receiver<AudioChunk>,
    stop_rx: Receiver<()>,
    result_tx: &Sender<LongMsg>,
    seq: u64,
    rate: u32,
    temp_dir: &PathBuf,
    caps: asr::Caps,
) -> anyhow::Result<()> {
    if caps.max_ms == 0 || rate == 0 {
        let _ = result_tx.send(LongMsg::Done);
        return Ok(());
    }
    let _ = std::fs::create_dir_all(temp_dir);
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
                &asr,
                &buf[from..cut.at],
                rate,
                from,
                idx,
                seq,
                temp_dir,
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
                    &asr,
                    &buf[from..at],
                    rate,
                    from,
                    idx,
                    seq,
                    temp_dir,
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
    asr: &Asr,
    samples: &[f32],
    rate: u32,
    from: usize,
    idx: usize,
    seq: u64,
    temp_dir: &PathBuf,
    result_tx: &Sender<LongMsg>,
) {
    if samples.is_empty() {
        return;
    }
    let s16 = asr::resample_to_16k(samples, rate);
    let path = temp_dir.join(format!("long-{seq}-{idx}.wav"));
    if asr::write_wav(&path, &s16, 16000).is_err() {
        return;
    }
    let rec = asr.recognize_full(&path);
    let _ = std::fs::remove_file(&path);
    if let Ok(rec) = rec {
        if !rec.text.trim().is_empty() && !asr::degenerate(&rec.text) {
            let log_root = temp_dir
                .parent()
                .map(PathBuf::from)
                .unwrap_or_else(|| temp_dir.clone());
            let _ = crate::append_log(
                &log_root,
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
