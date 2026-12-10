//! 屏幕 caret 定位：优先 Win32 GetGUIThreadInfo；失败由预览窗回退底部。
//!
//! 这里只做只读探测，不改变前台窗口/焦点。

use std::sync::mpsc;
use std::time::Duration;

use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetGUIThreadInfo, GetWindowThreadProcessId, GUITHREADINFO,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaretRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl CaretRect {
    pub fn width(self) -> i32 {
        (self.right - self.left).max(0)
    }
}

/// 返回当前前台 GUI 线程 caret 的屏幕矩形。拿不到时返回 None（调用方回退底部）。
pub fn locate() -> Option<CaretRect> {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return None;
        }
        let tid = GetWindowThreadProcessId(fg, None);
        if tid == 0 {
            return None;
        }
        let mut info: GUITHREADINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
        if GetGUIThreadInfo(tid, &mut info).is_err() {
            return None;
        }
        if info.hwndCaret.0.is_null() {
            return None;
        }
        let r = info.rcCaret;
        if r.right <= r.left && r.bottom <= r.top {
            return None;
        }
        let mut pt = POINT {
            x: r.left,
            y: r.top,
        };
        if !ClientToScreen(info.hwndCaret, &mut pt).as_bool() {
            return None;
        }
        let w = (r.right - r.left).max(1);
        let h = (r.bottom - r.top).max(1);
        Some(CaretRect {
            left: pt.x,
            top: pt.y,
            right: pt.x + w,
            bottom: pt.y + h,
        })
    }
}

/// Win32 caret 优先；失败走 UIA TextPattern（Chrome/Office 等），120ms 超时。
pub fn locate_with_uia(hwnd: isize, timeout_ms: u64) -> Option<CaretRect> {
    if let Some(r) = locate() {
        return Some(r);
    }
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(unsafe { uia_locate_inner(hwnd) });
    });
    rx.recv_timeout(Duration::from_millis(timeout_ms))
        .ok()
        .flatten()
}

unsafe fn text_rect_from_element(
    elem: &windows::Win32::UI::Accessibility::IUIAutomationElement,
) -> Option<CaretRect> {
    use windows::Win32::System::Ole::{
        SafeArrayAccessData, SafeArrayDestroy, SafeArrayGetLBound, SafeArrayGetUBound,
        SafeArrayUnaccessData,
    };
    use windows::Win32::UI::Accessibility::{IUIAutomationTextPattern, UIA_TextPatternId};
    let pattern: IUIAutomationTextPattern = elem.GetCurrentPatternAs(UIA_TextPatternId).ok()?;
    let selection = pattern.GetSelection().ok()?;
    if selection.Length().ok()? <= 0 {
        return None;
    }
    let range = selection.GetElement(0).ok()?;
    let sa = range.GetBoundingRectangles().ok()?;
    if sa.is_null() {
        return None;
    }
    let lb = SafeArrayGetLBound(sa, 1).ok()?;
    let ub = SafeArrayGetUBound(sa, 1).ok()?;
    let count = (ub - lb + 1).max(0) as usize;
    let mut ptr: *mut core::ffi::c_void = std::ptr::null_mut();
    if SafeArrayAccessData(sa, &mut ptr).is_err() || ptr.is_null() {
        let _ = SafeArrayDestroy(sa);
        return None;
    }
    let vals = std::slice::from_raw_parts(ptr as *const f64, count);
    let mut out = None;
    if vals.len() >= 4 {
        let i = (vals.len() / 4 - 1) * 4;
        let l = vals[i];
        let t = vals[i + 1];
        let w = vals[i + 2];
        let h = vals[i + 3];
        if l.is_finite() && t.is_finite() {
            let h = if h > 0.0 { h } else { 16.0 };
            out = Some(CaretRect {
                left: l.round() as i32,
                top: t.round() as i32,
                right: (l + w.max(1.0)).round() as i32,
                bottom: (t + h).round() as i32,
            });
        }
    }
    let _ = SafeArrayUnaccessData(sa);
    let _ = SafeArrayDestroy(sa);
    out
}

