//! 桌面语音条：150×30 voice-note 形态（对齐定稿规格：按钮22 / 柱宽1.5 / 时间9.5px）。
//! 独立置顶窗口，录音时出现在主屏任务栏上方居中；不抢焦点、不进任务栏、不进 Alt+Tab。
//! 录音态：柱高由后端真实电平驱动，从右往左连续流逝；识别/完成/失败只换状态与颜色。

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use winit::dpi::{LogicalPosition, LogicalSize, PhysicalPosition};
use winit::event_loop::ActiveEventLoop;
use winit::platform::windows::WindowAttributesExtWindows;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Window, WindowLevel};
use wry::WebViewBuilder;

/// 可见胶囊 150×30，外面留 4px 给阴影，窗口 158×38
pub const BAR_W: f64 = 158.0;
pub const BAR_H: f64 = 38.0;

const CHECK_HOLD_MS: u64 = 1000;
const EXIT_MS: u64 = 180;
const ERR_HOLD_NO_SOUND: u64 = 2000;
const ERR_HOLD_DEVICE: u64 = 2600;
const ERR_HOLD_NOT_HEARD: u64 = 2800;

/// 结果态停留时间（不含 180ms 退出）；成功 1000ms，错误按场景。
fn hold_ms(st: &str, msg: &str) -> u64 {
    match st {
        "ok" => CHECK_HOLD_MS,
        "err" => {
            if msg.contains("没收到") {
                ERR_HOLD_NO_SOUND
            } else if msg.contains("没听清") {
                ERR_HOLD_NOT_HEARD
            } else if msg.contains("设备") {
                ERR_HOLD_DEVICE
            } else {
                ERR_HOLD_NOT_HEARD
            }
        }
        _ => 0,
    }
}

pub struct Bar {
    window: Window,
    webview: wry::WebView,
    visible: bool,
    hide_at: Option<Instant>,
    tx: std::sync::mpsc::Sender<crate::Cmd>,
    hide_seq: Arc<AtomicU64>,
    region_circle: bool,
    region_at: Option<Instant>,
}

impl Bar {
    pub fn new(
        el: &ActiveEventLoop,
        tx: std::sync::mpsc::Sender<crate::Cmd>,
    ) -> anyhow::Result<Self> {
        let window = el.create_window(
            Window::default_attributes()
                .with_title(crate::brand::TITLE_BAR)
                .with_inner_size(LogicalSize::new(BAR_W, BAR_H))
                .with_decorations(false)
                .with_resizable(false)
                .with_transparent(true)
                .with_window_level(WindowLevel::AlwaysOnTop)
                .with_skip_taskbar(true)
                .with_active(false)
                .with_visible(false),
        )?;

        // 先放到屏幕外：窗口保持可见让 WebView2 预热，真正显示时只移位置，零等待
        window.set_outer_position(PhysicalPosition::new(-10000, -10000));

        let webview = WebViewBuilder::new()
            .with_transparent(true)
            .with_bounds(wry::Rect {
                position: LogicalPosition::new(0.0, 0.0).into(),
                size: LogicalSize::new(BAR_W, BAR_H).into(),
            })
            .with_html(BAR_HTML)
            .with_ipc_handler({
                let tx = tx.clone();
                move |req: wry::http::Request<String>| {
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(req.body()) {
                        if v.get("cmd").and_then(|c| c.as_str()) == Some("barStop") {
                            let _ = tx.send(crate::Cmd::Log("barStop".into()));
                            let _ = tx.send(crate::Cmd::StopRec);
                        }
                    }
                }
            })
            .build_as_child(&window)?;

        // 只显示、不激活：否则录音时会把焦点从用户正在打字的窗口抢走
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

        prepare_mouse_hook(tx.clone());
        let _ = webview.set_visible(false);
        let bar = Self {
            window,
            webview,
            visible: false,
            hide_at: None,
            tx,
            hide_seq: Arc::new(AtomicU64::new(0)),
            region_circle: false,
            region_at: None,
        };
        // 不保持 WS_VISIBLE：隐藏时必须是 SW_HIDE，否则窗口虽在 -10000 仍可被
        // 外部工具/窗口枚举移动，露出一个停在屏幕中间的白色胶囊。
        if let Some(hwnd) = hwnd_of(&bar.window) {
            use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};
            unsafe {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        }
        Ok(bar)
    }

