//! 安装器 UI 原型：状态、布局、命中区、环境探测。只做界面，不执行安装。

use std::path::PathBuf;

use super::theme::{Color, Rect};

pub const DW: f32 = 780.0;
pub const DH: f32 = 600.0;
pub const TITLE_H: f32 = 42.0;
pub const FOOTER_H: f32 = 74.0;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const APP_NAME: &str = "Voicelet";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Welcome,
    License,
    Location,
    Options,
    Env,
    Progress,
    Done,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum InstallMode {
    PerUser,
    AllUsers,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hit {
    None,
    Min,
    Close,
    Back,
    Next,
    LicenseCheck,
    ModePerUser,
    ModeAllUsers,
    Browse,
    OptDesktop,
    OptStartMenu,
    OptAutostart,
    Finish,
    FinishLaunch,
    Refresh,
}

#[derive(Clone)]
pub struct EnvReport {
    pub windows: String,
    pub webview2: Option<String>,
    pub free_gb: f64,
    pub audio: Vec<String>,
    pub installed: Option<(String, String)>,
    pub running: bool,
}

pub struct SetupState {
    pub page: Page,
    pub accepted: bool,
    pub mode: InstallMode,
    pub path: String,
    pub custom_path: bool,
    pub desktop: bool,
    pub startmenu: bool,
    pub autostart: bool,
    pub launch_after: bool,
    pub env: EnvReport,
    pub progress: f32,
    pub stage: String,
    pub install_error: Option<String>,
    pub close_requested: bool,
}

impl SetupState {
    pub fn new() -> Self {
        let mode = InstallMode::PerUser;
        let mut s = Self {
            page: Page::Welcome,
            accepted: false,
            mode,
            path: default_path(mode),
            custom_path: false,
            desktop: true,
            startmenu: true,
            autostart: false,
            launch_after: false,
            env: EnvReport {
                windows: String::new(),
                webview2: None,
                free_gb: 0.0,
                audio: Vec::new(),
                installed: None,
                running: false,
            },
            progress: 0.0,
            stage: String::new(),
            install_error: None,
            close_requested: false,
        };
        s.refresh_env();
        s
    }

    pub fn refresh_env(&mut self) {
        self.env = probe_env(&self.path);
    }

    pub fn set_mode(&mut self, mode: InstallMode) {
        self.mode = mode;
        if !self.custom_path {
            self.path = default_path(mode);
            self.refresh_env();
        }
    }

    pub fn set_path(&mut self, path: String) {
        if !path.trim().is_empty() {
            self.path = path;
            self.custom_path = true;
            self.refresh_env();
        }
    }

    pub fn can_next(&self) -> bool {
        match self.page {
            Page::Welcome => true,
            Page::License => self.accepted,
            Page::Location => !self.path.trim().is_empty(),
            Page::Options => true,
            Page::Env => true,
            Page::Progress => false,
            Page::Done => true,
        }
    }

    pub fn next(&mut self) {
        match self.page {
            Page::Welcome => self.page = Page::License,
            Page::License if self.accepted => self.page = Page::Location,
            Page::Location if !self.path.trim().is_empty() => self.page = Page::Options,
            Page::Options => self.page = Page::Env,
            Page::Env => self.start_install(),
            Page::Progress => {}
            Page::Done => self.close_requested = true,
            _ => {}
        }
    }

    pub fn back(&mut self) {
        self.page = match self.page {
            Page::License => Page::Welcome,
            Page::Location => Page::License,
            Page::Options => Page::Location,
            Page::Env => Page::Options,
            Page::Progress => Page::Env,
            other => other,
        };
    }

    pub fn start_install(&mut self) {
        self.page = Page::Progress;
        self.progress = 0.0;
        self.stage = "正在准备安装目录…".into();
        self.install_error = None;
    }

    pub fn set_progress(&mut self, pct: f32, stage: String) {
        self.progress = pct.clamp(0.0, 100.0);
        self.stage = stage;
    }

    pub fn install_done(&mut self) {
        self.progress = 100.0;
        self.stage = "安装完成".into();
        self.page = Page::Done;
    }

    pub fn install_failed(&mut self, err: String) {
        self.install_error = Some(err.clone());
        self.progress = 0.0;
        self.stage = format!("安装失败：{err}");
        self.page = Page::Env;
    }
}

pub fn default_path(mode: InstallMode) -> String {
    match mode {
        InstallMode::PerUser => {
            let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| "C:\\Users\\Public".into());
            format!("{base}\\Programs\\Voicelet")
        }
        InstallMode::AllUsers => {
            let base = std::env::var("ProgramFiles").unwrap_or_else(|_| "C:\\Program Files".into());
            format!("{base}\\Voicelet")
        }
    }
}

