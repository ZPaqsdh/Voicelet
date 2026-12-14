//! TSF 输入法式上屏：松手定稿后临时把系统输入法切到 Voicelet IME，经管道让目标进程的
//! TSF 文本服务提交文字，然后立刻切回用户原来的输入法；失败返回 false 让调用方走原路径。

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use voicelet_ime as ime;
use voicelet_ime::server::PipeServer;
use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayout;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowThreadProcessId, PostMessageW,
};

static SERVER: OnceLock<PipeServer> = OnceLock::new();
/// 最近一次 IME 超时的目标 pid + 时间：同一进程 2 分钟内不再重试（省掉每次 900ms 白等）。
static FAILED_PID: Mutex<Option<(u32, Instant)>> = Mutex::new(None);
const FAIL_COOLDOWN: Duration = Duration::from_secs(120);

fn log(root: &PathBuf, msg: &str) {
    let _ = crate::append_log(root, &format!("[{}] {msg}", crate::now_cn().0));
}

/// 串行化 IME 投递（投递入口可能来自事件循环或识别 worker 线程）。
static DELIVER_LOCK: Mutex<()> = Mutex::new(());
/// 当前挂起的一次切换（activate 之后、restore 之前）。看门狗用它兜底：卡死/没走 Drop 时自动还原。
struct Pending {
    id: u64,
    since: Instant,
    prev_hkl: isize,
    snap: Vec<(isize, isize)>,
}
static PENDING: Mutex<Option<Pending>> = Mutex::new(None);
static NEXT_ID: AtomicU64 = AtomicU64::new(1);
const WATCHDOG_AFTER: Duration = Duration::from_secs(5);

fn recovery_file(root: &PathBuf) -> PathBuf {
    root.join("data").join("ime-restore.txt")
}

/// 切换前把“该还原成什么”落盘——进程中途崩溃/被杀时，下次启动靠它补还原。
fn write_recovery_file(root: &PathBuf, prev_hkl: isize, snap: &[(isize, isize)]) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::File::create(recovery_file(root)) {
        let _ = writeln!(f, "hkl={prev_hkl:x}");
        for (hwnd, hkl) in snap {
            let _ = writeln!(f, "w {hwnd:x} {hkl:x}");
        }
    }
}

fn clear_recovery_file(root: &PathBuf) {
    let _ = std::fs::remove_file(recovery_file(root));
}

fn read_recovery_file(root: &PathBuf) -> Option<(isize, Vec<(isize, isize)>)> {
    let s = std::fs::read_to_string(recovery_file(root)).ok()?;
    let mut hkl: isize = 0;
    let mut snap: Vec<(isize, isize)> = Vec::new();
    for line in s.lines() {
        if let Some(v) = line.strip_prefix("hkl=") {
            hkl = isize::from_str_radix(v.trim(), 16).ok()?;
        } else if let Some(rest) = line.strip_prefix("w ") {
            let mut it = rest.split_whitespace();
            let hw = isize::from_str_radix(it.next()?, 16).ok()?;
            let h = isize::from_str_radix(it.next()?, 16).ok()?;
            snap.push((hw, h));
        }
    }
    if hkl == 0 {
        None
    } else {
        Some((hkl, snap))
    }
}

/// 启动命名管道服务端（进程生命周期内常驻；重复调用无副作用）。
pub fn start_server(root: &PathBuf) {
    let _ = SERVER.get_or_init(|| {
        // 上次异常退出（崩溃/被杀）可能没还原输入法：启动时先补一次还原。
        if let Some((hkl, snap)) = read_recovery_file(root) {
            let ok = ime::restore_input_for_hkl(hkl);
            restore_window_hkls(&snap);
            clear_recovery_file(root);
            log(
                root,
                &format!(
                    "[ime] recover from crash: restore {} hkl={:#x}",
                    if ok { "ok" } else { "FAILED" },
                    hkl
                ),
            );
        }
        let s = PipeServer::start();
        log(root, "[ime] pipe server started");
        // 看门狗：activate 后 5s 还没还原（卡死/异常）→ 兜底还原。
        let wroot = root.clone();
        let _ = std::thread::Builder::new()
            .name("ime-watchdog".into())
            .spawn(move || loop {
                std::thread::sleep(Duration::from_secs(1));
                let due = match PENDING.lock() {
                    Ok(g) => g
                        .as_ref()
                        .map(|p| p.since.elapsed() >= WATCHDOG_AFTER)
                        .unwrap_or(false),
                    Err(_) => false,
                };
                if !due {
                    continue;
                }
                let taken = PENDING.lock().ok().and_then(|mut g| g.take());
                if let Some(p) = taken {
                    let ok = ime::restore_input_for_hkl(p.prev_hkl);
                    restore_window_hkls(&p.snap);
                    clear_recovery_file(&wroot);
                    log(
                        &wroot,
                        &format!(
                            "[ime] watchdog restore {} hkl={:#x}",
                            if ok { "ok" } else { "FAILED" },
                            p.prev_hkl
                        ),
                    );
                }
            });
        s
    });
}

