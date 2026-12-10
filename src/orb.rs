//! 桌面悬浮状态球：独立置顶窗口 + WebView 渲染。
//! 用 WebView 而不是 GDI 分层窗口：这个窗口需要接收鼠标事件（拖动/点击/右键），
//! 语音条已验证 WebView 的 pointer 事件在本机可靠；GDI 分层窗口实测收不到 WM_* 鼠标消息。
//! 常驻、置顶、不抢焦点、不进任务栏/Alt+Tab、可拖动；左键录音、右键菜单。

use std::sync::atomic::{AtomicI32, Ordering};

use winit::dpi::{LogicalPosition, LogicalSize, PhysicalPosition};
use winit::event_loop::ActiveEventLoop;
use winit::platform::windows::WindowAttributesExtWindows;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Window, WindowLevel};
use wry::WebViewBuilder;

/// 可见球 56px，四周留 8px 给阴影
pub const ORB_W: f64 = 72.0;
pub const ORB_H: f64 = 72.0;

static POS_X: AtomicI32 = AtomicI32::new(i32::MIN);
static POS_Y: AtomicI32 = AtomicI32::new(i32::MIN);

pub struct Orb {
    window: Window,
    webview: wry::WebView,
}

impl Orb {
    pub fn new(
        el: &ActiveEventLoop,
        tx: std::sync::mpsc::Sender<crate::Cmd>,
    ) -> anyhow::Result<Self> {
        let window = el.create_window(
            Window::default_attributes()
                .with_title(crate::brand::TITLE_ORB)
                .with_inner_size(LogicalSize::new(ORB_W, ORB_H))
                .with_decorations(false)
                .with_resizable(false)
                .with_transparent(true)
                .with_window_level(WindowLevel::AlwaysOnTop)
                .with_skip_taskbar(true)
                .with_active(false)
                // 先隐藏建窗：剥完系统框架位再首次显示，否则 WebView 透明区底下是窗口白底，
                // 圆形球外会出现 72×72 白方块/方框（BUG-036）
                .with_visible(false),
        )?;

        let (x, y) = default_pos(&window);
        POS_X.store(x, Ordering::SeqCst);
        POS_Y.store(y, Ordering::SeqCst);
        window.set_outer_position(PhysicalPosition::new(x, y));

        // 与主窗同一套无框处理：DWM 边框 + 框架样式位 + 扩展凸起边
        if let Some(hwnd) = hwnd_of(&window) {
            apply_frameless(hwnd);
            // 带框状态建窗时系统会把宽度撑到标题栏最小宽度（实测 170）；剥完样式后强制回到 72×72
            fit_orb(hwnd, window.scale_factor());
            window.set_outer_position(PhysicalPosition::new(x, y));
            // 之后 winit/系统再想套框架样式，在 WM_STYLECHANGING 阶段直接拒绝
            crate::install_frameless_guard(hwnd, true);
        }

        let webview = WebViewBuilder::new()
            .with_transparent(true)
            .with_bounds(wry::Rect {
                position: LogicalPosition::new(0.0, 0.0).into(),
                size: LogicalSize::new(ORB_W, ORB_H).into(),
            })
            .with_html(ORB_HTML)
            .with_ipc_handler(move |req: wry::http::Request<String>| {
                let Ok(v) = serde_json::from_str::<serde_json::Value>(req.body()) else {
                    return;
                };
                let cmd = match v.get("cmd").and_then(|c| c.as_str()).unwrap_or("") {
                    "orbClick" => crate::Cmd::OrbClick(
                        v.get("stop").and_then(|b| b.as_bool()).unwrap_or(false),
                    ),
                    "orbMenu" => crate::Cmd::OrbMenu,
                    "orbDragStart" => crate::Cmd::OrbDragStart,
                    "orbMove" => crate::Cmd::OrbMove(
                        v.get("x").and_then(|x| x.as_i64()).unwrap_or(0) as i32,
                        v.get("y").and_then(|y| y.as_i64()).unwrap_or(0) as i32,
                    ),
                    "orbMoveEnd" => crate::Cmd::OrbMoveEnd,
                    _ => return,
                };
                let _ = tx.send(cmd);
            })
            .build_as_child(&window)?;
        let _ = webview.set_visible(false);

        // 不抢焦点 + 不进 Alt+Tab（winit 显示时会把 EX 样式重置，set_visible 里还会再补一次）
        if let Some(hwnd) = hwnd_of(&window) {
            apply_noactivate(hwnd);
        }

        Ok(Self { window, webview })
    }

