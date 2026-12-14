//! Voicelet 最小 TSF 文本服务（输入法式上屏）。
//!
//! 结构：
//! - COM in-proc 服务器（DllGetClassObject / DllRegisterServer / DllUnregisterServer）
//! - TSF TIP：ITfTextInputProcessor（Activate/Deactivate）
//!   被激活时在激活线程上建一个隐藏窗口，并起读线程连接命名管道 `\\.\pipe\VoiceletIme`
//! - 收到一帧文字（u32 LE 长度 + UTF-8）→ 写入队列 → PostMessage 到隐藏窗口（回到激活线程）
//!   → ITfContext::RequestEditSession → ITfInsertAtSelection::InsertTextAtSelection 提交文字
//! - 只提交“前景窗口属于本进程”的文字（GetForegroundWindow 的 PID == 本进程 PID），
//!   所以服务端可以安全地向所有已连接实例广播同一帧。

#![cfg(windows)]

use std::collections::VecDeque;
use std::ffi::c_void;
use std::mem::size_of;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use windows::core::{implement, IUnknown, Interface, GUID, PCWSTR};
use windows::Win32::Foundation::{
    CLASS_E_CLASSNOTAVAILABLE, E_POINTER, HINSTANCE, HWND, LPARAM, LRESULT, S_FALSE, S_OK, WPARAM,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, IClassFactory, IClassFactory_Impl, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, HKL};
use windows::Win32::UI::TextServices::{
    CLSID_TF_CategoryMgr, CLSID_TF_InputProcessorProfiles, ITfCategoryMgr, ITfContext,
    ITfEditSession, ITfEditSession_Impl, ITfInputProcessorProfileMgr, ITfInputProcessorProfiles,
    ITfInsertAtSelection, ITfTextInputProcessor, ITfTextInputProcessor_Impl, ITfThreadMgr,
    GUID_TFCAT_TIP_KEYBOARD, INSERT_TEXT_AT_SELECTION_FLAGS, TF_CONTEXT_EDIT_CONTEXT_FLAGS,
    TF_ES_READWRITE, TF_ES_SYNC, TF_INPUTPROCESSORPROFILE, TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE,
    TF_IPPMF_FORSESSION, TF_LANGUAGEPROFILE, TF_PROFILETYPE_INPUTPROCESSOR,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetForegroundWindow, GetWindowThreadProcessId, PostMessageW,
    RegisterClassExW, HWND_MESSAGE, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WNDCLASSEXW,
};

/// Voicelet 输入法 TSF 文本服务的 CLSID。
pub const CLSID_VOICELET_IME: GUID = GUID::from_u128(0xa0c488b8_6afb_493d_9541_b8f64e57b5f7);
/// 语言配置文件 GUID（同一个 CLSID 下可以有多个 profile）。
pub const GUID_VOICELET_PROFILE: GUID = GUID::from_u128(0x7c350ebb_8fbc_4b4c_a7fb_928090d2288c);
/// 简体中文。
pub const LANG_ID_ZH_CN: u16 = 0x0804;
/// 英语（美国）：给非中文系统留一个可激活的 profile。
pub const LANG_ID_EN_US: u16 = 0x0409;

/// 主程序 → 输入法 的命名管道名。
pub const PIPE_NAME: &str = r"\\.\pipe\VoiceletIme2";

pub mod server;

const WM_APP_COMMIT: u32 = WM_APP + 0x21;

pub(crate) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 调试日志（DLL 运行在各宿主进程里，写临时文件便于排查）。
fn dll_trace(msg: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(std::env::temp_dir().join("voicelet-ime-dll.log"))
    {
        let _ = writeln!(f, "[{}] {msg}", std::process::id());
    }
}

/// ITfThreadMgr 不是 Send/Sync（COM 接口）；我们只在激活线程的窗口过程里用它，
/// 这里包一层让它可以放进全局静态。跨线程的调用只有 PostMessage（不碰它）。
struct TmSlot(Option<ITfThreadMgr>);
unsafe impl Send for TmSlot {}

