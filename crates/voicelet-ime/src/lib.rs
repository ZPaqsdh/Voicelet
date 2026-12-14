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

use windows::core::{implement, Interface, IUnknown, GUID, PCWSTR};
use windows::Win32::Foundation::{
    CLASS_E_CLASSNOTAVAILABLE, E_POINTER, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM, S_FALSE, S_OK,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, IClassFactory, IClassFactory_Impl, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::TextServices::{
    ITfCategoryMgr, ITfContext, ITfEditSession, ITfEditSession_Impl, ITfInputProcessorProfiles,
    ITfInsertAtSelection, ITfTextInputProcessor, ITfTextInputProcessor_Impl, ITfThreadMgr,
    CLSID_TF_CategoryMgr, CLSID_TF_InputProcessorProfiles, GUID_TFCAT_TIP_KEYBOARD,
    INSERT_TEXT_AT_SELECTION_FLAGS, TF_CONTEXT_EDIT_CONTEXT_FLAGS, TF_ES_READWRITE, TF_ES_SYNC,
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

/// 主程序 → 输入法 的命名管道名。
pub const PIPE_NAME: &str = r"\\.\pipe\VoiceletIme";

const WM_APP_COMMIT: u32 = WM_APP + 0x21;

fn wide(s: &str) -> Vec<u16> {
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
    queue: Mutex<VecDeque<String>>,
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
    dll_trace("wndproc WM_APP_COMMIT");
    loop {
        let text = {
            let st = state();
            match st.queue.lock() {
                Ok(mut q) => q.pop_front(),
                Err(_) => return,
            }
        };
        let Some(text) = text else { break };
        commit_text(&text);
    }
}

fn commit_text(text: &str) {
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
        return;
    }
    let tm = match st.thread_mgr.lock() {
        Ok(g) => g.0.clone(),
        Err(_) => None,
    };
    let Some(tm) = tm else {
        dll_trace("skip: no thread_mgr");
        return;
    };
    let tid = st.tid.load(Ordering::SeqCst);
    let dim = match unsafe { tm.GetFocus() } {
        Ok(d) => d,
        Err(e) => {
            dll_trace(&format!("skip: GetFocus err={e:?}"));
            return;
        }
    };
    let ctx = match unsafe { dim.GetTop() } {
        Ok(c) => c,
        Err(e) => {
            dll_trace(&format!("skip: GetTop err={e:?}"));
            return;
        }
    };
    dll_trace("got ctx");
    let utf16: Vec<u16> = text.encode_utf16().collect();
    if utf16.is_empty() {
        return;
    }
    let session: ITfEditSession = CommitEditSession {
        ctx: ctx.clone(),
        text: utf16,
    }
    .into();
    let flags = TF_CONTEXT_EDIT_CONTEXT_FLAGS(TF_ES_SYNC.0 | TF_ES_READWRITE.0);
    let r = unsafe { ctx.RequestEditSession(tid, &session, flags) };
    dll_trace(&format!("commit chars={} result={:?}", text.chars().count(), r));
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
            let _ = insert.InsertTextAtSelection(ec, INSERT_TEXT_AT_SELECTION_FLAGS(0), &self.text)?;
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 命名管道读线程
// ---------------------------------------------------------------------------

fn pipe_reader_loop() {
    use std::io::Read;
    loop {
        match std::fs::OpenOptions::new().read(true).open(PIPE_NAME) {
            Ok(mut f) => { dll_trace("pipe connected"); loop {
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
                    let st = state();
                    if let Ok(mut q) = st.queue.lock() {
                        q.push_back(text);
                    }
                    let hwnd = st.hwnd.load(Ordering::SeqCst);
                    dll_trace(&format!("frame received chars={chars} hwnd={hwnd}"));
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
    format!(r"SOFTWARE\Classes\CLSID\{}", format_guid(&CLSID_VOICELET_IME))
}

fn format_guid(g: &GUID) -> String {
    format!(
        "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}",
        g.data1, g.data2, g.data3, g.data4[0], g.data4[1], g.data4[2], g.data4[3],
        g.data4[4], g.data4[5], g.data4[6], g.data4[7]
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
        Ok(std::path::PathBuf::from(String::from_utf16_lossy(&buf[..n as usize])))
    }
}

fn trace(msg: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(std::env::temp_dir().join("voicelet-ime-reg.log")) {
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
        ITfInputProcessorProfiles, CLSID_TF_InputProcessorProfiles,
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
    reg_set_sz(&format!(r"{sub}\InprocServer32"), Some("ThreadingModel"), "Apartment")?;
    trace("reg done; cocreate profiles...");

    let profiles: ITfInputProcessorProfiles =
        unsafe { CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)? };
    trace("profiles ok; register...");
    unsafe {
        let _ = profiles.RemoveLanguageProfile(
            &CLSID_VOICELET_IME,
            LANG_ID_ZH_CN,
            &GUID_VOICELET_PROFILE,
        );
        let _ = profiles.Unregister(&CLSID_VOICELET_IME);
        profiles.Register(&CLSID_VOICELET_IME)?;
        trace("registered; add language profile...");
        let desc: Vec<u16> = "Voicelet 输入法".encode_utf16().collect();
        // 空切片 `&[]` 的指针是悬垂的，TSF 可能解引用导致崩溃；给一个真实缓冲区 + 长度 0。
        let icon: Vec<u16> = vec![0];
        profiles.AddLanguageProfile(
            &CLSID_VOICELET_IME,
            LANG_ID_ZH_CN,
            &GUID_VOICELET_PROFILE,
            &desc,
            &icon[..0],
            0,
        )?;
        trace("profile added; enable...");
        let _ = profiles.EnableLanguageProfile(
            &CLSID_VOICELET_IME,
            LANG_ID_ZH_CN,
            &GUID_VOICELET_PROFILE,
            true,
        );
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
            let _ = profiles.RemoveLanguageProfile(
                &CLSID_VOICELET_IME,
                LANG_ID_ZH_CN,
                &GUID_VOICELET_PROFILE,
            );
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
