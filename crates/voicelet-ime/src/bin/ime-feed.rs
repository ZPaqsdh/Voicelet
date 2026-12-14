//! ime-feed — voicelet-ime 的测试投喂工具。
//!
//! 建命名管道 `\\.\pipe\VoiceletIme` 的若干实例，等 DLL 读线程连接后，
//! 把命令行文本按 `[u32 LE 长度][UTF-8]` 帧写给所有已连接实例。
//! 用法：ime-feed <文本> [--instances N] [--wait-ms 1200]

use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use windows::core::PCWSTR;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::{
    FlushFileBuffers, WriteFile, PIPE_ACCESS_OUTBOUND,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, NAMED_PIPE_MODE, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE,
    PIPE_WAIT,
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn main() {
    let mut text = String::new();
    let mut instances: usize = 30;
    let mut wait_ms: u64 = 1200;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == "--instances" {
            instances = args.next().and_then(|v| v.parse().ok()).unwrap_or(30);
        } else if a == "--wait-ms" {
            wait_ms = args.next().and_then(|v| v.parse().ok()).unwrap_or(1200);
        } else {
            if !text.is_empty() {
                text.push(' ');
            }
            text.push_str(&a);
        }
    }
    if text.is_empty() {
        eprintln!("usage: ime-feed <text> [--instances N] [--wait-ms MS]");
        std::process::exit(2);
    }

    let handles: Arc<Mutex<Vec<isize>>> = Arc::new(Mutex::new(Vec::new()));
    let connected = Arc::new(AtomicI32::new(0));
    let name = wide(r"\\.\pipe\VoiceletIme");

    for _ in 0..instances {
        let handles = handles.clone();
        let connected = connected.clone();
        let name = name.clone();
        std::thread::spawn(move || {
            let h = unsafe {
                CreateNamedPipeW(
                    PCWSTR(name.as_ptr()),
                    PIPE_ACCESS_OUTBOUND,
                    NAMED_PIPE_MODE(PIPE_TYPE_BYTE.0 | PIPE_READMODE_BYTE.0 | PIPE_WAIT.0),
                    windows::Win32::System::Pipes::PIPE_UNLIMITED_INSTANCES,
                    4096,
                    4096,
                    0,
                    None,
                )
            };
            if h.is_invalid() {
                return;
            }
            if unsafe { ConnectNamedPipe(h, None) }.is_ok() {
                if let Ok(mut g) = handles.lock() {
                    g.push(h.0 as isize);
                }
                connected.fetch_add(1, Ordering::SeqCst);
            }
            // 保持连接；进程退出时由系统关闭句柄。
            loop {
                std::thread::sleep(Duration::from_secs(600));
            }
        });
    }

    let deadline = std::time::Instant::now() + Duration::from_millis(wait_ms);
    while std::time::Instant::now() < deadline && connected.load(Ordering::SeqCst) == 0 {
        std::thread::sleep(Duration::from_millis(25));
    }
    // 再多等一点让其它实例也连上。
    std::thread::sleep(Duration::from_millis(150));

    let n = connected.load(Ordering::SeqCst);
    println!("ime-feed: {n} client(s) connected");
    if n == 0 {
        std::process::exit(3);
    }

    let bytes = text.as_bytes();
    let mut frame = Vec::with_capacity(4 + bytes.len());
    frame.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    frame.extend_from_slice(bytes);

    let list: Vec<isize> = handles.lock().map(|g| g.clone()).unwrap_or_default();
    let mut sent = 0;
    for h in list {
        let handle = HANDLE(h as *mut core::ffi::c_void);
        let r = unsafe {
            WriteFile(handle, Some(&frame), None, None).and_then(|_| FlushFileBuffers(handle))
        };
        if r.is_ok() {
            sent += 1;
        }
    }
    println!("ime-feed: sent to {sent}/{n} client(s): {text}");
    std::thread::sleep(Duration::from_millis(800));
}