struct State {
    thread_mgr: Mutex<TmSlot>,
    tid: AtomicU32,
    queue: Mutex<VecDeque<(String, std::sync::mpsc::Sender<bool>)>>,
    hwnd: AtomicIsize,
    reader_started: AtomicBool,
    window_tried: AtomicBool,
}

fn state() -> &'static State {
    static S: OnceLock<State> = OnceLock::new();
    S.get_or_init(|| State {
        thread_mgr: Mutex::new(TmSlot(None)),
        tid: AtomicU32::new(0),
        queue: Mutex::new(VecDeque::new()),
        hwnd: AtomicIsize::new(0),
        reader_started: AtomicBool::new(false),
        window_tried: AtomicBool::new(false),
    })
}

// ---------------------------------------------------------------------------
// TSF 文本服务对象
// ---------------------------------------------------------------------------

#[implement(ITfTextInputProcessor)]
struct VoiceletTextService;

impl ITfTextInputProcessor_Impl for VoiceletTextService_Impl {
    fn Activate(
        &self,
        ptim: windows_core::Ref<ITfThreadMgr>,
        tid: u32,
    ) -> windows_core::Result<()> {
        let st = state();
        if let Some(tm) = ptim.cloned() {
            if let Ok(mut g) = st.thread_mgr.lock() {
                g.0 = Some(tm);
            }
        }
        st.tid.store(tid, Ordering::SeqCst);
        dll_trace("Activate");
        ensure_runtime();
        Ok(())
    }

    fn Deactivate(&self) -> windows_core::Result<()> {
        dll_trace("Deactivate");
        if let Ok(mut g) = state().thread_mgr.lock() {
            g.0 = None;
        }
        Ok(())
    }
}

/// 首次激活时：在当前（激活）线程创建隐藏窗口，并启动管道读线程。
fn ensure_runtime() {
    let st = state();
    if !st.window_tried.swap(true, Ordering::SeqCst) {
        unsafe {
            let hwnd = create_hidden_window();
            match hwnd {
                Some(h) => {
                    dll_trace(&format!("hidden window ok {:?}", h.0));
                    st.hwnd.store(h.0 as isize, Ordering::SeqCst);
                }
                None => dll_trace(&format!(
                    "hidden window FAILED err={:?}",
                    windows::Win32::Foundation::GetLastError()
                )),
            }
        }
    }
    if !st.reader_started.swap(true, Ordering::SeqCst) {
        let _ = std::thread::Builder::new()
            .name("voicelet-ime-pipe".into())
            .spawn(pipe_reader_loop);
    }
}

