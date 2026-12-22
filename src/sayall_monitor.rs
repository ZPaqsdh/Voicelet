//! SayAll 语音流监测：只读 SayAll 诊断日志，看到它开始语音流就立刻发 StartRec。
//!
//! SayAll 设置「不按键」时不会注入右 Alt，也没法从按键判断开始；直接等 CABLE 电平
//! 过阈值会慢半拍甚至漏掉短句。这里只负责“对方开始语音 → 唤醒 Voicelet”，
//! 结束仍由音频流归零判定。日志不可用时 `sayall.rs` 的 CABLE 电平兜底仍在。

use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::Duration;

use crate::{append_log, now_cn, Cmd, Shared};

fn log_path() -> PathBuf {
    if let Some(custom) = std::env::var_os("VOICELET_SAYALL_LOG") {
        return PathBuf::from(custom);
    }
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
        .join("SayAll")
        .join("Logs")
        .join("sayall-diagnostic.log")
}

/// SayAll 诊断行是否是“语音流开始”事件（GATT AUDIO_START 或 voice_attempt）。
fn line_starts_voice(line: &str) -> bool {
    line.contains("voice_attempt")
        || (line.contains("component=gatt")
            && line.contains("event=packet")
            && line.contains("direction=C")
            && line.contains("preview=[04 "))
}

fn parse_new_lines(
    buf: &mut Vec<u8>,
    chunk: &[u8],
    auto_mode: bool,
    sayall_mode: bool,
    rec_active: bool,
    rec_busy: bool,
    tx: &Sender<Cmd>,
) -> usize {
    buf.extend_from_slice(chunk);
    let mut starts = 0usize;
    while let Some(pos) = buf.iter().position(|&b| b == b'\n') {
        let line = String::from_utf8_lossy(&buf[..pos]).to_string();
        buf.drain(..=pos);
        if auto_mode
            && sayall_mode
            && !rec_active
            && !rec_busy
            && line_starts_voice(&line)
            && crate::auto_request_start(tx)
        {
            starts += 1;
        }
    }
    if buf.len() > 1_048_576 {
        buf.clear();
    }
    starts
}

pub fn spawn(sh: Arc<Shared>, tx: Sender<Cmd>) {
    let path = log_path();
    let _ = std::thread::Builder::new()
        .name("voicelet-sayall-monitor".into())
        .spawn(move || monitor_loop(sh, tx, path));
}

fn monitor_loop(sh: Arc<Shared>, tx: Sender<Cmd>, path: PathBuf) {
    let mut pos: Option<u64> = None;
    let mut carry: Vec<u8> = Vec::new();
    let mut missing_after_init = false;
    loop {
        std::thread::sleep(Duration::from_millis(25));
        let meta = match fs::metadata(&path) {
            Ok(meta) => meta,
            Err(_) => {
                if pos.is_some() {
                    missing_after_init = true;
                }
                continue;
            }
        };
        let size = meta.len();
        let mut start = match pos {
            Some(_) if missing_after_init => 0,
            Some(old) if size < old => 0,
            Some(old) => old,
            None => size, // 启动时不回放历史日志
        };
        missing_after_init = false;
        if size <= start {
            pos = Some(size);
            if size == 0 {
                carry.clear();
            }
            continue;
        }
        let mut file = match File::open(&path) {
            Ok(file) => file,
            Err(_) => continue,
        };
        if start > 0 && file.seek(SeekFrom::Start(start)).is_err() {
            start = 0;
            carry.clear();
            if file.seek(SeekFrom::Start(0)).is_err() {
                continue;
            }
        }
        let mut chunk = Vec::new();
        if file.read_to_end(&mut chunk).is_err() {
            continue;
        }
        pos = Some(start + chunk.len() as u64);
        let auto = crate::AUTO_MODE.load(std::sync::atomic::Ordering::SeqCst);
        let sayall = crate::SAYALL_MODE.load(std::sync::atomic::Ordering::SeqCst);
        let active = sh.rec_active.load(std::sync::atomic::Ordering::SeqCst);
        let busy = sh.rec_busy.load(std::sync::atomic::Ordering::SeqCst);
        let starts = parse_new_lines(&mut carry, &chunk, auto, sayall, active, busy, &tx);
        if starts > 0 {
            let _ = append_log(
                &sh.root,
                &format!(
                    "[{}] [sayall-monitor] 对方语音流开始 → StartRec（诊断日志触发）",
                    now_cn().0
                ),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_event_matches_sayall_lines_only() {
        assert!(line_starts_voice(
            "2026-12-22T07:43:31.016Z pid=1 component=gatt event=packet direction=C byte_count=4 preview=[04 03 02 74]"
        ));
        assert!(line_starts_voice(
            "2026-12-22T07:43:31.038Z pid=1 voice_attempt session=116 tool=other path=none"
        ));
        assert!(!line_starts_voice(
            "2026-12-22T07:43:52.097Z pid=1 component=gatt event=packet direction=C byte_count=2 preview=[00 02]"
        ));
        assert!(!line_starts_voice("random log line"));
        // 分包行有换行时逐行解析，不跨行误匹配
        let mut carry = b"prefix ".to_vec();
        let (tx, _rx) = std::sync::mpsc::channel();
        let n = parse_new_lines(
            &mut carry,
            b"voice_attempt session=1\nnoise\n",
            false,
            true,
            false,
            false,
            &tx,
        );
        assert_eq!(n, 0);
    }
}
