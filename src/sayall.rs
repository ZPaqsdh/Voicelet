//! SayAll 模式：不负责触发起录（起停始终由用户设置的热键信号驱动），
//! 只常驻监听 CABLE Output，维护 0.5 秒预录环和无帧看门狗。

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::audio::{MonitorFrame, Recorder};
use crate::{Cmd, Shared};

pub const PREROLL_MS: u32 = 500;
const RING_MS: u32 = 1000;
const NO_FRAME_REBUILD_MS: u64 = 3000;
const REBUILD_BACKOFF_MS: u64 = 5000;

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
    let mut last_frame = Instant::now();
    let mut stall_logged = false;
    let mut rebuild_after = Instant::now() + Duration::from_millis(REBUILD_BACKOFF_MS);
    let mut last_ring_rate = 0u32;
    let mut auto_last_alive: Option<Instant> = None;
    let mut auto_stop_sent = false;
    let mut auto_was_active = false;
    let mut auto_alive_frames: u32 = 0;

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
                let now = Instant::now();
                let auto = crate::AUTO_MODE.load(Ordering::SeqCst);
                if auto {
                    let level = crate::auto_frame_level(&frame.samples);
                    let loud = level >= crate::AUTO_SPEECH_LEVEL;
                    let alive = crate::auto_stream_is_alive(&frame.samples);
                    if alive {
                        auto_last_alive = Some(now);
                        auto_alive_frames = auto_alive_frames.saturating_add(1);
                    } else {
                        auto_alive_frames = 0;
                    }
                    // 新版 SayAll 不再写文本诊断日志：按键开始推流时 CABLE 从纯零变底噪，
                    // 用流起点唤醒就够快；响亮帧（loud）仍作即时兜底，连续非零帧防毛刺。
                    let wake = loud || auto_alive_frames >= crate::AUTO_ONSET_FRAMES;
                    let active = sh.rec_active.load(Ordering::SeqCst);
                    let busy = sh.rec_busy.load(Ordering::SeqCst);
                    // 不管由 SayAll 日志事件还是电平兜底起录，都以 rec_active 上升沿重置
                    // 音频流计时（两路共用一个全局冷却，不会连发 StartRec）。
                    if active && !auto_was_active {
                        auto_was_active = true;
                        auto_stop_sent = false;
                        auto_last_alive = Some(now);
                    } else if !active {
                        auto_was_active = false;
                    }
                    if crate::auto_should_start(auto, active, busy, wake)
                        && crate::auto_request_start(&tx)
                    {
                        slog(
                            &sh,
                            &format!(
                                "自动听音频流触发 start level={level:.3} frames={auto_alive_frames} loud={loud}"
                            ),
                        );
                    }
                    let zero_ms =
                        auto_last_alive.map_or(0, |at| now.duration_since(at).as_millis() as u64);
                    if crate::auto_should_stop(auto, active, auto_stop_sent, zero_ms) {
                        auto_stop_sent = true;
                        slog(
                            &sh,
                            &format!("自动听语音流结束（CABLE 归零 {zero_ms}ms）→ StopRec"),
                        );
                        let _ = tx.send(Cmd::StopRec);
                    }
                } else {
                    auto_last_alive = None;
                    auto_stop_sent = false;
                    auto_was_active = false;
                    auto_alive_frames = 0;
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                // 设备不再回调音频帧（暂停推流/睡眠）时看门狗兜底，不依赖最后电平。
                if crate::AUTO_MODE.load(Ordering::SeqCst)
                    && !auto_stop_sent
                    && sh.rec_active.load(Ordering::SeqCst)
                    && last_frame.elapsed() >= Duration::from_millis(crate::AUTO_FRAME_STALL_MS)
                {
                    auto_stop_sent = true;
                    slog(
                        &sh,
                        &format!("自动听无音频帧 {}ms → StopRec", crate::AUTO_FRAME_STALL_MS),
                    );
                    let _ = tx.send(Cmd::StopRec);
                }
                if !crate::AUTO_MODE.load(Ordering::SeqCst) {
                    auto_alive_frames = 0;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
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
}
