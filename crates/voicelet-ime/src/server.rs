//! 命名管道服务端（Voicelet 主程序用）。
//!
//! 协议（双向）：
//! - 客户端（各宿主进程里的 TSF DLL 读线程）连接后先写 4 字节 `[pid LE]`（hello）。
//! - 服务端发文本帧：`[u32 LE len][utf8 bytes]`；随后读 1 字节 ack（1=成功，0=失败）。
//!
//! 注意（踩过的坑）：服务端管道是同步句柄，同一句柄上不能一边挂着阻塞的 ReadFile 一边
//! WriteFile —— Windows 会把同步 I/O 串行化，两边互相等死。所以连接线程只做
//! ConnectNamedPipe + 读 hello，之后不保持读操作；`deliver_to_pid` 自己按顺序
//! “写帧 → PeekNamedPipe 轮询 → ReadFile 读 ack”。多个宿主进程靠并发多个监听实例支持。

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Storage::FileSystem::{
    FlushFileBuffers, ReadFile, WriteFile, PIPE_ACCESS_DUPLEX,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PeekNamedPipe, NAMED_PIPE_MODE,
    PIPE_READMODE_BYTE, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};

use crate::PIPE_NAME;

const MAX_WAITING: usize = 32;

struct Conn {
    handle: isize,
}

struct Inner {
    conns: Mutex<HashMap<u32, Arc<Conn>>>,
    deliver: Mutex<()>,
}

/// 命名管道服务端句柄（轻量，可放静态）。
pub struct PipeServer {
    inner: Arc<Inner>,
}

impl PipeServer {
    /// 后台启动 accept 线程（循环建管道实例、等客户端连接、登记 pid）。
    pub fn start() -> PipeServer {
        let inner = Arc::new(Inner {
            conns: Mutex::new(HashMap::new()),
            deliver: Mutex::new(()),
        });
        let accept_inner = inner.clone();
        let _ = std::thread::Builder::new()
            .name("voicelet-ime-accept".into())
            .spawn(move || accept_loop(accept_inner));
        PipeServer { inner }
    }

    /// 当前已连接的客户端 pid 列表（调试/日志用）。
    pub fn connected_pids(&self) -> Vec<u32> {
        self.inner
            .conns
            .lock()
            .map(|m| m.keys().cloned().collect())
            .unwrap_or_default()
    }

