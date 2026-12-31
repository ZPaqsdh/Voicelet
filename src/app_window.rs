//! 主窗/浮层窗口构建、托盘、窗口生命周期、单实例与热键重装。
//! 自 main.rs 拆出（S1.2 第 4 步，行为不变）。

use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering as AO};
use std::sync::mpsc::Sender;
use std::sync::{Mutex, OnceLock};

use tray_icon::menu::{Menu, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowId};
use wry::http::Request;
use wry::WebViewBuilder;

use crate::{
    append_log, apply_hotkey_mode, audio, bar, brand, config, log_cfg_error, now_cn, orb, output,
    process_utterance, read_wav_mono, stream, App, Cmd, ORB_SEQ,
};

/// 托盘菜单 ID → 应用命令；`hist` 需要调用方先显示主窗，未知 ID 忽略。
pub(crate) fn tray_menu_cmd(id: &str, recording: bool) -> Option<Cmd> {
    match id {
        "open" => Some(Cmd::ShowWindow),
        "rec" => Some(if recording {
            Cmd::StopRec
        } else {
            Cmd::StartRec
        }),
        "hist" => Some(Cmd::Eval("window.__mv && __mv.goPage('p-hist')".into())),
        "exit" => Some(Cmd::Exit),
        _ => None,
    }
}

/// 托盘左键切换主窗：可见且未最小化 → 收进托盘；隐藏或最小化 → 显示并前置。
pub(crate) fn window_toggle_should_hide(visible: bool, minimized: bool) -> bool {
    visible && !minimized
}

static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);

static SINGLETON_HANDLE: std::sync::OnceLock<isize> = std::sync::OnceLock::new();
static LEGACY_SINGLETON_HANDLE: std::sync::OnceLock<isize> = std::sync::OnceLock::new();

/// 0 = 无已有实例；1 = 新实例；2 = 旧版 MiniVoco 实例。
static EXISTING_KIND: AtomicU32 = AtomicU32::new(0);

pub(crate) fn acquire_named_mutex(name: &str, slot: &OnceLock<isize>) -> Option<bool> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::CreateMutexW;
    let wide = to_wide(name);
    match unsafe { CreateMutexW(None, false, PCWSTR(wide.as_ptr())) } {
        Ok(h) => {
            if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
                let _ = unsafe { CloseHandle(h) };
                Some(false)
            } else {
                let _ = slot.set(h.0 as isize);
                Some(true)
            }
        }
        Err(_) => None,
    }
}

/// 生产：同一 Windows 登录会话只允许一个 Voicelet GUI，没有任何测试豁免。
/// 升级窗口期同时持有旧版互斥量，保证新版运行时旧版无法再起第二个托盘/钩子。
pub(crate) fn acquire_singleton() -> bool {
    if acquire_named_mutex(brand::MUTEX_NEW, &SINGLETON_HANDLE) == Some(false) {
        EXISTING_KIND.store(1, AO::SeqCst);
        return false;
    }
    if acquire_named_mutex(brand::MUTEX_LEGACY, &LEGACY_SINGLETON_HANDLE) == Some(false) {
        EXISTING_KIND.store(2, AO::SeqCst);
        return false;
    }
    true
}

pub(crate) fn existing_kind() -> u32 {
    EXISTING_KIND.load(AO::SeqCst)
}

pub(crate) fn find_window_by_title(title: &str) -> Option<windows::Win32::Foundation::HWND> {
    use windows::core::PCWSTR;
    use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
    let wide = to_wide(title);
    unsafe { FindWindowW(None, PCWSTR(wide.as_ptr())).ok() }
}

pub(crate) fn find_main_window() -> Option<windows::Win32::Foundation::HWND> {
    find_window_by_title(brand::TITLE_MAIN).or_else(|| find_window_by_title(brand::LEGACY_TITLE))
}

