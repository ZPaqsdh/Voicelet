use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug)]
pub struct AudioChunk {
    pub seq: u64,
    pub samples: Vec<f32>,
}

/// SayAll 监听帧：录音器常开采集时交给 sayall 线程做预录环/静音兜底。
#[derive(Clone, Debug)]
pub struct MonitorFrame {
    pub gen: u64,
    pub rate: u32,
    pub samples: Vec<f32>,
}

struct Capture {
    recording: bool,
    buf: Vec<f32>,
}

pub struct Recorder {
    /// 持有流句柄，drop 即停止采集
    #[allow(dead_code)]
    stream: cpal::Stream,
    capture: Arc<Mutex<Capture>>,
    /// 实时预览 tap：录音回调只 try_send，绝不阻塞声卡线程。
    tap: Arc<Mutex<Option<SyncSender<AudioChunk>>>>,
    tap_seq: Arc<AtomicU64>,
    /// 长音频分段 tap；与预览 tap 独立，只在无预览模式使用。
    seg_tap: Arc<Mutex<Option<SyncSender<AudioChunk>>>>,
    seg_seq: Arc<AtomicU64>,
    /// SayAll 监听 tap：未录音时也持续把音频送给预录线程。
    monitor: Arc<Mutex<Option<(u64, SyncSender<MonitorFrame>)>>>,
    monitor_on: Arc<AtomicBool>,
    dropped: Arc<AtomicU64>,
    monitor_dropped: Arc<AtomicU64>,
    pub rate: u32,
    /// 创建时使用的设备偏好（配置原值），用于判断"设置里换了设备"
    pub pref: String,
    /// 实际打开的设备名（SayAll 模式只允许 CABLE Output 挂监听）
    pub device_name: String,
}

pub fn list_input_devices() -> Vec<String> {
    let host = cpal::default_host();
    match host.input_devices() {
        Ok(it) => it
            .filter_map(|d| d.description().ok().map(|x| x.name().to_string()))
            .collect(),
        Err(_) => vec![],
    }
}

fn pick_device(dev_pref: &str, allow_default: bool) -> anyhow::Result<(cpal::Device, String)> {
    let host = cpal::default_host();
    let want = match dev_pref {
        "cable" => "CABLE Output",
        "usb" => "USB Audio",
        "realtek" => "Realtek",
        other => other,
    };
    if let Ok(it) = host.input_devices() {
        for d in it {
            if let Ok(desc) = d.description() {
                let name = desc.name().to_string();
                if name.contains(want) {
                    return Ok((d, name));
                }
            }
        }
    }
    if allow_default {
        let d = host
            .default_input_device()
            .ok_or_else(|| anyhow::anyhow!("无可用输入设备"))?;
        let name = d
            .description()
            .map(|x| x.name().to_string())
            .unwrap_or_else(|_| "默认设备".into());
        return Ok((d, name));
    }
    anyhow::bail!("未找到输入设备：{dev_pref}")
}

impl Recorder {
    pub fn new(dev_pref: &str) -> anyhow::Result<Self> {
        Self::build(dev_pref, true)
    }

    /// 连接自检：只按所选设备打开，不回退默认设备；打开后立即释放。
    pub fn probe(dev_pref: &str) -> anyhow::Result<()> {
        drop(Self::build(dev_pref, false)?);
        Ok(())
    }

