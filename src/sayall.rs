//! SayAll 模式：不负责触发起录（起停始终由 SayAll 的右 Alt 热键信号驱动），
//! 只常驻监听 CABLE Output，维护 0.5 秒预录环、长静音孤儿兜底和无帧看门狗。

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::audio::{MonitorFrame, Recorder};
use crate::{Cmd, Shared};

pub const PREROLL_MS: u32 = 500;
const RING_MS: u32 = 1000;
/// 长静音孤儿兜底：正常按住期间（没出声、句中停顿、抖动）绝不停录，松键由右 Alt UP 结束；
/// 只有连续静音到这个时长仍没等到 UP，才怀疑抬起事件丢失（例如钩子被系统摘掉）。
pub const ORPHAN_SILENCE_MS: u32 = 15_000;
const QUIET_RMS_MIN: f32 = 0.001;
const QUIET_FLOOR_MULT: f32 = 1.3;
const FLOOR_CAP: f32 = 0.008;
const FLOOR_IDLE_MAX_RMS: f32 = 0.006;
const NO_FRAME_REBUILD_MS: u64 = 3000;
const REBUILD_BACKOFF_MS: u64 = 5000;
const FRAME_GAP_RESET_MS: u64 = 500;

pub struct SayallRing {
    rate: u32,
    samples: VecDeque<f32>,
}

impl SayallRing {
    pub fn new() -> Self {
        Self {
            rate: 0,
            samples: VecDeque::new(),
        }
    }

    pub fn reset(&mut self) {
        self.rate = 0;
        self.samples.clear();
    }

    fn push(&mut self, rate: u32, data: &[f32]) {
        if rate == 0 || rate != self.rate {
            self.rate = rate;
            self.samples.clear();
        }
        self.samples.extend(data.iter().copied());
        let cap = ((rate as u64 * RING_MS as u64) / 1000).max(1) as usize;
        let excess = self.samples.len().saturating_sub(cap);
        if excess > 0 {
            self.samples.drain(..excess);
        }
    }

    fn take_last(&self, rate: u32, ms: u32) -> Vec<f32> {
        if rate == 0 || rate != self.rate {
            return Vec::new();
        }
        let want = ((rate as u64 * ms as u64) / 1000).max(1) as usize;
        let n = self.samples.len().min(want);
        let skip = self.samples.len() - n;
        self.samples.iter().skip(skip).copied().collect()
    }
}

fn frame_rms(samples: &[f32]) -> Option<f32> {
    if samples.is_empty() {
        return None;
    }
    let sum: f32 = samples.iter().map(|s| s * s).sum();
    Some((sum / samples.len() as f32).sqrt())
}

/// 录音中的长静音孤儿兜底：连续 `ORPHAN_SILENCE_MS` 听不到任何声音才判定 SayAll 的
/// 右 Alt 松开事件可能丢了。阈值压得很低（只看“接近数字静音”），避免真实遥控器轻声
/// 说话或句中停顿被误判；同时记录本段是否听到过人声，交给主线程决定“识别还是静默放弃”。
struct SilenceTracker {
    floor: f32,
    silent_ms: u32,
    heard_voice: bool,
}

impl SilenceTracker {
    fn new() -> Self {
        Self {
            floor: 0.0005,
            silent_ms: 0,
            heard_voice: false,
        }
    }

    /// 新的一段录音开始（录音 token 变化）：静音计时与“听到过人声”都清零。
    fn begin_recording(&mut self) {
        self.silent_ms = 0;
        self.heard_voice = false;
    }

    fn break_silence(&mut self) {
        self.silent_ms = 0;
    }

    fn idle_frame(&mut self, samples: &[f32]) {
        self.silent_ms = 0;
        if let Some(rms) = frame_rms(samples) {
            if rms < FLOOR_IDLE_MAX_RMS {
                self.floor = (self.floor * 0.95 + rms * 0.05).clamp(0.0001, FLOOR_CAP);
            }
        }
    }

    /// 返回是否到达孤儿兜底阈值（不是正常收尾信号）。
    fn recording_frame(&mut self, samples: &[f32], rate: u32) -> bool {
        let Some(rms) = frame_rms(samples) else {
            return false;
        };
        let thr = (self.floor * QUIET_FLOOR_MULT).max(QUIET_RMS_MIN);
        if rms < thr {
            let ms = ((samples.len() as u64 * 1000) / rate.max(1) as u64).max(1) as u32;
            self.silent_ms = self.silent_ms.saturating_add(ms);
        } else {
            self.silent_ms = 0;
            self.heard_voice = true;
        }
        self.silent_ms >= ORPHAN_SILENCE_MS
    }
}

