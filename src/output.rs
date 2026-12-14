use std::sync::mpsc;
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Threading::{
    CreateWaitableTimerExW, SetWaitableTimer, WaitForSingleObject,
    CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, INFINITE, TIMER_ALL_ACCESS,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, VIRTUAL_KEY,
};

fn send_vk_checked(vk: u16, up: bool) -> u32 {
    let flags = KEYBD_EVENT_FLAGS(if up { KEYEVENTF_KEYUP.0 } else { 0 });
    let inp = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    unsafe { SendInput(&[inp], std::mem::size_of::<INPUT>() as i32) }
}

/// 把修饰键的“按下”状态清干净（只清物理上已松开的，用户真按着的不动）。
///
/// 为什么必须有这一步：目标窗口的修饰键状态是消息驱动的。热键若是纯修饰键
/// （默认右 Alt），低层钩子会把它的按下/抬起都吞掉，前台窗口可能仍认为
/// Alt/Ctrl 处于按下状态；这时注入 Ctrl+V 会变成 Alt+Ctrl+V、注入换行会变成
/// Alt+Enter（浏览器/资源管理器里等于关窗口/关标签）。
/// 粘字前后各清一次，代价是几个多余的 keyup，不会误伤。
pub fn release_modifiers() {
    // Ctrl(左/右) / Shift(左/右) / Alt(左/右) / Win(左/右) / Menu
    const MODS: [u16; 11] = [
        0x11, 0xA2, 0xA3, 0x10, 0xA0, 0xA1, 0x12, 0xA4, 0xA5, 0x5B, 0x5C,
    ];
    for vk in MODS {
        let physically_down = unsafe {
            (windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(vk as i32) as u16
                & 0x8000)
                != 0
        };
        if physically_down {
            continue;
        }
        let _ = send_vk_checked(vk, true);
    }
}

/// 需要真实按键（而不是 Unicode 字符）的控制字符。
fn vk_for_char(ch: char) -> Option<u16> {
    match ch {
        '\n' | '\r' => Some(0x0D), // VK_RETURN
        '\t' => Some(0x09),        // VK_TAB
        _ => None,
    }
}

fn send_unicode_checked(ch: u16, up: bool) -> u32 {
    let flags = KEYBD_EVENT_FLAGS(if up {
        KEYEVENTF_KEYUP.0 | KEYEVENTF_UNICODE.0
    } else {
        KEYEVENTF_UNICODE.0
    });
    let inp = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(0),
                wScan: ch,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    unsafe { SendInput(&[inp], std::mem::size_of::<INPUT>() as i32) }
}

/// 打字速度档位：每字符间隔 + 句末/句内标点停顿。
/// 三档必须明显拉开；剪贴板模式不使用本结构。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpeedProfile {
    pub per_char_ms: u64,
    pub sentence_pause_ms: u64,
    pub clause_pause_ms: u64,
}

pub fn speed_profile(speed: &str) -> SpeedProfile {
    match speed {
        "fast" => SpeedProfile {
            per_char_ms: 12,
            sentence_pause_ms: 120,
            clause_pause_ms: 40,
        },
        "slow" => SpeedProfile {
            per_char_ms: 140,
            sentence_pause_ms: 360,
            clause_pause_ms: 140,
        },
        _ => SpeedProfile {
            per_char_ms: 45,
            sentence_pause_ms: 240,
            clause_pause_ms: 90,
        },
    }
}

fn punct_pause(ch: char, p: &SpeedProfile) -> u64 {
    if ch == '\n' {
        return p.sentence_pause_ms;
    }
    match ch {
        '。' | '！' | '？' | '.' | '!' | '?' => p.sentence_pause_ms,
        '，' | '、' | '；' | '：' | ',' | ';' | ':' => p.clause_pause_ms,
        _ => 0,
    }
}

/// 单字符计划延迟（毫秒），纯函数便于单测。
fn delay_for(i: usize, ch: char, p: &SpeedProfile) -> u64 {
    let jitter = 0.8 + ((i * 37 % 41) as f64 / 100.0); // 0.80–1.20 确定性抖动
    (p.per_char_ms as f64 * jitter) as u64 + punct_pause(ch, p)
}

/// 高精度等待：Windows 默认 Sleep 粒度约 15.6ms，会把 fast/normal 抹平。
/// 这里用 high-resolution waitable timer；创建失败时回退普通 sleep。
struct HiResTimer(HANDLE);

impl HiResTimer {
    fn new() -> Option<Self> {
        unsafe {
            CreateWaitableTimerExW(
                None,
                PCWSTR::null(),
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS.0,
            )
        }
        .ok()
        .map(Self)
    }