pub(crate) fn activate_existing() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, IsIconic, SetForegroundWindow, ShowWindowAsync, ASFW_ANY,
        SW_RESTORE, SW_SHOW,
    };
    for _ in 0..30 {
        for title in [brand::TITLE_MAIN, brand::LEGACY_TITLE] {
            if let Some(h) = find_window_by_title(title) {
                if !h.is_invalid() {
                    unsafe {
                        let _ = ShowWindowAsync(
                            h,
                            if IsIconic(h).as_bool() {
                                SW_RESTORE
                            } else {
                                SW_SHOW
                            },
                        );
                        let _ = AllowSetForegroundWindow(ASFW_ANY);
                        let _ = SetForegroundWindow(h);
                    }
                    return true;
                }
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    false
}

impl App {
    /// 建窗后如果前台被自家窗口抢走：普通启动还原到主窗，自启动/自检还原到建窗前窗口。
    pub(crate) fn restore_startup_focus(&self, prev: isize) {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::System::Threading::GetCurrentProcessId;
        use windows::Win32::UI::WindowsAndMessaging::{
            GetForegroundWindow, GetWindowThreadProcessId, IsWindow, SetForegroundWindow,
        };
        unsafe {
            let cur = GetForegroundWindow();
            let mut pid = 0u32;
            GetWindowThreadProcessId(cur, Some(&mut pid as *mut u32));
            if pid != GetCurrentProcessId() {
                return; // 前台已属于别的应用/用户，别抢
            }
            if !self.bar_test && !self.start_hidden {
                let main = MAIN_HWND.load(AO::SeqCst);
                if main != 0 && cur.0 as isize != main {
                    let _ = SetForegroundWindow(HWND(main as *mut core::ffi::c_void));
                }
                return;
            }
            if prev != 0 && prev != cur.0 as isize {
                let h = HWND(prev as *mut core::ffi::c_void);
                if IsWindow(Some(h)).as_bool() {
                    let _ = SetForegroundWindow(h);
                }
            }
        }
    }

    pub(crate) fn show_window(&self) {
        if let Some(w) = &self.window {
            w.set_visible(true);
            w.set_minimized(false);
            if let Some(wv) = &self.webview {
                let _ = wv.set_visible(true);
            }
            self.eval("document.documentElement.classList.remove('win-paused')");
            restyle_window(w);
            w.focus_window();
        }
        self.sync_eco();
    }

    pub(crate) fn hide_window(&self) {
        self.eval("document.documentElement.classList.add('win-paused')");
        if let Some(w) = &self.window {
            w.set_visible(false);
        }
        if let Some(wv) = &self.webview {
            let _ = wv.set_visible(false);
        }
        self.sync_eco();
    }

    /// 托盘左键切换主窗：显示且未最小化 → 收进托盘；隐藏或最小化 → 显示并前置。
    pub(crate) fn toggle_window(&self) -> bool {
        let visible = self
            .window
            .as_ref()
            .and_then(|w| w.is_visible())
            .unwrap_or(false);
        let minimized = self
            .window
            .as_ref()
            .and_then(|w| w.is_minimized())
            .unwrap_or(false);
        if window_toggle_should_hide(visible, minimized) {
            self.hide_window();
        } else {
            self.show_window();
        }
        self.window
            .as_ref()
            .and_then(|w| w.is_visible())
            .unwrap_or(false)
    }

    pub(crate) fn build_main(&mut self, el: &ActiveEventLoop) {
        let attrs = Window::default_attributes()
            .with_title(brand::TITLE_MAIN)
            .with_inner_size(winit::dpi::LogicalSize::new(1180.0, 820.0))
            .with_transparent(true)
            .with_decorations(false)
            // 先隐藏建窗：剥完样式位再首次显示，DWM 才不会缓存系统标题栏残影
            .with_visible(false);
        let window = el.create_window(attrs).unwrap();
        {
            use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(h) = window.window_handle() {
                if let RawWindowHandle::Win32(w) = h.as_raw() {
                    let hwnd = w.hwnd.get();
                    MAIN_HWND.store(hwnd, AO::SeqCst);
                    let h = windows::Win32::Foundation::HWND(hwnd as *mut core::ffi::c_void);
                    strip_dwm_frame(h);
                    strip_window_styles(h);
                    install_frameless_guard(h, false);
                    set_window_icon(h);
                }
            }
        }
        let program_root = self.shared.program_root.clone();
        let html = std::fs::read_to_string(program_root.join("ui").join("index.html"))
            .unwrap_or_else(|_| "<html><body>UI missing</body></html>".to_string());
        let tx = self.tx.clone();
        // 显式铺满：wry 的 build_as_child 不会自动跟随父窗尺寸（只有非 child 才装父窗子类），
        // 不写 bounds 会停在默认 200×200。Resized 事件负责后续同步。
        let isz = window.inner_size().to_logical::<f64>(window.scale_factor());
        let webview = WebViewBuilder::new()
            .with_transparent(true)
            .with_bounds(wry::Rect {
                position: wry::dpi::LogicalPosition::new(0.0, 0.0).into(),
                size: wry::dpi::LogicalSize::new(isz.width, isz.height).into(),
            })
            .with_html(html)
            .with_ipc_handler(move |req: Request<String>| {
                let body = req.body().clone();
                let v: serde_json::Value = match serde_json::from_str(&body) {
                    Ok(v) => v,
                    Err(_) => return,
                };
                let cmd = v.get("cmd").and_then(|c| c.as_str()).unwrap_or("");
                let g = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
                let c = match cmd {
                    "startRec" => Cmd::StartRec,
                    "stopRec" => Cmd::StopRec,
                    "getConfig" => Cmd::GetConfig,
                    "saveConfig" => Cmd::SaveConfig(body),
                    "packImport" => {
                        let text = v
                            .get("text")
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string();
                        let force = v.get("force").and_then(|x| x.as_bool()).unwrap_or(false);
                        Cmd::PackImport { text, force }
                    }
                    "packSetEnabled" => Cmd::PackSetEnabled {
                        id: v
                            .get("id")
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string(),
                        enabled: v.get("enabled").and_then(|x| x.as_bool()).unwrap_or(false),
                    },
                    "packDelete" => Cmd::PackDelete {
                        id: v
                            .get("id")
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string(),
                    },
                    "packEntries" => Cmd::PackEntries {
                        id: v
                            .get("id")
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string(),
                    },
                    "textTry" => Cmd::TextTry { text: g("text") },
                    "log" => Cmd::Log(g("msg")),
                    "reset" => Cmd::Reset,
                    "listDevices" => Cmd::ListDevices,
                    "mem" => Cmd::Mem,
                    "micTest" => Cmd::MicTest,
                    "micProbe" => Cmd::MicProbe(g("dev")),
                    "browseDir" => Cmd::BrowseDir,
                    "pickModelDir" => Cmd::PickModelDir,
                    "validateModelDir" => Cmd::ValidateModelDir(g("path")),
                    "showWindow" => Cmd::ShowWindow,
                    "hideWindow" => Cmd::HideWindow,
                    "output" => Cmd::Output(g("text")),
                    "copy" => Cmd::Copy(g("text")),
                    "openUrl" => Cmd::OpenUrl(g("url")),
                    "exportHistory" => Cmd::ExportHistory,
                    "download" => Cmd::Download(
                        g("engine"),
                        v.get("source").and_then(|x| x.as_u64()).map(|x| x as usize),
                        v.get("restart").and_then(|x| x.as_bool()).unwrap_or(false),
                    ),
                    "cancelDownload" => Cmd::CancelDownload,
                    "getPreviewModel" => Cmd::GetPreviewModel,
                    "gpuRetry" => Cmd::GpuRetry,
                    "checkUpdate" => Cmd::UpdateCheck {
                        manual: v.get("manual").and_then(|x| x.as_bool()).unwrap_or(true),
                    },
                    "downloadUpdate" => Cmd::DownloadUpdate,
                    "cancelUpdateDownload" => Cmd::CancelUpdateDownload,
                    "installUpdate" => Cmd::InstallUpdate,
                    "skipUpdate" => Cmd::SkipUpdate {
                        version: g("version"),
                    },
                    "previewDownload" => Cmd::PreviewDownload(
                        v.get("source").and_then(|x| x.as_u64()).map(|x| x as usize),
                        v.get("restart").and_then(|x| x.as_bool()).unwrap_or(false),
                    ),
                    "getModel" => Cmd::GetModel,
                    "getAutostart" => Cmd::GetAutostart,
                    "setAutostart" => Cmd::SetAutostart(
                        v.get("enabled").and_then(|x| x.as_bool()).unwrap_or(false),
                    ),
                    "winDragStart" => Cmd::WinDragStart,
                    "winMove" => Cmd::WinMove(
                        v.get("x").and_then(|x| x.as_i64()).unwrap_or(0) as i32,
                        v.get("y").and_then(|y| y.as_i64()).unwrap_or(0) as i32,
                    ),
                    "winDragEnd" => Cmd::WinDragEnd,
                    "winMin" => Cmd::WinMin,
                    "winMax" => Cmd::WinMax,
                    "winClose" => Cmd::WinClose,
                    _ => return,
                };
                let _ = tx.send(c);
            })
            .build_as_child(&window)
            .unwrap();
        self.window = Some(window);
        self.webview = Some(webview);
        if self.start_hidden {
            if let Some(wv) = &self.webview {
                let _ = wv.set_visible(false);
            }
        }
        // 首次显示后立刻做一次 raw hide/show：winit 的 show 仍会合成一条
        // 系统标题栏长条（实测），这一下把 DWM 的首帧丢掉。窗口只闪一帧。
        if let Some(w) = &self.window {
            restyle_window(w);
            if !self.start_hidden {
                w.set_visible(true);
                restyle_window(w);
                use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
                if let Ok(h) = w.window_handle() {
                    if let RawWindowHandle::Win32(raw) = h.as_raw() {
                        use windows::Win32::UI::WindowsAndMessaging::{
                            ShowWindow, SW_HIDE, SW_SHOWNOACTIVATE,
                        };
                        let hwnd = windows::Win32::Foundation::HWND(
                            raw.hwnd.get() as *mut core::ffi::c_void
                        );
                        unsafe {
                            let _ = ShowWindow(hwnd, SW_HIDE);
                            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                        }
                        restyle_window(w);
                    }
                }
            }
        }
        if self.type_test {
            // 打字自检只落在自家「识别历史」的搜索框里，绝不往任意前台窗口打字
            self.eval("try{var n=document.querySelector('.navitem[data-page=\"p-hist\"]');if(n)n.click();setTimeout(function(){var s=document.getElementById('hsearch');if(s){s.focus();s.value='';}},350);}catch(e){}");
            let sh = self.shared.clone();
            std::thread::spawn(move || {
                use windows::Win32::UI::WindowsAndMessaging::{
                    GetForegroundWindow, SetForegroundWindow,
                };
                let want = MAIN_HWND.load(AO::SeqCst);
                let mut focused = false;
                for _ in 0..40 {
                    std::thread::sleep(std::time::Duration::from_millis(200));
                    if want != 0 && unsafe { GetForegroundWindow().0 as isize } == want {
                        focused = true;
                        break;
                    }
                    if want != 0 {
                        unsafe {
                            let _ = SetForegroundWindow(windows::Win32::Foundation::HWND(
                                want as *mut core::ffi::c_void,
                            ));
                        }
                    }
                }
                if !focused {
                    let _ = append_log(
                        &sh.root,
                        &format!("[{}] 打字自检跳过：窗口不在前台", now_cn().0),
                    );
                    let _ = sh
                        .tx_typing
                        .send("window.__typing && __typing(0,0)".to_string());
                    return;
                }
                let text =
                    "这是模拟打字的真实效果，逗号会停一下。句号停得更久！可以看得出是逐字进去的。";
                let _ = sh.tx_typing.send(format!(
                    "window.__streamStart&&window.__streamStart({})",
                    serde_json::to_string(text).unwrap_or_else(|_| "\"\"".into())
                ));
                let _ = sh.tx_cmd.send(Cmd::StreamStart(text.to_string()));
                let _ = sh
                    .tx_typing
                    .send("window.__typing && __typing(0,1)".to_string());
                let stream_tx = sh.tx_cmd.clone();
                let profile = output::SpeedProfile {
                    per_char_ms: 30,
                    sentence_pause_ms: 240,
                    clause_pause_ms: 90,
                };
                let ok = output::type_text_animated(text, &profile, |d, t| {
                    let js = format!(
                        "window.__typing&&window.__typing({d},{t});window.__streamProgress&&window.__streamProgress({d},{t})"
                    );
                    let _ = sh.tx_typing.send(js);
                    let _ = stream_tx.send(Cmd::StreamProgress { done: d, total: t });
                });
                let ok = ok.is_ok();
                let _ = sh.tx_typing.send(format!(
                    "window.__streamEnd&&window.__streamEnd({});window.__typing&&window.__typing(0,0)",
                    if ok { "true" } else { "false" }
                ));
                let _ = sh.tx_cmd.send(Cmd::StreamEnd { ok });
                let _ = append_log(
                    &sh.root,
                    &format!(
                        "[{}] 打字自检 {} 字，结果 {}",
                        now_cn().0,
                        text.chars().count(),
                        ok
                    ),
                );
            });
        }
    }

    pub(crate) fn build_stream(&mut self, el: &ActiveEventLoop) {
        match stream::StreamOverlay::new(el, self.tx.clone(), &self.shared.program_root) {
            Ok(s) => self.stream = Some(s),
            Err(e) => {
                let _ = append_log(
                    &self.shared.root,
                    &format!("[{}] 流式浮层创建失败: {e}", now_cn().0),
                );
            }
        }
    }

    pub(crate) fn build_orb(&mut self, _el: &ActiveEventLoop) {
        match orb::Orb::new(_el, self.tx.clone()) {
            Ok(o) => {
                // 窗口先隐藏建好，这里按配置决定是否首次显示
                let orb_on = self.shared.cfg.lock().unwrap().settings.orb;
                o.set_visible(orb_on);
                self.orb = Some(o);
            }
            Err(e) => {
                let _ = append_log(
                    &self.shared.root,
                    &format!("[{}] 点阵球创建失败: {e}", now_cn().0),
                );
            }
        }
    }

    pub(crate) fn build_bar(&mut self, el: &ActiveEventLoop) {
        // 桌面悬浮语音条：独立置顶窗口，录音时出现在任务栏上方居中
        match bar::Bar::new(el, self.tx.clone()) {
            Ok(b) => {
                self.bar_id = Some(b.window_id());
                self.bar = Some(b);
            }
            Err(e) => {
                let _ = append_log(
                    &self.shared.root,
                    &format!("[{}] 悬浮语音条创建失败: {e}", now_cn().0),
                );
            }
        }
        if let Some(wav) = self.bar_wav_test.clone() {
            // 真实链路自检：WAV → ASR → 实际投递 → 勾，不弹主窗、不取声
            let delay: u64 = std::env::var("MINIVOCO_BAR_TEST_DELAY_MS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(1500);
            let secs: u64 = std::env::var("MINIVOCO_BAR_TEST_SECS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(30);
            let sh = self.shared.clone();
            let tx = self.tx.clone();
            let root = self.shared.root.clone();
            let wav_display = wav.display().to_string();
            let _ = append_log(
                &self.shared.root,
                &format!(
                    "[{}] 语音条 WAV 自检 {} delay={delay}ms {secs}s",
                    now_cn().0,
                    wav_display
                ),
            );
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(delay));
                let _ = tx.send(Cmd::Bar {
                    st: "busy".into(),
                    msg: String::new(),
                });
                std::thread::sleep(std::time::Duration::from_millis(250));
                let hotwords = sh.effective_hotwords();
                let res = read_wav_mono(&wav).and_then(|(samples, rate)| {
                    process_utterance(
                        &sh,
                        &samples,
                        rate,
                        0,
                        "",
                        &hotwords,
                        None,
                        None,
                        &std::sync::atomic::AtomicBool::new(false),
                        false,
                    )
                });
                match res {
                    Ok((_, n, ms)) => {
                        let _ = append_log(
                            &root,
                            &format!("[{}] [bar-wav-test] 完成 输出{n}字 识别{ms}ms", now_cn().0),
                        );
                    }
                    Err(e) => {
                        let msg = e.to_string();
                        let _ = append_log(
                            &root,
                            &format!("[{}] [bar-wav-test] 失败 {msg}", now_cn().0),
                        );
                        let _ = tx.send(Cmd::Bar {
                            st: "err".into(),
                            msg,
                        });
                    }
                }
            });
            self.bar_test_until = Some(
                std::time::Instant::now()
                    + std::time::Duration::from_millis(delay)
                    + std::time::Duration::from_secs(secs),
            );
        } else if self.bar_flow_test {
            // 状态流转自检：rec → busy → ok → err → hide，不取声、不弹主窗
            let delay: u64 = std::env::var("MINIVOCO_BAR_TEST_DELAY_MS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(1500);
            let secs: u64 = std::env::var("MINIVOCO_BAR_TEST_SECS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(10);
            self.bar_flow_step = 0;
            self.bar_flow_at =
                Some(std::time::Instant::now() + std::time::Duration::from_millis(delay));
            self.bar_test_until = Some(
                std::time::Instant::now()
                    + std::time::Duration::from_millis(delay)
                    + std::time::Duration::from_secs(secs),
            );
            let _ = append_log(
                &self.shared.root,
                &format!(
                    "[{}] 语音条流程自检启动 delay={delay}ms {secs}s",
                    now_cn().0
                ),
            );
        } else if self.bar_test {
            let test_state =
                std::env::var("MINIVOCO_BAR_TEST_STATE").unwrap_or_else(|_| "rec".to_string());
            let test_state = match test_state.as_str() {
                "rec" | "busy" | "ok" | "err" => test_state,
                _ => "rec".to_string(),
            };
            let test_msg = std::env::var("MINIVOCO_BAR_TEST_MSG").unwrap_or_else(|_| {
                if test_state == "err" {
                    "没听清 · 再说一遍".to_string()
                } else {
                    "语音条自检".to_string()
                }
            });
            // 只有 rec 自检需要取声；busy/ok/err 只做视觉/点击穿透检查。
            // MINIVOCO_BAR_TEST_MIC=0 可在不碰音频设备的情况下单独验 rec 视觉。
            let want_mic = std::env::var("MINIVOCO_BAR_TEST_MIC")
                .map(|v| v != "0")
                .unwrap_or(true);
            if test_state == "rec" && want_mic {
                let mut g = self.shared.rec.lock().unwrap();
                match audio::Recorder::new("") {
                    Ok(r) => {
                        r.start();
                        *g = Some(r);
                    }
                    Err(e) => {
                        let _ = append_log(
                            &self.shared.root,
                            &format!("[{}] 语音条自检取声失败: {e}", now_cn().0),
                        );
                    }
                }
            }
            let delay: u64 = std::env::var("MINIVOCO_BAR_TEST_DELAY_MS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(1500);
            let secs: u64 = std::env::var("MINIVOCO_BAR_TEST_SECS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(6);
            let tx = self.tx.clone();
            let st = test_state.clone();
            let msg = test_msg.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(delay));
                let _ = tx.send(Cmd::Bar { st, msg });
            });
            let _ = append_log(
                &self.shared.root,
                &format!(
                    "[{}] 语音条自检启动 state={} msg={} delay={delay}ms {secs}s",
                    now_cn().0,
                    test_state,
                    test_msg
                ),
            );
            self.bar_test_until = Some(
                std::time::Instant::now()
                    + std::time::Duration::from_millis(delay)
                    + std::time::Duration::from_secs(secs),
            );
        }
    }

    pub(crate) fn handle_window_event(&mut self, id: WindowId, event: WindowEvent) {
        // 事件必须按窗口路由：主窗、语音条、悬浮球是三个独立 winit 窗口。
        // 之前只挡了语音条，悬浮球建窗时的 Resized(72×72) 落到主窗处理器，
        // 把主 WebView set_bounds 成球大小 → 整个界面只剩左上角一条（BUG-035）。
        let is_main = self.window.as_ref().map(|w| w.id()) == Some(id);
        if !is_main {
            if Some(id) == self.bar_id && matches!(&event, WindowEvent::CloseRequested) {
                if let Some(b) = &mut self.bar {
                    b.hide();
                }
            }
            return;
        }
        match event {
            WindowEvent::CloseRequested => {
                self.hide_window();
            }
            WindowEvent::Resized(size) => {
                // 最小化时 Windows 会报 0×0，别把 WebView 缩没
                if size.width == 0 || size.height == 0 {
                    return;
                }
                if let (Some(w), Some(wv)) = (&self.window, &self.webview) {
                    let s = size.to_logical::<u32>(w.scale_factor());
                    let _ = wv.set_bounds(wry::Rect {
                        position: wry::dpi::LogicalPosition::new(0, 0).into(),
                        size: wry::dpi::LogicalSize::new(s.width, s.height).into(),
                    });
                }
            }
            _ => {}
        }
    }

    pub(crate) fn poll_tray(&mut self, el: &ActiveEventLoop) {
        // 托盘菜单
        while let Ok(ev) = tray_icon::menu::MenuEvent::receiver().try_recv() {
            let id = ev.id().0.clone();
            let recording = if id == "rec" {
                self.shared
                    .rec
                    .lock()
                    .unwrap()
                    .as_ref()
                    .map(|r| r.is_recording())
                    .unwrap_or(false)
            } else {
                false
            };
            let Some(c) = tray_menu_cmd(&id, recording) else {
                continue;
            };
            if id == "hist" {
                self.show_window();
            }
            self.user_event(el, c);
        }
        // 托盘左键：单击切换主窗显示/隐藏；快速双击合并为一次切换；右键由 tray-icon 弹菜单。
        while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
            let now = std::time::Instant::now();
            match ev {
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } => {
                    if self.tray_dbl_until.map(|t| now < t).unwrap_or(false) {
                        continue;
                    }
                    self.tray_toggle_at = Some(now + std::time::Duration::from_millis(260));
                }
                TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                } => {
                    self.tray_toggle_at = None;
                    if self.tray_dbl_until.map(|t| now < t).unwrap_or(false) {
                        continue;
                    }
                    self.tray_dbl_until = Some(now + std::time::Duration::from_millis(450));
                    let before = self
                        .window
                        .as_ref()
                        .and_then(|w| w.is_visible())
                        .unwrap_or(false);
                    let after = self.toggle_window();
                    let _ = append_log(
                        &self.shared.root,
                        &format!(
                            "[{}] [tray] 双击 → {}（visible {} → {}）",
                            now_cn().0,
                            if after {
                                "显示主窗"
                            } else {
                                "隐藏主窗"
                            },
                            before,
                            after
                        ),
                    );
                }
                _ => {}
            }
        }
        if let Some(t) = self.tray_toggle_at {
            if std::time::Instant::now() >= t {
                self.tray_toggle_at = None;
                let before = self
                    .window
                    .as_ref()
                    .and_then(|w| w.is_visible())
                    .unwrap_or(false);
                let after = self.toggle_window();
                let _ = append_log(
                    &self.shared.root,
                    &format!(
                        "[{}] [tray] 单击 → {}（visible {} → {}）",
                        now_cn().0,
                        if after {
                            "显示主窗"
                        } else {
                            "隐藏主窗"
                        },
                        before,
                        after
                    ),
                );
            }
        }
    }

    pub(crate) fn handle_reregister_hotkey(&mut self) {
        let (hotkey, mode, sayall) = {
            let g = self.shared.cfg.lock().unwrap();
            (
                g.settings.hotkey.clone(),
                g.settings.mode.clone(),
                g.settings.sayall_mode,
            )
        };
        apply_hotkey_mode(&hotkey, &mode, sayall);
        let hk = config::hotkey_string(&hotkey);
        let _ = append_log(
            &self.shared.root,
            &format!("[{}] 热键注册 {hk} mode={mode} sayall={sayall}", now_cn().0),
        );
    }

    pub(crate) fn handle_orb_click(&mut self, stop: bool) {
        // 球的点击带“点击瞬间球处于什么状态”：停止点击延迟到识别结束/空闲时才到，
        // 也只能 Stop，不会反过来又开一段。
        use std::sync::atomic::Ordering;
        if self.shared.rec_busy.load(Ordering::SeqCst) && !self.preview_mode() {
            self.eval("__realToast('正在识别，请稍等')");
            return;
        }
        if stop {
            let _ = self.dispatch(Cmd::StopRec);
        } else {
            let _ = self.dispatch(Cmd::StartRec);
        }
    }

    pub(crate) fn handle_orb_idle(&mut self, seq: u32) {
        if ORB_SEQ.load(AO::SeqCst) == seq
            && !self.shared.rec_active.load(AO::SeqCst)
            && !self.shared.rec_busy.load(AO::SeqCst)
        {
            if let Some(o) = &mut self.orb {
                o.state("idle");
            }
        }
    }

    pub(crate) fn handle_orb_drag_start(&mut self) {
        self.orb_drag_base = self.orb.as_ref().map(|o| o.pos());
    }

    pub(crate) fn handle_orb_move(&mut self, dx: i32, dy: i32) {
        if let (Some(o), Some((bx, by))) = (&self.orb, self.orb_drag_base) {
            o.move_to(bx, by, dx, dy);
        }
    }

    pub(crate) fn handle_orb_move_end(&mut self) {
        self.orb_drag_base = None;
    }

    pub(crate) fn handle_orb_hide(&mut self) {
        if let Some(o) = &self.orb {
            o.set_visible(false);
        }
        let mut g = self.shared.cfg.lock().unwrap();
        g.settings.orb = false;
        if let Err(e) = g.save(&self.shared.root) {
            log_cfg_error(&self.shared.root, "保存悬浮球状态", &e);
        }
        drop(g);
        self.eval("try{S.settings.orb=false;var o=document.getElementById('sw-orb');if(o)o.checked=false;}catch(e){}__realToast('悬浮状态球已隐藏，可在设置里重新打开')");
    }

    pub(crate) fn handle_win_drag_end(&mut self) {
        *DRAG.lock().unwrap() = None;
    }

    pub(crate) fn handle_win_min(&mut self) {
        if let Some(w) = &self.window {
            w.set_minimized(true);
        }
    }

    pub(crate) fn handle_win_max(&mut self) {
        if let Some(w) = &self.window {
            let maxed = !w.is_maximized();
            w.set_maximized(maxed);
            restyle_window(w);
            self.eval(&format!(
                "try{{window.__setWinMaxed&&__setWinMaxed({})}}catch(e){{}}",
                maxed
            ));
        }
    }

    pub(crate) fn handle_win_close(&mut self) {
        self.hide_window();
    }

    pub(crate) fn handle_orb_menu(&mut self) {
        orb_menu(&self.tx);
    }

    pub(crate) fn handle_win_drag_start(&mut self) {
        drag_begin();
    }

    pub(crate) fn handle_win_move(&mut self, x: i32, y: i32) {
        drag_move(x, y);
    }
}