fn is_cable_name(name: &str) -> bool {
    name.to_ascii_lowercase().contains("cable output")
}

fn cfg_is_cable_dev(dev: &str) -> bool {
    dev.eq_ignore_ascii_case("cable") || is_cable_name(dev)
}

fn slog(sh: &Shared, line: &str) {
    let _ = crate::append_log(
        &sh.root,
        &format!("[{}] [sayall] {line}", crate::now_cn().0),
    );
}

/// 取环形缓冲里最近 ≤500ms 的 CABLE Output 音频作为起录预录。
pub fn take_preroll(sh: &Arc<Shared>, rate: u32) -> Vec<f32> {
    sh.sayall_ring.lock().unwrap().take_last(rate, PREROLL_MS)
}

/// 把 SayAll 监听发送端挂到新建/预热的录音器上（仅 CABLE Output 设备）。
pub fn attach_to_recorder(sh: &Arc<Shared>, rec: &Recorder) -> bool {
    if !is_cable_name(&rec.device_name) {
        return false;
    }
    let g = sh.sayall_tx.lock().unwrap();
    if let Some((gen, tx)) = g.as_ref() {
        rec.set_monitor(*gen, Some(tx.clone()));
        true
    } else {
        false
    }
}

/// 按当前配置启停 SayAll 监听线程，并挂/摘已有录音器。
pub fn reconcile(sh: &Arc<Shared>, tx: &Sender<Cmd>, reason: &str) {
    let (on, dev) = {
        let c = sh.cfg.lock().unwrap();
        (c.settings.sayall_mode, c.settings.dev.clone())
    };
    crate::SAYALL_MODE.store(on, Ordering::SeqCst);
    let gen = crate::SAYALL_GEN
        .fetch_add(1, Ordering::SeqCst)
        .wrapping_add(1);
    crate::SAYALL_REC_TOKEN.store(0, Ordering::SeqCst);
    if let Some((_, stop)) = sh.sayall_stop.lock().unwrap().take() {
        stop.store(true, Ordering::SeqCst);
    }
    *sh.sayall_tx.lock().unwrap() = None;
    sh.sayall_ring.lock().unwrap().reset();
    {
        let g = sh.rec.lock().unwrap();
        if let Some(r) = g.as_ref() {
            r.set_monitor(gen, None);
        }
    }
    if !on {
        slog(sh, &format!("已关闭（{reason}）"));
        return;
    }
    if !cfg_is_cable_dev(&dev) {
        slog(
            sh,
            &format!("已开启但输入设备不是 CABLE Output（dev={dev}），未启用监听"),
        );
        return;
    }
    let (mtx, mrx) = mpsc::sync_channel::<MonitorFrame>(2048);
    *sh.sayall_tx.lock().unwrap() = Some((gen, mtx.clone()));
    let stop = Arc::new(AtomicBool::new(false));
    *sh.sayall_stop.lock().unwrap() = Some((gen, stop.clone()));
    let mut attached = false;
    let mut dev_name = String::new();
    {
        let g = sh.rec.lock().unwrap();
        if let Some(r) = g.as_ref() {
            dev_name = r.device_name.clone();
            if is_cable_name(&r.device_name) {
                r.set_monitor(gen, Some(mtx.clone()));
                attached = true;
            }
        }
    }
    spawn_monitor(sh.clone(), tx.clone(), gen, mrx, stop);
    slog(
        sh,
        &format!(
            "已启用 gen={gen} dev={dev} attached={attached} device_name={dev_name:?}（{reason}）"
        ),
    );
}

fn spawn_monitor(
    sh: Arc<Shared>,
    tx: Sender<Cmd>,
    gen: u64,
    rx: Receiver<MonitorFrame>,
    stop: Arc<AtomicBool>,
) {
    let _ = std::thread::Builder::new()
        .name(format!("voicelet-sayall-{gen}"))
        .spawn(move || monitor_loop(sh, tx, gen, rx, stop));
}

