//! 全局热键（WH_KEYBOARD_LL 低级键盘钩子）、按键状态与松开确认判定。
//! 自 main.rs 拆出（S1.2 第 1 步，行为不变）。

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, Ordering as AO};
use std::sync::mpsc::{self, Sender};
use std::sync::OnceLock;

use crate::config;
use crate::{append_log, now_cn, Cmd, AUTO_START_COOLDOWN_MS};

// ============ 全局热键：WH_KEYBOARD_LL 低级键盘钩子 ============
// 用钩子而不是 RegisterHotKey：纯修饰键（右Alt）能按住说话，且不会吞掉普通键。
pub(crate) static HK_TX: OnceLock<Sender<Cmd>> = OnceLock::new();
pub(crate) static HK_VK: AtomicU32 = AtomicU32::new(0xA5);
pub(crate) static HK_MODS: AtomicU32 = AtomicU32::new(0);
pub(crate) static HK_HOLD: AtomicBool = AtomicBool::new(true);
pub(crate) static HK_DOWN: AtomicBool = AtomicBool::new(false);
pub(crate) static HK_MODIFIER_ONLY: AtomicBool = AtomicBool::new(true);
pub(crate) static HK_OTHER_KEY: AtomicBool = AtomicBool::new(false);
/// 钩子发过一次“开始录音”还没被 StartRec 消费；用来区分热键启动与球/托盘启动。
pub(crate) static HK_STARTED: AtomicBool = AtomicBool::new(false);
/// 录音启动来源：热键按住（可以靠物理键状态校验松开）还是球/托盘（不校验）。
pub(crate) static REC_FROM_HOTKEY: AtomicBool = AtomicBool::new(false);
/// 连续读到“物理键已松开”的 tick 数；≥10（约 330ms）才补发 StopRec，避免抖动误停。
pub(crate) static HK_RELEASE_TICKS: AtomicU32 = AtomicU32::new(0);
/// 本次录音已经历的 tick 数；刚开始的 800ms 内不做松开补偿（按下瞬间状态还没稳定）。
pub(crate) static REC_TICKS: AtomicU32 = AtomicU32::new(0);
/// 纯修饰键按下后 220ms 内若又按了别的键（Alt+Tab 等）则取消录音；
/// 由主循环按到期时间检查，不在钩子回调里 spawn 线程（降低被系统摘钩风险）。
pub(crate) static HK_OTHER_CANCEL_MS: AtomicU64 = AtomicU64::new(0);
/// 每次热键按下（新录音）自增的代号：防止延迟的 CancelRec 误杀下一段录音。
pub(crate) static HK_REC_ID: AtomicU64 = AtomicU64::new(0);
/// 本次“取消候选”所属的录音代号（只在按下后 220ms 组合键窗口内被标记）。
pub(crate) static HK_OTHER_REC_ID: AtomicU64 = AtomicU64::new(0);
/// 窗口外的其他键每次录音只记一行日志（用于追 F5 等来源），不影响录音。
pub(crate) static HK_OTHER_OUTSIDE_LOGGED: AtomicBool = AtomicBool::new(false);
/// 低级键盘钩子句柄（`SetWindowsHookExW` 返回值缓存）。
pub(crate) static HK_HOOK: AtomicIsize = AtomicIsize::new(0);
pub(crate) static HK_T0: OnceLock<std::time::Instant> = OnceLock::new();

/// SayAll 模式镜像（配置）：监听线程只读原子，不锁 cfg。
pub(crate) static SAYALL_MODE: AtomicBool = AtomicBool::new(false);
/// 自动听模式镜像（mode=auto）：监听线程按电平自动起停，不依赖热键注入。
pub(crate) static AUTO_MODE: AtomicBool = AtomicBool::new(false);
/// 自动听的全局起录冷却（电平兜底与 SayAll 事件监测共用，防止两路同时发 StartRec）。
pub(crate) static AUTO_LAST_START_MS: AtomicU64 = AtomicU64::new(0);
pub(crate) static SAYALL_GEN: AtomicU64 = AtomicU64::new(0);

pub(crate) fn hk_now_ms() -> u64 {
    HK_T0
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_millis() as u64
}

/// 其他键只在“热键按下后 220ms 的组合键窗口内”才算取消候选；窗口外一律不影响录音。
pub(crate) fn other_key_marks_cancel(
    is_down: bool,
    hk_down: bool,
    now_ms: u64,
    deadline_ms: u64,
) -> bool {
    is_down && hk_down && deadline_ms != 0 && now_ms <= deadline_ms
}