    fn wait(&self, duration: Duration) {
        if duration.is_zero() {
            return;
        }
        let due = -((duration.as_nanos() / 100) as i64);
        unsafe {
            if SetWaitableTimer(self.0, &due, 0, None, None, false).is_ok() {
                let _ = WaitForSingleObject(self.0, INFINITE);
                return;
            }
        }
        std::thread::sleep(duration);
    }
}

impl Drop for HiResTimer {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// 模拟打字：逐字注入，带节拍抖动与标点停顿；每字回调一次进度。
/// 按累计 deadline 等待，避免逐次 sleep 的累计漂移。
/// 返回 Err(n)：第 n 个字（0-based 字符计数）发送失败，n 是已成功输入的字数。
/// 失败立即停止，调用方可以只粘贴剩余后缀，避免整段重复。
pub fn type_text_animated(
    text: &str,
    profile: &SpeedProfile,
    mut on_progress: impl FnMut(usize, usize),
) -> Result<(), usize> {
    // 逐字注入里换行/Tab 走的是真实 VK，修饰键残留会变成 Alt+Enter 等组合。
    release_modifiers();
    let chars: Vec<char> = text.chars().collect();
    let total = chars.len();
    let timer = HiResTimer::new();
    let start = Instant::now();
    let mut target = Duration::ZERO;
    for (i, ch) in chars.iter().enumerate() {
        if let Some(vk) = vk_for_char(*ch) {
            let down = send_vk_checked(vk, false);
            if down == 0 {
                return Err(i);
            }
            let up = send_vk_checked(vk, true);
            if up == 0 {
                return Err(i + 1);
            }
        } else {
            let mut buf = [0u16; 2];
            for unit in ch.encode_utf16(&mut buf) {
                let down = send_unicode_checked(*unit, false);
                if down == 0 {
                    return Err(i);
                }
                let up = send_unicode_checked(*unit, true);
                if up == 0 {
                    // 字符已经按下去了，按已输入算，避免回退时再贴一遍。
                    return Err(i + 1);
                }
            }
        }
        // 每个字符都回报：流式显影需要按实际打字进度逐词对焦。
        on_progress(i + 1, total);
        target += Duration::from_millis(delay_for(i, *ch, profile));
        let elapsed = start.elapsed();
        if target > elapsed {
            let remaining = target - elapsed;
            match &timer {
                Some(t) => t.wait(remaining),
                None => std::thread::sleep(remaining),
            }
        }
    }
    Ok(())
}

/// 输出策略：直输失败时按设置回退到剪贴板，且只粘贴尚未直输的尾段。
/// 用泛型闭包是为了单测能模拟“直输失败/粘贴失败/部分成功”。
#[derive(Debug, PartialEq, Eq)]
pub enum Delivery {
    Typed,
    Pasted,
}

impl Delivery {
    pub fn mode(&self) -> &'static str {
        match self {
            Delivery::Typed => "typed",
            Delivery::Pasted => "pasted",
        }
    }
}

pub fn deliver_text<F, G>(
    text: &str,
    mode: &str,
    fallback: bool,
    mut type_fn: F,
    mut paste_fn: G,
) -> anyhow::Result<Delivery>
where
    F: FnMut(&str) -> Result<(), usize>,
    G: FnMut(&str) -> anyhow::Result<()>,
{
    if mode == "clip" {
        paste_fn(text)?;
        return Ok(Delivery::Pasted);
    }
    match type_fn(text) {
        Ok(()) => Ok(Delivery::Typed),
        Err(typed) => {
            if !fallback {
                anyhow::bail!("文字输出失败 · 已取消上屏");
            }
            let rest: String = text.chars().skip(typed).collect();
            if !rest.is_empty() {
                paste_fn(&rest).map_err(|e| anyhow::anyhow!("直输失败，剪贴板回退也失败：{e}"))?;
            }
            Ok(Delivery::Pasted)
        }
    }
}

/// 整段输出优先：先整体粘贴，失败才逐字注入。
/// 长文不再逐字等待；按“一起输出”的用户体验要求，type 模式也先试整段。
pub fn deliver_text_ordered<F, G>(
    text: &str,
    mode: &str,
    fallback: bool,
    mut paste_fn: G,
    mut type_fn: F,
) -> anyhow::Result<Delivery>
where
    F: FnMut(&str) -> Result<(), usize>,
    G: FnMut(&str) -> anyhow::Result<()>,
{
    if mode == "clip" {
        paste_fn(text)?;
        return Ok(Delivery::Pasted);
    }
    match paste_fn(text) {
        Ok(()) => Ok(Delivery::Pasted),
        Err(paste_err) => {
            if !fallback {
                return Err(paste_err.context("整段粘贴失败（未开回退）"));
            }
            type_fn(text)
                .map_err(|typed| anyhow::anyhow!("整段粘贴失败，逐字注入只完成 {typed} 字"))?;
            Ok(Delivery::Typed)
        }
    }
}

