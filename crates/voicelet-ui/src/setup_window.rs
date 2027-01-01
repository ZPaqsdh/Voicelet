//! 安装器 UI 原型的原生窗口：780×600、无边框、单窗口、可拖动。

use anyhow::anyhow;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{GetLastError, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateRoundRectRgn, GetMonitorInfoW, MonitorFromWindow, ScreenToClient, SetWindowRgn,
    ValidateRect, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::Shell::{
    IsUserAnAdmin, ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
};
use windows::Win32::UI::WindowsAndMessaging::*;

use super::render::Renderer;
use super::setup::{self, Hit, InstallMode, Page, SetupState};
use voicelet_install_core::{InstallJob, InstallMsg, InstallRequest, OnlineRequest};

const TIMER_PROGRESS: usize = 0x5653;

pub fn run() -> anyhow::Result<()> {
    unsafe {
        use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let hmodule = GetModuleHandleW(None)?;
        let hinstance = HINSTANCE(hmodule.0);
        let class_name = w!("VoiceletSetupUI");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: Default::default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: Default::default(),
            lpszMenuName: windows::core::PCWSTR::null(),
            lpszClassName: class_name,
        };
        if RegisterClassW(&wc) == 0 {
            return Err(anyhow!("RegisterClassW failed: {}", GetLastError().0));
        }
        let hwnd = CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_APPWINDOW,
            class_name,
            w!("Voicelet 安装程序 · UI 原型"),
            WS_POPUP,
            0,
            0,
            setup::DW as i32,
            setup::DH as i32,
            None,
            None,
            Some(hinstance),
            None,
        )?;
        if hwnd.0.is_null() {
            return Err(anyhow!("CreateWindowExW returned null"));
        }
        let mut app = SetupApp::new(hwnd)?;
        if let Some(page) =
            std::env::args().find_map(|a| a.strip_prefix("--page=").map(|s| s.to_string()))
        {
            app.apply_preview_page(&page);
        }
        app.apply_region();
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, &mut app as *mut SetupApp as isize);
        app.redraw();
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let _ = SetFocus(Some(hwnd));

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
    }
    Ok(())
}

struct SetupApp {
    hwnd: HWND,
    renderer: Renderer,
    state: SetupState,
    install_job: Option<InstallJob>,
    payload: Option<std::path::PathBuf>,
    dpi: f32,
    width: u32,
    height: u32,
}

impl SetupApp {
    fn new(hwnd: HWND) -> anyhow::Result<Self> {
        unsafe {
            let dpi = GetDpiForWindow(hwnd) as f32;
            let scale = dpi / 96.0;
            let mut w = (setup::DW * scale).round() as u32;
            let mut h = (setup::DH * scale).round() as u32;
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
            let mut renderer = Renderer::new(hwnd, w, h, dpi)?;
            renderer.set_full_bleed(true);
            let _ =
                renderer.load_logo_png(include_bytes!("../../../assets/icon/png/voicelet-256.png"));
            let payload = std::env::args()
                .find_map(|a| a.strip_prefix("--payload=").map(std::path::PathBuf::from));
            let mut state = SetupState::new();
            if std::env::args().any(|a| a == "--scope=all-users") {
                state.set_mode(InstallMode::AllUsers);
            }
            if let Some(p) =
                std::env::args().find_map(|a| a.strip_prefix("--path=").map(|v| v.to_string()))
            {
                state.set_path(p);
            }
            if std::env::args().any(|a| a == "--no-desktop") {
                state.desktop = false;
            }
            if std::env::args().any(|a| a == "--no-startmenu") {
                state.startmenu = false;
            }
            Ok(Self {
                hwnd,
                renderer,
                state,
                install_job: None,
                payload,
                dpi,
                width: w,
                height: h,
            })
        }
    }

    fn redraw(&mut self) {
        if let Err(e) = self.renderer.draw_setup(&self.state) {
            eprintln!("setup draw failed: {e}");
        }
    }

    fn apply_region(&self) {
        unsafe {
            let rgn =
                CreateRoundRectRgn(0, 0, self.width as i32 + 1, self.height as i32 + 1, 18, 18);
            if !rgn.is_invalid() {
                let _ = SetWindowRgn(self.hwnd, Some(rgn), true);
            }
        }
    }