    pub fn window_id(&self) -> winit::window::WindowId {
        self.window.id()
    }

    /// 显示并切状态；停留/退出时间统一在这里计算，调用方不再传 hide_ms。
    pub fn show(&mut self, st: &str, msg: &str) {
        self.hide_seq.fetch_add(1, Ordering::SeqCst);
        self.hide_at = None;
        let hold = hold_ms(st, msg);
        self.state(st, msg);
        let scale = self.window.scale_factor();
        if st == "rec" {
            // 录音胶囊必须可点（停止）：窗口区域保持完整 158×38
            self.region_at = None;
            self.apply_region(false, scale);
        } else {
            // 胶囊缩成圆需要 200ms；缩完再裁窗口区域，避免把 morph 剪掉。
            // 每次进入结果态都先恢复整窗区域，再定时缩成圆。
            self.region_at = Some(Instant::now() + Duration::from_millis(300));
            self.apply_region(false, scale);
        }
        self.set_visible(true);
        self.set_mouse_active(st == "rec");
        if hold > 0 {
            self.hide_after(hold + EXIT_MS);
        }
    }

    pub fn state(&self, st: &str, msg: &str) {
        let hold = hold_ms(st, msg);
        let js = format!(
            "window.__st&&window.__st({},{},{});",
            js_str(st),
            js_str(msg),
            hold
        );
        let _ = self.webview.evaluate_script(&js);
    }

    /// 真实输入电平（0..1），由 cpal 采到的 PCM 算 RMS
    pub fn level(&self, v: f32) {
        let _ = self.webview.evaluate_script(&format!(
            "window.__lv&&window.__lv({:.3});",
            v.clamp(0.0, 1.0)
        ));
    }

    fn hide_after(&mut self, ms: u64) {
        self.hide_at = Some(Instant::now() + Duration::from_millis(ms));
        // tick 依赖事件循环唤醒；再用独立定时器兜底，保证胶囊不会一直挂着。
        let seq = self.hide_seq.load(Ordering::SeqCst);
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(ms));
            let _ = tx.send(crate::Cmd::BarHide(seq));
        });
    }

    /// 只有仍是同一个显示代次时才收起，避免旧定时器把新录音条藏掉。
    pub fn hide_if_seq(&mut self, seq: u64) {
        if self.hide_seq.load(Ordering::SeqCst) == seq {
            self.hide();
        }
    }

    pub fn tick(&mut self) {
        if let Some(t) = self.hide_at {
            if Instant::now() >= t {
                self.hide_at = None;
                self.set_visible(false);
            }
        }
        if let Some(t) = self.region_at {
            if Instant::now() >= t {
                self.region_at = None;
                self.apply_region(true, self.window.scale_factor());
            }
        }
    }

    fn set_mouse_active(&self, active: bool) {
        if active {
            set_mouse_active_hwnd(hwnd_of(&self.window));
        } else {
            set_mouse_active_hwnd(None);
        }
    }

    fn apply_region(&mut self, circle: bool, scale: f64) {
        self.region_circle = circle;
        if let Some(hwnd) = hwnd_of(&self.window) {
            apply_window_region(hwnd, circle, scale);
        }
    }

    pub fn visible(&self) -> bool {
        self.visible
    }

    pub fn hide(&mut self) {
        self.hide_seq.fetch_add(1, Ordering::SeqCst);
        self.hide_at = None;
        set_mouse_active_hwnd(None);
        let _ = self
            .webview
            .evaluate_script("window.__barPause&&window.__barPause();");
        self.set_visible(false);
    }

    fn set_visible(&mut self, on: bool) {
        if on == self.visible {
            return;
        }
        let _ = self.webview.set_visible(on);
        if on {
            self.apply_region(self.region_circle, self.window.scale_factor());
            if let Some((x, y)) = bottom_center(&self.window) {
                self.window.set_outer_position(PhysicalPosition::new(x, y));
            }
            // 重新提到置顶带最上层（不激活），再显示；隐藏时 SW_HIDE。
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
            self.region_at = None;
            set_mouse_active_hwnd(None);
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
}

/// 录音胶囊的点击：不用原生透明窗口（实测收不到鼠标输入），
/// 改用 WH_MOUSE_LL 低级鼠标钩子。只在录音态、且点击落在语音条窗口内时
/// 发送 StopRec，并吞掉这次按下；其余点击原样放行。
static BAR_REC: AtomicBool = AtomicBool::new(false);
static BAR_RECT: std::sync::Mutex<Option<(i32, i32, i32, i32)>> = std::sync::Mutex::new(None);
static STOP_TX: std::sync::Mutex<Option<std::sync::mpsc::Sender<crate::Cmd>>> =
    std::sync::Mutex::new(None);
static MOUSE_HOOK: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

fn set_mouse_active_hwnd(hwnd: Option<windows::Win32::Foundation::HWND>) {
    if let Some(h) = hwnd {
        let mut r = windows::Win32::Foundation::RECT::default();
        if unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowRect(h, &mut r) }.is_ok() {
            *BAR_RECT.lock().unwrap() = Some((r.left, r.top, r.right, r.bottom));
            BAR_REC.store(true, Ordering::SeqCst);
            ensure_mouse_hook();
            return;
        }
    }
    BAR_REC.store(false, Ordering::SeqCst);
    drop_mouse_hook();
}