/// 只写剪贴板，不发送 Ctrl+V（前台已切走时保留内容）。
/// 剪贴板可能被其他程序长期占用；放到独立线程并限时，避免识别 worker 永久卡住。
pub fn copy_text(text: &str) -> anyhow::Result<()> {
    const CLIPBOARD_TIMEOUT: Duration = Duration::from_secs(3);
    let (tx, rx) = mpsc::channel();
    let text = text.to_string();
    std::thread::spawn(move || {
        let r = (|| -> anyhow::Result<()> {
            let mut cb = arboard::Clipboard::new()?;
            cb.set_text(text)?;
            Ok(())
        })();
        let _ = tx.send(r);
    });
    match rx.recv_timeout(CLIPBOARD_TIMEOUT) {
        Ok(r) => r,
        Err(RecvTimeoutError::Timeout) => {
            anyhow::bail!("剪贴板被占用超过3秒，未粘贴")
        }
        Err(RecvTimeoutError::Disconnected) => {
            anyhow::bail!("剪贴板写入线程异常退出")
        }
    }
}

fn is_edit_like(hwnd: isize) -> bool {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::GetClassNameW;
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(HWND(hwnd as *mut core::ffi::c_void), &mut buf) };
    if n <= 0 {
        return false;
    }
    let class = String::from_utf16_lossy(&buf[..n as usize]).to_ascii_lowercase();
    class == "edit" || class.starts_with("richedit") || class.contains("scintilla")
}

/// 只有标准编辑控件才发 WM_PASTE；浏览器顶层窗口会“成功”吞掉消息，必须走 Ctrl+V。
pub fn paste_to_control(text: &str, hwnd: isize) -> anyhow::Result<()> {
    if hwnd != 0 && is_edit_like(hwnd) {
        copy_text(text)?;
        use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{SendMessageW, WM_PASTE};
        let r = unsafe {
            SendMessageW(
                HWND(hwnd as *mut core::ffi::c_void),
                WM_PASTE,
                Some(WPARAM(0)),
                Some(LPARAM(0)),
            )
        };
        if r.0 != 0 {
            return Ok(());
        }
    }
    paste_text(text)
}