    /// 拖动：以按下时的窗口位置为基准，加位移
    pub fn move_to(&self, base_x: i32, base_y: i32, dx: i32, dy: i32) {
        let x = base_x + dx;
        let y = base_y + dy;
        POS_X.store(x, Ordering::SeqCst);
        POS_Y.store(y, Ordering::SeqCst);
        self.window.set_outer_position(PhysicalPosition::new(x, y));
    }

    pub fn pos(&self) -> (i32, i32) {
        (POS_X.load(Ordering::SeqCst), POS_Y.load(Ordering::SeqCst))
    }

    pub fn set_visible(&self, on: bool) {
        let _ = self.webview.set_visible(on);
        if !on {
            self.window.set_visible(false);
            return;
        }
        self.window.set_visible(true);
        if let Some(hwnd) = hwnd_of(&self.window) {
            // winit 显示会把样式重新套回来，显示后再剥一次，并强制回 72×72 与最后位置
            apply_frameless(hwnd);
            fit_orb(hwnd, self.window.scale_factor());
            self.window.set_outer_position(PhysicalPosition::new(
                POS_X.load(Ordering::SeqCst),
                POS_Y.load(Ordering::SeqCst),
            ));
            // winit 的 show 仍会合成一条 "Voicelet ..." 标题栏首帧；
            // raw hide/show 丢掉它（球只闪一帧，BUG-037）
            use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE, SW_SHOWNOACTIVATE};
            unsafe {
                let _ = ShowWindow(hwnd, SW_HIDE);
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
            apply_frameless(hwnd);
            fit_orb(hwnd, self.window.scale_factor());
            self.window.set_outer_position(PhysicalPosition::new(
                POS_X.load(Ordering::SeqCst),
                POS_Y.load(Ordering::SeqCst),
            ));
        }
        self.raise();
    }

    fn raise(&self) {
        if let Some(hwnd) = hwnd_of(&self.window) {
            use windows::Win32::UI::WindowsAndMessaging::{
                SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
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
            }
        }
    }

    pub fn state(&self, st: &str) {
        let _ = self
            .webview
            .evaluate_script(&format!("window.__orbSt&&window.__orbSt({});", js_str(st)));
    }

    pub fn visible(&self) -> bool {
        self.window.is_visible().unwrap_or(false)
    }

    pub fn level(&self, v: f32) {
        let _ = self.webview.evaluate_script(&format!(
            "window.__orbLv&&window.__orbLv({:.3});",
            v.clamp(0.0, 1.0)
        ));
    }

    pub fn tick(&self) {
        if !self.window.is_visible().unwrap_or(false) {
            return;
        }
        let _ = self
            .webview
            .evaluate_script("window.__orbTick&&window.__orbTick();");
    }
}

fn apply_frameless(hwnd: windows::Win32::Foundation::HWND) {
    crate::strip_dwm_frame(hwnd);
    crate::strip_window_styles(hwnd);
    apply_noactivate(hwnd);
}

fn apply_noactivate(hwnd: windows::Win32::Foundation::HWND) {
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    };
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(
            hwnd,
            GWL_EXSTYLE,
            ex | WS_EX_NOACTIVATE.0 as isize | WS_EX_TOOLWINDOW.0 as isize,
        );
    }
}

