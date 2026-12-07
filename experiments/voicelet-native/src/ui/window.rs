//! B2/B3 原生窗口：raw Win32 + `WS_EX_NOREDIRECTIONBITMAP`，内容全部由 DirectComposition 合成。
//! `--gallery` 进入 B3 组件画廊；默认仍是 B2 文本/输入页。两页共用窗口/合成/标题栏。

use anyhow::anyhow;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    GetLastError, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, ScreenToClient, ValidateRect, DEFAULT_CHARSET, HBRUSH,
    LOGFONTW, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::Ime::{
    ImmAssociateContextEx, ImmGetCompositionStringW, ImmGetContext, ImmNotifyIME,
    ImmReleaseContext, ImmSetCandidateWindow, ImmSetCompositionFontW, ImmSetCompositionWindow,
    ImmSetConversionStatus, CANDIDATEFORM, CFS_CANDIDATEPOS, CFS_POINT, COMPOSITIONFORM,
    CPS_CANCEL, GCS_COMPSTR, GCS_CURSORPOS, GCS_RESULTSTR, HIMC, IACE_DEFAULT,
    IME_COMPOSITION_STRING, IME_CONVERSION_MODE, ISC_SHOWUICOMPOSITIONWINDOW, NI_COMPOSITIONSTR,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, SetFocus, VK_A, VK_BACK, VK_C, VK_CONTROL, VK_DELETE,
    VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LEFT, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_TAB, VK_UP,
    VK_V, VK_X,
};
use windows::Win32::UI::WindowsAndMessaging::*;

use super::gallery::{self, GalleryState, WidgetId, TAB_ORDER};
use super::render::Renderer;
use super::settings::{self, SettingsState};
use super::text::{Focus, TextEditor};
use super::theme;

const DESIGN_W: f32 = 1180.0;
const DESIGN_H: f32 = 820.0;
const TIMER_CARET: usize = 0x4D56;
const TIMER_CARET_MS: u32 = 530;
const TIMER_GALLERY: usize = 0x4D57;
const TIMER_GALLERY_MS: u32 = 16;
const TOAST_TTL_MS: u64 = 2500;

pub const WM_APP_GALLERY_FOCUS: u32 = WM_APP + 110;
pub const WM_APP_GALLERY_ACTIVATE: u32 = WM_APP + 111;
pub const WM_APP_GALLERY_VIEW: u32 = WM_APP + 112;

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Text,
    Gallery,
    Settings,
}

/// 自测钩子（只在本机进程内使用）：1=单行，2=多行，0=无。
pub const WM_APP_FOCUS_EDITOR: u32 = WM_APP + 100;
/// 自测钩子：把当前 IME 切到中文/全角模式，保证拼音候选可复现。
pub const WM_APP_IME_FORCE_CN: u32 = WM_APP + 101;
/// 自测钩子：WM_COPYDATA.dwData，用于把 UTF-8 文本写入当前聚焦输入框。
const WM_DATA_SET_EDITOR: usize = 0x4D56_0002;

pub fn run(
    forced_scale: Option<f32>,
    start_gallery: bool,
    start_settings: bool,
) -> anyhow::Result<()> {
    log(if start_settings {
        "run: start B4.1 settings"
    } else if start_gallery {
        "run: start B3 gallery"
    } else {
        "run: start B2"
    });
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let hmodule = GetModuleHandleW(None)?;
        let hinstance = HINSTANCE(hmodule.0);
        // 类名保持 B1 的，避免回退脚本失效；窗口标题区分 B2。
        let class_name = w!("MiniVocoNativeB1");

        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: Default::default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: HBRUSH::default(),
            lpszMenuName: PCWSTR::null(),
            lpszClassName: class_name,
        };
        if RegisterClassW(&wc) == 0 {
            return Err(anyhow!("RegisterClassW failed: {}", GetLastError().0));
        }

        let hwnd = CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_APPWINDOW,
            class_name,
            if start_settings {
                w!("MiniVoco Native B4.1 · 通用设置")
            } else if start_gallery {
                w!("MiniVoco Native B3 · 组件画廊")
            } else {
                w!("MiniVoco Native B2")
            },
            WS_POPUP,
            0,
            0,
            DESIGN_W as i32,
            DESIGN_H as i32,
            None,
            None,
            Some(hinstance),
            None,
        )?;
        if hwnd.0.is_null() {
            return Err(anyhow!("CreateWindowExW returned null"));
        }

        let mut app = NativeApp::new(hwnd, forced_scale, start_gallery, start_settings)?;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, &mut app as *mut NativeApp as isize);
        app.gallery_write_state();
        app.redraw();
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let _ = SetFocus(Some(hwnd));
        log("window shown");

        let mut msg = MSG::default();
        loop {
            let ret = GetMessageW(&mut msg, None, 0, 0);
            if ret.0 == -1 {
                return Err(anyhow!("GetMessageW failed: {}", GetLastError().0));
            }
            if ret.0 == 0 {
                break;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        log("run: exit");
    }
    Ok(())
}

struct DragState {
    cursor: POINT,
    win: RECT,
}

struct NativeApp {
    hwnd: HWND,
    renderer: Renderer,
    drag: Option<DragState>,
    selecting: Option<Focus>,
    dpi: f32,
    width: u32,
    height: u32,
    forced_scale: Option<f32>,
    focus: Focus,
    single: TextEditor,
    multi: TextEditor,
    has_focus: bool,
    caret_on: bool,
    cursor_arrow: HCURSOR,
    cursor_ibeam: HCURSOR,
    view: View,
    full_bleed: bool,
    gallery: GalleryState,
    settings: SettingsState,
    gallery_timer: bool,
    return_to_gallery: bool,
}

