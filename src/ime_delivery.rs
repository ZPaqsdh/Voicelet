//! TSF 输入法式上屏：松手定稿后临时把系统输入法切到 Voicelet IME，经管道让目标进程的
//! TSF 文本服务提交文字，然后立刻切回用户原来的输入法；失败返回 false 让调用方走原路径。

use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use voicelet_ime as ime;
use voicelet_ime::server::PipeServer;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

static SERVER: OnceLock<PipeServer> = OnceLock::new();

fn log(root: &PathBuf, msg: &str) {
    let _ = crate::append_log(root, &format!("[{}] {msg}", crate::now_cn().0));
}

/// 启动命名管道服务端（进程生命周期内常驻；重复调用无副作用）。
pub fn start_server(root: &PathBuf) {
    let _ = SERVER.get_or_init(|| {
        let s = PipeServer::start();
        log(root, "[ime] pipe server started");
        s
    });
}

struct Restore<'a> {
    prev_hkl: isize,
    root: &'a PathBuf,
}

impl Drop for Restore<'_> {
    fn drop(&mut self) {
        let ok = ime::restore_input_for_hkl(self.prev_hkl);
        log(
            self.root,
            &format!(
                "[ime] restore {} hkl={:#x}",
                if ok { "ok" } else { "FAILED" },
                self.prev_hkl
            ),
        );
    }
}

/// 尝试经 TSF 输入法提交；成功返回 true。任何失败/超时返回 false（调用方走原粘贴路径）。
/// `target_hwnd != 0` 时要求当前前台仍是该窗口。
pub fn try_ime_deliver(text: &str, target_hwnd: isize, root: &PathBuf) -> bool {
    if text.is_empty() {
        return false;
    }
    if text.contains('\n') || text.contains('\r') {
        log(root, "[ime] skip multiline -> fallback");
        return false;
    }
    let Some(server) = SERVER.get() else {
        return false;
    };
    let prev_hkl = ime::foreground_hkl();
    if prev_hkl == 0 {
        log(root, "[ime] skip: no foreground hkl -> fallback");
        return false;
    }

    let fg = unsafe { GetForegroundWindow() };
    if target_hwnd != 0 && fg.0 as isize != target_hwnd {
        log(root, "[ime] skip: foreground changed -> fallback");
        return false;
    }
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(fg, Some(&mut pid));
    }
    if pid == 0 {
        return false;
    }

    let t0 = Instant::now();
    if !ime::activate_voicelet_ime() {
        log(root, "[ime] activate FAILED -> fallback");
        return false;
    }
    let _guard = Restore { prev_hkl, root };

    let committed = server.deliver_to_pid(
        pid,
        text,
        Duration::from_millis(900),
        Duration::from_millis(1200),
    );
    let ms = t0.elapsed().as_millis();
    if committed {
        log(
            root,
            &format!("[ime] committed {}字 {}ms", text.chars().count(), ms),
        );
        true
    } else {
        log(
            root,
            &format!(
                "[ime] timeout(no client/ack pid={pid}) {}ms -> fallback",
                ms
            ),
        );
        false
    }
}