fn ensure_mouse_hook() {
    if MOUSE_HOOK.load(Ordering::SeqCst) != 0 {
        return;
    }
    match unsafe {
        windows::Win32::UI::WindowsAndMessaging::SetWindowsHookExW(
            windows::Win32::UI::WindowsAndMessaging::WH_MOUSE_LL,
            Some(mouse_proc),
            None,
            0,
        )
    } {
        Ok(h) => {
            MOUSE_HOOK.store(h.0 as isize, Ordering::SeqCst);
        }
        Err(e) => {
            let _ = eprintln!("鼠标钩子安装失败: {e}");
            if let Ok(g) = STOP_TX.lock() {
                if let Some(tx) = g.as_ref() {
                    let _ = tx.send(crate::Cmd::Log(format!("鼠标钩子安装失败: {e}")));
                }
            }
        }
    }
}

fn drop_mouse_hook() {
    let h = MOUSE_HOOK.swap(0, Ordering::SeqCst);
    if h != 0 {
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::UnhookWindowsHookEx(
                windows::Win32::UI::WindowsAndMessaging::HHOOK(h as *mut core::ffi::c_void),
            );
        }
    }
}

unsafe extern "system" fn mouse_proc(
    code: i32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::WindowsAndMessaging::{CallNextHookEx, MSLLHOOKSTRUCT, WM_LBUTTONDOWN};
    if code >= 0 && BAR_REC.load(Ordering::SeqCst) && wparam.0 as u32 == WM_LBUTTONDOWN {
        let ms = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
        let (x, y) = (ms.pt.x, ms.pt.y);
        let hit = BAR_RECT
            .lock()
            .ok()
            .and_then(|g| *g)
            .map(|(l, t, r, b)| x >= l && x < r && y >= t && y < b)
            .unwrap_or(false);
        if hit {
            BAR_REC.store(false, Ordering::SeqCst);
            if let Ok(g) = STOP_TX.lock() {
                if let Some(tx) = g.as_ref() {
                    let _ = tx.send(crate::Cmd::Log("barStop".into()));
                    let _ = tx.send(crate::Cmd::StopRec);
                }
            }
            return windows::Win32::Foundation::LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

fn prepare_mouse_hook(tx: std::sync::mpsc::Sender<crate::Cmd>) {
    if let Ok(mut g) = STOP_TX.lock() {
        *g = Some(tx);
    }
}

/// 用窗口区域裁掉透明 gutter：非录音态只保留中间 40×40（含阴影），
/// 其余 118px 宽的区域不属于窗口，点击直接落到桌面/下层窗口。
/// 不能切 WS_EX_TRANSPARENT：实测 WebView2 子窗口被切换后整页停止绘制（空白）。
fn apply_window_region(hwnd: windows::Win32::Foundation::HWND, circle: bool, scale: f64) {
    use windows::Win32::Graphics::Gdi::{CreateRectRgn, CreateRoundRectRgn, SetWindowRgn};
    let w = (BAR_W * scale).round() as i32;
    let h = (BAR_H * scale).round() as i32;
    let (x, y, rw, rh, rad) = if circle {
        let side = (40.0 * scale).round() as i32;
        ((w - side) / 2, (h - side) / 2, side, side, side)
    } else {
        (0, 0, w, h, 0)
    };
    let hrgn = unsafe {
        if circle {
            CreateRoundRectRgn(x, y, x + rw, y + rh, rad, rad)
        } else {
            CreateRectRgn(x, y, x + rw, y + rh)
        }
    };
    if hrgn.is_invalid() {
        return;
    }
    // SetWindowRgn 成功后区域归系统所有，不能再 DeleteObject。
    unsafe {
        let _ = SetWindowRgn(hwnd, Some(hrgn), true);
    }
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

/// 主屏工作区（已排除任务栏）底部居中，胶囊底边距任务栏 8px
fn bottom_center(window: &Window) -> Option<(i32, i32)> {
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
    let s = window.scale_factor();
    let w = (BAR_W * s).round() as i32;
    let h = (BAR_H * s).round() as i32;
    let x = r.left + ((r.right - r.left) - w) / 2;
    let y = r.bottom - h - (4.0 * s).round() as i32;
    Some((x, y))
}

fn js_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".to_string())
}

const BAR_HTML: &str = r##"<!doctype html>
<html><head><meta charset="utf-8"><title>Voicelet Bar</title><style>
  *{box-sizing:border-box}
  html,body{margin:0;width:100%;height:100%;background:transparent;overflow:hidden;user-select:none;
    font-family:"Microsoft YaHei UI","Segoe UI",system-ui,sans-serif}
  .bar{position:absolute;inset:0;pointer-events:none;transition:opacity .18s ease,transform .18s ease}
  .bar.exiting{opacity:0;transform:scale(.92)}
  .vn{position:absolute;inset:0;pointer-events:none}
  /* 固定尺寸两层：只动 opacity/transform，不再逐帧改 width/height */
  .capsule{position:absolute;left:50%;top:50%;width:150px;height:30px;
    transform:translate(-50%,-50%) scale(.94);
    background:#fef2f2;border:1px solid #fecaca;border-radius:999px;
    box-shadow:0 2px 6px rgba(0,0,0,.12);overflow:hidden;pointer-events:none;
    opacity:0;transition:opacity .14s ease,transform .14s ease}
  .vn.rec .capsule{opacity:1;transform:translate(-50%,-50%) scale(1);
    pointer-events:auto;cursor:pointer;transition-duration:.08s}
  .glow{position:absolute;inset:0;border-radius:inherit;pointer-events:none;opacity:0;transition:opacity .3s;
    background:radial-gradient(70px 26px at 88% 50%,rgba(220,38,38,.13),transparent 70%)}
  .vn.rec .glow{opacity:1}
  .cap{position:absolute;left:50%;top:50%;transform:translate(-50%,-50%);
    width:148px;height:28px;padding:2px 8px 2px 3px;display:flex;align-items:center;gap:5px;
    visibility:hidden;pointer-events:none;z-index:1}
  .vn.rec .cap{visibility:visible}
  .pp{width:22px;height:22px;border-radius:50%;border:none;background:#fff;color:#dc2626;padding:0;
    display:flex;align-items:center;justify-content:center;flex:0 0 auto;
    box-shadow:0 1px 2px rgba(0,0,0,.1);outline:none;pointer-events:none}
  .pp svg{width:10px;height:10px;display:block}
  .live{display:block;flex:1;min-width:0;height:24px}
  .tm{font-size:9.5px;color:#71717a;font-variant-numeric:tabular-nums;letter-spacing:-.02em;
    flex:0 0 auto;white-space:nowrap}
  .vn.rec .tm{color:#dc2626}
  .disc{position:absolute;left:50%;top:50%;width:30px;height:30px;
    transform:translate(-50%,-50%) scale(.72);
    display:flex;align-items:center;justify-content:center;
    background:#F4F4F9;border:1px solid #E6E6EF;color:#18181b;border-radius:50%;
    box-shadow:0 2px 8px rgba(0,0,0,.16),0 1px 2px rgba(0,0,0,.06);
    opacity:0;pointer-events:none;z-index:2;
    transition:opacity .16s ease,transform .16s ease}
  .vn.busy .disc,.vn.ok .disc{opacity:1;transform:translate(-50%,-50%) scale(1)}
  .vn.err .disc{opacity:1;transform:translate(-50%,-50%) scale(1);
    background:#dc2626;border-color:#dc2626;color:#fff}
  .spin{width:16px;height:16px;display:none;align-items:center;justify-content:center;
    transform-origin:center;animation:spin 1s linear infinite}
  .vn.busy .spin{display:flex}
  .spin svg{width:100%;height:100%;display:block}
  .spin path{fill:none;stroke:#52525b;stroke-width:2.4;stroke-linecap:round}
  .ico{display:none;width:15px;height:15px;overflow:visible}
  .vn.ok .check{display:block}
  .vn.err .x{display:block}
  .check path{fill:none;stroke:#16a34a;stroke-width:2.4;stroke-linecap:round;stroke-linejoin:round;
    stroke-dasharray:1;stroke-dashoffset:1}
  .check.draw path{animation:checkdraw .18s ease forwards}
  .check.shown path{stroke-dashoffset:0}
  .x path{fill:none;stroke:#fff;stroke-width:2.4;stroke-linecap:round;stroke-linejoin:round}
  @keyframes spin{to{transform:rotate(360deg)}}
  @keyframes checkdraw{to{stroke-dashoffset:0}}
  @media (prefers-reduced-motion:reduce){
    .bar,.capsule,.disc{transition:none!important}
    .spin{animation:none}
    .check path{animation:none!important;stroke-dashoffset:0!important}
  }
</style></head>
<body>
  <div class="bar" id="bar">
    <div class="vn rec" id="vn">
      <div class="capsule" id="capsule">
        <span class="glow" aria-hidden="true"></span>
        <div class="cap" id="cap">
          <button class="pp" id="pp" title="停止录音" aria-label="停止录音"></button>
          <canvas class="live" id="cv"></canvas>
          <span class="tm" id="tm">0:00</span>
        </div>
      </div>
      <div class="disc" id="disc" aria-hidden="true">
        <div class="spin"><svg viewBox="0 0 24 24"><path d="M21 12a9 9 0 1 1-6.219-8.56"></path></svg></div>
        <svg class="ico check" viewBox="0 0 24 24"><path pathLength="1" d="M20 6 9 17l-5-5"></path></svg>
        <svg class="ico x" viewBox="0 0 24 24"><path d="M6 6 18 18M18 6 6 18"></path></svg>
      </div>
    </div>
  </div>
<script>
  var bar=document.getElementById('bar'), vn=document.getElementById('vn'), pp=document.getElementById('pp'),
      cv=document.getElementById('cv'), ctx=cv.getContext('2d'), tmEl=document.getElementById('tm');
  var STOP='<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><rect x="5" y="5" width="14" height="14" rx="3" fill="currentColor" stroke="none"></rect></svg>';
  var N=17, STRIP=24, st='idle', target=0, cur=0, hist=[], t0=0, raf=0, timers=[], ep=0;
  var lastW=-1, lastDpr=-1, lastDraw=0, lastSec=-1, paused=false;
  var reduce=!!(window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches);

  function fit(){
    var d=Math.min(2,window.devicePixelRatio||1);
    var w=cv.clientWidth||80;
    if(w!==lastW || d!==lastDpr){
      cv.width=Math.round(w*d); cv.height=Math.round(STRIP*d);
      ctx.setTransform(d,0,0,d,0,0);
      lastW=w; lastDpr=d;
    }
    return w;
  }
  function clearTimers(){ timers.forEach(clearTimeout); timers=[]; }
  function after(ms,fn){
    var e=ep;
    timers.push(setTimeout(function(){ if(e===ep) fn(); },Math.max(0,ms)));
  }
  function checkStart(){
    var c=document.querySelector('.check');
    c.classList.remove('draw','shown');
    void c.getBoundingClientRect();
    if(reduce) c.classList.add('shown'); else c.classList.add('draw');
  }
  function start(){ paused=false; if(!raf){ fit(); lastDraw=0; lastSec=-1; raf=requestAnimationFrame(draw); } }
  function stop(){ if(raf){ cancelAnimationFrame(raf); raf=0; } }
  window.__barPause=function(){ paused=true; stop(); };
  function draw(ts){
    if(st!=='rec' || paused){ raf=0; return; }
    // 60fps 上限：高刷屏（180Hz）不再无上限重绘，既顺滑又省 CPU
    if(lastDraw && ts-lastDraw<16){ raf=requestAnimationFrame(draw); return; }
    lastDraw=ts;
    var w=fit(), h=STRIP;
    // 快速起振、较慢回落：说话时柱高立即跟上，静音后自然收
    cur = target>cur ? target : cur+(target-cur)*.35;
    hist.push(cur); if(hist.length>N) hist.shift();
    ctx.clearRect(0,0,w,h);
    var bw=w/N;
    for(var i=0;i<N;i++){
      var v=hist[i]||0;
      var bh=Math.max(2,Math.min(h,(Math.pow(v,.65)*1.15+.06)*h));
      ctx.globalAlpha=.35+.65*(i/N);
      ctx.fillStyle='#dc2626';
      var x=i*bw+.6,r=.75;
      ctx.beginPath();
      ctx.moveTo(x+r,(h-bh)/2);
      ctx.arcTo(x+bw-1.2,(h-bh)/2,x+bw-1.2,(h-bh)/2+r,r);
      ctx.arcTo(x+bw-1.2,(h+bh)/2,x,(h+bh)/2,r);
      ctx.arcTo(x,(h+bh)/2,x,(h-bh)/2,r);
      ctx.arcTo(x,(h-bh)/2,x+bw-1.2,(h-bh)/2,r);
      ctx.closePath(); ctx.fill();
    }
    ctx.globalAlpha=1;
    var s=(Date.now()-t0)/1000, sec=Math.floor(s);
    if(sec!==lastSec){
      lastSec=sec;
      tmEl.textContent = s<60 ? '0:'+('0'+sec).slice(-2) : Math.floor(s/60)+':'+('0'+Math.floor(s%60)).slice(-2);
    }
    raf=requestAnimationFrame(draw);
  }

  window.__lv=function(v){ v=+v||0; target=Math.max(0,Math.min(1,v)); };
  window.__st=function(s,m,hold){
    ep++; clearTimers();
    if(s==='rec'){
      st=s;
      bar.classList.remove('exiting');
      vn.className='vn rec';
      pp.innerHTML=STOP;
      t0=Date.now(); hist=[]; cur=0; target=0; tmEl.textContent='0:00';
      start(); return;
    }
    // 先停绘制、清波形、隐藏录音层（CSS 同步 visibility:hidden），再切 class；
    // 这样缩圆/圆层里不会残留红色波形，也不会有 120ms 透明度尾巴。
    stop();
    hist=[]; cur=0; target=0;
    try{ ctx.clearRect(0,0,cv.width,cv.height); }catch(e){}
    st=s;
    bar.classList.remove('exiting');
    vn.className='vn '+(s==='busy'?'busy':s==='ok'?'ok':s==='err'?'err':'');
    if(s==='ok'){
      checkStart();
      after(+hold||1000,function(){ bar.classList.add('exiting'); });
    } else if(s==='err'){
      after(+hold||2600,function(){ bar.classList.add('exiting'); });
    }
  };
  vn.addEventListener('click',function(e){
    e.preventDefault();
    if(st==='rec') window.ipc.postMessage(JSON.stringify({cmd:'barStop'}));
  });
  pp.innerHTML=STOP;
</script>
</body></html>"##;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn result_holds_match_expected_scenarios() {
        assert_eq!(hold_ms("ok", ""), 1000);
        assert_eq!(hold_ms("err", "没收到声音 · 说话时间太短"), 2000);
        assert_eq!(hold_ms("err", "没听清 · 再说一遍"), 2800);
        assert_eq!(hold_ms("err", "录音设备错误"), 2600);
        assert_eq!(hold_ms("err", "其他失败"), 2800);
        assert_eq!(hold_ms("rec", ""), 0);
        assert_eq!(hold_ms("busy", ""), 0);
    }

    #[test]
    fn bar_html_is_new_visual_contract() {
        assert!(BAR_HTML.contains("M6 6 18 18M18 6 6 18"));
        assert!(BAR_HTML.contains("M20 6 9 17l-5-5"));
        assert!(BAR_HTML.contains("M21 12a9 9 0 1 1-6.219-8.56"));
        assert!(BAR_HTML.contains("barStop"));
        assert!(!BAR_HTML.contains("···"));
        assert!(!BAR_HTML.contains("已上屏"));
        assert!(!BAR_HTML.contains("识别中"));
        assert!(!BAR_HTML.contains("✓"));
        assert!(!BAR_HTML.contains("class=\"bars\""));
    }
}