pub struct Layout {
    pub min: Rect,
    pub close: Rect,
    pub back: Rect,
    pub next: Rect,
    pub content: Rect,
    pub license_box: Rect,
    pub license_check: Rect,
    pub mode_user: Rect,
    pub mode_all: Rect,
    pub path_row: Rect,
    pub browse: Rect,
    pub opt_desktop: Rect,
    pub opt_start: Rect,
    pub opt_autostart: Rect,
    pub env_rows: Vec<Rect>,
    pub refresh: Rect,
    pub progress_bar: Rect,
    pub done_finish: Rect,
    pub done_launch: Rect,
}

fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

pub fn layout() -> Layout {
    let content = r(36.0, 112.0, DW - 72.0, 382.0);
    let mut env_rows = Vec::new();
    for i in 0..5 {
        env_rows.push(r(36.0, 162.0 + i as f32 * 42.0, DW - 72.0, 34.0));
    }
    Layout {
        min: r(DW - 84.0, 7.0, 30.0, 28.0),
        close: r(DW - 48.0, 7.0, 30.0, 28.0),
        back: r(36.0, DH - 56.0, 104.0, 36.0),
        next: r(DW - 152.0, DH - 56.0, 116.0, 36.0),
        content,
        license_box: r(36.0, 158.0, DW - 72.0, 278.0),
        license_check: r(36.0, 448.0, DW - 72.0, 30.0),
        mode_user: r(36.0, 158.0, 340.0, 92.0),
        mode_all: r(404.0, 158.0, 340.0, 92.0),
        path_row: r(36.0, 276.0, DW - 72.0, 42.0),
        browse: r(DW - 122.0, 282.0, 74.0, 30.0),
        opt_desktop: r(36.0, 158.0, DW - 72.0, 32.0),
        opt_start: r(36.0, 198.0, DW - 72.0, 32.0),
        opt_autostart: r(36.0, 238.0, DW - 72.0, 32.0),
        env_rows,
        refresh: r(DW - 136.0, 386.0, 100.0, 30.0),
        progress_bar: r(36.0, 262.0, DW - 72.0, 12.0),
        done_finish: r(DW - 36.0 - 352.0, DH - 56.0, 86.0, 36.0),
        done_launch: r(DW - 36.0 - 258.0, DH - 56.0, 258.0, 36.0),
    }
}

pub fn hit(x: f32, y: f32, state: &SetupState) -> Hit {
    let l = layout();
    if l.min.contains(x, y) {
        return Hit::Min;
    }
    if l.close.contains(x, y) {
        return Hit::Close;
    }
    if l.back.contains(x, y)
        && state.page != Page::Welcome
        && state.page != Page::Progress
        && state.page != Page::Done
    {
        return Hit::Back;
    }
    if l.next.contains(x, y) && state.page != Page::Progress && state.page != Page::Done {
        return Hit::Next;
    }
    match state.page {
        Page::License => {
            if l.license_check.contains(x, y) {
                Hit::LicenseCheck
            } else {
                Hit::None
            }
        }
        Page::Location => {
            if l.mode_user.contains(x, y) {
                Hit::ModePerUser
            } else if l.mode_all.contains(x, y) {
                Hit::ModeAllUsers
            } else if l.browse.contains(x, y) {
                Hit::Browse
            } else {
                Hit::None
            }
        }
        Page::Options => {
            if l.opt_desktop.contains(x, y) {
                Hit::OptDesktop
            } else if l.opt_start.contains(x, y) {
                Hit::OptStartMenu
            } else if l.opt_autostart.contains(x, y) {
                Hit::OptAutostart
            } else {
                Hit::None
            }
        }
        Page::Env => {
            if l.refresh.contains(x, y) {
                Hit::Refresh
            } else {
                Hit::None
            }
        }
        Page::Done => {
            if l.done_finish.contains(x, y) {
                Hit::Finish
            } else if l.done_launch.contains(x, y) {
                Hit::FinishLaunch
            } else {
                Hit::None
            }
        }
        _ => Hit::None,
    }
}

