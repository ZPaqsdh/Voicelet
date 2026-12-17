//! Independent GPU worker thread + request/status plumbing for the main app.
//!
//! The main thread only holds a [`GpuPipeline`] handle and talks to the worker
//! through `mpsc`; the worker thread (`voicelet-gpu`) owns the wgpu device and
//! the [`Engine`], so a GPU failure (error or panic) only degrades the GPU
//! pipeline and never takes the process down.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::engine::Engine;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuState {
    /// 计算设备选了仅 CPU，或所选引擎不支持 GPU
    Disabled,
    /// 已启动但未加载任何模型
    Standby,
    /// 正在加载模型 / 探测 DX12 设备
    Warming,
    /// 引擎已加载，可处理识别
    Ready,
    /// 运行中出错（当前句已回退 CPU）；可重试
    Degraded,
    /// 没有可用的 DX12 设备，或模型文件缺失/加载失败
    Unavailable,
}

impl GpuState {
    pub fn as_str(self) -> &'static str {
        match self {
            GpuState::Disabled => "disabled",
            GpuState::Standby => "standby",
            GpuState::Warming => "warming",
            GpuState::Ready => "ready",
            GpuState::Degraded => "degraded",
            GpuState::Unavailable => "unavailable",
        }
    }
}

#[derive(Clone, Debug)]
pub struct GpuStatus {
    pub state: GpuState,
    pub adapter: String,
    pub reason: String,
}

impl Default for GpuStatus {
    fn default() -> Self {
        Self {
            state: GpuState::Standby,
            adapter: String::new(),
            reason: String::new(),
        }
    }
}

pub enum GpuRequest {
    Preload {
        engine: String,
        model_dir: PathBuf,
    },
    Recognize {
        id: u64,
        seq: u64,
        engine: String,
        samples: Vec<f32>,
        rate: u32,
        reply: Sender<GpuReply>,
    },
    Unload,
    Retry,
    Shutdown,
}

#[derive(Clone, Debug)]
pub enum GpuReply {
    Ready {
        engine: String,
        load_ms: u64,
    },
    Result {
        id: u64,
        seq: u64,
        text: String,
        tokens: Vec<String>,
        ms: u64,
    },
    Error {
        id: u64,
        seq: u64,
        msg: String,
    },
}

struct Shared {
    status: Mutex<GpuStatus>,
    version: AtomicU64,
    ready: AtomicBool,
}

/// Handle to the GPU worker thread. Cheap to clone via `Arc`, `Send + Sync`.
pub struct GpuPipeline {
    tx: Sender<GpuRequest>,
    shared: Arc<Shared>,
    next_id: AtomicU64,
}

impl GpuPipeline {
    /// Spawns the `voicelet-gpu` worker thread. Never fails: if the thread
    /// cannot start, requests fail to send and the pipeline stays not-ready.
    pub fn spawn() -> Self {
        let (tx, rx) = mpsc::channel();
        let shared = Arc::new(Shared {
            status: Mutex::new(GpuStatus::default()),
            version: AtomicU64::new(1),
            ready: AtomicBool::new(false),
        });
        let sh = shared.clone();
        let _ = std::thread::Builder::new()
            .name("voicelet-gpu".into())
            .spawn(move || worker_loop(rx, sh));
        Self {
            tx,
            shared,
            next_id: AtomicU64::new(1),
        }
    }

    pub fn preload(&self, engine: &str, model_dir: &Path) {
        let _ = self.tx.send(GpuRequest::Preload {
            engine: engine.to_string(),
            model_dir: model_dir.to_path_buf(),
        });
    }

    pub fn unload(&self) {
        let _ = self.tx.send(GpuRequest::Unload);
    }

    pub fn retry(&self) {
        let _ = self.tx.send(GpuRequest::Retry);
    }

    pub fn shutdown(&self) {
        let _ = self.tx.send(GpuRequest::Shutdown);
    }

    /// Queue one utterance for GPU recognition. The result (or error) arrives
    /// on the returned receiver; drop it to abandon the request.
    pub fn start_recognize(
        &self,
        seq: u64,
        engine: &str,
        samples: Vec<f32>,
        rate: u32,
    ) -> Option<Receiver<GpuReply>> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (reply_tx, reply_rx) = mpsc::channel();
        self.tx
            .send(GpuRequest::Recognize {
                id,
                seq,
                engine: engine.to_string(),
                samples,
                rate,
                reply: reply_tx,
            })
            .ok()?;
        Some(reply_rx)
    }

    pub fn status(&self) -> GpuStatus {
        self.shared
            .status
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    /// Monotonic status version; bump on every state change (poll to push UI).
    pub fn version(&self) -> u64 {
        self.shared.version.load(Ordering::Acquire)
    }

    pub fn is_ready(&self) -> bool {
        self.shared.ready.load(Ordering::Acquire)
    }
}