impl NativeApp {
    fn new(
        hwnd: HWND,
        forced_scale: Option<f32>,
        start_gallery: bool,
        start_settings: bool,
    ) -> anyhow::Result<Self> {
        unsafe {
            let dpi = forced_scale
                .map(|s| 96.0 * s)
                .unwrap_or_else(|| GetDpiForWindow(hwnd) as f32);
            let scale = dpi / 96.0;
            let mut w = (DESIGN_W * scale).round() as u32;
            let mut h = (DESIGN_H * scale).round() as u32;
            let mut x = 0i32;
            let mut y = 0i32;

            let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(monitor, &mut mi).as_bool() {
                let work_w = (mi.rcWork.right - mi.rcWork.left).max(1) as u32;
                let work_h = (mi.rcWork.bottom - mi.rcWork.top).max(1) as u32;
                w = w.min(work_w);
                h = h.min(work_h);
                x = mi.rcWork.left + ((work_w as i32 - w as i32) / 2);
                y = mi.rcWork.top + ((work_h as i32 - h as i32) / 2);
            }
            let _ = SetWindowPos(
                hwnd,
                None,
                x,
                y,
                w as i32,
                h as i32,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            let renderer = Renderer::new(hwnd, w, h, dpi)?;
            let cursor_arrow = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
            let cursor_ibeam = LoadCursorW(None, IDC_IBEAM).unwrap_or_default();
            let app = Self {
                hwnd,
                renderer,
                drag: None,
                selecting: None,
                dpi,
                width: w,
                height: h,
                forced_scale,
                focus: if start_gallery || start_settings {
                    Focus::None
                } else {
                    Focus::Single
                },
                single: TextEditor::new(),
                multi: TextEditor::new(),
                has_focus: false,
                caret_on: true,
                cursor_arrow,
                cursor_ibeam,
                view: if start_settings {
                    View::Settings
                } else if start_gallery {
                    View::Gallery
                } else {
                    View::Text
                },
                full_bleed: false,
                gallery: GalleryState::new(),
                settings: SettingsState::new(),
                gallery_timer: false,
                return_to_gallery: false,
            };
            log(&format!(
                "renderer ready {}x{} dpi={:.0} forced={:?}",
                w, h, dpi, forced_scale
            ));
            Ok(app)
        }
    }

    fn scale(&self) -> f32 {
        self.dpi / 96.0
    }

    fn theme_layout(&self) -> theme::Layout {
        let scale = self.scale();
        theme::layout_with_margin(
            self.width as f32 / scale,
            self.height as f32 / scale,
            if self.full_bleed { 0.0 } else { theme::MARGIN },
        )
    }

    fn redraw(&mut self) {
        self.full_bleed = unsafe { IsZoomed(self.hwnd).as_bool() };
        self.renderer.set_full_bleed(self.full_bleed);
        self.renderer
            .set_settings_style(self.view == View::Settings);
        let r = match self.view {
            View::Text => self.renderer.draw(
                self.focus,
                &mut self.single,
                &mut self.multi,
                self.caret_on && self.has_focus,
            ),
            View::Gallery => self.renderer.draw_gallery(&self.gallery),
            View::Settings => self.renderer.draw_settings(&self.settings),
        };
        if let Err(e) = r {
            log(&format!("draw failed: {e:?}"));
        }
    }

    fn gallery_layout(&self) -> gallery::GalleryLayout {
        let l = self.theme_layout();
        gallery::layout(
            l.card,
            self.gallery.scroll_y,
            self.gallery.select_open,
            self.gallery.modal_open,
            self.gallery.table_rows.len(),
            self.gallery.toasts.len(),
        )
    }

    fn gallery_write_state(&self) {
        let state = serde_json::json!({
            "view": match self.view { View::Gallery => "gallery", View::Text => "text", View::Settings => "settings" },
            "focus": self.gallery.focused().label(),
            "focus_index": self.gallery.focus,
            "scroll_y": self.gallery.scroll_y,
            "switch": self.gallery.switch_on,
            "check_a": self.gallery.check_a,
            "check_b": self.gallery.check_b,
            "radio": self.gallery.radio,
            "segment": self.gallery.segment,
            "select_open": self.gallery.select_open,
            "select_index": self.gallery.select_index,
            "modal": self.gallery.modal_open,
            "modal_focus": self.gallery.modal_focus,
            "toasts": self.gallery.toasts.len(),
            "rows": self.gallery.table_rows.len(),
            "delete_confirm": self.gallery.delete_confirm,
            "counter": self.gallery.counter,
            "counter_target": self.gallery.counter_target,
            "last_action": self.gallery.last_action,
        });
        let _ = std::fs::write(
            std::env::temp_dir().join("minivoco-gallery-state.json"),
            state.to_string(),
        );
    }

    fn gallery_start_timer(&mut self) {
        if !self.gallery_timer {
            self.gallery_timer = true;
            unsafe {
                SetTimer(Some(self.hwnd), TIMER_GALLERY, TIMER_GALLERY_MS, None);
            }
        }
    }

    fn gallery_tick(&mut self) {
        let now = gallery::now_ms();
        let mut changed = false;
        if self.gallery.expire_toasts(now, TOAST_TTL_MS) {
            changed = true;
        }
        if self.gallery.counter_start_ms != 0 && !self.gallery.counter_animating(now) {
            self.gallery.counter = self.gallery.counter_target;
            self.gallery.counter_start_ms = 0;
            changed = true;
        }
        let active = !self.gallery.toasts.is_empty() || self.gallery.counter_animating(now);
        self.redraw();
        if changed {
            self.gallery_write_state();
        }
        if !active {
            unsafe {
                let _ = KillTimer(Some(self.hwnd), TIMER_GALLERY);
            }
            self.gallery_timer = false;
            if changed {
                self.gallery_write_state();
            }
        }
    }

    fn gallery_toast(&mut self, text: &str) {
        let now = gallery::now_ms();
        self.gallery.show_toast(text, now);
        self.gallery_start_timer();
        self.gallery_write_state();
        self.redraw();
    }

    fn gallery_scroll_into_view(&mut self) {
        let gl = self.gallery_layout();
        let r = gl.rect_of(self.gallery.focused());
        let vp = gl.viewport;
        if r.y < vp.y + 8.0 {
            self.gallery.scroll_y -= vp.y + 8.0 - r.y;
        } else if r.bottom() > vp.bottom() - 8.0 {
            self.gallery.scroll_y += r.bottom() - (vp.bottom() - 8.0);
        }
        self.gallery.clamp_scroll(vp.h);
    }

    fn gallery_set_focus_index(&mut self, idx: usize) {
        self.gallery.focus = idx.min(TAB_ORDER.len() - 1);
        self.gallery_scroll_into_view();
        self.gallery_write_state();
        self.redraw();
    }

    fn switch_view(&mut self, view: View, return_to_gallery: bool) {
        if self.view == view {
            return;
        }
        if view == View::Text {
            if let Some(ed) = self.active_editor() {
                ed.cancel_composition();
            }
            unsafe {
                let _ = KillTimer(Some(self.hwnd), TIMER_GALLERY);
            }
            self.gallery_timer = false;
            self.gallery.toasts.clear();
            if self.gallery.counter_start_ms != 0 {
                self.gallery.counter = self.gallery.counter_target;
                self.gallery.counter_start_ms = 0;
            }
            self.view = View::Text;
            self.return_to_gallery = return_to_gallery;
            self.focus = Focus::Single;
            self.reset_blink();
            unsafe {
                let _ = SetFocus(Some(self.hwnd));
            }
        } else {
            self.view = View::Gallery;
            self.return_to_gallery = false;
            self.focus = Focus::None;
            self.gallery.select_open = false;
            self.gallery.modal_open = false;
        }
        self.gallery_write_state();
        self.redraw();
    }

    fn gallery_nav_click(&mut self, i: usize) {
        match i {
            0 => {
                if self.view != View::Gallery {
                    self.switch_view(View::Gallery, false);
                }
            }
            1 => self.switch_view(View::Text, true),
            2 => self.gallery_toast("设置页将在 B4 接入"),
            _ => self.gallery_toast("历史页将在 B4 接入"),
        }
    }

    fn gallery_activate_id(&mut self, id: WidgetId) {
        match id {
            WidgetId::Primary => self.gallery_toast("主操作已触发 · 原生 Button"),
            WidgetId::Ghost => self.gallery_toast("次要操作已触发 · Ghost"),
            WidgetId::Gray => self.gallery_toast("灰色按钮已触发"),
            WidgetId::Danger => self.gallery_toast("危险操作已触发（示例）"),
            WidgetId::Icon => self.gallery_toast("图标按钮已触发 · +"),
            WidgetId::TextDemo => {
                self.switch_view(View::Text, true);
                return;
            }
            WidgetId::Switch => {
                self.gallery.switch_on = !self.gallery.switch_on;
                self.gallery.last_action = format!("switch={}", self.gallery.switch_on);
            }
            WidgetId::CheckA => {
                self.gallery.check_a = !self.gallery.check_a;
                self.gallery.last_action = format!("check_a={}", self.gallery.check_a);
            }
            WidgetId::CheckB => {
                self.gallery.check_b = !self.gallery.check_b;
                self.gallery.last_action = format!("check_b={}", self.gallery.check_b);
            }
            WidgetId::Radio1 => {
                self.gallery.radio = 0;
                self.gallery.last_action = "radio=0".into();
            }
            WidgetId::Radio2 => {
                self.gallery.radio = 1;
                self.gallery.last_action = "radio=1".into();
            }
            WidgetId::Radio3 => {
                self.gallery.radio = 2;
                self.gallery.last_action = "radio=2".into();
            }
            WidgetId::Seg1 => {
                self.gallery.segment = 0;
                self.gallery.last_action = "segment=0".into();
            }
            WidgetId::Seg2 => {
                self.gallery.segment = 1;
                self.gallery.last_action = "segment=1".into();
            }
            WidgetId::Seg3 => {
                self.gallery.segment = 2;
                self.gallery.last_action = "segment=2".into();
            }
            WidgetId::Select => {
                self.gallery.select_open = !self.gallery.select_open;
                self.gallery.last_action = format!("select_open={}", self.gallery.select_open);
            }
            WidgetId::Counter => {
                self.gallery.counter_target = self.gallery.counter_target.saturating_add(37);
                self.gallery.counter_start_ms = gallery::now_ms();
                self.gallery.last_action =
                    format!("counter_target={}", self.gallery.counter_target);
                self.gallery_start_timer();
            }
            WidgetId::ToastBtn => {
                self.gallery_toast("已保存设置（原生 Toast 示例）");
                return;
            }
            WidgetId::ModalBtn => {
                self.gallery.modal_open = true;
                self.gallery.modal_focus = 0;
                self.gallery.last_action = "modal_open".into();
            }
        }
        self.gallery_write_state();
        self.redraw();
    }

    fn gallery_activate_focused(&mut self) {
        let id = self.gallery.focused();
        self.gallery_activate_id(id);
    }

    fn gallery_mouse_down(&mut self, x: i32, y: i32) {
        let scale = self.scale();
        let dx = x as f32 / scale;
        let dy = y as f32 / scale;
        let gl = self.gallery_layout();

        if self.gallery.modal_open {
            if gl.modal_cancel.contains(dx, dy) {
                self.gallery.modal_open = false;
                self.gallery_write_state();
                self.redraw();
            } else if gl.modal_confirm.contains(dx, dy) {
                self.gallery.modal_open = false;
                self.gallery_write_state();
                self.gallery_toast("已确认 · Modal 关闭");
            }
            return;
        }

        if self.gallery.select_open {
            for (i, r) in gl.select_options.iter().enumerate() {
                if r.contains(dx, dy) {
                    self.gallery.select_index = i;
                    self.gallery.select_open = false;
                    self.gallery.last_action = format!("select_index={i}");
                    self.gallery_write_state();
                    self.redraw();
                    return;
                }
            }
            self.gallery.select_open = false;
            self.gallery_write_state();
            self.redraw();
            return;
        }

        for (i, r) in gl
            .toast_closes
            .iter()
            .enumerate()
            .take(self.gallery.toasts.len())
        {
            if r.contains(dx, dy) {
                self.gallery.toasts.remove(i);
                self.gallery_write_state();
                self.redraw();
                return;
            }
        }

        for (i, r) in gl.nav.iter().enumerate() {
            if r.contains(dx, dy) {
                self.gallery_nav_click(i);
                return;
            }
        }

        if let Some(ci) = self.gallery.delete_confirm {
            let (cancel, confirm) = gallery::delete_buttons(gl.table, ci);
            if cancel.contains(dx, dy) {
                self.gallery.delete_confirm = None;
                self.gallery_write_state();
                self.redraw();
            } else if confirm.contains(dx, dy) {
                if ci < self.gallery.table_rows.len() {
                    self.gallery.table_rows.remove(ci);
                    self.gallery.last_action = "table_delete".into();
                }
                self.gallery.delete_confirm = None;
                self.gallery_write_state();
                self.redraw();
                self.gallery_toast("已删除 1 条记录（示例）");
            }
            return;
        }

        for i in 0..self.gallery.table_rows.len().min(4) {
            if let Some(r) = gl.deletes[i] {
                if r.contains(dx, dy) {
                    self.gallery.delete_confirm = Some(i);
                    self.gallery_write_state();
                    self.redraw();
                    return;
                }
            }
        }

        for id in TAB_ORDER {
            let r = gl.rect_of(id);
            if r.contains(dx, dy) {
                self.gallery.set_focus(id);
                self.gallery_activate_id(id);
                return;
            }
        }
    }

    fn gallery_mouse_move(&mut self, x: i32, y: i32) {
        let scale = self.scale();
        let dx = x as f32 / scale;
        let dy = y as f32 / scale;
        let gl = self.gallery_layout();
        let hover = TAB_ORDER
            .iter()
            .copied()
            .find(|id| gl.rect_of(*id).contains(dx, dy));
        if self.gallery.hover != hover {
            self.gallery.hover = hover;
            self.redraw();
        }
    }

    fn gallery_wheel(&mut self, delta: i16) {
        if self.gallery.modal_open {
            return;
        }
        let gl = self.gallery_layout();
        self.gallery.scroll_y -= delta as f32 / 120.0 * 52.0;
        self.gallery.clamp_scroll(gl.viewport.h);
        self.gallery_write_state();
        self.redraw();
    }

    fn settings_scroll(&mut self, delta: f32) {
        let l = self.theme_layout();
        let gl = settings::layout(l.card, self.settings.scroll_y);
        self.settings.scroll_y += delta;
        self.settings.clamp_scroll(gl.viewport.h);
        self.redraw();
    }

    fn settings_key(&mut self, vk: u32) -> bool {
        const VK_UP_U: u32 = VK_UP.0 as u32;
        const VK_DOWN_U: u32 = VK_DOWN.0 as u32;
        const VK_PRIOR_U: u32 = 0x21;
        const VK_NEXT_U: u32 = 0x22;
        const VK_HOME_U: u32 = VK_HOME.0 as u32;
        const VK_END_U: u32 = VK_END.0 as u32;
        match vk {
            VK_UP_U => {
                self.settings_scroll(-48.0);
                true
            }
            VK_DOWN_U => {
                self.settings_scroll(48.0);
                true
            }
            VK_PRIOR_U => {
                self.settings_scroll(-300.0);
                true
            }
            VK_NEXT_U => {
                self.settings_scroll(300.0);
                true
            }
            VK_HOME_U => {
                self.settings.scroll_y = 0.0;
                self.redraw();
                true
            }
            VK_END_U => {
                let l = self.theme_layout();
                let gl = settings::layout(l.card, 0.0);
                self.settings.scroll_y = (settings::CONTENT_H - gl.viewport.h).max(0.0);
                self.redraw();
                true
            }
            _ => false,
        }
    }

    fn gallery_key(&mut self, vk: u32, shift: bool) -> bool {
        const VK_SPACE_U: u32 = 0x20;
        const VK_PRIOR_U: u32 = 0x21;
        const VK_NEXT_U: u32 = 0x22;
        const VK_TAB_U: u32 = VK_TAB.0 as u32;
        const VK_RETURN_U: u32 = VK_RETURN.0 as u32;
        const VK_ESCAPE_U: u32 = VK_ESCAPE.0 as u32;
        const VK_UP_U: u32 = VK_UP.0 as u32;
        const VK_DOWN_U: u32 = VK_DOWN.0 as u32;
        const VK_HOME_U: u32 = VK_HOME.0 as u32;
        const VK_END_U: u32 = VK_END.0 as u32;

        if self.gallery.modal_open {
            match vk {
                VK_TAB_U => {
                    self.gallery.modal_focus = (self.gallery.modal_focus + 1) % 2;
                    self.gallery_write_state();
                    self.redraw();
                    true
                }
                VK_RETURN_U | VK_SPACE_U => {
                    let confirm = self.gallery.modal_focus == 1;
                    self.gallery.modal_open = false;
                    self.gallery_write_state();
                    self.redraw();
                    if confirm {
                        self.gallery_toast("已确认 · Modal 关闭");
                    }
                    true
                }
                VK_ESCAPE_U => {
                    self.gallery.modal_open = false;
                    self.gallery_write_state();
                    self.redraw();
                    true
                }
                _ => false,
            }
        } else if self.gallery.select_open {
            match vk {
                VK_UP_U => {
                    self.gallery.select_index = self.gallery.select_index.saturating_sub(1);
                    self.gallery_write_state();
                    self.redraw();
                    true
                }
                VK_DOWN_U => {
                    self.gallery.select_index =
                        (self.gallery.select_index + 1).min(gallery::SELECT_OPTIONS.len() - 1);
                    self.gallery_write_state();
                    self.redraw();
                    true
                }
                VK_RETURN_U | VK_SPACE_U => {
                    self.gallery.select_open = false;
                    self.gallery.last_action =
                        format!("select_index={}", self.gallery.select_index);
                    self.gallery_write_state();
                    self.redraw();
                    true
                }
                VK_ESCAPE_U => {
                    self.gallery.select_open = false;
                    self.gallery_write_state();
                    self.redraw();
                    true
                }
                VK_TAB_U => {
                    self.gallery.select_open = false;
                    self.gallery.focus_next(shift);
                    self.gallery_scroll_into_view();
                    self.gallery_write_state();
                    self.redraw();
                    true
                }
                _ => false,
            }
        } else {
            match vk {
                VK_TAB_U => {
                    self.gallery.focus_next(shift);
                    self.gallery_scroll_into_view();
                    self.gallery_write_state();
                    self.redraw();
                    true
                }
                VK_RETURN_U | VK_SPACE_U => {
                    self.gallery_activate_focused();
                    true
                }
                VK_UP_U => {
                    self.gallery.scroll_y -= 48.0;
                    let gl = self.gallery_layout();
                    self.gallery.clamp_scroll(gl.viewport.h);
                    self.gallery_write_state();
                    self.redraw();
                    true
                }
                VK_DOWN_U => {
                    self.gallery.scroll_y += 48.0;
                    let gl = self.gallery_layout();
                    self.gallery.clamp_scroll(gl.viewport.h);
                    self.gallery_write_state();
                    self.redraw();
                    true
                }
                VK_PRIOR_U => {
                    self.gallery.scroll_y -= 300.0;
                    let gl = self.gallery_layout();
                    self.gallery.clamp_scroll(gl.viewport.h);
                    self.gallery_write_state();
                    self.redraw();
                    true
                }
                VK_NEXT_U => {
                    self.gallery.scroll_y += 300.0;
                    let gl = self.gallery_layout();
                    self.gallery.clamp_scroll(gl.viewport.h);
                    self.gallery_write_state();
                    self.redraw();
                    true
                }
                VK_HOME_U => {
                    self.gallery.scroll_y = 0.0;
                    self.gallery_write_state();
                    self.redraw();
                    true
                }
                VK_END_U => {
                    let gl = self.gallery_layout();
                    self.gallery.scroll_y = (gallery::CONTENT_H - gl.viewport.h).max(0.0);
                    self.gallery_write_state();
                    self.redraw();
                    true
                }
                VK_ESCAPE_U => {
                    self.gallery.hover = None;
                    true
                }
                _ => false,
            }
        }
    }

    fn resize(&mut self, w: u32, h: u32) {
        if w == 0 || h == 0 {
            return;
        }
        self.width = w;
        self.height = h;
        self.full_bleed = unsafe { IsZoomed(self.hwnd).as_bool() };
        let dpi = self.dpi;
        if let Err(e) = self.renderer.resize(w, h, dpi) {
            log(&format!("resize failed: {e:?}"));
        }
        if self.view == View::Gallery {
            let gl = self.gallery_layout();
            self.gallery.clamp_scroll(gl.viewport.h);
            self.gallery_write_state();
        } else if self.view == View::Settings {
            let l = self.theme_layout();
            let gl = settings::layout(l.card, self.settings.scroll_y);
            self.settings.clamp_scroll(gl.viewport.h);
        }
        self.redraw();
    }

    fn on_dpi(&mut self, dpi: u32) {
        if self.forced_scale.is_some() {
            return;
        }
        self.dpi = dpi as f32;
        unsafe {
            let mut rect = RECT::default();
            let _ = GetClientRect(self.hwnd, &mut rect);
            self.resize(
                (rect.right - rect.left).max(0) as u32,
                (rect.bottom - rect.top).max(0) as u32,
            );
        }
        log(&format!("dpi changed to {}", dpi));
    }

    fn editor(&mut self, kind: Focus) -> Option<&mut TextEditor> {
        match kind {
            Focus::Single => Some(&mut self.single),
            Focus::Multi => Some(&mut self.multi),
            Focus::None => None,
        }
    }

    fn active_editor(&mut self) -> Option<&mut TextEditor> {
        self.editor(self.focus)
    }

    fn reset_blink(&mut self) {
        self.caret_on = true;
        if self.has_focus {
            unsafe {
                let _ = KillTimer(Some(self.hwnd), TIMER_CARET);
                SetTimer(Some(self.hwnd), TIMER_CARET, TIMER_CARET_MS, None);
            }
        }
    }

    fn set_editor_focus(&mut self, kind: Focus) {
        if self.focus == kind {
            self.write_state();
            return;
        }
        if let Some(ed) = self.active_editor() {
            ed.cancel_composition();
        }
        self.focus = kind;
        self.reset_blink();
        self.redraw();
        self.position_ime();
        log(&format!("editor focus -> {}", kind.label()));
    }

    fn on_mouse_down(&mut self, x: i32, y: i32) -> bool {
        let scale = self.scale();
        let lx = x as f32 / scale;
        let ly = y as f32 / scale;
        let l = self.theme_layout();

        if l.close.contains(lx, ly) {
            log("close clicked");
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
            return false;
        }
        if l.max.contains(lx, ly) {
            unsafe {
                if IsZoomed(self.hwnd).as_bool() {
                    let _ = ShowWindow(self.hwnd, SW_RESTORE);
                    log("restore clicked");
                } else {
                    let _ = ShowWindow(self.hwnd, SW_MAXIMIZE);
                    log("maximize clicked");
                }
            }
            return false;
        }
        if l.min.contains(lx, ly) {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_MINIMIZE);
            }
            log("minimize clicked");
            return false;
        }

