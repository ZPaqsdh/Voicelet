//! 计算设备路由（薄层）：CPU 离线 worker（offline_worker，保持不动）与 GPU 管线（voicelet-gpu）之间。
//!
//! - `settings.compute`: `auto` / `cpu` / `gpu`；只有 Qwen3-ASR 0.6B 有 GPU 引擎，其它引擎始终走 CPU。
//! - GPU 未就绪：本句直接走 CPU（同时由调用方催 GPU 预热）。
//! - GPU 失败 / 超时 / 断开：当前句自动改派 CPU；CPU 永远可用。

use std::path::Path;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use voicelet_gpu::service::GpuReply;

pub use voicelet_gpu::service::{GpuPipeline, GpuState};

use crate::offline_worker;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Cpu,
    Gpu,
}

impl Source {
    pub fn as_str(self) -> &'static str {
        match self {
            Source::Cpu => "cpu",
            Source::Gpu => "gpu",
        }
    }
}

/// 统一后的定稿结果（CPU / GPU 同形）。
pub enum FinalReply {
    Ok {
        seq: u64,
        text: offline_worker::OfflineText,
        elapsed_ms: u64,
    },
    Err {
        seq: u64,
        msg: String,
        elapsed_ms: u64,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub enum WaitErr {
    Timeout,
    Disconnected,
}

/// 一次离线定稿的接收端（CPU 离线 worker 或 GPU 管线）。
pub enum FinalRx {
    Cpu(Receiver<offline_worker::Reply>),
    Gpu(Receiver<GpuReply>),
}

impl FinalRx {
    pub fn recv_timeout(&self, timeout: Duration) -> Result<FinalReply, WaitErr> {
        match self {
            FinalRx::Cpu(rx) => match rx.recv_timeout(timeout) {
                Ok(offline_worker::Reply::Ok {
                    seq,
                    text,
                    elapsed_ms,
                }) => Ok(FinalReply::Ok {
                    seq,
                    text,
                    elapsed_ms,
                }),
                Ok(offline_worker::Reply::Err {
                    seq,
                    msg,
                    elapsed_ms,
                }) => Ok(FinalReply::Err {
                    seq,
                    msg,
                    elapsed_ms,
                }),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Err(WaitErr::Timeout),
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Err(WaitErr::Disconnected),
            },
            FinalRx::Gpu(rx) => match rx.recv_timeout(timeout) {
                Ok(GpuReply::Result {
                    seq,
                    text,
                    tokens,
                    ms,
                    ..
                }) => Ok(FinalReply::Ok {
                    seq,
                    text: offline_worker::OfflineText {
                        text,
                        tokens,
                        timestamps: Vec::new(),
                        ms,
                        engine: "qwen".into(),
                    },
                    elapsed_ms: ms,
                }),
                Ok(GpuReply::Error { seq, msg, .. }) => Ok(FinalReply::Err {
                    seq,
                    msg,
                    elapsed_ms: 0,
                }),
                Ok(GpuReply::Ready { .. }) => Err(WaitErr::Disconnected),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Err(WaitErr::Timeout),
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Err(WaitErr::Disconnected),
            },
        }
    }
}

/// 本句是否尝试 GPU：引擎能力表 gpu=true（当前仅 Qwen3-ASR）且 GPU 线程已就绪。
pub fn use_gpu(compute: &str, engine: &str, gpu_ready: bool) -> bool {
    compute != "cpu" && crate::download::supports_gpu(engine) && gpu_ready
}

/// 设置/引擎是否允许启用 GPU（决定预热与惰性加载）。
pub fn gpu_allowed(compute: &str, engine: &str) -> bool {
    compute != "cpu" && crate::download::supports_gpu(engine)
}

/// 在模型根目录里找到引擎对应的模型子目录，再请求 GPU 预加载；找不到模型就卸载待机。
pub fn preload_engine(sh: &crate::Shared, engine: &str, models_root: &Path) -> bool {
    match crate::download::find_model(engine, models_root) {
        Some(dir) => {
            sh.gpu.preload(engine, &dir);
            true
        }
        None => {
            sh.gpu.unload();
            false
        }
    }
}

/// 首次使用/开始录音时按需拉起 GPU 引擎：不看 preload_models（对应离线 CPU 在 StartRec 的按需 preload）。
pub fn ensure_preload(sh: &crate::Shared, engine: &str, model_dir: &Path) {
    let compute = sh.cfg.lock().unwrap().settings.compute.clone();
    if gpu_allowed(&compute, engine) {
        preload_engine(sh, engine, model_dir);
    } else {
        sh.gpu.unload();
    }
}

/// 按当前配置（compute / preload_models / engine）同步 GPU 预加载状态。
/// 调用点与离线 CPU 预加载一致：启动、预览就绪、设置保存、下载完成、开始录音。
pub fn sync_preload(sh: &crate::Shared, engine: &str, model_dir: &Path) {
    let (preload, compute) = {
        let g = sh.cfg.lock().unwrap();
        (g.settings.preload_models, g.settings.compute.clone())
    };
    if preload && gpu_allowed(&compute, engine) {
        preload_engine(sh, engine, model_dir);
    } else {
        sh.gpu.unload();
    }
}

/// 一句离线定稿的等待上下文：支持 GPU 失败时改派 CPU 后继续等同一句。
pub struct FinalJob {
    rx: FinalRx,
    pub source: Source,
    pub engine: String,
    t0: Instant,
    budget_ms: u64,
}

impl FinalJob {
    pub fn new(rx: FinalRx, source: Source, engine: &str, budget_ms: u64) -> Self {
        Self {
            rx,
            source,
            engine: engine.to_string(),
            t0: Instant::now(),
            budget_ms,
        }
    }

    pub fn elapsed(&self) -> Duration {
        self.t0.elapsed()
    }

    /// 等待结果。`cpu_fallback` 在 GPU 出错 / 超时 / 断开时被调用一次，返回改派后的
    /// CPU 接收端；给它新的完整预算（老预算已耗尽或已失败）。返回（结果, 最终使用的管线）。
    pub fn wait(
        &mut self,
        mut cpu_fallback: impl FnMut(&str) -> Option<FinalRx>,
    ) -> (Result<FinalReply, WaitErr>, Source) {
        loop {
            let remaining = Duration::from_millis(self.budget_ms).saturating_sub(self.t0.elapsed());
            let res = self.rx.recv_timeout(remaining);
            let gpu_failed =
                self.source == Source::Gpu && !matches!(res, Ok(FinalReply::Ok { .. }));
            if !gpu_failed {
                return (res, self.source);
            }
            let why = match &res {
                Ok(FinalReply::Err { msg, .. }) => format!("error: {msg}"),
                Err(WaitErr::Timeout) => format!("timeout budget={}ms", self.budget_ms),
                Err(WaitErr::Disconnected) => "worker disconnected".to_string(),
                Ok(FinalReply::Ok { .. }) => unreachable!("handled above"),
            };
            match cpu_fallback(&why) {
                Some(rx) => {
                    self.rx = rx;
                    self.source = Source::Cpu;
                    self.t0 = Instant::now();
                }
                None => return (res, Source::Gpu),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::sync::{Arc, Mutex};
    use std::thread;

    fn gpu_channel() -> (mpsc::Sender<GpuReply>, FinalRx) {
        let (tx, rx) = mpsc::channel();
        (tx, FinalRx::Gpu(rx))
    }

    fn cpu_ok_channel(seq: u64, text: &str) -> FinalRx {
        let (tx, rx) = mpsc::channel();
        let text = text.to_string();
        thread::spawn(move || {
            let _ = tx.send(offline_worker::Reply::Ok {
                seq,
                text: offline_worker::OfflineText {
                    text: text.clone(),
                    tokens: vec![text.clone()],
                    timestamps: vec![0.0],
                    ms: 5,
                    engine: "qwen".into(),
                },
                elapsed_ms: 6,
            });
        });
        FinalRx::Cpu(rx)
    }

    #[test]
    fn routing_rules() {
        assert!(use_gpu("auto", "qwen", true));
        assert!(use_gpu("gpu", "qwen", true));
        assert!(!use_gpu("auto", "qwen", false));
        assert!(!use_gpu("cpu", "qwen", true));
        assert!(!use_gpu("auto", "sensevoice", true));
        assert!(!use_gpu("gpu", "firered", true));
        assert!(gpu_allowed("auto", "qwen"));
        assert!(gpu_allowed("gpu", "qwen"));
        assert!(!gpu_allowed("cpu", "qwen"));
        assert!(!gpu_allowed("auto", "sensevoice"));
    }

    #[test]
    fn gpu_result_is_used_without_fallback() {
        let (tx, rx) = gpu_channel();
        tx.send(GpuReply::Result {
            id: 1,
            seq: 42,
            text: "继续。".into(),
            tokens: vec!["继续".into(), "。".into()],
            ms: 180,
        })
        .unwrap();
        let mut job = FinalJob::new(rx, Source::Gpu, "qwen", 500);
        let called = Arc::new(Mutex::new(0));
        let c = called.clone();
        let (res, src) = job.wait(|_| {
            *c.lock().unwrap() += 1;
            None
        });
        assert_eq!(src, Source::Gpu);
        assert!(*called.lock().unwrap() == 0);
        match res {
            Ok(FinalReply::Ok {
                seq,
                text,
                elapsed_ms,
            }) => {
                assert_eq!(seq, 42);
                assert_eq!(text.text, "继续。");
                assert_eq!(text.engine, "qwen");
                assert_eq!(elapsed_ms, 180);
            }
            _ => panic!("expected ok"),
        }
    }

    #[test]
    fn gpu_error_falls_back_to_cpu() {
        let (tx, rx) = gpu_channel();
        thread::spawn(move || {
            let _ = tx.send(GpuReply::Error {
                id: 1,
                seq: 7,
                msg: "device lost".into(),
            });
        });
        let mut job = FinalJob::new(rx, Source::Gpu, "qwen", 500);
        let called = Arc::new(Mutex::new(0));
        let c = called.clone();
        let (res, src) = job.wait(|why| {
            assert!(why.contains("device lost"), "why={why}");
            *c.lock().unwrap() += 1;
            Some(cpu_ok_channel(7, "CPU 兜底"))
        });
        assert_eq!(src, Source::Cpu);
        assert_eq!(*called.lock().unwrap(), 1);
        match res {
            Ok(FinalReply::Ok { seq, text, .. }) => {
                assert_eq!(seq, 7);
                assert_eq!(text.text, "CPU 兜底");
            }
            _ => panic!("expected cpu fallback ok"),
        }
    }

    #[test]
    fn gpu_timeout_falls_back_to_cpu() {
        let (_tx, rx) = gpu_channel(); // keep sender alive, never send
        let mut job = FinalJob::new(rx, Source::Gpu, "qwen", 30);
        let called = Arc::new(Mutex::new(0));
        let c = called.clone();
        let (res, src) = job.wait(|why| {
            assert!(why.contains("timeout"), "why={why}");
            *c.lock().unwrap() += 1;
            Some(cpu_ok_channel(9, "超时兜底"))
        });
        assert_eq!(src, Source::Cpu);
        assert_eq!(*called.lock().unwrap(), 1);
        match res {
            Ok(FinalReply::Ok { seq, text, .. }) => {
                assert_eq!(seq, 9);
                assert_eq!(text.text, "超时兜底");
            }
            _ => panic!("expected cpu fallback ok"),
        }
    }

    #[test]
    fn gpu_worker_disconnect_falls_back_to_cpu() {
        let (tx, rx) = gpu_channel();
        drop(tx); // worker died
        let mut job = FinalJob::new(rx, Source::Gpu, "qwen", 500);
        let called = Arc::new(Mutex::new(0));
        let c = called.clone();
        let (res, src) = job.wait(|why| {
            assert!(why.contains("disconnected"), "why={why}");
            *c.lock().unwrap() += 1;
            Some(cpu_ok_channel(11, "断开兜底"))
        });
        assert_eq!(src, Source::Cpu);
        assert_eq!(*called.lock().unwrap(), 1);
        assert!(matches!(res, Ok(FinalReply::Ok { seq: 11, .. })));
    }

    #[test]
    fn gpu_failure_without_cpu_returns_error() {
        let (tx, rx) = gpu_channel();
        thread::spawn(move || {
            let _ = tx.send(GpuReply::Error {
                id: 1,
                seq: 3,
                msg: "oom".into(),
            });
        });
        let mut job = FinalJob::new(rx, Source::Gpu, "qwen", 500);
        let (res, src) = job.wait(|_| None);
        assert_eq!(src, Source::Gpu);
        match res {
            Ok(FinalReply::Err { seq, msg, .. }) => {
                assert_eq!(seq, 3);
                assert_eq!(msg, "oom");
            }
            _ => panic!("expected gpu error passthrough"),
        }
    }

    #[test]
    fn cpu_error_is_not_retried() {
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let _ = tx.send(offline_worker::Reply::Err {
                seq: 5,
                msg: "cpu failed".into(),
                elapsed_ms: 4,
            });
        });
        let mut job = FinalJob::new(FinalRx::Cpu(rx), Source::Cpu, "qwen", 500);
        let called = Arc::new(Mutex::new(0));
        let c = called.clone();
        let (res, src) = job.wait(|_| {
            *c.lock().unwrap() += 1;
            None
        });
        assert_eq!(src, Source::Cpu);
        assert_eq!(*called.lock().unwrap(), 0);
        assert!(matches!(res, Ok(FinalReply::Err { seq: 5, .. })));
    }
}