/// 切换前的可见窗口 HKL 快照：FORSESSION 激活会把所有窗口线程的输入语言都改掉，
/// 提交后要逐个还原（不能只还原前台那个窗口）。
static SNAP: Mutex<Vec<(isize, isize)>> = Mutex::new(Vec::new());

unsafe extern "system" fn snap_enum(hwnd: HWND, _lp: LPARAM) -> BOOL {
    // 不筛可见性：主窗/托盘态窗口也要拍进去（它们同样会被 FORSESSION 改掉）。
    let tid = GetWindowThreadProcessId(hwnd, None);
    if tid != 0 {
        let hkl = GetKeyboardLayout(tid).0 as isize;
        if let Ok(mut g) = SNAP.lock() {
            g.push((hwnd.0 as isize, hkl));
        }
    }
    BOOL(1)
}

fn snapshot_hkls() -> Vec<(isize, isize)> {
    if let Ok(mut g) = SNAP.lock() {
        g.clear();
    }
    unsafe {
        let _ = EnumWindows(Some(snap_enum), LPARAM(0));
    }
    SNAP.lock()
        .map(|mut g| std::mem::take(&mut *g))
        .unwrap_or_default()
}

fn restore_window_hkls(snap: &[(isize, isize)]) {
    for (hwnd, hkl) in snap {
        if *hkl == 0 {
            continue;
        }
        let h = HWND(*hwnd as *mut core::ffi::c_void);
        let tid = unsafe { GetWindowThreadProcessId(h, None) };
        if tid == 0 {
            continue;
        }
        let cur = unsafe { GetKeyboardLayout(tid).0 as isize };
        if cur != *hkl {
            unsafe {
                let _ = PostMessageW(
                    Some(h),
                    0x0050, /* WM_INPUTLANGCHANGEREQUEST */
                    WPARAM(0),
                    LPARAM(*hkl),
                );
            }
        }
    }
}

struct Restore<'a> {
    id: u64,
    prev_hkl: isize,
    snap: Vec<(isize, isize)>,
    root: &'a PathBuf,
}

impl Drop for Restore<'_> {
    fn drop(&mut self) {
        let ok = ime::restore_input_for_hkl(self.prev_hkl);
        restore_window_hkls(&self.snap);
        if let Ok(mut g) = PENDING.lock() {
            if g.as_ref().map(|p| p.id == self.id).unwrap_or(false) {
                *g = None;
            }
        }
        clear_recovery_file(self.root);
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
    let _serial = DELIVER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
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
    // 同一进程刚超时过（比如没加载新 TSF DLL 的 IDE）：冷却期内直接回退，不再白等。
    if let Ok(g) = FAILED_PID.lock() {
        if let Some((p, at)) = *g {
            if p == pid && at.elapsed() < FAIL_COOLDOWN {
                log(
                    root,
                    &format!("[ime] skip: pid={pid} recently timed out -> fallback"),
                );
                return false;
            }
        }
    }

    let snap = snapshot_hkls();
    let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    if let Ok(mut g) = PENDING.lock() {
        *g = Some(Pending {
            id,
            since: Instant::now(),
            prev_hkl,
            snap: snap.clone(),
        });
    }
    write_recovery_file(root, prev_hkl, &snap);
    let t0 = Instant::now();
    if !ime::activate_voicelet_ime() {
        if let Ok(mut g) = PENDING.lock() {
            if g.as_ref().map(|p| p.id == id).unwrap_or(false) {
                *g = None;
            }
        }
        clear_recovery_file(root);
        log(root, "[ime] activate FAILED -> fallback");
        return false;
    }
    let _guard = Restore {
        id,
        prev_hkl,
        snap,
        root,
    };

    let committed = server.deliver_to_pid(
        pid,
        text,
        Duration::from_millis(900),
        Duration::from_millis(1200),
    );
    let ms = t0.elapsed().as_millis();
    if committed {
        if let Ok(mut g) = FAILED_PID.lock() {
            if g.map(|(p, _)| p == pid).unwrap_or(false) {
                *g = None;
            }
        }
        log(
            root,
            &format!("[ime] committed {}字 {}ms", text.chars().count(), ms),
        );
        true
    } else {
        if let Ok(mut g) = FAILED_PID.lock() {
            *g = Some((pid, Instant::now()));
        }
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