        if self.view == View::Settings {
            if l.titlebar.contains(lx, ly) {
                unsafe {
                    let mut cursor = POINT::default();
                    let mut win = RECT::default();
                    let _ = GetCursorPos(&mut cursor);
                    let _ = GetWindowRect(self.hwnd, &mut win);
                    self.drag = Some(DragState { cursor, win });
                }
                log("drag start");
                return true;
            }
            return false;
        }

        if self.view == View::Gallery {
            if l.titlebar.contains(lx, ly) {
                unsafe {
                    let mut cursor = POINT::default();
                    let mut win = RECT::default();
                    let _ = GetCursorPos(&mut cursor);
                    let _ = GetWindowRect(self.hwnd, &mut win);
                    self.drag = Some(DragState { cursor, win });
                }
                log("drag start");
                return true;
            }
            self.gallery_mouse_down(x, y);
            return false;
        }

        let hit_kind = if l.single.contains(lx, ly) {
            Some(Focus::Single)
        } else if l.multi.contains(lx, ly) {
            Some(Focus::Multi)
        } else {
            None
        };
        if let Some(kind) = hit_kind {
            self.set_editor_focus(kind);
            if let Some(ed) = self.editor(kind) {
                ed.cancel_composition();
            }
            let pos = {
                let ed = match kind {
                    Focus::Single => &self.single,
                    Focus::Multi => &self.multi,
                    Focus::None => unreachable!(),
                };
                self.renderer.hit_test(kind, ed, x, y)
            };
            if let Some(pos) = pos {
                if let Some(ed) = self.editor(kind) {
                    ed.set_caret(pos);
                }
            }
            self.selecting = Some(kind);
            self.reset_blink();
            self.redraw();
            self.write_state();
            return true;
        }

