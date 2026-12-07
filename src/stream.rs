//! 剪贴板模式的实时流式预览窗。
//!
//! 外部 `app/ui/preview.html` 负责视觉/动画；Rust 只负责状态、尺寸、定位与粘贴时序。
//! 不抢焦点、不进任务栏，支持任务栏上方与跟随 caret 两种位置。

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event_loop::ActiveEventLoop;
use winit::platform::windows::WindowAttributesExtWindows;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Window, WindowLevel};
use wry::WebViewBuilder;

pub const PREVIEW_W: f64 = 520.0;
pub const PREVIEW_MIN_H: f64 = 90.0;
pub const PREVIEW_MAX_H: f64 = 240.0;

#[derive(Clone, Debug, Default)]
pub struct ArmCfg {
    pub theme: String,
    pub pos: String,
    pub anim: String,
    pub msg: String,
}

pub struct StreamOverlay {
    window: Window,
    webview: wry::WebView,
    visible: bool,
    hide_seq: Arc<AtomicU64>,
    tx: std::sync::mpsc::Sender<crate::Cmd>,
    theme: String,
    pos: String,
    anim: String,
    content_h: f64,
    /// 本次预览开始时的 caret 锚点（Win32 或 UIA 兜底）。
    caret_anchor: Option<crate::caret::CaretRect>,
}

impl StreamOverlay {
    pub fn new(
        el: &ActiveEventLoop,
        tx: std::sync::mpsc::Sender<crate::Cmd>,
        root: &Path,
    ) -> anyhow::Result<Self> {
        let html = std::fs::read_to_string(root.join("ui").join("preview.html")).unwrap_or_else(|e| {
            format!(
                "<!doctype html><meta charset=\"utf-8\"><body style=\"margin:0;background:#fff;color:#991b1b;font:13px 'Microsoft YaHei UI';padding:14px\">预览界面缺失：{}</body>",
                e
            )
        });
        let window = el.create_window(
            Window::default_attributes()
                .with_title(crate::brand::TITLE_PREVIEW)
                .with_inner_size(LogicalSize::new(PREVIEW_W, PREVIEW_MIN_H))
                .with_decorations(false)
                .with_resizable(false)
                .with_transparent(true)
                .with_window_level(WindowLevel::AlwaysOnTop)
                .with_skip_taskbar(true)
                .with_active(false)
                .with_visible(false),
        )?;
        window.set_outer_position(PhysicalPosition::new(-10000, -10000));

        let ipc_tx = tx.clone();
        let webview = WebViewBuilder::new()
            .with_transparent(true)
            .with_bounds(wry::Rect {
                position: winit::dpi::LogicalPosition::new(0.0, 0.0).into(),
                size: LogicalSize::new(PREVIEW_W, PREVIEW_MIN_H).into(),
            })
            .with_ipc_handler(move |req: wry::http::Request<String>| {
                let Ok(v) = serde_json::from_str::<serde_json::Value>(req.body()) else {
                    return;
                };
                match v.get("cmd").and_then(|c| c.as_str()).unwrap_or("") {
                    "pvH" => {
                        if let Some(h) = v.get("h").and_then(|x| x.as_u64()) {
                            let _ = ipc_tx.send(crate::Cmd::PreviewHeight(h as u32));
                        }
                    }
                    "pvConfirm" | "pvCopy" | "pvDiscard" => {
                        let text = v
                            .get("text")
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string();
                        let cmd = match v.get("cmd").and_then(|x| x.as_str()).unwrap_or("") {
                            "pvConfirm" => crate::Cmd::ConfirmHeld(text),
                            "pvCopy" => crate::Cmd::Copy(text),
                            "pvDiscard" => crate::Cmd::DiscardHeld(text),
                            _ => return,
                        };
                        let _ = ipc_tx.send(cmd);
                    }
                    "pvSendDone" => {
                        let anim = v
                            .get("anim")
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string();
                        let _ = ipc_tx.send(crate::Cmd::PreviewSendDone { anim });
                    }
                    "pvReady" => {
                        let _ = ipc_tx.send(crate::Cmd::PreviewReady);
                    }
                    _ => {}
                }
            })
            .with_html(html)
            .build_as_child(&window)?;

        if let Some(hwnd) = hwnd_of(&window) {
            use windows::Win32::UI::WindowsAndMessaging::{
                GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_NOACTIVATE,
                WS_EX_TOOLWINDOW,
            };
            unsafe {
                let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                SetWindowLongPtrW(
                    hwnd,
                    GWL_EXSTYLE,
                    ex | WS_EX_NOACTIVATE.0 as isize | WS_EX_TOOLWINDOW.0 as isize,
                );
            }
            crate::strip_dwm_frame(hwnd);
            crate::strip_window_styles(hwnd);
            crate::install_frameless_guard(hwnd, false);
        }

        let overlay = Self {
            window,
            webview,
            visible: false,
            hide_seq: Arc::new(AtomicU64::new(0)),
            tx,
            theme: "light".into(),
            pos: "bottom".into(),
            anim: "float".into(),
            content_h: PREVIEW_MIN_H,
            caret_anchor: None,
        };
        if let Some(hwnd) = hwnd_of(&overlay.window) {
            use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};
            unsafe {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        }
        Ok(overlay)
    }