unsafe fn create_hidden_window() -> Option<HWND> {
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    let hinst: HINSTANCE = match GetModuleHandleW(None) {
        Ok(m) => HINSTANCE(m.0),
        Err(_) => return None,
    };
    let class = wide("VoiceletImeWindow");
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(wnd_proc),
        hInstance: hinst,
        lpszClassName: PCWSTR(class.as_ptr()),
        ..Default::default()
    };
    let _ = RegisterClassExW(&wc);
    CreateWindowExW(
        WINDOW_EX_STYLE(0),
        PCWSTR(class.as_ptr()),
        PCWSTR(class.as_ptr()),
        WINDOW_STYLE(0),
        0,
        0,
        0,
        0,
        Some(HWND_MESSAGE),
        None,
        Some(hinst),
        None,
    )
    .ok()
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_APP_COMMIT {
        drain_queue_and_commit();
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

fn drain_queue_and_commit() {
    loop {
        let item = {
            let st = state();
            match st.queue.lock() {
                Ok(mut q) => q.pop_front(),
                Err(_) => return,
            }
        };
        let Some((text, tx)) = item else { break };
        let ok = commit_text(&text);
        let _ = tx.send(ok);
    }
}

fn commit_text(text: &str) -> bool {
    let st = state();
    dll_trace(&format!("commit_text enter chars={}", text.chars().count()));
    // 只有当前进程拥有的窗口在前台时才提交（服务端广播时其它实例自然忽略）。
    let fg_pid = unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            0
        } else {
            let mut pid = 0u32;
            GetWindowThreadProcessId(fg, Some(&mut pid));
            pid
        }
    };
    if fg_pid != std::process::id() {
        dll_trace(&format!("skip: fg_pid={fg_pid} me={}", std::process::id()));
        return false;
    }
    let tm = match st.thread_mgr.lock() {
        Ok(g) => g.0.clone(),
        Err(_) => None,
    };
    let Some(tm) = tm else {
        dll_trace("skip: no thread_mgr");
        return false;
    };
    let tid = st.tid.load(Ordering::SeqCst);
    let dim = match unsafe { tm.GetFocus() } {
        Ok(d) => d,
        Err(e) => {
            dll_trace(&format!("skip: GetFocus err={e:?}"));
            return false;
        }
    };
    let ctx = match unsafe { dim.GetTop() } {
        Ok(c) => c,
        Err(e) => {
            dll_trace(&format!("skip: GetTop err={e:?}"));
            return false;
        }
    };
    dll_trace("got ctx");
    let utf16: Vec<u16> = text.encode_utf16().collect();
    if utf16.is_empty() {
        return false;
    }
    let session: ITfEditSession = CommitEditSession {
        ctx: ctx.clone(),
        text: utf16,
    }
    .into();
    let flags = TF_CONTEXT_EDIT_CONTEXT_FLAGS(TF_ES_SYNC.0 | TF_ES_READWRITE.0);
    let r = unsafe { ctx.RequestEditSession(tid, &session, flags) };
    let ok = match &r {
        Ok(hr) => hr.0 == 0,
        Err(_) => false,
    };
    dll_trace(&format!(
        "commit chars={} result={:?} ok={ok}",
        text.chars().count(),
        r
    ));
    ok
}

#[implement(ITfEditSession)]
struct CommitEditSession {
    ctx: ITfContext,
    text: Vec<u16>,
}