/// 松开时是否走取消：仅 modifier-only 热键 + 窗口内标记过其他键。
pub(crate) fn should_cancel_on_up(modifier_only: bool, other_key: bool) -> bool {
    modifier_only && other_key
}
/// 钩子日志走独立线程：低层钩子回调里绝不能同步开文件写盘（会超 LowLevelHooksTimeout
/// 被系统静默摘钩），这里只做一次 try_send。
pub(crate) static HK_LOG_TX: OnceLock<Sender<String>> = OnceLock::new();

pub(crate) fn hook_log(line: String) {
    if let Some(tx) = HK_LOG_TX.get() {
        // unbounded channel：send 不阻塞，钩子回调里也不会等 IO。
        let _ = tx.send(line);
    }
}

pub(crate) fn start_hook_logger(root: PathBuf) {
    let (tx, rx) = mpsc::channel::<String>();
    if HK_LOG_TX.set(tx).is_err() {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("voicelet-hooklog".into())
        .spawn(move || {
            for line in rx {
                let _ = append_log(&root, &format!("[{}] {line}", now_cn().0));
            }
        });
}
pub(crate) fn install_hotkey_hook(tx: Sender<Cmd>) {
    let _ = HK_TX.set(tx);
    match unsafe {
        windows::Win32::UI::WindowsAndMessaging::SetWindowsHookExW(
            windows::Win32::UI::WindowsAndMessaging::WH_KEYBOARD_LL,
            Some(kbd_proc),
            None,
            0,
        )
    } {
        Ok(h) => {
            HK_HOOK.store(h.0 as isize, AO::SeqCst);
        }
        Err(e) => {
            eprintln!("键盘钩子安装失败: {e}");
        }
    }
}

pub(crate) fn hotkey_binding_changed(
    old_mode: &str,
    old_hk: &config::HotkeyCfg,
    new_mode: &str,
    new_hk: &config::HotkeyCfg,
) -> bool {
    old_mode != new_mode || config::hotkey_string(old_hk) != config::hotkey_string(new_hk)
}

pub(crate) fn apply_hotkey(hk: &config::HotkeyCfg, hold: bool) {
    let (vk, mods) = config::hotkey_vk(hk);
    HK_VK.store(vk as u32, AO::SeqCst);
    HK_MODS.store(mods, AO::SeqCst);
    HK_HOLD.store(hold, AO::SeqCst);
    HK_MODIFIER_ONLY.store(hk.modifier_only, AO::SeqCst);
}

/// 自动听请求起录：全局冷却内只接受一次，两路触发（SayAll 日志事件 / CABLE 电平）
/// 都走这里，避免同一会话连发两次 StartRec。
pub(crate) fn auto_request_start(tx: &Sender<Cmd>) -> bool {
    let now = hk_now_ms();
    let last = AUTO_LAST_START_MS.load(AO::SeqCst);
    if last != 0 && now.saturating_sub(last) < AUTO_START_COOLDOWN_MS {
        return false;
    }
    AUTO_LAST_START_MS.store(now, AO::SeqCst);
    let _ = tx.send(Cmd::StartRec);
    true
}

/// 按设置安装热键行为；SayAll 模式只监测对方，不绑定我们这边的键盘热键。
pub(crate) fn apply_hotkey_mode(hk: &config::HotkeyCfg, mode: &str, sayall_mode: bool) {
    let auto = sayall_mode;
    AUTO_MODE.store(auto, AO::SeqCst);
    if auto {
        HK_VK.store(0, AO::SeqCst);
        HK_MODS.store(0, AO::SeqCst);
        HK_HOLD.store(false, AO::SeqCst);
        HK_MODIFIER_ONLY.store(false, AO::SeqCst);
        return;
    }
    apply_hotkey(hk, mode == "hold");
}

pub(crate) fn mods_ok(need: u32) -> bool {
    if need == 0 {
        return true;
    }
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    let down = |vk: i32| unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 };
    let ctrl = down(0x11) || down(0xA2) || down(0xA3);
    let shift = down(0x10) || down(0xA0) || down(0xA1);
    let alt = down(0x12) || down(0xA4) || down(0xA5);
    let win = down(0x5B) || down(0x5C);
    (need & config::MOD_CTRL == 0 || ctrl)
        && (need & config::MOD_SHIFT == 0 || shift)
        && (need & config::MOD_ALT == 0 || alt)
        && (need & config::MOD_WIN == 0 || win)
}