/// 显示后再剥一次：winit 在 show 窗口时会把 WS_OVERLAPPEDWINDOW / EX 样式重新套回来（实测），
/// 只做建窗时的一次剥离不够（再次显示/最大化都会复位）。
fn restyle_window(window: &Window) {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    if let Ok(h) = window.window_handle() {
        if let RawWindowHandle::Win32(w) = h.as_raw() {
            let hwnd = windows::Win32::Foundation::HWND(w.hwnd.get() as *mut core::ffi::c_void);
            strip_dwm_frame(hwnd);
            strip_window_styles(hwnd);
        }
    }
}

const FRAMELESS_SUBCLASS_ID: usize = 0x4D56_0001;

/// 在窗口过程层守住"无框"：winit 每次 show/minimize/maximize/DPI 变化都会重新
/// SetWindowLong 套回 WS_OVERLAPPEDWINDOW；事后剥会留下标题栏残影。这里在
/// WM_STYLECHANGING 阶段直接改掉 styleNew，样式根本不会被真正套上（根治 BUG-037）。
unsafe extern "system" fn frameless_subclass_proc(
    hwnd: windows::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
    _uidsubclass: usize,
    dwrefdata: usize,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::Shell::DefSubclassProc;
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GWL_STYLE, STYLESTRUCT, WM_NCACTIVATE, WM_NCPAINT, WM_STYLECHANGING,
        WS_CAPTION, WS_EX_CLIENTEDGE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_WINDOWEDGE,
        WS_MAXIMIZEBOX, WS_SYSMENU, WS_THICKFRAME,
    };
    // 非客户区一律不画：系统标题栏长条就是从 WM_NCPAINT / 主题 NC 绘制来的。
    // 这是无边框窗口的经典做法，和样式位剥离叠加后，任何 show/最小化/还原都不会再出长条。
    const WM_NCUAHDRAWCAPTION: u32 = 0x00AE;
    const WM_NCUAHDRAWFRAME: u32 = 0x00AF;
    if msg == WM_NCPAINT || msg == WM_NCUAHDRAWCAPTION || msg == WM_NCUAHDRAWFRAME {
        return windows::Win32::Foundation::LRESULT(0);
    }
    if msg == WM_NCACTIVATE {
        // 通知系统非客户区"已更新"，不要重画
        return windows::Win32::Foundation::LRESULT(1);
    }
    if msg == WM_STYLECHANGING {
        let ss = unsafe { &mut *(lparam.0 as *mut STYLESTRUCT) };
        let index = wparam.0 as i32;
        if index == GWL_STYLE.0 {
            // 保留 WS_MINIMIZEBOX：任务栏按钮单击最小化/恢复正常工作依赖它；
            // 它只影响系统菜单能力，不会画标题栏（CAPTION/THICKFRAME/NC 绘制仍剥掉）。
            ss.styleNew &= !(WS_CAPTION.0 | WS_THICKFRAME.0 | WS_SYSMENU.0 | WS_MAXIMIZEBOX.0);
        } else if index == GWL_EXSTYLE.0 {
            ss.styleNew &= !(WS_EX_WINDOWEDGE.0 | WS_EX_CLIENTEDGE.0);
            if dwrefdata == 1 {
                ss.styleNew |= WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0;
            }
        }
    }
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