/// 剪贴板粘贴：写剪贴板 + 发送 Ctrl+V。
/// 热键已被低层钩子吞掉，不会再有 Alt 落在目标窗口，无需补 Alt 抬起。
pub fn paste_text(text: &str) -> anyhow::Result<()> {
    copy_text(text)?;
    // 注入 Ctrl+V 之前把残留修饰键清掉：否则 Alt 还“按着”，
    // 前台窗口收到的可能是 Alt+Ctrl+V，浏览器里会开菜单/丢焦点，
    // 严重时组合键直接关掉窗口。
    release_modifiers();
    // Ctrl down, V down/up, Ctrl up
    let vk = |v: u16, up: bool| {
        let flags = KEYBD_EVENT_FLAGS(if up { KEYEVENTF_KEYUP.0 } else { 0 });
        let inp = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(v),
                    wScan: 0,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        unsafe { SendInput(&[inp], std::mem::size_of::<INPUT>() as i32) }
    };
    let mut ok = true;
    ok &= vk(0x11, false) > 0;
    ok &= vk(0x56, false) > 0;
    ok &= vk(0x56, true) > 0;
    ok &= vk(0x11, true) > 0;
    // 收尾再清一次：万一 Ctrl 抬起被吞，别把 Ctrl 的按下状态留给下一个按键。
    release_modifiers();
    if !ok {
        anyhow::bail!("剪贴板已写入，但 Ctrl+V 注入失败");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newline_and_tab_use_real_vk() {
        assert_eq!(vk_for_char('\n'), Some(0x0D));
        assert_eq!(vk_for_char('\r'), Some(0x0D));
        assert_eq!(vk_for_char('\t'), Some(0x09));
        assert_eq!(vk_for_char(' '), None);
        assert_eq!(vk_for_char('，'), None);
    }

    #[test]
    fn speed_profile_values_and_monotonic_order() {
        let fast = speed_profile("fast");
        let normal = speed_profile("normal");
        let slow = speed_profile("slow");
        assert_eq!(
            fast,
            SpeedProfile {
                per_char_ms: 12,
                sentence_pause_ms: 120,
                clause_pause_ms: 40,
            }
        );
        assert_eq!(
            normal,
            SpeedProfile {
                per_char_ms: 45,
                sentence_pause_ms: 240,
                clause_pause_ms: 90,
            }
        );
        assert_eq!(
            slow,
            SpeedProfile {
                per_char_ms: 140,
                sentence_pause_ms: 360,
                clause_pause_ms: 140,
            }
        );
        assert!(fast.per_char_ms < normal.per_char_ms);
        assert!(normal.per_char_ms < slow.per_char_ms);
        assert!(fast.sentence_pause_ms < normal.sentence_pause_ms);
        assert!(normal.sentence_pause_ms < slow.sentence_pause_ms);
    }

    #[test]
    fn unknown_speed_falls_back_to_normal() {
        assert_eq!(speed_profile("turbo"), speed_profile("normal"));
        assert_eq!(speed_profile(""), speed_profile("normal"));
    }

    #[test]
    fn planned_delays_follow_formula_and_scale_with_speed() {
        let text: Vec<char> = "你好，世界。".chars().collect();
        let plan = |p: &SpeedProfile| -> Vec<u64> {
            text.iter()
                .enumerate()
                .map(|(i, ch)| delay_for(i, *ch, p))
                .collect()
        };
        let fast = plan(&speed_profile("fast"));
        let normal = plan(&speed_profile("normal"));
        let slow = plan(&speed_profile("slow"));
        assert_eq!(fast.len(), text.len());
        for i in 0..text.len() {
            assert!(fast[i] < normal[i], "i={i}");
            assert!(normal[i] < slow[i], "i={i}");
        }
        // 同一抖动序号下，句末标点比普通字符多出 sentence_pause；逗号多出 clause_pause。
        let p = speed_profile("normal");
        let plain = delay_for(1, '你', &p);
        let clause = delay_for(1, '，', &p);
        let sentence = delay_for(1, '。', &p);
        assert_eq!(clause, plain + 90);
        assert_eq!(sentence, plain + 240);
    }

    #[test]
    fn type_success_does_not_paste() {
        let mut pasted = Vec::new();
        let d = deliver_text(
            "hello",
            "type",
            true,
            |_| Ok(()),
            |s: &str| {
                pasted.push(s.to_string());
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(d, Delivery::Typed);
        assert!(pasted.is_empty());
    }

    #[test]
    fn ordered_pastes_whole_text_first() {
        let mut typed = Vec::new();
        let d = deliver_text_ordered(
            "hello world",
            "type",
            true,
            |s: &str| {
                assert_eq!(s, "hello world");
                Ok(())
            },
            |s: &str| {
                typed.push(s.to_string());
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(d, Delivery::Pasted);
        assert!(typed.is_empty());
    }

    #[test]
    fn ordered_falls_back_to_typing_when_paste_fails() {
        let mut typed = Vec::new();
        let d = deliver_text_ordered(
            "abc",
            "type",
            true,
            |_| anyhow::bail!("paste failed"),
            |s: &str| {
                typed.push(s.to_string());
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(d, Delivery::Typed);
        assert_eq!(typed, vec!["abc"]);
    }

    #[test]
    fn ordered_paste_failure_without_fallback_is_error() {
        let r = deliver_text_ordered("abc", "type", false, |_| anyhow::bail!("no"), |_| Ok(()));
        assert!(r.is_err());
    }

    #[test]
    fn fallback_pastes_only_unsent_suffix() {
        let mut pasted = Vec::new();
        let d = deliver_text(
            "abcdef",
            "type",
            true,
            |_| Err(3),
            |s: &str| {
                pasted.push(s.to_string());
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(d, Delivery::Pasted);
        assert_eq!(pasted, vec!["def"]);
    }

    #[test]
    fn fallback_off_reports_error() {
        let mut pasted = Vec::new();
        let r = deliver_text(
            "abc",
            "type",
            false,
            |_| Err(0),
            |s: &str| {
                pasted.push(s.to_string());
                Ok(())
            },
        );
        assert!(r.is_err());
        assert!(pasted.is_empty());
    }

    #[test]
    fn paste_failure_is_not_swallowed() {
        let r = deliver_text(
            "abcdef",
            "type",
            true,
            |_| Err(2),
            |_| Err(anyhow::anyhow!("clipboard busy")),
        );
        assert!(r.is_err());
        assert!(r.unwrap_err().to_string().contains("回退也失败"));
    }

    #[test]
    fn clip_mode_uses_clipboard() {
        let mut pasted = Vec::new();
        let d = deliver_text(
            "hello",
            "clip",
            false,
            |_| panic!("type must not run"),
            |s: &str| {
                pasted.push(s.to_string());
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(d, Delivery::Pasted);
        assert_eq!(pasted, vec!["hello"]);
    }
}