    fn eval(&self, js: &str) {
        let _ = self.webview.evaluate_script(js);
    }

    pub fn show_arm(&mut self, cfg: &ArmCfg) {
        self.hide_seq.fetch_add(1, Ordering::SeqCst);
        self.theme = if cfg.theme == "dark" { "dark" } else { "light" }.into();
        self.pos = if cfg.pos == "caret" {
            "caret"
        } else {
            "bottom"
        }
        .into();
        self.anim = match cfg.anim.as_str() {
            "collapse" => "collapse",
            "float" => "float",
            "delayed" => "delayed",
            _ => "float",
        }
        .into();
        self.caret_anchor = if self.pos == "caret" {
            let hwnd = crate::caret::foreground_hwnd();
            crate::caret::locate_with_uia(hwnd, 120)
        } else {
            None
        };
        let payload = serde_json::json!({
            "theme": self.theme,
            "pos": self.pos,
            "anim": self.anim,
            "msg": cfg.msg,
        });
        self.set_height(PREVIEW_MIN_H);
        self.eval(&format!(
            "window.__pvTheme&&__pvTheme({});window.__pvAnim&&__pvAnim({});window.__pvArm&&__pvArm({});",
            js_str(&self.theme),
            js_str(&self.anim),
            payload
        ));
        self.set_visible(true);
    }

    pub fn level(&self, v: f32) {
        self.eval(&format!("window.__pvLevel&&__pvLevel({v:.3});"));
    }

    pub fn partial(&self, text: &str) {
        self.eval(&format!(
            "window.__pvPartial&&__pvPartial({});",
            js_str(text)
        ));
    }

    pub fn finalizing(&self, msg: &str) {
        self.eval(&format!(
            "window.__pvFinalizing&&__pvFinalizing({});",
            js_str(msg)
        ));
    }

    pub fn show_final(&mut self, text: &str, hot: &[(usize, usize)], weak: &[(usize, usize)]) {
        self.hide_seq.fetch_add(1, Ordering::SeqCst);
        let payload = serde_json::json!({"text": text, "hot": hot, "weak": weak});
        self.eval(&format!("window.__pvFinal&&__pvFinal({});", payload));
        self.set_visible(true);
    }

    pub fn hold(&mut self, text: &str, reason: &str) {
        self.hide_seq.fetch_add(1, Ordering::SeqCst);
        let payload = serde_json::json!({"text": text, "reason": reason});
        self.eval(&format!("window.__pvHold&&__pvHold({});", payload));
        self.set_visible(true);
    }

    pub fn send(&self, anim: &str) {
        self.eval(&format!("window.__pvSend&&__pvSend({});", js_str(anim)));
    }

    pub fn done(&mut self, ok: bool, msg: &str) {
        self.eval(&format!(
            "window.__pvDone&&__pvDone({},{});",
            ok,
            js_str(msg)
        ));
        self.schedule_hide(if ok { 700 } else { 2500 });
    }

    pub fn error(&mut self, msg: &str) {
        self.hide_seq.fetch_add(1, Ordering::SeqCst);
        self.eval(&format!("window.__pvError&&__pvError({});", js_str(msg)));
        self.set_visible(true);
        self.schedule_hide(2500);
    }

    /// 旧调用兼容：只显示最终文本（不发发送动画）。
    pub fn show_text(&mut self, text: &str) {
        self.show_final(text, &[], &[]);
    }

    pub fn progress(&self, _done: usize, _total: usize) {}

    pub fn finish(&mut self, ok: bool) {
        self.done(
            ok,
            if ok {
                "已发送"
            } else {
                "输出失败 · 已中断"
            },
        );
    }

    pub fn show_error(&mut self, msg: &str) {
        self.error(msg);
    }