impl Drop for GpuPipeline {
    fn drop(&mut self) {
        self.shutdown();
    }
}

struct Worker {
    shared: Arc<Shared>,
    engine: Option<Engine>,
    loaded: Option<(String, PathBuf)>,
    last_spec: Option<(String, PathBuf)>,
    adapter: String,
}

fn short_msg(s: &str) -> String {
    let line = s.lines().next().unwrap_or("").trim();
    line.chars().take(200).collect()
}

impl Worker {
    fn publish(&self, state: GpuState, reason: &str) {
        let mut g = match self.shared.status.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        if g.state == state && g.adapter == self.adapter && g.reason == reason {
            return;
        }
        g.state = state;
        g.adapter = self.adapter.clone();
        g.reason = reason.to_string();
        self.shared
            .ready
            .store(state == GpuState::Ready, Ordering::Release);
        self.shared.version.fetch_add(1, Ordering::AcqRel);
    }

    fn drop_engine(&mut self) {
        self.engine = None;
        self.loaded = None;
    }

    fn try_load(&mut self, engine: &str, model_dir: &Path) {
        if engine != "qwen" {
            self.drop_engine();
            self.adapter.clear();
            self.publish(GpuState::Disabled, "GPU 加速仅支持 Qwen3-ASR");
            return;
        }
        let spec = (engine.to_string(), model_dir.to_path_buf());
        if self.engine.is_some() && self.loaded.as_ref() == Some(&spec) {
            return;
        }
        self.drop_engine();
        self.adapter.clear();
        self.publish(GpuState::Warming, "");
        let t0 = Instant::now();
        let res = catch_unwind(AssertUnwindSafe(|| Engine::load(model_dir)));
        match res {
            Ok(Ok(eng)) => {
                self.adapter = eng.adapter_info();
                let _load_ms = t0.elapsed().as_millis() as u64;
                self.engine = Some(eng);
                self.loaded = Some(spec);
                self.publish(GpuState::Ready, "");
            }
            Ok(Err(e)) => {
                self.publish(GpuState::Unavailable, &short_msg(&format!("{e:#}")));
            }
            Err(_) => {
                self.publish(GpuState::Degraded, "GPU 加载时崩溃（已隔离）");
            }
        }
    }

    fn handle_preload(&mut self, engine: String, model_dir: PathBuf) {
        self.last_spec = Some((engine.clone(), model_dir.clone()));
        self.try_load(&engine, &model_dir);
    }

    fn handle_unload(&mut self) {
        let st = self
            .shared
            .status
            .lock()
            .map(|g| g.state)
            .unwrap_or(GpuState::Standby);
        if st == GpuState::Standby && self.engine.is_none() && self.loaded.is_none() {
            return;
        }
        self.drop_engine();
        // 卸载后不再按旧 spec 惰性重载（配置已切走）；重试由调用方重新 Preload。
        self.last_spec = None;
        self.adapter.clear();
        self.publish(GpuState::Standby, "");
    }

    fn handle_retry(&mut self) {
        match self.last_spec.clone() {
            Some((engine, dir)) => self.try_load(&engine, &dir),
            None => self.publish(GpuState::Standby, ""),
        }
    }

    fn fail_reply(reply: &Sender<GpuReply>, id: u64, seq: u64, msg: &str) {
        let _ = reply.send(GpuReply::Error {
            id,
            seq,
            msg: msg.to_string(),
        });
    }