impl ITfEditSession_Impl for CommitEditSession_Impl {
    fn DoEditSession(&self, ec: u32) -> windows::core::Result<()> {
        let insert: ITfInsertAtSelection = self.ctx.cast()?;
        unsafe {
            let _ =
                insert.InsertTextAtSelection(ec, INSERT_TEXT_AT_SELECTION_FLAGS(0), &self.text)?;
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 命名管道读线程
// ---------------------------------------------------------------------------

fn pipe_reader_loop() {
    use std::io::{Read, Write};
    loop {
        match std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(PIPE_NAME)
        {
            Ok(mut f) => {
                dll_trace("pipe connected");
                let _ = f.write_all(&std::process::id().to_le_bytes());
                let _ = f.flush();
                loop {
                    let mut len = [0u8; 4];
                    if f.read_exact(&mut len).is_err() {
                        break;
                    }
                    let n = u32::from_le_bytes(len) as usize;
                    if n == 0 || n > 1_000_000 {
                        break;
                    }
                    let mut buf = vec![0u8; n];
                    if f.read_exact(&mut buf).is_err() {
                        break;
                    }
                    if let Ok(text) = String::from_utf8(buf) {
                        let chars = text.chars().count();
                        let (tx, rx) = std::sync::mpsc::channel::<bool>();
                        let st = state();
                        if let Ok(mut q) = st.queue.lock() {
                            q.push_back((text, tx));
                        }
                        let hwnd = st.hwnd.load(Ordering::SeqCst);
                        dll_trace(&format!("frame received chars={chars} hwnd={hwnd}"));
                        let mut ok = false;
                        if hwnd != 0 {
                            let r = unsafe {
                                PostMessageW(
                                    Some(HWND(hwnd as *mut c_void)),
                                    WM_APP_COMMIT,
                                    WPARAM(0),
                                    LPARAM(0),
                                )
                            };
                            dll_trace(&format!("postmessage {:?}", r));
                            ok = rx.recv_timeout(Duration::from_secs(3)).unwrap_or(false);
                        }
                        let ack = if ok { 1u8 } else { 0u8 };
                        if f.write_all(&[ack]).is_err() || f.flush().is_err() {
                            break;
                        }
                    }
                }
            }
            Err(_) => {}
        }
        std::thread::sleep(Duration::from_millis(400));
    }
}

// ---------------------------------------------------------------------------
// COM 类工厂与 DLL 导出
// ---------------------------------------------------------------------------

#[implement(IClassFactory)]
struct VoiceletClassFactory;

impl IClassFactory_Impl for VoiceletClassFactory_Impl {
    fn CreateInstance(
        &self,
        _punkouter: windows_core::Ref<IUnknown>,
        riid: *const GUID,
        ppvobject: *mut *mut c_void,
    ) -> windows_core::Result<()> {
        if ppvobject.is_null() {
            return Err(windows::core::Error::from_hresult(E_POINTER));
        }
        let svc: ITfTextInputProcessor = VoiceletTextService.into();
        let unk: IUnknown = svc.cast()?;
        unsafe {
            let hr = unk.query(&*riid, ppvobject);
            hr.ok()
        }
    }

    fn LockServer(&self, _flock: windows_core::BOOL) -> windows_core::Result<()> {
        Ok(())
    }
}

#[no_mangle]
pub extern "system" fn DllGetClassObject(
    rclsid: *const GUID,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> windows::core::HRESULT {
    if rclsid.is_null() || riid.is_null() || ppv.is_null() {
        return E_POINTER;
    }
    let clsid = unsafe { *rclsid };
    if clsid != CLSID_VOICELET_IME {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    let factory: IClassFactory = VoiceletClassFactory.into();
    unsafe { factory.query(&*riid, ppv) }
}

#[no_mangle]
pub extern "system" fn DllCanUnloadNow() -> windows::core::HRESULT {
    S_FALSE
}

// ---------------------------------------------------------------------------
// 注册 / 注销
// ---------------------------------------------------------------------------

fn reg_sub() -> String {
    format!(
        r"SOFTWARE\Classes\CLSID\{}",
        format_guid(&CLSID_VOICELET_IME)
    )
}

fn format_guid(g: &GUID) -> String {
    format!(
        "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}",
        g.data1,
        g.data2,
        g.data3,
        g.data4[0],
        g.data4[1],
        g.data4[2],
        g.data4[3],
        g.data4[4],
        g.data4[5],
        g.data4[6],
        g.data4[7]
    )
}

fn reg_set_sz(subkey: &str, name: Option<&str>, value: &str) -> windows::core::Result<()> {
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegSetValueExW, HKEY, KEY_WRITE, REG_OPTION_NON_VOLATILE,
        REG_SZ,
    };
    let sub = wide(subkey);
    let mut h = HKEY::default();
    unsafe {
        RegCreateKeyExW(
            windows::Win32::System::Registry::HKEY_LOCAL_MACHINE,
            PCWSTR(sub.as_ptr()),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut h,
            None,
        )
        .ok()?;
    }
    let data: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = unsafe {
        std::slice::from_raw_parts(data.as_ptr() as *const u8, data.len() * size_of::<u16>())
    };
    let name_w = name.map(wide);
    let e = unsafe {
        RegSetValueExW(
            h,
            name_w
                .as_ref()
                .map(|v| PCWSTR(v.as_ptr()))
                .unwrap_or(PCWSTR::null()),
            None,
            REG_SZ,
            Some(bytes),
        )
    };
    unsafe {
        let _ = RegCloseKey(h);
    }
    e.ok()
}

fn dll_path() -> windows::core::Result<std::path::PathBuf> {
    use windows::Win32::Foundation::HMODULE;
    use windows::Win32::System::LibraryLoader::{
        GetModuleFileNameW, GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
        GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    };
    unsafe {
        let addr = dll_path as *const c_void;
        let mut hm = HMODULE::default();
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            PCWSTR(addr as *const u16),
            &mut hm,
        )?;
        let mut buf = vec![0u16; 2048];
        let n = GetModuleFileNameW(Some(hm), &mut buf);
        if n == 0 {
            return Err(windows::core::Error::from_thread());
        }
        Ok(std::path::PathBuf::from(String::from_utf16_lossy(
            &buf[..n as usize],
        )))
    }
}

fn trace(msg: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(std::env::temp_dir().join("voicelet-ime-reg.log"))
    {
        let _ = writeln!(f, "{msg}");
    }
}

pub fn register_server() -> windows::core::Result<()> {
    let dll = dll_path()?;
    register_server_at(&dll)
}

/// 以指定 DLL 路径注册（DllRegisterServer 自动取本模块路径；CLI 显式传 DLL 路径）。
pub fn register_server_at(dll: &std::path::Path) -> windows::core::Result<()> {
    trace("start");
    use windows::Win32::UI::TextServices::{
        CLSID_TF_InputProcessorProfiles, ITfInputProcessorProfiles,
    };
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    trace(&format!("dll={}", dll.display()));
    let dll_s = dll.to_string_lossy().to_string();
    let sub = reg_sub();
    trace("reg clsid...");
    reg_set_sz(&sub, None, "Voicelet IME")?;
    trace("reg inproc...");
    reg_set_sz(&format!(r"{sub}\InprocServer32"), None, &dll_s)?;
    reg_set_sz(
        &format!(r"{sub}\InprocServer32"),
        Some("ThreadingModel"),
        "Apartment",
    )?;
    trace("reg done; cocreate profiles...");

    let profiles: ITfInputProcessorProfiles =
        unsafe { CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)? };
    trace("profiles ok; register...");
    unsafe {
        // 多语言 profile：zh-CN + en-US（非中文系统也能激活我们的 TIP）。
        for lg in [LANG_ID_ZH_CN, LANG_ID_EN_US] {
            let _ = profiles.RemoveLanguageProfile(&CLSID_VOICELET_IME, lg, &GUID_VOICELET_PROFILE);
        }
        let _ = profiles.Unregister(&CLSID_VOICELET_IME);
        profiles.Register(&CLSID_VOICELET_IME)?;
        trace("registered; add language profile...");
        let mut desc: Vec<u16> = "Voicelet 输入法".encode_utf16().collect();
        desc.push(0);
        // 空切片 `&[]` 的指针是悬垂的，TSF 可能解引用导致崩溃；给一个真实缓冲区 + 长度 0。
        let icon: Vec<u16> = vec![0];
        for lg in [LANG_ID_ZH_CN, LANG_ID_EN_US] {
            profiles.AddLanguageProfile(
                &CLSID_VOICELET_IME,
                lg,
                &GUID_VOICELET_PROFILE,
                &desc,
                &icon[..0],
                0,
            )?;
            let _ = profiles.EnableLanguageProfile(
                &CLSID_VOICELET_IME,
                lg,
                &GUID_VOICELET_PROFILE,
                true,
            );
        }
    }
    trace("cocreate category...");
    let cat: ITfCategoryMgr =
        unsafe { CoCreateInstance(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER)? };
    trace("register category...");
    unsafe {
        cat.RegisterCategory(
            &CLSID_VOICELET_IME,
            &GUID_TFCAT_TIP_KEYBOARD,
            &CLSID_VOICELET_IME,
        )?;
    }
    trace("all done");
    Ok(())
}

pub fn unregister_server() -> windows::core::Result<()> {
    use windows::Win32::System::Registry::{RegDeleteTreeW, HKEY_LOCAL_MACHINE};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    if let Ok(profiles) = unsafe {
        CoCreateInstance::<_, ITfInputProcessorProfiles>(
            &CLSID_TF_InputProcessorProfiles,
            None,
            CLSCTX_INPROC_SERVER,
        )
    } {
        unsafe {
            for lg in [LANG_ID_ZH_CN, LANG_ID_EN_US] {
                let _ =
                    profiles.RemoveLanguageProfile(&CLSID_VOICELET_IME, lg, &GUID_VOICELET_PROFILE);
            }
            let _ = profiles.Unregister(&CLSID_VOICELET_IME);
        }
    }
    if let Ok(cat) = unsafe {
        CoCreateInstance::<_, ITfCategoryMgr>(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER)
    } {
        unsafe {
            let _ = cat.UnregisterCategory(
                &CLSID_VOICELET_IME,
                &GUID_TFCAT_TIP_KEYBOARD,
                &CLSID_VOICELET_IME,
            );
        }
    }
    let sub = wide(&reg_sub());
    unsafe {
        let _ = RegDeleteTreeW(HKEY_LOCAL_MACHINE, PCWSTR(sub.as_ptr()));
    }
    Ok(())
}

#[no_mangle]
pub extern "system" fn DllRegisterServer() -> windows::core::HRESULT {
    match register_server() {
        Ok(()) => S_OK,
        Err(e) => {
            let hr = e.code();
            if hr.0 == 0 {
                windows::Win32::Foundation::E_FAIL
            } else {
                hr
            }
        }
    }
}

#[no_mangle]
pub extern "system" fn DllUnregisterServer() -> windows::core::HRESULT {
    match unregister_server() {
        Ok(()) => S_OK,
        Err(e) => {
            let hr = e.code();
            if hr.0 == 0 {
                windows::Win32::Foundation::E_FAIL
            } else {
                hr
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 活动输入法 profile（切到 Voicelet IME → 提交 → 切回原输入法）
// ---------------------------------------------------------------------------

/// 当前活动输入法 profile 快照（用于语音上屏前后切换/还原）。
#[derive(Clone, Debug)]
pub struct ActiveProfile {
    pub profile_type: u32,
    pub langid: u16,
    pub clsid: GUID,
    pub guid_profile: GUID,
    pub hkl: isize,
}

fn tsf_profiles() -> Option<ITfInputProcessorProfiles> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER).ok()
    }
}

/// 取当前活动（键盘类）输入法 profile。失败时退而枚举 zh-CN 的 active 项。
pub fn get_active_profile() -> Option<ActiveProfile> {
    let profiles = tsf_profiles()?;
    let mgr: ITfInputProcessorProfileMgr = profiles.cast().ok()?;
    let mut p = TF_INPUTPROCESSORPROFILE::default();
    if unsafe { mgr.GetActiveProfile(&GUID_TFCAT_TIP_KEYBOARD, &mut p) }.is_ok() {
        return Some(ActiveProfile {
            profile_type: p.dwProfileType,
            langid: p.langid,
            clsid: p.clsid,
            guid_profile: p.guidProfile,
            hkl: p.hkl.0 as isize,
        });
    }
    if let Ok(e) = unsafe { profiles.EnumLanguageProfiles(LANG_ID_ZH_CN) } {
        let mut buf = [TF_LANGUAGEPROFILE::default(); 32];
        let mut fetched = 0u32;
        let _ = unsafe { e.Next(&mut buf, &mut fetched) };
        for p in buf.iter().take(fetched as usize) {
            if p.fActive.as_bool() {
                return Some(ActiveProfile {
                    profile_type: TF_PROFILETYPE_INPUTPROCESSOR,
                    langid: p.langid,
                    clsid: p.clsid,
                    guid_profile: p.guidProfile,
                    hkl: 0,
                });
            }
        }
    }
    None
}

/// 把会话活动输入法切到 Voicelet IME（全局 FORSESSION）。
pub fn activate_voicelet_ime() -> bool {
    let Some(profiles) = tsf_profiles() else {
        return false;
    };
    let Ok(mgr) = profiles.cast::<ITfInputProcessorProfileMgr>() else {
        return false;
    };
    let flags = TF_IPPMF_FORSESSION | TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE;
    for lg in [LANG_ID_ZH_CN, LANG_ID_EN_US] {
        let r = unsafe {
            mgr.ActivateProfile(
                TF_PROFILETYPE_INPUTPROCESSOR,
                lg,
                &CLSID_VOICELET_IME,
                &GUID_VOICELET_PROFILE,
                HKL(std::ptr::null_mut()),
                flags,
            )
        };
        if r.is_ok() {
            return true;
        }
    }
    false
}

/// 还原到之前保存的 profile（TIP 或键盘布局都支持）。
pub fn restore_profile(p: &ActiveProfile) -> bool {
    let Some(profiles) = tsf_profiles() else {
        return false;
    };
    let Ok(mgr) = profiles.cast::<ITfInputProcessorProfileMgr>() else {
        return false;
    };
    // TF_PROFILETYPE_KEYBOARDLAYOUT = 2：clsid/guidProfile 必须为 NULL，用 hkl。
    let (clsid, guid) = if p.profile_type == 2 {
        (GUID::from_u128(0), GUID::from_u128(0))
    } else {
        (p.clsid, p.guid_profile)
    };
    let flags = TF_IPPMF_FORSESSION | TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE;
    unsafe {
        mgr.ActivateProfile(
            p.profile_type,
            p.langid,
            &clsid,
            &guid,
            HKL(p.hkl as *mut c_void),
            flags,
        )
    }
    .is_ok()
}

/// 前台窗口所在线程的输入法键盘布局（HKL）。用于切换前记录“用户原来的输入法”。
pub fn foreground_hkl() -> isize {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return 0;
        }
        let tid = GetWindowThreadProcessId(fg, None);
        if tid == 0 {
            return 0;
        }
        GetKeyboardLayout(tid).0 as isize
    }
}

/// 按 HKL 把会话输入法还原：
/// - 中文（zh-CN）布局 → 激活 zh-CN 默认输入法 TIP（GetDefaultLanguageProfile，通常微软拼音）
/// - 其它（英文键盘等）→ 按键盘布局还原。
pub fn restore_input_for_hkl(hkl: isize) -> bool {
    if hkl == 0 {
        return false;
    }
    let h = hkl as u32;
    let langid = (h & 0xFFFF) as u16;
    let Some(profiles) = tsf_profiles() else {
        return false;
    };
    let Ok(mgr) = profiles.cast::<ITfInputProcessorProfileMgr>() else {
        return false;
    };
    let flags = TF_IPPMF_FORSESSION | TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE;
    // 1) 该语言下用户启用的第一个 TIP（全部语言通用：从 HKCU User Profile 读 `0804:{CLSID}{GUID}`）。
    //    比“默认语言 profile”准——第三方 IME 可能把默认占走（实测豆包）。
    if let Some((clsid, guid)) = enabled_tip_for_langid(langid) {
        let r = unsafe {
            mgr.ActivateProfile(
                TF_PROFILETYPE_INPUTPROCESSOR,
                langid,
                &clsid,
                &guid,
                HKL(std::ptr::null_mut()),
                flags,
            )
        };
        if r.is_ok() {
            return true;
        }
    }
    // 2) 系统默认语言 profile 兜底（空 CLSID 表示该语言没有默认 TIP，跳过）。
    let cat = GUID_TFCAT_TIP_KEYBOARD;
    let mut clsid = GUID::from_u128(0);
    let mut guid = GUID::from_u128(0);
    if unsafe { profiles.GetDefaultLanguageProfile(langid, &cat, &mut clsid, &mut guid) }.is_ok()
        && clsid != GUID::from_u128(0)
    {
        let r = unsafe {
            mgr.ActivateProfile(
                TF_PROFILETYPE_INPUTPROCESSOR,
                langid,
                &clsid,
                &guid,
                HKL(std::ptr::null_mut()),
                flags,
            )
        };
        if r.is_ok() {
            return true;
        }
    }
    // 键盘布局（英文 en-US 等）：ActivateProfile(KEYBOARDLAYOUT) 返回成功但实测不改线程
    // 布局（2026-12-15 实测），再给前台窗口发 WM_INPUTLANGCHANGEREQUEST 才真正生效。
    let z = GUID::from_u128(0);
    let ok = unsafe {
        mgr.ActivateProfile(
            2, // TF_PROFILETYPE_KEYBOARDLAYOUT
            langid,
            &z,
            &z,
            HKL(hkl as *mut c_void),
            flags,
        )
    }
    .is_ok();
    unsafe {
        let fg = GetForegroundWindow();
        if !fg.0.is_null() {
            let _ = PostMessageW(
                Some(fg),
                0x0050, /* WM_INPUTLANGCHANGEREQUEST */
                WPARAM(0),
                LPARAM(hkl),
            );
        }
    }
    ok
}

/// 读 HKCU 用户输入法列表里某语言（按 langid）启用的第一个 TIP：
/// 遍历 `HKCU\Control Panel\International\User Profile\<tag>` 的所有子键，
/// 值名形如 `0804:{CLSID}{GUID}` 或 `0409:...`；只看 `{langid:04x}:` 前缀。
pub fn enabled_tip_for_langid(langid: u16) -> Option<(GUID, GUID)> {
    use windows::Win32::System::Registry::{
        RegCloseKey, RegEnumKeyExW, RegEnumValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
    };
    let root = wide(r"Control Panel\International\User Profile");
    let mut h = HKEY::default();
    unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(root.as_ptr()),
            None,
            KEY_READ,
            &mut h,
        )
        .ok()
        .ok()?;
    }
    let prefix = format!("{langid:04x}:");
    let mut out = None;
    let mut i = 0u32;
    loop {
        let mut kname = vec![0u16; 128];
        let mut klen = kname.len() as u32;
        let r = unsafe {
            RegEnumKeyExW(
                h,
                i,
                Some(windows::core::PWSTR(kname.as_mut_ptr())),
                &mut klen,
                None,
                None,
                None,
                None,
            )
        };
        if r.0 != 0 {
            break;
        }
        i += 1;
        let sub = wide(&String::from_utf16_lossy(&kname[..klen as usize]));
        let mut sh = HKEY::default();
        let opened =
            unsafe { RegOpenKeyExW(h, PCWSTR(sub.as_ptr()), None, KEY_READ, &mut sh) }.is_ok();
        if opened {
            let mut j = 0u32;
            loop {
                let mut vname = vec![0u16; 256];
                let mut vlen = vname.len() as u32;
                let r = unsafe {
                    RegEnumValueW(
                        sh,
                        j,
                        Some(windows::core::PWSTR(vname.as_mut_ptr())),
                        &mut vlen,
                        None,
                        None,
                        None,
                        None,
                    )
                };
                if r.0 != 0 {
                    break;
                }
                j += 1;
                let v = String::from_utf16_lossy(&vname[..vlen as usize]);
                if v.len() > prefix.len() && v[..prefix.len()].eq_ignore_ascii_case(&prefix) {
                    if let Some(pair) = split_guid_pair(&v[prefix.len()..]) {
                        out = Some(pair);
                        break;
                    }
                }
            }
            unsafe {
                let _ = RegCloseKey(sh);
            }
            if out.is_some() {
                break;
            }
        }
    }
    unsafe {
        let _ = RegCloseKey(h);
    }
    out
}