    fn build(dev_pref: &str, allow_default: bool) -> anyhow::Result<Self> {
        let (device, device_name) = pick_device(dev_pref, allow_default)?;
        let supported = device.default_input_config()?;
        let rate = supported.sample_rate();
        let channels = supported.channels() as usize;
        let fmt = supported.sample_format();
        let cfg = cpal::StreamConfig {
            channels: channels as u16,
            sample_rate: rate,
            buffer_size: cpal::BufferSize::Default,
        };
        let capture = Arc::new(Mutex::new(Capture {
            recording: false,
            buf: Vec::<f32>::new(),
        }));
        let tap = Arc::new(Mutex::new(None::<SyncSender<AudioChunk>>));
        let tap_seq = Arc::new(AtomicU64::new(0));
        let seg_tap = Arc::new(Mutex::new(None::<SyncSender<AudioChunk>>));
        let seg_seq = Arc::new(AtomicU64::new(0));
        let monitor = Arc::new(Mutex::new(None::<(u64, SyncSender<MonitorFrame>)>));
        let monitor_on = Arc::new(AtomicBool::new(false));
        let dropped = Arc::new(AtomicU64::new(0));
        let monitor_dropped = Arc::new(AtomicU64::new(0));
        let c2 = capture.clone();
        let t2 = tap.clone();
        let t3 = tap_seq.clone();
        let t4 = seg_tap.clone();
        let t5 = seg_seq.clone();
        let d3 = dropped.clone();
        let m2 = monitor.clone();
        let m_on2 = monitor_on.clone();
        let md2 = monitor_dropped.clone();
        let err_fn = |e| eprintln!("audio stream error: {e}");
        let push = move |data: &[f32]| {
            let rec_on = c2.lock().unwrap().recording;
            let mon_on = m_on2.load(Ordering::Relaxed);
            if !rec_on && !mon_on {
                return;
            }
            let mono: Vec<f32> = if channels == 1 {
                data.to_vec()
            } else {
                data.chunks(channels)
                    .map(|ch| ch.iter().sum::<f32>() / channels as f32)
                    .collect()
            };
            if rec_on {
                c2.lock().unwrap().buf.extend_from_slice(&mono);
                if let Some(tx) = t2.lock().unwrap().as_ref() {
                    let chunk = AudioChunk {
                        seq: t3.load(Ordering::Relaxed),
                        samples: mono.clone(),
                    };
                    if tx.try_send(chunk).is_err() {
                        d3.fetch_add(1, Ordering::Relaxed);
                    }
                }
                if let Some(tx) = t4.lock().unwrap().as_ref() {
                    let chunk = AudioChunk {
                        seq: t5.load(Ordering::Relaxed),
                        samples: mono.clone(),
                    };
                    if tx.try_send(chunk).is_err() {
                        d3.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
            if mon_on {
                if let Some((gen, tx)) = m2.lock().unwrap().as_ref() {
                    let frame = MonitorFrame {
                        gen: *gen,
                        rate,
                        samples: mono,
                    };
                    if tx.try_send(frame).is_err() {
                        md2.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
        };
        let stream = match fmt {
            cpal::SampleFormat::F32 => {
                device.build_input_stream(cfg, move |d: &[f32], _| push(d), err_fn, None)?
            }
            cpal::SampleFormat::I16 => device.build_input_stream(
                cfg,
                move |d: &[i16], _| {
                    let v: Vec<f32> = d.iter().map(|&s| s as f32 / 32768.0).collect();
                    push(&v);
                },
                err_fn,
                None,
            )?,
            cpal::SampleFormat::U16 => device.build_input_stream(
                cfg,
                move |d: &[u16], _| {
                    let v: Vec<f32> = d.iter().map(|&s| (s as f32 - 32768.0) / 32768.0).collect();
                    push(&v);
                },
                err_fn,
                None,
            )?,
            other => anyhow::bail!("不支持的采样格式 {other:?}"),
        };
        stream.play()?;
        Ok(Self {
            stream,
            capture,
            tap,
            tap_seq,
            seg_tap,
            seg_seq,
            monitor,
            monitor_on,
            dropped,
            monitor_dropped,
            rate,
            pref: dev_pref.to_string(),
            device_name,
        })
    }
    pub fn set_tap(&self, tx: Option<SyncSender<AudioChunk>>, seq: u64) {
        self.tap_seq.store(seq, Ordering::Relaxed);
        *self.tap.lock().unwrap() = tx;
    }
    pub fn set_seg_tap(&self, tx: Option<SyncSender<AudioChunk>>, seq: u64) {
        self.seg_seq.store(seq, Ordering::Relaxed);
        *self.seg_tap.lock().unwrap() = tx;
    }
    /// 挂/摘 SayAll 监听 tap（gen 用于丢弃换代前的帧）。
    pub fn set_monitor(&self, gen: u64, tx: Option<SyncSender<MonitorFrame>>) {
        match tx {
            Some(t) => {
                *self.monitor.lock().unwrap() = Some((gen, t));
                self.monitor_on.store(true, Ordering::Relaxed);
            }
            None => {
                self.monitor_on.store(false, Ordering::Relaxed);
                *self.monitor.lock().unwrap() = None;
            }
        }
    }
    pub fn monitor_enabled(&self) -> bool {
        self.monitor_on.load(Ordering::Relaxed)
    }
    pub fn take_dropped(&self) -> u64 {
        self.dropped.swap(0, Ordering::Relaxed)
    }
    pub fn take_monitor_dropped(&self) -> u64 {
        self.monitor_dropped.swap(0, Ordering::Relaxed)
    }
    pub fn start(&self) {
        self.start_with_preroll(&[]);
    }
    /// 原子地「用预录填充缓冲并开始录音」，避免起录瞬间丢首块/顺序反了。
    pub fn start_with_preroll(&self, seed: &[f32]) {
        let mut c = self.capture.lock().unwrap();
        c.buf.clear();
        c.buf.extend_from_slice(seed);
        c.recording = true;
    }
    pub fn stop(&self) -> Vec<f32> {
        let mut c = self.capture.lock().unwrap();
        c.recording = false;
        c.buf.clone()
    }
    pub fn is_recording(&self) -> bool {
        self.capture.lock().unwrap().recording
    }

    /// 首启麦克风检测：按所选设备严格打开，采一小段，返回 0..1 峰值。
    /// 不复用正式录音状态，避免和热键/语音条抢同一段流。
    pub fn measure_peak(dev_pref: &str, ms: u64) -> anyhow::Result<f32> {
        let r = Self::build(dev_pref, false)?;
        r.start();
        std::thread::sleep(std::time::Duration::from_millis(ms));
        let samples = r.stop();
        let peak = samples.iter().fold(0.0f32, |m, &v| m.max(v.abs()));
        Ok((peak * 3.0).min(1.0))
    }
    /// 当前录音电平 0..1（供 UI 波形）；只取最近约 10ms（48k 下 480 点），
    /// 窗口太长会把波形拖成"慢半拍"。
    pub fn level(&self) -> f32 {
        let c = self.capture.lock().unwrap();
        recent_level(&c.buf, self.rate)
    }
}

/// 只看最近约 10ms（按设备采样率换算）：语音一停，电平马上归零，波形不残留。
fn recent_level(samples: &[f32], rate: u32) -> f32 {
    let n = samples.len();
    if n == 0 {
        return 0.0;
    }
    let win = ((rate as usize) / 100).clamp(80, 4800);
    rms_level(&samples[n.saturating_sub(win)..])
}

fn rms_level(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let rms = (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt();
    (rms * 3.0).min(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rms_level_silence_and_signal() {
        assert_eq!(rms_level(&[]), 0.0);
        assert_eq!(rms_level(&[0.0; 1600]), 0.0);
        assert!(rms_level(&[0.1; 1600]) > 0.2);
        assert!(rms_level(&[0.001; 1600]) < 0.01);
    }

    #[test]
    fn rms_level_short_slice_does_not_panic() {
        assert!(rms_level(&[0.2]) > 0.0);
    }

    #[test]
    fn recent_level_uses_last_10ms_only() {
        // 旧信号响、最近 10ms 静音：电平必须归零（不留尾）
        let mut v = vec![0.9f32; 9600];
        v.extend(std::iter::repeat(0.0).take(4800));
        assert_eq!(recent_level(&v, 48000), 0.0);
        // 最近 10ms 有声音：立即拉起
        let mut w = vec![0.0f32; 4800];
        w.extend(std::iter::repeat(0.9).take(480));
        assert!(recent_level(&w, 48000) > 0.2);
    }
}