    fn apply_preview_page(&mut self, page: &str) {
        match page {
            "license" => self.state.page = Page::License,
            "location" => {
                self.state.accepted = true;
                self.state.page = Page::Location;
            }
            "options" => {
                self.state.accepted = true;
                self.state.page = Page::Options;
            }
            "env" => {
                self.state.accepted = true;
                self.state.page = Page::Env;
            }
            "progress" => {
                self.state.accepted = true;
                self.state.page = Page::Progress;
                self.state.progress = 56.0;
                self.state.stage = "正在复制程序文件…（原型演示，不写入系统）".into();
            }
            "done" => {
                self.state.accepted = true;
                self.state.page = Page::Done;
            }
            _ => self.state.page = Page::Welcome,
        }
    }

    fn resize(&mut self, w: u32, h: u32) {
        if w == 0 || h == 0 {
            return;
        }
        self.width = w;
        self.height = h;
        if let Err(e) = self.renderer.resize(w, h, self.dpi) {
            eprintln!("setup resize failed: {e}");
        }
        self.apply_region();
        self.redraw();
    }

    fn on_dpi(&mut self, dpi: u32) {
        self.dpi = dpi as f32;
        if let Err(e) = self.renderer.resize(self.width, self.height, self.dpi) {
            eprintln!("setup dpi resize failed: {e}");
        }
        self.apply_region();
        self.redraw();
    }

    fn on_click(&mut self, x: i32, y: i32) {
        let scale = self.dpi / 96.0;
        let dx = x as f32 / scale;
        let dy = y as f32 / scale;
        let hit = setup::hit(dx, dy, &self.state);
        match hit {
            Hit::Min => unsafe {
                let _ = ShowWindow(self.hwnd, SW_MINIMIZE);
            },
            Hit::Close => unsafe {
                let _ = DestroyWindow(self.hwnd);
                return;
            },
            Hit::Back => {
                if self.state.page == Page::Progress {
                    self.cancel_install();
                } else {
                    self.state.back();
                }
            }
            Hit::Next => self.advance(),
            Hit::LicenseCheck => self.state.accepted = !self.state.accepted,
            Hit::ModePerUser => self.state.set_mode(InstallMode::PerUser),
            Hit::ModeAllUsers => self.state.set_mode(InstallMode::AllUsers),
            Hit::Browse => {
                if let Some(p) = pick_folder() {
                    self.state.set_path(p);
                }
            }
            Hit::OptDesktop => self.state.desktop = !self.state.desktop,
            Hit::OptStartMenu => self.state.startmenu = !self.state.startmenu,
            Hit::OptAutostart => self.state.autostart = !self.state.autostart,
            Hit::Finish => self.state.close_requested = true,
            Hit::FinishLaunch => {
                self.state.launch_after = true;
                self.state.close_requested = true;
            }
            Hit::Refresh => self.state.refresh_env(),
            Hit::None => {}
        }
        if self.state.close_requested {
            if self.state.launch_after {
                launch_app(&self.state.path);
            }
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
            return;
        }
        self.redraw();
    }

    fn advance(&mut self) {
        if self.state.page == Page::Env {
            self.start_install();
            return;
        }
        if self.state.can_next() {
            self.state.next();
        }
    }

    fn start_install(&mut self) {
        if self.install_job.is_some() {
            return;
        }
        if self.state.mode == InstallMode::AllUsers && !is_elevated() {
            match self.relaunch_elevated() {
                Ok(()) => {
                    self.state.close_requested = true;
                }
                Err(e) => {
                    self.state.install_failed(e);
                }
            }
            self.redraw();
            return;
        }
        let online = std::env::args().any(|a| a == "--online");
        let job = if online {
            self.build_online_request().map(InstallJob::start_online)
        } else {
            self.build_request().map(InstallJob::start)
        };
        match job {
            Ok(job) => {
                self.state.start_install();
                self.install_job = Some(job);
                unsafe {
                    let _ = SetTimer(Some(self.hwnd), TIMER_PROGRESS, 50, None);
                }
            }
            Err(e) => {
                self.state.install_failed(e);
            }
        }
        self.redraw();
    }