fn monitor_loop(
    sh: Arc<Shared>,
    tx: Sender<Cmd>,
    gen: u64,
    rx: Receiver<MonitorFrame>,
    stop: Arc<AtomicBool>,
) {
    let mut tracker = SilenceTracker::new();
    let mut last_frame = Instant::now();
    let mut stall_logged = false;
    let mut rebuild_after = Instant::now() + Duration::from_millis(REBUILD_BACKOFF_MS);
    let mut stop_sent_for: u64 = 0;
    let mut cur_token: u64 = 0;
    let mut last_ring_rate = 0u32;

    loop {
        if stop.load(Ordering::SeqCst)
            || !crate::SAYALL_MODE.load(Ordering::SeqCst)
            || crate::SAYALL_GEN.load(Ordering::SeqCst) != gen
        {
            break;
        }
        let msg = rx.recv_timeout(Duration::from_millis(100));
        match msg {
            Ok(frame) => {
                if frame.gen != gen {
                    continue;
                }
                if stop.load(Ordering::SeqCst) {
                    break;
                }
                last_frame = Instant::now();
                stall_logged = false;
                last_ring_rate = frame.rate;
                sh.sayall_ring
                    .lock()
                    .unwrap()
                    .push(frame.rate, &frame.samples);
                let token = crate::SAYALL_REC_TOKEN.load(Ordering::SeqCst);
                if token == 0 {
                    stop_sent_for = 0;
                    cur_token = 0;
                    tracker.idle_frame(&frame.samples);
                } else {
                    if token != cur_token {
                        cur_token = token;
                        stop_sent_for = 0;
                        tracker.begin_recording();
                    }
                    if token != stop_sent_for && tracker.recording_frame(&frame.samples, frame.rate)
                    {
                        stop_sent_for = token;
                        let silent = tracker.silent_ms;
                        let heard_voice = tracker.heard_voice;
                        tracker.break_silence();
                        slog(
                            &sh,
                            &format!(
                                "长静音孤儿兜底 seq={token} silent={silent}ms floor={:.4} heard_voice={heard_voice}",
                                tracker.floor
                            ),
                        );
                        let _ = tx.send(Cmd::SayallOrphanStop {
                            gen,
                            token,
                            heard_voice,
                        });
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        // 帧断了就重新计时：没收到帧不能算“静音”，否则设备睡眠会被误判成无声收尾。
        if last_frame.elapsed() >= Duration::from_millis(FRAME_GAP_RESET_MS) {
            tracker.break_silence();
        }
        // 流卡死看门狗：启用中超过 3s 没有任何帧
        if !stall_logged && last_frame.elapsed() >= Duration::from_millis(NO_FRAME_REBUILD_MS) {
            stall_logged = true;
            slog(
                &sh,
                "音频流静默无帧 3s（设备可能断开/睡眠）；空闲时将尝试重建",
            );
        }
        if stall_logged
            && last_frame.elapsed() >= Duration::from_millis(NO_FRAME_REBUILD_MS)
            && !sh.rec_active.load(Ordering::SeqCst)
            && Instant::now() >= rebuild_after
        {
            rebuild_after = Instant::now() + Duration::from_millis(REBUILD_BACKOFF_MS);
            slog(
                &sh,
                &format!("请求重建录音器 gen={gen} rate={last_ring_rate}"),
            );
            let _ = tx.send(Cmd::SayallRebuild { gen });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(rate: u32, ms: u32, amp: f32) -> Vec<f32> {
        let n = (rate as u64 * ms as u64 / 1000) as usize;
        let f = 440.0f32;
        (0..n)
            .map(|i| (2.0 * std::f32::consts::PI * f * i as f32 / rate as f32).sin() * amp)
            .collect()
    }

    fn silence(rate: u32, ms: u32) -> Vec<f32> {
        vec![0.0; (rate as u64 * ms as u64 / 1000) as usize]
    }

    #[test]
    fn ring_trims_and_preroll_takes_last_500ms() {
        let rate = 48000;
        let mut ring = SayallRing::new();
        ring.push(rate, &silence(rate, 1000));
        ring.push(rate, &tone(rate, 200, 0.05));
        let cap = (rate as usize * RING_MS as usize) / 1000;
        assert_eq!(ring.samples.len(), cap);
        let pre = ring.take_last(rate, PREROLL_MS);
        assert_eq!(pre.len(), rate as usize * PREROLL_MS as usize / 1000);
        let tail = &pre[pre.len() - rate as usize / 10..];
        assert!(tail.iter().any(|s| s.abs() > 0.02));
    }

    #[test]
    fn ring_rejects_rate_mismatch() {
        let mut ring = SayallRing::new();
        ring.push(48000, &vec![0.1f32; 480]);
        assert!(ring.take_last(16000, PREROLL_MS).is_empty());
    }

    fn feed_silence(tr: &mut SilenceTracker, rate: u32, total_ms: u32) -> (bool, u32) {
        // 30ms 一帧喂静音；返回 (是否触发孤儿兜底, 喂了几帧)
        let frame_ms = 30u32;
        let n = total_ms / frame_ms;
        let mut fired = false;
        for _ in 0..n {
            fired |= tr.recording_frame(&silence(rate, frame_ms), rate);
        }
        (fired, n)
    }

    #[test]
    fn hold_silence_never_triggers_within_short_pause() {
        let rate = 48000;
        let mut tr = SilenceTracker::new();
        tr.begin_recording();
        assert!(!tr.recording_frame(&tone(rate, 300, 0.02), rate));
        assert!(tr.heard_voice);
        // 用户还按着，停顿 5 秒（原先 2 秒就会被误停）
        let (fired, _) = feed_silence(&mut tr, rate, 5_000);
        assert!(!fired);
        assert!(tr.silent_ms >= 4_900 && tr.silent_ms < ORPHAN_SILENCE_MS);
        // 再说一句，静音计时必须清零、仍不触发
        assert!(!tr.recording_frame(&tone(rate, 100, 0.02), rate));
        assert_eq!(tr.silent_ms, 0);
        let (fired, _) = feed_silence(&mut tr, rate, 3_000);
        assert!(!fired);
    }

    #[test]
    fn orphan_triggers_only_after_long_silence() {
        let rate = 48000;
        let mut tr = SilenceTracker::new();
        tr.begin_recording();
        // 499 帧 × 30ms = 14970ms，还没到 15s
        let (fired, _) = feed_silence(&mut tr, rate, (ORPHAN_SILENCE_MS / 30 - 1) * 30);
        assert!(!fired);
        assert_eq!(tr.silent_ms, 14970);
        // 再一帧凑满 15s 才触发
        assert!(tr.recording_frame(&silence(rate, 30), rate));
        assert!(tr.silent_ms >= ORPHAN_SILENCE_MS);
        assert!(!tr.heard_voice);
    }

    #[test]
    fn begin_recording_resets_silence_and_voice_flag() {
        let rate = 48000;
        let mut tr = SilenceTracker::new();
        tr.begin_recording();
        assert!(!tr.recording_frame(&tone(rate, 100, 0.02), rate));
        let (fired, _) = feed_silence(&mut tr, rate, 10_000);
        assert!(!fired);
        // 下一段录音（token 变化）重新计时：不能继承上一段的 10s 静音
        tr.begin_recording();
        assert_eq!(tr.silent_ms, 0);
        assert!(!tr.heard_voice);
        let (fired, _) = feed_silence(&mut tr, rate, 10_000);
        assert!(!fired);
    }

    #[test]
    fn quiet_speech_is_voice_not_silence() {
        let rate = 48000;
        let mut tr = SilenceTracker::new();
        tr.begin_recording();
        // 实测遥控器录音：30ms 帧 RMS 常在 0.002~0.008 之间，句间停顿约 0.0015+
        for _ in 0..120 {
            assert!(!tr.recording_frame(&tone(rate, 30, 0.004), rate));
            assert!(!tr.recording_frame(&silence(rate, 60), rate));
            if tr.recording_frame(&tone(rate, 30, 0.0018), rate) {
                panic!("quiet speech must not be treated as silence");
            }
        }
        assert_eq!(tr.silent_ms, 0);
        assert!(tr.heard_voice);
    }

    #[test]
    fn break_silence_resets_accumulation_without_clearing_voice() {
        let rate = 48000;
        let mut tr = SilenceTracker::new();
        tr.begin_recording();
        assert!(!tr.recording_frame(&tone(rate, 100, 0.02), rate));
        let (fired, _) = feed_silence(&mut tr, rate, 1_000);
        assert!(!fired);
        tr.break_silence();
        assert_eq!(tr.silent_ms, 0);
        assert!(tr.heard_voice);
        let (fired, _) = feed_silence(&mut tr, rate, 2_000);
        assert!(!fired);
        assert!(tr.silent_ms < ORPHAN_SILENCE_MS);
    }
}