    fn schedule_hide(&mut self, ms: u64) {
        self.hide_seq.fetch_add(1, Ordering::SeqCst);
        let seq = self.hide_seq.load(Ordering::SeqCst);
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(ms));
            let _ = tx.send(crate::Cmd::PreviewHide(seq));
        });
    }

    pub fn hide_if_seq(&mut self, seq: u64) {
        if self.hide_seq.load(Ordering::SeqCst) == seq {
            self.hide();
        }
    }

    pub fn hide(&mut self) {
        self.hide_seq.fetch_add(1, Ordering::SeqCst);
        self.eval("window.__pvHide&&__pvHide();");
        self.set_visible(false);
    }

    pub fn visible(&self) -> bool {
        self.visible
    }

    pub fn set_height(&mut self, h: f64) {
        let h = h.clamp(PREVIEW_MIN_H, PREVIEW_MAX_H);
        if (h - self.content_h).abs() < 1.0 {
            return;
        }
        self.content_h = h;
        let _ = self
            .window
            .request_inner_size(LogicalSize::new(PREVIEW_W, h));
        let _ = self.webview.set_bounds(wry::Rect {
            position: winit::dpi::LogicalPosition::new(0.0, 0.0).into(),
            size: LogicalSize::new(PREVIEW_W, h).into(),
        });
        if self.visible {
            self.reposition();
        }
    }

    fn set_visible(&mut self, on: bool) {
        if on == self.visible {
            if on {
                self.reposition();
            }
            return;
        }
        if on {
            self.reposition();
            if let Some(hwnd) = hwnd_of(&self.window) {
                use windows::Win32::UI::WindowsAndMessaging::{
                    SetWindowPos, ShowWindow, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
                    SW_SHOWNOACTIVATE,
                };
                unsafe {
                    let _ = SetWindowPos(
                        hwnd,
                        Some(HWND_TOPMOST),
                        0,
                        0,
                        0,
                        0,
                        SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
                    );
                    let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                }
            }
        } else {
            if let Some(hwnd) = hwnd_of(&self.window) {
                use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};
                unsafe {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
            }
            self.window
                .set_outer_position(PhysicalPosition::new(-10000, -10000));
        }
        self.visible = on;
    }

    fn reposition(&self) {
        let scale = self.window.scale_factor();
        let w = (PREVIEW_W * scale).round() as i32;
        let h = (self.content_h * scale).round() as i32;
        let fg = unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
        let work = work_area_for_window(fg)
            .or_else(primary_work_area)
            .unwrap_or(windows::Win32::Foundation::RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            });
        let (mut x, mut y) = if self.pos == "caret" {
            match self.caret_anchor {
                Some(c) => {
                    let cw = work_area_for_point(windows::Win32::Foundation::POINT {
                        x: c.left,
                        y: c.top,
                    })
                    .unwrap_or(work);
                    let x = c.left + c.width() / 2 - w / 2;
                    let mut y = c.top - h - (12.0 * scale).round() as i32;
                    if y < cw.top + 4 {
                        y = c.bottom + (12.0 * scale).round() as i32;
                    }
                    (x, y)
                }
                None => bottom_anchor(work, w, h, scale),
            }
        } else {
            bottom_anchor(work, w, h, scale)
        };
        x = x.clamp(work.left + 4, (work.right - w - 4).max(work.left + 4));
        y = y.clamp(work.top + 4, (work.bottom - h - 4).max(work.top + 4));
        self.window.set_outer_position(PhysicalPosition::new(x, y));
    }
}

fn bottom_anchor(r: windows::Win32::Foundation::RECT, w: i32, h: i32, scale: f64) -> (i32, i32) {
    let x = r.left + ((r.right - r.left) - w) / 2;
    let y = r.bottom - h - (16.0 * scale).round() as i32;
    (x, y)
}

fn work_area_for_window(
    hwnd: windows::Win32::Foundation::HWND,
) -> Option<windows::Win32::Foundation::RECT> {
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    unsafe {
        let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if mon.0.is_null() {
            return None;
        }
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(mon, &mut mi).as_bool() {
            Some(mi.rcWork)
        } else {
            None
        }
    }
}

fn work_area_for_point(
    pt: windows::Win32::Foundation::POINT,
) -> Option<windows::Win32::Foundation::RECT> {
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    unsafe {
        let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        if mon.0.is_null() {
            return None;
        }
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(mon, &mut mi).as_bool() {
            Some(mi.rcWork)
        } else {
            None
        }
    }
}

fn primary_work_area() -> Option<windows::Win32::Foundation::RECT> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    };
    let mut r = RECT::default();
    unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut r as *mut RECT as *mut core::ffi::c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .ok()?;
    }
    Some(r)
}

fn hwnd_of(window: &Window) -> Option<windows::Win32::Foundation::HWND> {
    let handle = window.window_handle().ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(w) => Some(windows::Win32::Foundation::HWND(
            w.hwnd.get() as *mut core::ffi::c_void
        )),
        _ => None,
    }
}

fn js_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".to_string())
}