    /// 等指定 pid 的客户端连上（最多等 `timeout`）。
    pub fn wait_client(&self, pid: u32, timeout: Duration) -> bool {
        let start = Instant::now();
        loop {
            if self
                .inner
                .conns
                .lock()
                .map(|m| m.contains_key(&pid))
                .unwrap_or(false)
            {
                return true;
            }
            if start.elapsed() >= timeout {
                return false;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn drop_conn_for(&self, pid: u32, h_raw: isize) {
        if let Ok(mut m) = self.inner.conns.lock() {
            let same = m.get(&pid).map(|c| c.handle == h_raw).unwrap_or(false);
            if same {
                m.remove(&pid);
            }
        }
        let h = HANDLE(h_raw as *mut core::ffi::c_void);
        unsafe {
            let _ = DisconnectNamedPipe(h);
            let _ = CloseHandle(h);
        }
    }

    /// 给指定 pid 的客户端发一帧文本，并等它回 ack。
    /// 客户端没连上（`wait_client` 超时）或没回 ack（`wait_ack` 超时）都返回 false。
    pub fn deliver_to_pid(
        &self,
        pid: u32,
        text: &str,
        wait_client: Duration,
        wait_ack: Duration,
    ) -> bool {
        let _serial = self.inner.deliver.lock();
        if !self.wait_client(pid, wait_client) {
            return false;
        }
        let conn = match self
            .inner
            .conns
            .lock()
            .ok()
            .and_then(|m| m.get(&pid).cloned())
        {
            Some(c) => c,
            None => return false,
        };
        let h_raw = conn.handle;
        let handle = HANDLE(h_raw as *mut core::ffi::c_void);
        let bytes = text.as_bytes();
        let mut frame = Vec::with_capacity(4 + bytes.len());
        frame.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        frame.extend_from_slice(bytes);
        let w = unsafe {
            WriteFile(handle, Some(&frame), None, None).and_then(|_| FlushFileBuffers(handle))
        };
        if w.is_err() {
            self.drop_conn_for(pid, h_raw);
            return false;
        }
        // 等 ack：PeekNamedPipe 轮询，超时则断开这条连接（客户端会重连）
        let deadline = Instant::now() + wait_ack;
        loop {
            let mut avail = 0u32;
            let pk = unsafe { PeekNamedPipe(handle, None, 0, None, Some(&mut avail), None) };
            if pk.is_err() {
                self.drop_conn_for(pid, h_raw);
                return false;
            }
            if avail >= 1 {
                break;
            }
            if Instant::now() >= deadline {
                self.drop_conn_for(pid, h_raw);
                return false;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let mut ack = [0u8; 1];
        let mut nread = 0u32;
        let r = unsafe { ReadFile(handle, Some(&mut ack), Some(&mut nread), None) };
        if r.is_err() || nread != 1 {
            self.drop_conn_for(pid, h_raw);
            return false;
        }
        ack[0] == 1
    }
}

fn accept_loop(inner: Arc<Inner>) {
    let name = crate::wide(PIPE_NAME);
    let waiting = Arc::new(AtomicUsize::new(0));
    loop {
        if waiting.load(Ordering::SeqCst) >= MAX_WAITING {
            std::thread::sleep(Duration::from_millis(50));
            continue;
        }
        let h = unsafe {
            CreateNamedPipeW(
                PCWSTR(name.as_ptr()),
                PIPE_ACCESS_DUPLEX,
                NAMED_PIPE_MODE(PIPE_TYPE_BYTE.0 | PIPE_READMODE_BYTE.0 | PIPE_WAIT.0),
                PIPE_UNLIMITED_INSTANCES,
                65536,
                4096,
                0,
                None,
            )
        };
        if h.is_invalid() {
            std::thread::sleep(Duration::from_millis(300));
            continue;
        }
        waiting.fetch_add(1, Ordering::SeqCst);
        let inner2 = inner.clone();
        let waiting2 = waiting.clone();
        let h_raw = h.0 as isize;
        let spawned = std::thread::Builder::new()
            .name("voicelet-ime-conn".into())
            .spawn(move || {
                serve_conn(inner2, HANDLE(h_raw as *mut core::ffi::c_void), waiting2);
            });
        if spawned.is_err() {
            waiting.fetch_sub(1, Ordering::SeqCst);
            unsafe {
                let _ = CloseHandle(HANDLE(h_raw as *mut core::ffi::c_void));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

/// 一个监听实例被连上后的收尾：读 hello 登记 pid。读完后此线程退出，
/// 之后该句柄的 I/O（写帧 + 读 ack）只在 `deliver_to_pid` 里串行进行。
fn serve_conn(inner: Arc<Inner>, h: HANDLE, waiting: Arc<AtomicUsize>) {
    let h_raw = h.0 as isize;
    let connected = match unsafe { ConnectNamedPipe(h, None) } {
        Ok(()) => true,
        Err(e) => ((e.code().0 as u32) & 0xFFFF) == 535, // ERROR_PIPE_CONNECTED
    };
    waiting.fetch_sub(1, Ordering::SeqCst);
    if !connected {
        unsafe {
            let _ = CloseHandle(h);
        }
        return;
    }
    // hello: 4 字节 pid
    let mut pid_buf = [0u8; 4];
    let mut nread = 0u32;
    let r = unsafe { ReadFile(h, Some(&mut pid_buf), Some(&mut nread), None) };
    if r.is_err() || nread != 4 {
        unsafe {
            let _ = DisconnectNamedPipe(h);
            let _ = CloseHandle(h);
        }
        return;
    }
    let pid = u32::from_le_bytes(pid_buf);
    let conn = Arc::new(Conn { handle: h_raw });
    let old = match inner.conns.lock() {
        Ok(mut m) => m.insert(pid, conn),
        Err(_) => None,
    };
    if let Some(o) = old {
        // 同一 pid 的新连接替换旧连接
        let oh = HANDLE(o.handle as *mut core::ffi::c_void);
        unsafe {
            let _ = DisconnectNamedPipe(oh);
            let _ = CloseHandle(oh);
        }
    }
}