fn fit_orb(hwnd: windows::Win32::Foundation::HWND, scale: f64) {
    use windows::Win32::Graphics::Gdi::{CreateEllipticRgn, DeleteObject, SetWindowRgn};
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER,
    };
    let w = (ORB_W * scale).round() as i32;
    let h = (ORB_H * scale).round() as i32;
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            w,
            h,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
        // 窗口本身裁成圆形：即使 WebView 透明合成/光晕出问题，也不可能露出方形边。
        // 之后 SetWindowRgn 成功时由系统持有 region，不手动 DeleteObject。
        let rgn = CreateEllipticRgn(0, 0, w, h);
        if !rgn.is_invalid() && SetWindowRgn(hwnd, Some(rgn), true) == 0 {
            let _ = DeleteObject(rgn.into());
        }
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

/// 主屏工作区右下角，距边 20px
fn default_pos(window: &Window) -> (i32, i32) {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    };
    let mut r = RECT::default();
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut r as *mut RECT as *mut core::ffi::c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
    };
    if !ok {
        return (900, 600);
    }
    let s = window.scale_factor();
    let w = (ORB_W * s).round() as i32;
    let h = (ORB_H * s).round() as i32;
    let gap = (20.0 * s).round() as i32;
    (r.right - w - gap, r.bottom - h - gap)
}

fn js_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".to_string())
}