        if l.titlebar.contains(lx, ly) {
            unsafe {
                let mut cursor = POINT::default();
                let mut win = RECT::default();
                let _ = GetCursorPos(&mut cursor);
                let _ = GetWindowRect(self.hwnd, &mut win);
                self.drag = Some(DragState { cursor, win });
            }
            log("drag start");
            return true;
        }
        false
    }

    fn on_mouse_move(&mut self) {
        if let Some(d) = &self.drag {
            unsafe {
                let mut cursor = POINT::default();
                if GetCursorPos(&mut cursor).is_err() {
                    return;
                }
                let nx = d.win.left + (cursor.x - d.cursor.x);
                let ny = d.win.top + (cursor.y - d.cursor.y);
                let _ = SetWindowPos(
                    self.hwnd,
                    None,
                    nx,
                    ny,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            return;
        }
        if self.view == View::Settings {
            return;
        }
        if self.view == View::Gallery {
            unsafe {
                let mut cursor = POINT::default();
                if GetCursorPos(&mut cursor).is_err() {
                    return;
                }
                let mut client = cursor;
                if !ScreenToClient(self.hwnd, &mut client).as_bool() {
                    return;
                }
                self.gallery_mouse_move(client.x, client.y);
            }
            return;
        }
        if let Some(kind) = self.selecting {
            unsafe {
                let mut cursor = POINT::default();
                if GetCursorPos(&mut cursor).is_err() {
                    return;
                }
                let mut client = cursor;
                let _ = ScreenToClient(self.hwnd, &mut client);
                let pos = {
                    let ed = match kind {
                        Focus::Single => &self.single,
                        Focus::Multi => &self.multi,
                        Focus::None => unreachable!(),
                    };
                    self.renderer.hit_test(kind, ed, client.x, client.y)
                };
                if let Some(pos) = pos {
                    if let Some(ed) = self.editor(kind) {
                        ed.extend_caret_to(pos);
                    }
                }
                self.reset_blink();
                self.redraw();
                self.write_state();
            }
        }
    }

    fn on_mouse_up(&mut self) {
        if self.drag.take().is_some() {
            log("drag end");
        }
        if self.view == View::Gallery || self.view == View::Settings {
            return;
        }
        if self.selecting.take().is_some() {
            log("selection end");
        }
        self.write_state();
    }

    fn update_hover_cursor(&self) {
        unsafe {
            let mut cursor = POINT::default();
            if GetCursorPos(&mut cursor).is_err() {
                return;
            }
            let mut client = cursor;
            if !ScreenToClient(self.hwnd, &mut client).as_bool() {
                return;
            }
            let scale = self.scale();
            let lx = client.x as f32 / scale;
            let ly = client.y as f32 / scale;
            if self.view == View::Gallery || self.view == View::Settings {
                SetCursor(Some(self.cursor_arrow));
                return;
            }
            let l = self.theme_layout();
            let c = if l.single.contains(lx, ly) || l.multi.contains(lx, ly) {
                self.cursor_ibeam
            } else {
                self.cursor_arrow
            };
            SetCursor(Some(c));
        }
    }

    fn log_edit(&self, tag: &str) {
        log(&format!(
            "{tag}: focus={} single={:?} multi={:?}",
            self.focus.label(),
            self.single.text(),
            self.multi.text(),
        ));
        self.write_state();
    }

    /// 自测状态文件：避免跨进程用 WM_APP 指针（user32 不搬运自定义消息指针）。
    fn write_state(&self) {
        let state = serde_json::json!({
            "focus": self.focus.label(),
            "single": self.single.text(),
            "multi": self.multi.text(),
            "single_caret": self.single.caret,
            "multi_caret": self.multi.caret,
            "single_anchor": self.single.anchor,
            "multi_anchor": self.multi.anchor,
            "single_sel": self.single.selection().map(|(a, b)| b - a).unwrap_or(0),
            "multi_sel": self.multi.selection().map(|(a, b)| b - a).unwrap_or(0),
            "single_scroll_x": self.single.scroll_x,
            "single_scroll_y": self.single.scroll_y,
            "multi_scroll_x": self.multi.scroll_x,
            "multi_scroll_y": self.multi.scroll_y,
        });
        let _ = std::fs::write(
            std::env::temp_dir().join("minivoco-native-b2-state.json"),
            state.to_string(),
        );
    }

    fn after_edit(&mut self, tag: &str) {
        self.reset_blink();
        self.redraw();
        self.position_ime();
        self.log_edit(tag);
    }

    fn copy(&mut self) -> bool {
        let sel = match self.focus {
            Focus::Single => self.single.selected_text(),
            Focus::Multi => self.multi.selected_text(),
            Focus::None => None,
        };
        if let Some(text) = sel {
            if let Ok(mut cb) = arboard::Clipboard::new() {
                let _ = cb.set_text(text);
                log("clipboard copy");
                return true;
            }
        }
        false
    }

    fn cut(&mut self) -> bool {
        if self.copy() {
            if let Some(ed) = self.active_editor() {
                ed.delete_selection();
            }
            self.after_edit("cut");
            true
        } else {
            false
        }
    }

    fn paste(&mut self) {
        let Some(raw) = arboard::Clipboard::new()
            .ok()
            .and_then(|mut cb| cb.get_text().ok())
        else {
            log("paste: clipboard empty/failed");
            return;
        };
        let single = self.focus == Focus::Single;
        let text = if single {
            raw.replace("\r\n", "\n").replace(['\r', '\n'], " ")
        } else {
            raw.replace("\r\n", "\n").replace('\r', "\n")
        };
        if let Some(ed) = self.active_editor() {
            ed.insert_str(&text);
        }
        self.after_edit("paste");
    }

    fn handle_key(&mut self, vk: u32, ctrl: bool, shift: bool) -> bool {
        if self.focus == Focus::None {
            return false;
        }
        // IME 组合中：方向键/回车/空格用于选候选，全部交给 IME。
        let composing = self
            .active_editor()
            .map(|e| e.is_composing())
            .unwrap_or(false);
        if composing {
            return false;
        }

        const VK_A_U: u32 = VK_A.0 as u32;
        const VK_C_U: u32 = VK_C.0 as u32;
        const VK_V_U: u32 = VK_V.0 as u32;
        const VK_X_U: u32 = VK_X.0 as u32;
        const VK_LEFT_U: u32 = VK_LEFT.0 as u32;
        const VK_RIGHT_U: u32 = VK_RIGHT.0 as u32;
        const VK_UP_U: u32 = VK_UP.0 as u32;
        const VK_DOWN_U: u32 = VK_DOWN.0 as u32;
        const VK_HOME_U: u32 = VK_HOME.0 as u32;
        const VK_END_U: u32 = VK_END.0 as u32;
        const VK_BACK_U: u32 = VK_BACK.0 as u32;
        const VK_DELETE_U: u32 = VK_DELETE.0 as u32;
        const VK_TAB_U: u32 = VK_TAB.0 as u32;
        const VK_RETURN_U: u32 = VK_RETURN.0 as u32;
        const VK_ESCAPE_U: u32 = VK_ESCAPE.0 as u32;

        match vk {
            VK_LEFT_U => {
                self.active_editor().map(|e| e.move_left(shift, ctrl));
            }
            VK_RIGHT_U => {
                self.active_editor().map(|e| e.move_right(shift, ctrl));
            }
            VK_UP_U => {
                self.active_editor().map(|e| e.up(shift));
            }
            VK_DOWN_U => {
                self.active_editor().map(|e| e.down(shift));
            }
            VK_HOME_U => {
                self.active_editor().map(|e| e.home(shift));
            }
            VK_END_U => {
                self.active_editor().map(|e| e.end(shift));
            }
            VK_BACK_U => {
                let changed = self.active_editor().map(|e| e.backspace()).unwrap_or(false);
                if changed {
                    self.after_edit("backspace");
                }
                return true;
            }
            VK_DELETE_U => {
                let changed = self
                    .active_editor()
                    .map(|e| e.delete_forward())
                    .unwrap_or(false);
                if changed {
                    self.after_edit("delete");
                }
                return true;
            }
            VK_A_U if ctrl => {
                self.active_editor().map(|e| e.select_all());
                self.reset_blink();
                self.redraw();
                self.write_state();
                log("select all");
                return true;
            }
            VK_C_U if ctrl => {
                self.copy();
                return true;
            }
            VK_X_U if ctrl => {
                self.cut();
                return true;
            }
            VK_V_U if ctrl => {
                self.paste();
                return true;
            }
            VK_TAB_U => {
                let next = match self.focus {
                    Focus::Single => Focus::Multi,
                    Focus::Multi => Focus::Single,
                    Focus::None => Focus::Single,
                };
                self.set_editor_focus(next);
                return true;
            }
            VK_RETURN_U => {
                if self.focus == Focus::Single {
                    self.set_editor_focus(Focus::Multi);
                    log("enter: single -> multi");
                } else {
                    self.active_editor().map(|e| e.insert_str("\n"));
                    self.after_edit("enter");
                }
                return true;
            }
            VK_ESCAPE_U => {
                log("escape: close");
                unsafe {
                    let _ = DestroyWindow(self.hwnd);
                }
                return true;
            }
            _ => return false,
        }
        self.reset_blink();
        self.redraw();
        self.position_ime();
        self.write_state();
        true
    }

    fn position_ime(&self) {
        let Some((x, y, h)) = self.renderer.caret_client_pos() else {
            return;
        };
        unsafe {
            let himc = ImmGetContext(self.hwnd);
            if himc.is_invalid() {
                return;
            }
            let pt = POINT { x, y: y + h + 2 };
            let comp = COMPOSITIONFORM {
                dwStyle: CFS_POINT,
                ptCurrentPos: pt,
                rcArea: RECT::default(),
            };
            let _ = ImmSetCompositionWindow(himc, &comp);
            let cand = CANDIDATEFORM {
                dwIndex: 0,
                dwStyle: CFS_CANDIDATEPOS,
                ptCurrentPos: pt,
                rcArea: RECT::default(),
            };
            let _ = ImmSetCandidateWindow(himc, &cand);

            let scale = self.scale();
            let mut lf = LOGFONTW::default();
            lf.lfHeight = -((15.0 * scale).round() as i32);
            lf.lfWeight = 400;
            lf.lfCharSet = DEFAULT_CHARSET;
            let face: Vec<u16> = "Microsoft YaHei UI".encode_utf16().chain([0]).collect();
            for (dst, src) in lf.lfFaceName.iter_mut().zip(face.iter()) {
                *dst = *src;
            }
            let _ = ImmSetCompositionFontW(himc, &lf);
            let _ = ImmReleaseContext(self.hwnd, himc);
        }
    }

    fn ime_start(&mut self) {
        if self.focus == Focus::None {
            return;
        }
        if let Some(ed) = self.active_editor() {
            ed.prepare_composition();
        }
        self.reset_blink();
        self.redraw();
        self.position_ime();
        log("IME start");
    }

    fn ime_composition(&mut self, flags: u32) -> bool {
        if self.focus == Focus::None {
            return false;
        }
        unsafe {
            let himc = ImmGetContext(self.hwnd);
            if himc.is_invalid() {
                return false;
            }
            let mut handled = false;
            if flags & GCS_RESULTSTR.0 != 0 {
                if let Some(s) = comp_string(himc, GCS_RESULTSTR) {
                    if let Some(ed) = self.active_editor() {
                        ed.composition_result(&s);
                    }
                    log(&format!("IME result {:?}", s));
                    handled = true;
                }
            }
            if flags & GCS_COMPSTR.0 != 0 {
                if let Some(s) = comp_string(himc, GCS_COMPSTR) {
                    let cursor = if flags & GCS_CURSORPOS.0 != 0 {
                        let pos = ImmGetCompositionStringW(himc, GCS_CURSORPOS, None, 0);
                        if pos >= 0 {
                            Some(pos as usize)
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    if let Some(ed) = self.active_editor() {
                        ed.composition_update(&s, cursor);
                    }
                    log(&format!("IME comp {:?} cursor={:?}", s, cursor));
                    handled = true;
                }
            }
            let _ = ImmReleaseContext(self.hwnd, himc);
            if handled {
                self.reset_blink();
                self.redraw();
                self.position_ime();
                self.log_edit("ime");
            }
            handled
        }
    }

    fn ime_end(&mut self) {
        let composing = self
            .active_editor()
            .map(|e| e.is_composing())
            .unwrap_or(false);
        if composing {
            if let Some(ed) = self.active_editor() {
                ed.cancel_composition();
            }
            self.redraw();
            self.position_ime();
            log("IME end: compose cancelled");
            self.log_edit("ime-end");
        } else {
            log("IME end");
        }
    }

    fn cancel_ime(&mut self) {
        unsafe {
            let himc = ImmGetContext(self.hwnd);
            if !himc.is_invalid() {
                let _ = ImmNotifyIME(himc, NI_COMPOSITIONSTR, CPS_CANCEL, 0);
                let _ = ImmReleaseContext(self.hwnd, himc);
            }
        }
        if let Some(ed) = self.active_editor() {
            ed.cancel_composition();
        }
    }

    fn window_focus(&mut self, focused: bool) {
        self.has_focus = focused;
        if focused {
            if self.view == View::Text {
                self.caret_on = true;
                unsafe {
                    let _ =
                        ImmAssociateContextEx(self.hwnd, HIMC(std::ptr::null_mut()), IACE_DEFAULT);
                    SetTimer(Some(self.hwnd), TIMER_CARET, TIMER_CARET_MS, None);
                }
            }
        } else {
            unsafe {
                let _ = KillTimer(Some(self.hwnd), TIMER_CARET);
            }
            if self.view == View::Text {
                self.cancel_ime();
            }
        }
        self.redraw();
        if focused && self.view == View::Text {
            self.position_ime();
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut NativeApp;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let app = unsafe { &mut *ptr };

    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            unsafe {
                let _ = ValidateRect(Some(hwnd), None);
            }
            LRESULT(0)
        }
        WM_NCCALCSIZE if wparam.0 != 0 => LRESULT(0),
        WM_NCPAINT => LRESULT(0),
        WM_NCACTIVATE => LRESULT(1),
        WM_SIZE => {
            let w = (lparam.0 & 0xFFFF) as u32;
            let h = ((lparam.0 >> 16) & 0xFFFF) as u32;
            app.resize(w, h);
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let dpi = (wparam.0 & 0xFFFF) as u32;
            unsafe {
                let r = &*(lparam.0 as *const RECT);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    r.left,
                    r.top,
                    (r.right - r.left).max(1),
                    (r.bottom - r.top).max(1),
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            app.on_dpi(dpi);
            LRESULT(0)
        }
        WM_GETMINMAXINFO => {
            unsafe {
                let mmi = &mut *(lparam.0 as *mut MINMAXINFO);
                let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                let mut mi = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetMonitorInfoW(monitor, &mut mi).as_bool() {
                    mmi.ptMaxPosition.x = mi.rcWork.left;
                    mmi.ptMaxPosition.y = mi.rcWork.top;
                    mmi.ptMaxSize.x = mi.rcWork.right - mi.rcWork.left;
                    mmi.ptMaxSize.y = mi.rcWork.bottom - mi.rcWork.top;
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            if app.on_mouse_down(x, y) {
                unsafe {
                    let _ = SetCapture(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            app.on_mouse_move();
            if app.drag.is_none() && app.selecting.is_none() {
                app.update_hover_cursor();
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            app.on_mouse_up();
            unsafe {
                let _ = ReleaseCapture();
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) & 0xFFFF) as i16;
            if app.view == View::Gallery {
                app.gallery_wheel(delta);
            } else if app.view == View::Settings {
                app.settings_scroll(delta as f32 / 120.0 * 52.0);
            }
            LRESULT(0)
        }
        WM_SETCURSOR => {
            app.update_hover_cursor();
            LRESULT(0)
        }
        WM_SETFOCUS => {
            app.window_focus(true);
            LRESULT(0)
        }
        WM_KILLFOCUS => {
            app.window_focus(false);
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == TIMER_CARET => {
            if app.has_focus && app.view == View::Text {
                app.caret_on = !app.caret_on;
                app.redraw();
            }
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == TIMER_GALLERY => {
            if app.view == View::Gallery {
                app.gallery_tick();
            } else {
                unsafe {
                    let _ = KillTimer(Some(hwnd), TIMER_GALLERY);
                }
                app.gallery_timer = false;
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u32;
            let ctrl = unsafe { (GetKeyState(VK_CONTROL.0 as i32) as i16) < 0 };
            let shift = unsafe { (GetKeyState(VK_SHIFT.0 as i32) as i16) < 0 };
            if app.view == View::Settings {
                if app.settings_key(vk) {
                    return LRESULT(0);
                }
                return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
            }
            if app.view == View::Gallery {
                if app.gallery_key(vk, shift) {
                    return LRESULT(0);
                }
                return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
            }
            if app.return_to_gallery && vk == VK_ESCAPE.0 as u32 {
                let composing = app
                    .active_editor()
                    .map(|e| e.is_composing())
                    .unwrap_or(false);
                if !composing {
                    app.switch_view(View::Gallery, false);
                    return LRESULT(0);
                }
            }
            if app.handle_key(vk, ctrl, shift) {
                LRESULT(0)
            } else {
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
        }
        WM_CHAR => {
            if app.view == View::Gallery || app.view == View::Settings {
                return LRESULT(0);
            }
            let unit = wparam.0 as u32;
            let ctrl = unsafe { (GetKeyState(VK_CONTROL.0 as i32) as i16) < 0 };
            if ctrl || unit < 0x20 || unit == 0x7F || unit > 0xFFFF {
                return LRESULT(0);
            }
            if app.focus == Focus::None || !app.has_focus {
                return LRESULT(0);
            }
            let composing = app
                .active_editor()
                .map(|e| e.is_composing())
                .unwrap_or(false);
            if composing {
                return LRESULT(0);
            }
            let changed = app
                .active_editor()
                .map(|e| e.push_utf16_unit(unit as u16))
                .unwrap_or(false);
            if changed {
                app.after_edit("char");
            }
            LRESULT(0)
        }
        WM_IME_SETCONTEXT => {
            // 组合串由我们自己画；隐藏系统 IME 的组合浮窗，候选窗保留。
            let new_lparam = LPARAM((lparam.0 & !(ISC_SHOWUICOMPOSITIONWINDOW as isize)) as isize);
            unsafe { DefWindowProcW(hwnd, msg, wparam, new_lparam) }
        }
        WM_IME_STARTCOMPOSITION => {
            app.ime_start();
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_IME_COMPOSITION => {
            let flags = lparam.0 as u32;
            if app.ime_composition(flags) {
                LRESULT(0)
            } else {
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
        }
        WM_IME_ENDCOMPOSITION => {
            app.ime_end();
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_IME_CHAR => {
            if app.focus != Focus::None && app.has_focus {
                let composing = app
                    .active_editor()
                    .map(|e| e.is_composing())
                    .unwrap_or(false);
                if !composing {
                    let changed = app
                        .active_editor()
                        .map(|e| e.push_utf16_unit(wparam.0 as u16))
                        .unwrap_or(false);
                    if changed {
                        app.after_edit("ime-char");
                    }
                }
            }
            LRESULT(0)
        }
        WM_APP_FOCUS_EDITOR => {
            if app.view == View::Gallery {
                app.switch_view(View::Text, true);
            }
            let kind = match wparam.0 {
                1 => Focus::Single,
                2 => Focus::Multi,
                _ => Focus::None,
            };
            app.set_editor_focus(kind);
            unsafe {
                let _ = SetFocus(Some(hwnd));
            }
            LRESULT(0)
        }
        WM_APP_GALLERY_FOCUS => {
            if app.view != View::Gallery {
                app.switch_view(View::Gallery, false);
            }
            app.gallery_set_focus_index(wparam.0 as usize);
            unsafe {
                let _ = SetFocus(Some(hwnd));
            }
            LRESULT(0)
        }
        WM_APP_GALLERY_ACTIVATE => {
            if app.view == View::Gallery {
                app.gallery_activate_focused();
            }
            LRESULT(0)
        }
        WM_APP_GALLERY_VIEW => {
            if wparam.0 == 1 {
                app.switch_view(View::Text, true);
            } else {
                app.switch_view(View::Gallery, false);
            }
            LRESULT(0)
        }
        WM_APP_IME_FORCE_CN => {
            unsafe {
                let himc = ImmGetContext(hwnd);
                if !himc.is_invalid() {
                    let _ = ImmSetConversionStatus(
                        himc,
                        IME_CONVERSION_MODE(9), // NATIVE | FULLSHAPE
                        windows::Win32::UI::Input::Ime::IME_SMODE_NONE,
                    );
                    let _ = ImmReleaseContext(hwnd, himc);
                }
            }
            log("test: force IME native mode");
            LRESULT(0)
        }
        WM_COPYDATA => {
            let cds = unsafe { &*(lparam.0 as *const COPYDATASTRUCT) };
            if cds.dwData == WM_DATA_SET_EDITOR && !cds.lpData.is_null() {
                let bytes = unsafe {
                    std::slice::from_raw_parts(cds.lpData as *const u8, cds.cbData as usize)
                };
                if let Ok(s) = std::str::from_utf8(bytes) {
                    if let Some(ed) = app.active_editor() {
                        ed.cancel_composition();
                        ed.chars = s.chars().collect();
                        ed.caret = ed.chars.len();
                        ed.anchor = ed.caret;
                    }
                    app.after_edit("copydata-set");
                }
            }
            LRESULT(1)
        }
        WM_CLOSE => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe {
                let _ = KillTimer(Some(hwnd), TIMER_CARET);
                let _ = KillTimer(Some(hwnd), TIMER_GALLERY);
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

unsafe fn comp_string(himc: HIMC, flag: IME_COMPOSITION_STRING) -> Option<String> {
    let bytes = unsafe { ImmGetCompositionStringW(himc, flag, None, 0) };
    if bytes <= 0 {
        return Some(String::new());
    }
    let mut buf = vec![0u16; (bytes as usize + 1) / 2];
    let copied = unsafe {
        ImmGetCompositionStringW(
            himc,
            flag,
            Some(buf.as_mut_ptr() as *mut std::ffi::c_void),
            bytes as u32,
        )
    };
    if copied < 0 {
        return None;
    }
    let units = (copied as usize) / 2;
    buf.truncate(units.min(buf.len()));
    Some(String::from_utf16_lossy(&buf))
}

fn log(msg: &str) {
    use std::io::Write;
    let path = std::env::temp_dir().join("minivoco-native-b2.log");
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(f, "[{stamp}] {msg}");
    }
}