unsafe fn descendant_text_rect(
    automation: &windows::Win32::UI::Accessibility::IUIAutomation,
    elem: &windows::Win32::UI::Accessibility::IUIAutomationElement,
) -> Option<CaretRect> {
    use windows::Win32::UI::Accessibility::{
        TreeScope_Descendants, UIA_DocumentControlTypeId, UIA_EditControlTypeId,
    };
    let cond = automation.CreateTrueCondition().ok()?;
    let arr = elem.FindAll(TreeScope_Descendants, &cond).ok()?;
    let n = arr.Length().ok()?;
    for i in 0..n {
        let Ok(e) = arr.GetElement(i) else {
            continue;
        };
        let Ok(ct) = e.CurrentControlType() else {
            continue;
        };
        if ct != UIA_EditControlTypeId && ct != UIA_DocumentControlTypeId {
            continue;
        }
        if let Some(r) = text_rect_from_element(&e) {
            return Some(r);
        }
    }
    None
}

unsafe fn uia_locate_inner(hwnd: isize) -> Option<CaretRect> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
    };
    use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation};
    if hwnd == 0 {
        return None;
    }
    let init = CoInitializeEx(None, COINIT_MULTITHREADED);
    let should_uninit = init.is_ok();
    let result = (|| {
        let automation: IUIAutomation =
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        // Chrome/Edge 的顶层窗口没有 TextPattern，必须从 UIA 焦点元素或它的子元素取。
        if let Ok(focused) = automation.GetFocusedElement() {
            if let Some(r) = text_rect_from_element(&focused) {
                return Some(r);
            }
            if let Some(r) = descendant_text_rect(&automation, &focused) {
                return Some(r);
            }
            return None;
        }
        let elem = automation
            .ElementFromHandle(HWND(hwnd as *mut core::ffi::c_void))
            .ok()?;
        if let Some(r) = text_rect_from_element(&elem) {
            return Some(r);
        }
        descendant_text_rect(&automation, &elem)
    })();
    if should_uninit {
        windows::Win32::System::Com::CoUninitialize();
    }
    result
}

/// 当前前台窗口句柄（用于粘贴前确认目标没被切走）。
pub fn foreground_hwnd() -> isize {
    unsafe { GetForegroundWindow().0 as isize }
}

/// 目标窗口线程当前焦点控件（跨进程只读）。
pub fn focus_info(h: isize) -> String {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetGUIThreadInfo, GetWindowThreadProcessId, GUITHREADINFO,
    };
    if h == 0 {
        return "0x0".into();
    }
    let hwnd = HWND(h as *mut core::ffi::c_void);
    unsafe {
        let tid = GetWindowThreadProcessId(hwnd, None);
        if tid == 0 {
            return "tid=0".into();
        }
        let mut info: GUITHREADINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
        if GetGUIThreadInfo(tid, &mut info).is_err() {
            return "no-gui-thread-info".into();
        }
        format!(
            "focus={} caret={}",
            hwnd_info(info.hwndFocus.0 as isize),
            hwnd_info(info.hwndCaret.0 as isize)
        )
    }
}

pub fn focus_hwnd(h: isize) -> Option<isize> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetGUIThreadInfo, GetWindowThreadProcessId, GUITHREADINFO,
    };
    if h == 0 {
        return None;
    }
    let hwnd = HWND(h as *mut core::ffi::c_void);
    unsafe {
        let tid = GetWindowThreadProcessId(hwnd, None);
        if tid == 0 {
            return None;
        }
        let mut info: GUITHREADINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
        if GetGUIThreadInfo(tid, &mut info).is_err() || info.hwndFocus.0.is_null() {
            return None;
        }
        Some(info.hwndFocus.0 as isize)
    }
}

pub fn alt_down() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    unsafe { (GetAsyncKeyState(0x12) as u16 & 0x8000) != 0 }
}

pub fn modifier_state() -> String {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    let down = |v: i32| unsafe { (GetAsyncKeyState(v) as u16 & 0x8000) != 0 };
    format!(
        "alt={} lalt={} ralt={} ctrl={} shift={}",
        down(0x12),
        down(0xA4),
        down(0xA5),
        down(0x11),
        down(0x10)
    )
}

/// 调试/证据用：窗口句柄 + 标题 + 类名（不读取输入内容）。
pub fn hwnd_info(h: isize) -> String {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetWindowTextW};
    if h == 0 {
        return "0x0".into();
    }
    let hwnd = HWND(h as *mut core::ffi::c_void);
    let mut title = [0u16; 256];
    let mut class = [0u16; 256];
    unsafe {
        let nt = GetWindowTextW(hwnd, &mut title) as usize;
        let nc = GetClassNameW(hwnd, &mut class) as usize;
        format!(
            "0x{h:x} {:?} [{:?}]",
            String::from_utf16_lossy(&title[..nt.min(title.len())]),
            String::from_utf16_lossy(&class[..nc.min(class.len())])
        )
    }
}