fn split_guid_pair(s: &str) -> Option<(GUID, GUID)> {
    let close = s.find('}')?;
    let a = &s[..=close];
    let rest = s[close + 1..].trim_start();
    let close2 = rest.find('}')?;
    let b = &rest[..=close2];
    Some((parse_guid_str(a)?, parse_guid_str(b)?))
}

fn parse_guid_str(s: &str) -> Option<GUID> {
    let t: String = s.chars().filter(|c| *c != '{' && *c != '}').collect();
    let p: Vec<&str> = t.split('-').collect();
    if p.len() != 5 {
        return None;
    }
    let d1 = u32::from_str_radix(p[0], 16).ok()?;
    let d2 = u16::from_str_radix(p[1], 16).ok()?;
    let d3 = u16::from_str_radix(p[2], 16).ok()?;
    // {8-4-4-4-12}：p[3] 是 2 字节、p[4] 是 6 字节
    if p[3].len() != 4 || p[4].len() != 12 {
        return None;
    }
    let mut d4 = [0u8; 8];
    for i in 0..2 {
        d4[i] = u8::from_str_radix(&p[3][i * 2..i * 2 + 2], 16).ok()?;
    }
    for i in 0..6 {
        d4[2 + i] = u8::from_str_radix(&p[4][i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(GUID::from_values(d1, d2, d3, d4))
}