pub fn title_color() -> Color {
    Color::rgb(24, 24, 27)
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn probe_env(path: &str) -> EnvReport {
    EnvReport {
        windows: os_version(),
        webview2: webview2_version(),
        free_gb: disk_free_gb(path),
        audio: audio_devices(),
        installed: installed_info(),
        running: process_running("voicelet.exe"),
    }
}

fn reg_sz(hive: windows::Win32::System::Registry::HKEY, key: &str, value: &str) -> Option<String> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegGetValueW, RRF_RT_REG_SZ, RRF_SUBKEY_WOW6432KEY, RRF_SUBKEY_WOW6464KEY,
    };
    let k = wide(key);
    let v = wide(value);
    for flag in [RRF_SUBKEY_WOW6432KEY, RRF_SUBKEY_WOW6464KEY] {
        let mut buf = [0u16; 512];
        let mut size = (buf.len() * 2) as u32;
        unsafe {
            let rc = RegGetValueW(
                hive,
                PCWSTR(k.as_ptr()),
                PCWSTR(v.as_ptr()),
                RRF_RT_REG_SZ | flag,
                None,
                Some(buf.as_mut_ptr() as *mut _),
                Some(&mut size),
            );
            if rc.is_ok() {
                let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
                let s = String::from_utf16_lossy(&buf[..len]).trim().to_string();
                if !s.is_empty() {
                    return Some(s);
                }
            }
        }
    }
    None
}

fn webview2_version() -> Option<String> {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    let key = r"Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    reg_sz(HKEY_CURRENT_USER, key, "pv").or_else(|| reg_sz(HKEY_LOCAL_MACHINE, key, "pv"))
}

fn os_version() -> String {
    #[repr(C)]
    struct OsVersionInfoW {
        size: u32,
        major: u32,
        minor: u32,
        build: u32,
        platform: u32,
        csd: [u16; 128],
    }
    type RtlGetVersion = unsafe extern "system" fn(*mut OsVersionInfoW) -> i32;
    let raw = unsafe {
        let lib = libloading::Library::new("ntdll.dll").ok();
        let f: Option<libloading::Symbol<RtlGetVersion>> =
            lib.as_ref().and_then(|l| l.get(b"RtlGetVersion\0").ok());
        if let Some(f) = f {
            let mut info = OsVersionInfoW {
                size: std::mem::size_of::<OsVersionInfoW>() as u32,
                major: 0,
                minor: 0,
                build: 0,
                platform: 0,
                csd: [0; 128],
            };
            if f(&mut info) == 0 {
                Some((info.major, info.minor, info.build))
            } else {
                None
            }
        } else {
            None
        }
    };
    match raw {
        Some((a, b, c)) => format!("Windows {a}.{b}.{c} x64"),
        None => "Windows（版本未知）".into(),
    }
}

fn disk_free_gb(path: &str) -> f64 {
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let s = path.replace('/', "\\");
    let volume = if s.len() >= 2 && s.as_bytes()[1] == b':' {
        format!("{}:\\", &s[..1])
    } else {
        "C:\\".to_string()
    };
    let w = wide(&volume);
    let mut free = 0u64;
    unsafe {
        if GetDiskFreeSpaceExW(PCWSTR(w.as_ptr()), Some(&mut free), None, None).is_ok() {
            free as f64 / 1024.0 / 1024.0 / 1024.0
        } else {
            0.0
        }
    }
}

fn audio_devices() -> Vec<String> {
    use cpal::traits::HostTrait;
    let host = cpal::default_host();
    let mut out = Vec::new();
    if let Ok(devices) = host.input_devices() {
        for d in devices {
            let name = d.to_string();
            {
                out.push(name);
            }
        }
    }
    out
}

fn installed_info() -> Option<(String, String)> {
    let mut candidates = Vec::new();
    if let Ok(base) = std::env::var("LOCALAPPDATA") {
        candidates.push(PathBuf::from(base).join("Programs\\Voicelet\\install.json"));
    }
    if let Ok(base) = std::env::var("ProgramFiles") {
        candidates.push(PathBuf::from(base).join("Voicelet\\install.json"));
    }
    for p in candidates {
        if let Ok(txt) = std::fs::read_to_string(&p) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) {
                let version = v
                    .get("version")
                    .and_then(|x| x.as_str())
                    .unwrap_or("?")
                    .to_string();
                let dir = v
                    .get("dir")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string();
                return Some((version, dir));
            }
        }
    }
    None
}

fn process_running(name: &str) -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    let want = name.to_ascii_lowercase();
    unsafe {
        if let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
            let mut e = PROCESSENTRY32W::default();
            e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            if Process32FirstW(snap, &mut e).is_ok() {
                loop {
                    let len = e
                        .szExeFile
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(e.szExeFile.len());
                    let n = String::from_utf16_lossy(&e.szExeFile[..len]).to_ascii_lowercase();
                    if n == want {
                        let _ = CloseHandle(snap);
                        return true;
                    }
                    if Process32NextW(snap, &mut e).is_err() {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snap);
        }
    }
    false
}