/// 物理键是否按下：修饰键同时检查通用 VK（VK_MENU 等），避免只读扩展 VK 时漏判。
pub(crate) fn hotkey_physically_down(vk: u16, modifier_only: bool) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    let down = |v: i32| unsafe { (GetAsyncKeyState(v) as u16 & 0x8000) != 0 };
    if vk == 0 {
        return false;
    }
    if !modifier_only {
        return down(vk as i32);
    }
    match vk {
        0xA4 | 0xA5 | 0x12 => down(0x12) || down(0xA4) || down(0xA5),
        0xA2 | 0xA3 | 0x11 => down(0x11) || down(0xA2) || down(0xA3),
        0xA0 | 0xA1 | 0x10 => down(0x10) || down(0xA0) || down(0xA1),
        0x5B | 0x5C => down(0x5B) || down(0x5C),
        _ => down(vk as i32),
    }
}

pub(crate) fn hotkey_phys_diag(vk: u16) -> String {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    let bit = |v: i32| -> u8 { unsafe { ((GetAsyncKeyState(v) as u16 & 0x8000) != 0) as u8 } };
    format!(
        "vk=0x{vk:02X} down(vk/0x12/0xA4/0xA5)={}/{}/{}/{}",
        bit(vk as i32),
        bit(0x12),
        bit(0xA4),
        bit(0xA5)
    )
}