pub(crate) fn install_frameless_guard(hwnd: windows::Win32::Foundation::HWND, is_orb: bool) {
    use windows::Win32::UI::Shell::SetWindowSubclass;
    unsafe {
        let _ = SetWindowSubclass(
            hwnd,
            Some(frameless_subclass_proc),
            FRAMELESS_SUBCLASS_ID,
            if is_orb { 1 } else { 0 },
        );
    }
}

/// 彻底去掉 WS_CAPTION / WS_THICKFRAME / WS_SYSMENU 等框架位（含 EX 的 3D 凸起边）。
/// DWM 描边只是表象；这些样式位在，系统仍会按"有边框窗口"处理，
/// 在透明窗口上就会补画标题栏残影/白底方框。
pub(crate) fn strip_window_styles(hwnd: windows::Win32::Foundation::HWND) {
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, GWL_STYLE,
        SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, WS_CAPTION,
        WS_EX_CLIENTEDGE, WS_EX_WINDOWEDGE, WS_MAXIMIZEBOX, WS_SYSMENU, WS_THICKFRAME,
    };
    unsafe {
        let st = GetWindowLongPtrW(hwnd, GWL_STYLE);
        // WS_MINIMIZEBOX 保留（任务栏按钮点击最小化/恢复要用），其余框架位照剥。
        let strip = (WS_CAPTION.0 | WS_THICKFRAME.0 | WS_SYSMENU.0 | WS_MAXIMIZEBOX.0) as isize;
        SetWindowLongPtrW(hwnd, GWL_STYLE, st & !strip);
        // 扩展样式里的 3D 凸起边/客户区凹边也会画方框（悬浮球实测带 WS_EX_WINDOWEDGE）
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let strip_ex = (WS_EX_WINDOWEDGE.0 | WS_EX_CLIENTEDGE.0) as isize;
        let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex & !strip_ex);
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