    fn handle_recognize(
        &mut self,
        id: u64,
        seq: u64,
        engine: String,
        samples: &[f32],
        rate: u32,
        reply: Sender<GpuReply>,
    ) {
        let t0 = Instant::now();
        if rate != 16000 {
            Self::fail_reply(
                &reply,
                id,
                seq,
                &format!("GPU 需要 16000Hz 采样，收到 {rate}"),
            );
            return;
        }
        if engine != "qwen" {
            Self::fail_reply(&reply, id, seq, "GPU 仅支持 Qwen3-ASR");
            return;
        }
        if self.engine.is_none() {
            match self.last_spec.clone() {
                Some((spec_engine, dir)) if spec_engine == engine => {
                    self.try_load(&spec_engine, &dir);
                }
                _ => {
                    Self::fail_reply(&reply, id, seq, "GPU 引擎未加载");
                    return;
                }
            }
        }
        let Some(eng) = self.engine.as_mut() else {
            Self::fail_reply(&reply, id, seq, "GPU 未就绪");
            return;
        };
        let res = catch_unwind(AssertUnwindSafe(|| eng.transcribe(samples)));
        match res {
            Ok(Ok(tr)) => {
                let ms = t0.elapsed().as_millis() as u64;
                let _ = reply.send(GpuReply::Result {
                    id,
                    seq,
                    text: tr.text,
                    tokens: tr.tokens,
                    ms,
                });
            }
            Ok(Err(e)) => {
                let msg = short_msg(&format!("{e:#}"));
                self.drop_engine();
                self.publish(GpuState::Degraded, &msg);
                Self::fail_reply(&reply, id, seq, &msg);
            }
            Err(_) => {
                self.drop_engine();
                self.publish(GpuState::Degraded, "GPU 推理时崩溃（已隔离）");
                Self::fail_reply(&reply, id, seq, "GPU 推理时崩溃（已隔离）");
            }
        }
    }
}

fn worker_loop(rx: Receiver<GpuRequest>, shared: Arc<Shared>) {
    let mut w = Worker {
        shared,
        engine: None,
        loaded: None,
        last_spec: None,
        adapter: String::new(),
    };
    while let Ok(req) = rx.recv() {
        match req {
            GpuRequest::Preload { engine, model_dir } => w.handle_preload(engine, model_dir),
            GpuRequest::Recognize {
                id,
                seq,
                engine,
                samples,
                rate,
                reply,
            } => w.handle_recognize(id, seq, engine, &samples, rate, reply),
            GpuRequest::Unload => w.handle_unload(),
            GpuRequest::Retry => w.handle_retry(),
            GpuRequest::Shutdown => break,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn wait_state(p: &GpuPipeline, want: GpuState) -> GpuStatus {
        for _ in 0..200 {
            let st = p.status();
            if st.state == want {
                return st;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        p.status()
    }

    #[test]
    fn spawns_in_standby_and_counts_version_bumps() {
        let p = GpuPipeline::spawn();
        assert_eq!(p.status().state, GpuState::Standby);
        assert!(!p.is_ready());
        let v0 = p.version();
        p.unload();
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(
            p.version(),
            v0,
            "unload while already standby must not bump"
        );
        p.shutdown();
    }

    #[test]
    fn non_qwen_engine_is_disabled() {
        let p = GpuPipeline::spawn();
        p.preload("sensevoice", Path::new("Z:/no/such/dir"));
        let st = wait_state(&p, GpuState::Disabled);
        assert_eq!(st.state, GpuState::Disabled);
        assert!(st.reason.contains("Qwen"));
        assert!(!p.is_ready());
        p.shutdown();
    }

    #[test]
    fn missing_model_dir_is_unavailable_then_recovers_on_retry() {
        let p = GpuPipeline::spawn();
        p.preload("qwen", Path::new("Z:/definitely/missing/qwen-model"));
        let st = wait_state(&p, GpuState::Unavailable);
        assert_eq!(st.state, GpuState::Unavailable);
        assert!(!st.reason.is_empty());
        assert!(!p.is_ready());
        p.retry();
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(p.status().state, GpuState::Unavailable);
        p.unload();
        let st = wait_state(&p, GpuState::Standby);
        assert_eq!(st.state, GpuState::Standby);
        p.shutdown();
    }

    #[test]
    fn recognize_errors_when_not_loaded() {
        let p = GpuPipeline::spawn();
        let rx = p
            .start_recognize(7, "qwen", vec![0.0; 1600], 16000)
            .unwrap();
        match rx.recv_timeout(Duration::from_secs(2)).unwrap() {
            GpuReply::Error { seq, msg, .. } => {
                assert_eq!(seq, 7);
                assert!(!msg.is_empty());
            }
            other => panic!("unexpected reply {other:?}"),
        }
        let rx = p.start_recognize(8, "qwen", vec![0.0; 1600], 8000).unwrap();
        match rx.recv_timeout(Duration::from_secs(2)).unwrap() {
            GpuReply::Error { seq, msg, .. } => {
                assert_eq!(seq, 8);
                assert!(msg.contains("16000"));
            }
            other => panic!("unexpected reply {other:?}"),
        }
        p.shutdown();
    }
}