pub(crate) unsafe extern "system" fn kbd_proc(
    code: i32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    if code >= 0 {
        let kb = unsafe {
            &*(lparam.0 as *const windows::Win32::UI::WindowsAndMessaging::KBDLLHOOKSTRUCT)
        };
        let vk = kb.vkCode as u16;
        let target = HK_VK.load(AO::Relaxed) as u16;
        use windows::Win32::UI::WindowsAndMessaging::{
            WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
        };
        let msg = wparam.0 as u32;
        let is_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
        let is_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
        if target == 0 {
            return unsafe {
                windows::Win32::UI::WindowsAndMessaging::CallNextHookEx(None, code, wparam, lparam)
            };
        }
        if vk != target {
            // 纯修饰键热键（如右 Alt）开始录音后，只有“按下后 220ms 内”的其他键才算
            // 组合键候选（Alt+Tab、Alt+菜单字母等）；长录音中途的任何按键只放行，不影响录音。
            let down_during = is_down && HK_DOWN.load(AO::Relaxed);
            let deadline = HK_OTHER_CANCEL_MS.load(AO::SeqCst);
            if down_during {
                // kb.flags.0 & 0x10 = LLKHF_INJECTED：区分实体按键与软件模拟（追 F5 来源用）。
                let injected = (kb.flags.0 & 0x10) != 0;
                if other_key_marks_cancel(is_down, true, hk_now_ms(), deadline) {
                    if !HK_OTHER_KEY.swap(true, AO::SeqCst) {
                        HK_OTHER_REC_ID.store(HK_REC_ID.load(AO::SeqCst), AO::SeqCst);
                        hook_log(format!(
                            "[hotkey] 录音中按下其他键 vk=0x{vk:02X} scan=0x{:02X} injected={injected}（组合键窗口内，标记取消候选）",
                            kb.scanCode
                        ));
                    }
                } else if !HK_OTHER_OUTSIDE_LOGGED.swap(true, AO::SeqCst) {
                    hook_log(format!(
                        "[hotkey] 录音中按下其他键 vk=0x{vk:02X} scan=0x{:02X} injected={injected}（窗口外，忽略，不影响录音）",
                        kb.scanCode
                    ));
                }
            }
            return unsafe {
                windows::Win32::UI::WindowsAndMessaging::CallNextHookEx(None, code, wparam, lparam)
            };
        }
        if is_down && mods_ok(HK_MODS.load(AO::Relaxed)) {
            if !HK_DOWN.swap(true, AO::SeqCst) {
                // 纯修饰键：Ctrl/Shift/Win 同时按着（AltGr 等）不触发
                if HK_MODIFIER_ONLY.load(AO::Relaxed) {
                    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
                    let down = |v: i32| unsafe { (GetAsyncKeyState(v) as u16 & 0x8000) != 0 };
                    if down(0x11)
                        || down(0xA2)
                        || down(0xA3)
                        || down(0x10)
                        || down(0xA0)
                        || down(0xA1)
                        || down(0x5B)
                        || down(0x5C)
                    {
                        HK_DOWN.store(false, AO::SeqCst);
                        hook_log(
                            "[hotkey] DOWN 拒绝：Ctrl/Shift/Win 同时按着（AltGr 等）".to_string(),
                        );
                        return unsafe {
                            windows::Win32::UI::WindowsAndMessaging::CallNextHookEx(
                                None, code, wparam, lparam,
                            )
                        };
                    }
                }
                HK_REC_ID.fetch_add(1, AO::SeqCst);
                HK_OTHER_KEY.store(false, AO::SeqCst);
                HK_OTHER_OUTSIDE_LOGGED.store(false, AO::SeqCst);
                HK_OTHER_CANCEL_MS.store(0, AO::SeqCst);
                hook_log(format!(
                    "[hotkey] DOWN vk=0x{vk:02X} hold={} modifier_only={}",
                    HK_HOLD.load(AO::Relaxed),
                    HK_MODIFIER_ONLY.load(AO::Relaxed)
                ));
                if let Some(tx) = HK_TX.get() {
                    HK_STARTED.store(true, AO::SeqCst);
                    let cmd = if HK_HOLD.load(AO::Relaxed) {
                        Cmd::StartRec
                    } else {
                        Cmd::ToggleRec
                    };
                    let _ = tx.send(cmd);
                    if HK_MODIFIER_ONLY.load(AO::Relaxed) {
                        HK_OTHER_CANCEL_MS.store(hk_now_ms() + 220, AO::SeqCst);
                    }
                }
                // 吞掉热键按键：Alt 不落到前台软件，Chromium 不再开菜单，
                // 也就不需要再用 Esc 去关（否则 Esc 会误关其他软件）。
                return windows::Win32::Foundation::LRESULT(1);
            }
            // 长按 auto-repeat 也吞，避免松手前再触发一次。
            return windows::Win32::Foundation::LRESULT(1);
        } else if is_up {
            HK_OTHER_CANCEL_MS.store(0, AO::SeqCst);
            let was_down = HK_DOWN.swap(false, AO::SeqCst);
            hook_log(format!(
                "[hotkey] UP vk=0x{vk:02X} was_down={was_down} other={} hold={} flags=0x{:X} scan=0x{:02X}",
                HK_OTHER_KEY.load(AO::SeqCst),
                HK_HOLD.load(AO::Relaxed),
                kb.flags.0,
                kb.scanCode
            ));
            if was_down && HK_HOLD.load(AO::Relaxed) {
                if let Some(tx) = HK_TX.get() {
                    let cmd = if should_cancel_on_up(
                        HK_MODIFIER_ONLY.load(AO::Relaxed),
                        HK_OTHER_KEY.load(AO::SeqCst),
                    ) {
                        Cmd::CancelRec {
                            rec_id: HK_OTHER_REC_ID.load(AO::SeqCst),
                        }
                    } else {
                        // 抬起不直接停：先进松开确认窗口（StartRec 的窗口内再按下会取消停止）。
                        Cmd::ReleaseRec
                    };
                    let _ = tx.send(cmd);
                }
            }
            if was_down {
                // 这次抬键属于被吞的那次按下，一并吞掉，避免 APP 端认为 Alt 仍按下。
                return windows::Win32::Foundation::LRESULT(1);
            }
        }
    }
    unsafe { windows::Win32::UI::WindowsAndMessaging::CallNextHookEx(None, code, wparam, lparam) }
}

/// 热键抬起后的「松开确认」窗口（按键抖动过滤/续说同段；2026-12-21 00:57 用户再调：3 秒太长，压到 1 秒左右）。
/// 松开后先等 1 秒，窗口内重新按下 = 误松接续，取消停止、继续同一段录音；
/// 到期没有新按下才停录并进入文字处理。适用于热键设置里用户自定义的任意按住热键（不写死右 Alt）。
pub(crate) const RELEASE_CONFIRM_MS: u64 = 1000;
/// SayAll（无线麦）模式下，遥控器会在说话停顿处提前发 AUDIO_STOP(0x02) 并释放
/// 虚拟右 Alt；用户日志里的续说停顿为 3–7.5 秒。热键抬起后保留录音到这段宽限结束，
/// 期间新的 STREAM_START/按下沿会取消停止、继续同一段录音，避免把一句话切成多段上屏。
pub(crate) const SAYALL_RELEASE_CONFIRM_MS: u64 = 8000;
/// 松开确认到期时，录音电平还高于此值 → 还听得到说话声，判为假 UP，继续录音。
pub(crate) const RELEASE_STILL_SPEAK_LEVEL: f32 = 0.01;