// ============ 去掉 Win11 DWM 边框 ============
// Win11 会给每个窗口画 1px 描边 + 系统圆角阴影，和自绘圆角叠在一起就出现"外框"。
// 这里把非客户区渲染关掉、边框颜色设透明、圆角交给 CSS。
pub(crate) fn strip_dwm_frame(hwnd: windows::Win32::Foundation::HWND) {
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_NCRENDERING_POLICY,
        DWMWA_WINDOW_CORNER_PREFERENCE, DWM_WINDOW_CORNER_PREFERENCE,
    };
    const DWMWA_COLOR_NONE: u32 = 0xFFFF_FFFE;
    unsafe {
        // 不要把 NCRENDERING 关掉：关掉会让 WS_CAPTION 重新露出来（系统标题栏回来）。
        // 只把边框颜色设成"无" + 关掉系统圆角，边框/阴影由 CSS 负责。
        let none = DWMWA_COLOR_NONE;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &none as *const _ as *const core::ffi::c_void,
            std::mem::size_of_val(&none) as u32,
        );
        // 圆角由 CSS 画，系统不要再加一层
        let pref = DWM_WINDOW_CORNER_PREFERENCE(1); // DONOTROUND
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &pref as *const _ as *const core::ffi::c_void,
            std::mem::size_of_val(&pref) as u32,
        );
        // DWM 的非客户区渲染会在最小化/还原后往客户端顶部补画一条系统标题栏
        // （实测 "Voicelet" 长条）。样式位已由 frameless guard 永久剥离，
        // 这里关掉 NC 渲染不会像 BUG-033 那样把标题栏带回来（BUG-037）。
        // 注意：官方值 2 = DWMNCRP_DISABLED；windows crate 的 DWMNCRP_* 常量与此相反，别用。
        let policy: u32 = 2;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_NCRENDERING_POLICY,
            &policy as *const _ as *const core::ffi::c_void,
            std::mem::size_of_val(&policy) as u32,
        );
    }
}