    fn relaunch_elevated(&self) -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|e| format!("读取安装器路径失败：{e}"))?;
        let mut args = vec![
            "--elevated".to_string(),
            "--scope=all-users".to_string(),
            "--page=env".to_string(),
        ];
        if let Some(p) = &self.payload {
            args.push(format!("--payload={}", p.display()));
        }
        if self.state.custom_path {
            args.push(format!("--path={}", self.state.path));
        }
        if !self.state.desktop {
            args.push("--no-desktop".into());
        }
        if !self.state.startmenu {
            args.push("--no-startmenu".into());
        }
        if self.state.autostart {
            args.push("--autostart".into());
        }
        if std::env::args().any(|a| a == "--online") {
            args.push("--online".into());
            if let Some(m) =
                std::env::args().find_map(|a| a.strip_prefix("--manifest=").map(|v| v.to_string()))
            {
                args.push(format!("--manifest={m}"));
            }
        }
        let params = args
            .iter()
            .map(|a| {
                if a.contains(' ') {
                    format!("\"{a}\"")
                } else {
                    a.clone()
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        let exe_h = HSTRING::from(exe.display().to_string());
        let params_h = HSTRING::from(params);
        let verb = w!("runas");
        let mut info = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS,
            hwnd: self.hwnd,
            lpVerb: PCWSTR(verb.as_ptr()),
            lpFile: PCWSTR(exe_h.as_ptr()),
            lpParameters: PCWSTR(params_h.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        unsafe {
            ShellExecuteExW(&mut info).map_err(|e| format!("请求管理员权限失败：{e}"))?;
            if !info.hProcess.is_invalid() {
                let _ = windows::Win32::Foundation::CloseHandle(info.hProcess);
            }
        }
        Ok(())
    }

    fn cancel_install(&mut self) {
        if let Some(job) = &self.install_job {
            job.cancel();
            self.state.stage = "正在取消安装…".into();
            self.redraw();
        }
    }

    fn build_request(&self) -> Result<InstallRequest, String> {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .ok_or_else(|| "无法定位安装器目录".to_string())?;
        let payload = self
            .payload
            .clone()
            .filter(|p| p.is_dir())
            .or_else(|| {
                let p = exe_dir.join("payload");
                p.is_dir().then_some(p)
            })
            .or_else(|| {
                (exe_dir.join("runtime").is_dir() && exe_dir.join("ui").is_dir())
                    .then_some(exe_dir.clone())
            })
            .or_else(voicelet_install_core::embedded_payload)
            .ok_or_else(|| {
                "找不到安装载荷；开发模式请用 --payload=<含 voicelet.exe/runtime/ui 的目录>"
                    .to_string()
            })?;
        let uninstaller = [
            exe_dir.join("voicelet-uninstall.exe"),
            payload.join("uninstall.exe"),
        ]
        .into_iter()
        .find(|p| p.is_file());
        let data_root = std::env::var("LOCALAPPDATA")
            .map(|b| std::path::PathBuf::from(b).join("Voicelet"))
            .unwrap_or_else(|_| std::path::PathBuf::from(&self.state.path));
        let scope = match self.state.mode {
            InstallMode::PerUser => "per-user",
            InstallMode::AllUsers => "all-users",
        };
        let kind = if std::env::args().any(|a| a == "--online") {
            "online"
        } else {
            "full"
        };
        Ok(InstallRequest {
            program_root: std::path::PathBuf::from(&self.state.path),
            data_root,
            scope: scope.into(),
            payload,
            uninstaller,
            uninstaller_bytes: Some(super::EMBEDDED_UNINSTALLER.to_vec()),
            webview2_installer: [
                std::path::PathBuf::from(&self.state.path)
                    .join("MicrosoftEdgeWebView2RuntimeInstallerX64.exe"),
                exe_dir.join("MicrosoftEdgeWebView2RuntimeInstallerX64.exe"),
            ]
            .into_iter()
            .find(|p| p.is_file()),
            desktop: self.state.desktop,
            startmenu: self.state.startmenu,
            autostart: self.state.autostart,
            installer_kind: kind.into(),
            version: option_env!("VOICELET_RELEASE_TAG")
                .map(|t| {
                    t.trim_start_matches('v')
                        .trim_start_matches('V')
                        .to_string()
                })
                .unwrap_or_else(|| voicelet_shared::VERSION.to_string()),
            cancel: None,
        })
    }

    fn build_online_request(&self) -> Result<OnlineRequest, String> {
        let manifest_url = std::env::args()
            .find_map(|a| a.strip_prefix("--manifest=").map(|v| v.to_string()))
            .or_else(|| std::env::var("VOICELET_MANIFEST_URL").ok())
            .ok_or_else(|| "在线安装需要 --manifest=<url> 或 VOICELET_MANIFEST_URL".to_string())?;
        let data_root = std::env::var("LOCALAPPDATA")
            .map(|b| std::path::PathBuf::from(b).join("Voicelet"))
            .unwrap_or_else(|_| std::path::PathBuf::from(&self.state.path));
        let scope = match self.state.mode {
            InstallMode::PerUser => "per-user",
            InstallMode::AllUsers => "all-users",
        };
        Ok(OnlineRequest {
            manifest_url,
            program_root: std::path::PathBuf::from(&self.state.path),
            data_root,
            scope: scope.into(),
            uninstaller_bytes: Some(super::EMBEDDED_UNINSTALLER.to_vec()),
            desktop: self.state.desktop,
            startmenu: self.state.startmenu,
            autostart: self.state.autostart,
            cancel: None,
        })
    }

    fn tick(&mut self) {
        let mut done = None;
        if let Some(job) = &self.install_job {
            loop {
                match job.try_recv() {
                    Some(InstallMsg::Progress(pct, stage)) => self.state.set_progress(pct, stage),
                    Some(InstallMsg::Done(res)) => {
                        done = Some(res);
                        break;
                    }
                    None => break,
                }
            }
        }
        if let Some(res) = done {
            self.install_job = None;
            match res {
                Ok(_) => self.state.install_done(),
                Err(e) => self.state.install_failed(e),
            }
            if self.state.page != Page::Progress {
                unsafe {
                    let _ = KillTimer(Some(self.hwnd), TIMER_PROGRESS);
                }
            }
        }
        self.redraw();
    }
}

fn is_elevated() -> bool {
    unsafe { IsUserAnAdmin().as_bool() }
}

fn launch_app(install_root: &str) {
    let exe = std::path::Path::new(install_root).join("Voicelet.exe");
    if exe.is_file() {
        let _ = std::process::Command::new(exe).spawn();
    }
}

fn pick_folder() -> Option<String> {
    use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::{
        SHBrowseForFolderW, SHGetPathFromIDListW, BIF_NEWDIALOGSTYLE, BROWSEINFOW,
    };
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let mut title: Vec<u16> = "选择 Voicelet 安装目录\0".encode_utf16().collect();
        let mut bi = BROWSEINFOW::default();
        bi.lpszTitle = windows::core::PCWSTR(title.as_mut_ptr());
        bi.ulFlags = BIF_NEWDIALOGSTYLE;
        let pidl = SHBrowseForFolderW(&mut bi);
        if pidl.is_null() {
            return None;
        }
        let mut buf = [0u16; 260];
        let ok = SHGetPathFromIDListW(pidl, &mut buf);
        CoTaskMemFree(Some(pidl as *const _));
        if ok.as_bool() {
            Some(
                String::from_utf16_lossy(&buf)
                    .trim_end_matches('\0')
                    .to_string(),
            )
        } else {
            None
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SetupApp;
    if ptr.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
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
        WM_NCHITTEST => {
            let sx = (lparam.0 & 0xFFFF) as i16 as i32;
            let sy = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut p = windows::Win32::Foundation::POINT { x: sx, y: sy };
            unsafe {
                let _ = ScreenToClient(hwnd, &mut p);
            }
            let scale = app.dpi / 96.0;
            let dx = p.x as f32 / scale;
            let dy = p.y as f32 / scale;
            let l = setup::layout();
            let on_button = l.min.contains(dx, dy) || l.close.contains(dx, dy);
            if on_button {
                LRESULT(HTCLIENT as isize)
            } else if dy < setup::TITLE_H {
                LRESULT(HTCAPTION as isize)
            } else {
                LRESULT(HTCLIENT as isize)
            }
        }
        WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            app.on_click(x, y);
            LRESULT(0)
        }
        WM_SIZE => {
            let w = (lparam.0 & 0xFFFF) as u32;
            let h = ((lparam.0 >> 16) & 0xFFFF) as u32;
            app.resize(w, h);
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let dpi = (wparam.0 & 0xFFFF) as u32;
            unsafe {
                let r = &*(lparam.0 as *const windows::Win32::Foundation::RECT);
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
        WM_TIMER if wparam.0 == TIMER_PROGRESS => {
            app.tick();
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u32;
            if vk == 0x0D || vk == 0x20 {
                app.advance();
                if app.state.close_requested {
                    if app.state.launch_after {
                        launch_app(&app.state.path);
                    }
                    unsafe {
                        let _ = DestroyWindow(hwnd);
                    }
                    return LRESULT(0);
                }
                app.redraw();
                LRESULT(0)
            } else if vk == 0x25 {
                if app.state.page == Page::Progress {
                    app.cancel_install();
                } else {
                    app.state.back();
                }
                app.redraw();
                LRESULT(0)
            } else if vk == 0x1B {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
                LRESULT(0)
            } else {
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
        }
        WM_CLOSE => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