/// 松开确认窗长度：SayAll 模式用跨 STOP 续听宽限，其余模式保持 1 秒。
pub(crate) fn release_confirm_ms(sayall_mode: bool) -> u64 {
    if sayall_mode {
        SAYALL_RELEASE_CONFIRM_MS
    } else {
        RELEASE_CONFIRM_MS
    }
}
/// 松开确认到期后的处置：没有录音→只清理；窗口期听到说话声→假 UP 续听；否则停录。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReleaseConfirmOutcome {
    Clear,
    RearmFakeUp,
    Stop,
}

pub(crate) fn release_confirm_outcome(rec_active: bool, voice_seen: bool) -> ReleaseConfirmOutcome {
    if !rec_active {
        ReleaseConfirmOutcome::Clear
    } else if voice_seen {
        ReleaseConfirmOutcome::RearmFakeUp
    } else {
        ReleaseConfirmOutcome::Stop
    }
}
/// 热键抬起的松开确认只对“热键启动且仍在录音”的按住录音生效。
pub(crate) fn should_schedule_release_stop(rec_active: bool, from_hotkey: bool) -> bool {
    rec_active && from_hotkey
}

/// 松开确认到期时还听得到说话声（大概率是假 UP，手其实还按着）→ 不停止。
pub(crate) fn release_window_still_speaking(level: f32) -> bool {
    level >= RELEASE_STILL_SPEAK_LEVEL
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_change_requires_hotkey_reapply() {
        let hk = config::HotkeyCfg::default();
        assert!(hotkey_binding_changed("hold", &hk, "toggle", &hk));
        assert!(!hotkey_binding_changed("toggle", &hk, "toggle", &hk));
    }

    #[test]
    fn release_confirm_only_for_active_hotkey_recording() {
        assert!(should_schedule_release_stop(true, true));
        assert!(!should_schedule_release_stop(false, true));
        assert!(!should_schedule_release_stop(true, false));
        assert!(!should_schedule_release_stop(false, false));
        // 2026-12-21 00:57 用户再调：松开确认窗=1 秒左右的防抖/续说窗口
        assert!(RELEASE_CONFIRM_MS >= 500 && RELEASE_CONFIRM_MS <= 1500);
        // SayAll（无线麦）场景：遥控器提前 STOP 的停顿实测 3–7.5 秒；续听宽限覆盖到 8 秒
        assert_eq!(release_confirm_ms(false), RELEASE_CONFIRM_MS);
        assert_eq!(release_confirm_ms(true), SAYALL_RELEASE_CONFIRM_MS);
        assert!(SAYALL_RELEASE_CONFIRM_MS >= 7_600 && SAYALL_RELEASE_CONFIRM_MS <= 10_000);
        // 到期时还听得到说话声 → 判假 UP，继续录音（2026-12-21 02:43 用户日志反馈）
        assert!(release_window_still_speaking(0.02));
        assert!(!release_window_still_speaking(0.0));
    }

    #[test]
    fn other_key_only_cancels_inside_initial_combo_window() {
        // 按下右 Alt 后 220ms 内按到别的键 → 取消候选（Alt+Tab 等组合键）
        assert!(other_key_marks_cancel(true, true, 100, 220));
        assert!(other_key_marks_cancel(true, true, 220, 220)); // 边界含
                                                               // 窗口外（长录音第 3 秒才按 F5 等）→ 不算取消候选
        assert!(!other_key_marks_cancel(true, true, 221, 220));
        assert!(!other_key_marks_cancel(true, true, 3000, 220));
        // 没有窗口（非 modifier-only / 未按下热键 / 已抬起）→ 永不标记
        assert!(!other_key_marks_cancel(true, true, 100, 0));
        assert!(!other_key_marks_cancel(false, true, 100, 220));
        assert!(!other_key_marks_cancel(true, false, 100, 220));
        // 松开时只有 modifier-only 且窗口内标记过才取消
        assert!(should_cancel_on_up(true, true));
        assert!(!should_cancel_on_up(true, false));
        assert!(!should_cancel_on_up(false, true));
        assert!(!should_cancel_on_up(false, false));
    }
}