// ============ 无边框窗口拖拽（非模态，避免卡死） ============
// winit 的 drag_window 会发 WM_NCLBUTTONDOWN 进入系统模态移动循环，
// 消息泵被占住，WebView2 收不到消息 → 系统判定"未响应"。
// 这里改成 JS 跟踪鼠标 + 主线程按增量 SetWindowPos。
static DRAG: Mutex<Option<DragState>> = Mutex::new(None);

struct DragState {
    hwnd: isize,
    start_win: (i32, i32),
}

fn drag_begin() {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, IsZoomed, ShowWindow, SW_RESTORE};
    let hwnd = MAIN_HWND.load(AO::SeqCst);
    if hwnd == 0 {
        return;
    }
    let h = windows::Win32::Foundation::HWND(hwnd as *mut core::ffi::c_void);
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
        // 最大化时拖动标题栏：先还原，再按拖动位移移动（与系统窗口行为一致）。
        if IsZoomed(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
    }
    let (mut l, mut t) = (0i32, 0i32);
    unsafe {
        let mut r = windows::Win32::Foundation::RECT::default();
        if windows::Win32::UI::WindowsAndMessaging::GetWindowRect(h, &mut r).is_ok() {
            l = r.left;
            t = r.top;
        }
    }
    let _ = p; // 起始光标位置由前端按 screenX/Y 差值给出，这里只需窗口起点
    *DRAG.lock().unwrap() = Some(DragState {
        hwnd,
        start_win: (l, t),
    });
}