const ORB_HTML: &str = r##"<!doctype html>
<html><head><meta charset="utf-8"><style>
  *{box-sizing:border-box}
  html,body{margin:0;width:100%;height:100%;background:transparent;overflow:hidden;user-select:none;
    font-family:"Microsoft YaHei UI","Segoe UI",system-ui,sans-serif}
  .wrap{position:absolute;inset:8px;border-radius:50%;background:#18181b;
    display:flex;align-items:center;justify-content:center;cursor:grab;
    box-shadow:0 0 0 1px rgba(255,255,255,.10),inset 0 1px 0 rgba(255,255,255,.08);
    transition:transform .28s cubic-bezier(.34,1.3,.64,1),background-color .25s}
  .wrap:hover{transform:translateY(-1px) scale(1.03)}
  .wrap:active{cursor:grabbing;transform:scale(.96)}
  canvas{display:block;width:36px;height:36px;pointer-events:none}
  /* 光晕只画在 72×72 窗口的圆形范围里：到窗口边缘前已衰减为 0，
     不会像 box-shadow 那样被方形 WebView 裁成方光。 */
  .halo{position:absolute;inset:0;border-radius:50%;pointer-events:none;opacity:0;
    background:radial-gradient(circle at 50% 50%,rgba(220,38,38,0) 46%,rgba(220,38,38,.18) 56%,rgba(220,38,38,.34) 64%,rgba(220,38,38,0) 84%);
    transition:opacity .25s}
  body.rec .halo{opacity:1;animation:haloPulse 1.35s ease-in-out infinite}
  body.busy .halo{opacity:.35;background:radial-gradient(circle at 50% 50%,rgba(161,161,170,0) 46%,rgba(161,161,170,.14) 56%,rgba(161,161,170,.28) 64%,rgba(161,161,170,0) 84%)}
  body.err .halo{opacity:.8;background:radial-gradient(circle at 50% 50%,rgba(248,113,113,0) 46%,rgba(248,113,113,.22) 56%,rgba(248,113,113,.42) 64%,rgba(248,113,113,0) 84%)}
  @keyframes haloPulse{0%,100%{opacity:.5}50%{opacity:1}}
  body.rec .wrap{background:#2a0f10;box-shadow:0 0 0 1px rgba(248,113,113,.35),inset 0 0 14px rgba(220,38,38,.25)}
  body.busy .wrap{background:#141417}
  body.err .wrap{background:#2a0f10;box-shadow:0 0 0 2px rgba(248,113,113,.8),inset 0 0 14px rgba(248,113,113,.2)}
</style></head><body class="idle">
<div class="halo"></div><div class="wrap" id="wrap"><canvas id="cv" width="72" height="72"></canvas></div>
<script>
(function(){
  var cv=document.getElementById('cv'), ctx=cv.getContext('2d');
  var st='idle', lv=0, t=0, raf=0, idleTimer=0;
  var COL={idle:[212,212,216], rec:[220,38,38], busy:[161,161,170], err:[248,113,113]};
  function draw(){
    var w=cv.width, n=5, pad=12, step=(w-pad*2)/(n-1);
    ctx.clearRect(0,0,w,w);
    var c=COL[st]||COL.idle;
    for(var y=0;y<n;y++)for(var x=0;x<n;x++){
      var d=Math.hypot(x-(n-1)/2,y-(n-1)/2), a;
      if(st==='rec'){ a=(0.12+0.88*(0.5+0.5*Math.sin(t*6.2-d*1.7)))*(0.35+0.85*lv); }
      else if(st==='busy'){ a=0.15+0.85*(0.5+0.5*Math.sin(t*4.0-d*1.25)); }
      else if(st==='err'){ a=0.25+0.75*(0.5+0.5*Math.sin(t*7.0-d*1.9)); }
      else { a=0.42*(1-d/3.7); }
      a=Math.max(0.06,Math.min(1,a));
      var rad=3.4+(st==='rec'?lv*2.6:0);
      ctx.globalAlpha=a;
      ctx.fillStyle='rgb('+c[0]+','+c[1]+','+c[2]+')';
      ctx.beginPath(); ctx.arc(pad+x*step,pad+y*step,rad,0,7); ctx.fill();
    }
    ctx.globalAlpha=1;
  }
  function loop(ts){ t=ts/1000; draw(); raf=(st==='idle'?0:requestAnimationFrame(loop)); }
  window.__orbSt=function(s){ if(idleTimer){clearTimeout(idleTimer);idleTimer=0;} st=s; document.body.className=s; if(s!=='idle'&&!raf) raf=requestAnimationFrame(loop); if(s==='idle'){ setTimeout(function(){ if(st==='idle') draw(); },300);} if(s==='err'){ idleTimer=setTimeout(function(){ idleTimer=0; if(st==='err'){ st='idle'; document.body.className='idle'; if(raf){cancelAnimationFrame(raf);raf=0;} draw(); } },1800);} };
  window.__orbLv=function(v){ lv=Math.max(0,Math.min(1,v)); if(st==='rec'&&!raf) draw(); };
  window.__orbTick=function(){ if(st!=='idle'&&!raf) raf=requestAnimationFrame(loop); };
  draw();

  var down=null;
  var wrap=document.getElementById('wrap');
  wrap.addEventListener('pointerdown',function(e){
    if(e.button!==0) return;
    down={x:e.screenX,y:e.screenY,moved:false};
    try{ wrap.setPointerCapture(e.pointerId); }catch(_){}
    window.ipc.postMessage(JSON.stringify({cmd:'orbDragStart'}));
    e.preventDefault();
  });
  wrap.addEventListener('pointermove',function(e){
    if(!down) return;
    var dx=e.screenX-down.x, dy=e.screenY-down.y;
    if(!down.moved && Math.abs(dx)+Math.abs(dy)<3) return;
    down.moved=true;
    window.ipc.postMessage(JSON.stringify({cmd:'orbMove',x:dx,y:dy}));
  });
  wrap.addEventListener('pointerup',function(e){
    if(!down) return;
    var moved=down.moved; down=null;
    try{ wrap.releasePointerCapture(e.pointerId); }catch(_){}
    window.ipc.postMessage(JSON.stringify(moved?{cmd:'orbMoveEnd'}:{cmd:'orbClick',stop:st==='rec'}));
  });
  wrap.addEventListener('pointercancel',function(){
    if(!down) return; down=null;
    window.ipc.postMessage(JSON.stringify({cmd:'orbMoveEnd'}));
  });
  wrap.addEventListener('contextmenu',function(e){
    e.preventDefault();
    window.ipc.postMessage(JSON.stringify({cmd:'orbMenu'}));
  });
})();
</script></body></html>"##;