fn drag_move(dx: i32, dy: i32) {
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
    };
    let g = DRAG.lock().unwrap();
    let Some(st) = g.as_ref() else { return };
    let x = st.start_win.0 + dx;
    let y = st.start_win.1 + dy;
    unsafe {
        let _ = SetWindowPos(
            windows::Win32::Foundation::HWND(st.hwnd as *mut core::ffi::c_void),
            None,
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

/// 从 exe 资源 ID 1 设置窗口大/小图标；任务栏、Alt-Tab、窗口左上角都用同一套。
pub(crate) fn set_window_icon(hwnd: windows::Win32::Foundation::HWND) {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{HINSTANCE, LPARAM, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        LoadImageW, SendMessageW, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTCOLOR, WM_SETICON,
    };
    unsafe {
        let Ok(module) = GetModuleHandleW(None) else {
            return;
        };
        let hinst = HINSTANCE(module.0);
        let name = PCWSTR(std::ptr::dangling::<u16>());
        if let Ok(h) = LoadImageW(Some(hinst), name, IMAGE_ICON, 32, 32, LR_DEFAULTCOLOR) {
            let _ = SendMessageW(
                hwnd,
                WM_SETICON,
                Some(WPARAM(ICON_BIG as usize)),
                Some(LPARAM(h.0 as isize)),
            );
        }
        if let Ok(h) = LoadImageW(Some(hinst), name, IMAGE_ICON, 16, 16, LR_DEFAULTCOLOR) {
            let _ = SendMessageW(
                hwnd,
                WM_SETICON,
                Some(WPARAM(ICON_SMALL as usize)),
                Some(LPARAM(h.0 as isize)),
            );
        }
    }
}

pub(crate) fn build_tray() -> (Option<tray_icon::TrayIcon>, Option<MenuItem>) {
    let menu = Menu::new();
    let open = MenuItem::with_id("open", "打开主窗口", true, None);
    let rec = MenuItem::with_id("rec", "开始录音", true, None);
    let hist = MenuItem::with_id("hist", "识别历史", true, None);
    let exit = MenuItem::with_id("exit", format!("退出 {}", brand::DISPLAY_NAME), true, None);
    let _ = menu.append_items(&[&open, &rec, &hist, &PredefinedMenuItem::separator(), &exit]);
    let icon = match tray_icon::Icon::from_resource(1, Some((32, 32))) {
        Ok(i) => i,
        Err(_) => return (None, None),
    };
    let tray = match TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip(brand::TOOLTIP)
        .with_icon(icon)
        .build()
    {
        Ok(t) => t,
        Err(_) => return (None, None),
    };
    (Some(tray), Some(rec))
}

/// 悬浮球右键菜单（原生弹出菜单）
pub(crate) fn orb_menu(tx: &Sender<Cmd>) {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, SetForegroundWindow,
        TrackPopupMenu, MF_SEPARATOR, MF_STRING, TPM_RETURNCMD, TPM_RIGHTBUTTON,
    };
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let items = [
            to_wide("打开主界面"),
            to_wide("开始 / 停止录音"),
            to_wide("隐藏悬浮球"),
            to_wide(&format!("退出 {}", brand::DISPLAY_NAME)),
        ];
        let _ = AppendMenuW(menu, MF_STRING, 1, PCWSTR(items[0].as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, 2, PCWSTR(items[1].as_ptr()));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, 3, PCWSTR(items[2].as_ptr()));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, 4, PCWSTR(items[3].as_ptr()));

        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        // 先让窗口到前台，菜单点击后才会正常收起
        let owner =
            windows::Win32::Foundation::HWND(MAIN_HWND.load(AO::SeqCst) as *mut core::ffi::c_void);
        let _ = SetForegroundWindow(owner);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            p.x,
            p.y,
            Some(0),
            owner,
            None,
        );
        let _ = DestroyMenu(menu);
        match cmd.0 {
            1 => {
                let _ = tx.send(Cmd::ShowWindow);
            }
            2 => {
                let _ = tx.send(Cmd::ToggleRec);
            }
            3 => {
                let _ = tx.send(Cmd::OrbHide);
            }
            4 => {
                let _ = tx.send(Cmd::Exit);
            }
            _ => {}
        }
    }
}

pub(crate) fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
