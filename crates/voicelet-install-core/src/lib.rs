//! 安装/卸载核心：载荷复制、install.json、快捷方式、Uninstall 注册表、HKCU 自启、清理。

use anyhow::{anyhow, Context, Result};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use voicelet_shared::paths::{self, InstallInfo};

pub const PRODUCT: &str = "Voicelet";
pub const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Voicelet";
pub const AUTOSTART_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub const AUTOSTART_VALUE: &str = "Voicelet";

#[derive(Clone, Debug)]
pub struct InstallRequest {
    pub program_root: PathBuf,
    pub data_root: PathBuf,
    pub scope: String,
    pub payload: PathBuf,
    pub uninstaller: Option<PathBuf>,
    pub uninstaller_bytes: Option<Vec<u8>>,
    pub webview2_installer: Option<PathBuf>,
    pub desktop: bool,
    pub startmenu: bool,
    pub autostart: bool,
    pub installer_kind: String,
    pub version: String,
    pub cancel: Option<Arc<AtomicBool>>,
}

#[derive(Clone, Debug)]
pub struct InstallReport {
    pub program_root: PathBuf,
    pub data_root: PathBuf,
    pub desktop_shortcut: Option<PathBuf>,
    pub start_menu_shortcut: Option<PathBuf>,
    pub uninstall_key: String,
}

fn check_cancel(cancel: Option<&AtomicBool>) -> Result<()> {
    if cancel.map(|c| c.load(Ordering::SeqCst)).unwrap_or(false) {
        return Err(anyhow!("用户取消安装"));
    }
    Ok(())
}

pub fn install(req: &InstallRequest, progress: &mut dyn FnMut(f32, &str)) -> Result<InstallReport> {
    if req.version.trim().is_empty() {
        return Err(anyhow!("安装版本为空"));
    }
    if let Some(wv) = &req.webview2_installer {
        if webview2_present() {
            progress(3.0, "WebView2 已安装，跳过内置安装器");
        } else {
            progress(3.0, "正在安装 WebView2 运行时…");
            let status = Command::new(wv)
                .args(["/silent", "/install"])
                .status()
                .with_context(|| format!("启动 WebView2 安装器失败：{}", wv.display()))?;
            if !status.success() && !webview2_present() {
                return Err(anyhow!("WebView2 安装器返回失败：{}", wv.display()));
            }
        }
    }
    let created_root = !req.program_root.exists();
    check_cancel(req.cancel.as_deref())?;
    progress(5.0, "正在准备安装目录…");
    std::fs::create_dir_all(&req.program_root)
        .with_context(|| format!("创建程序目录失败：{}", req.program_root.display()))?;
    std::fs::create_dir_all(&req.data_root)
        .with_context(|| format!("创建数据目录失败：{}", req.data_root.display()))?;
    std::fs::create_dir_all(req.data_root.join("data"))
        .with_context(|| format!("创建数据子目录失败：{}", req.data_root.display()))?;

    progress(20.0, "正在复制程序文件…");
    if let Err(e) = copy_payload(&req.payload, &req.program_root, req.cancel.as_deref()) {
        if created_root {
            let _ = std::fs::remove_dir_all(&req.program_root);
        }
        return Err(e);
    }
    check_cancel(req.cancel.as_deref())?;

    progress(45.0, "正在安装卸载器…");
    let uninstall_src = req
        .uninstaller
        .clone()
        .or_else(|| Some(req.payload.join("uninstall.exe")))
        .or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.join("voicelet-uninstall.exe")))
        })
        .filter(|p| p.is_file());
    let uninstall_dst = req.program_root.join("uninstall.exe");
    match uninstall_src {
        Some(src) => {
            std::fs::copy(&src, &uninstall_dst)
                .with_context(|| format!("复制卸载器失败：{}", src.display()))?;
        }
        None => match &req.uninstaller_bytes {
            Some(bytes) if !bytes.is_empty() => {
                std::fs::write(&uninstall_dst, bytes).context("写入内置卸载器失败")?;
            }
            _ => return Err(anyhow!("找不到卸载器 uninstall.exe")),
        },
    };

    progress(62.0, "正在写入安装信息…");
    let installed_at = now_local();
    let info = InstallInfo {
        schema_version: 1,
        product: PRODUCT.into(),
        version: req.version.clone(),
        channel: "stable".into(),
        scope: req.scope.clone(),
        install_root: req.program_root.display().to_string(),
        data_root: req.data_root.display().to_string(),
        model_root: req.data_root.join("models").display().to_string(),
        installer_kind: req.installer_kind.clone(),
        payload_sha256: String::new(),
        webview2_mode: if req.webview2_installer.is_some() {
            "bundled".into()
        } else {
            "system".into()
        },
        autostart: req.autostart,
        desktop_shortcut: req.desktop,
        start_menu_shortcut: req.startmenu,
        uninstall_key: uninstall_key(&req.scope),
        installed_at,
    };
    let json = serde_json::to_string_pretty(&info)?;
    std::fs::write(req.program_root.join(paths::INSTALL_JSON), json)
        .context("写入 install.json 失败")?;

    progress(74.0, "正在创建快捷方式…");
    let target = req.program_root.join("Voicelet.exe");
    let desktop = if req.desktop {
        Some(create_shortcut(
            &shortcut_dir(&req.scope, true)?,
            "Voicelet",
            &target,
        )?)
    } else {
        None
    };
    let start_menu = if req.startmenu {
        Some(create_shortcut(
            &shortcut_dir(&req.scope, false)?,
            "Voicelet",
            &target,
        )?)
    } else {
        None
    };

    progress(86.0, "正在写入卸载项…");
    write_uninstall_key(&req.scope, &info, &uninstall_dst)?;
    if req.autostart {
        write_autostart(&target)?;
    } else {
        let _ = remove_autostart();
    }

    check_cancel(req.cancel.as_deref())?;
    progress(96.0, "正在收尾…");
    Ok(InstallReport {
        program_root: req.program_root.clone(),
        data_root: req.data_root.clone(),
        desktop_shortcut: desktop,
        start_menu_shortcut: start_menu,
        uninstall_key: info.uninstall_key,
    })
}

/// 卸载：默认保留用户数据；自定义模型目录不删。
pub fn uninstall(program_root: &Path, keep_data: bool, current_exe: &Path) -> Result<()> {
    let info = paths::read_install_info(program_root)
        .ok_or_else(|| anyhow!("找不到 install.json，无法确定卸载信息"))?;
    let scope = if info.scope.is_empty() {
        "per-user"
    } else {
        &info.scope
    };

    if info.desktop_shortcut {
        let _ = std::fs::remove_file(shortcut_dir(scope, true)?.join("Voicelet.lnk"));
    }
    if info.start_menu_shortcut {
        let _ = std::fs::remove_file(shortcut_dir(scope, false)?.join("Voicelet.lnk"));
    }
    let _ = remove_uninstall_key(scope);
    let _ = remove_autostart();

    let data_root = PathBuf::from(&info.data_root);
    let custom_model =
        !info.model_root.is_empty() && PathBuf::from(&info.model_root) != data_root.join("models");
    if !keep_data && !custom_model && data_root != program_root && data_root.exists() {
        let _ = std::fs::remove_dir_all(&data_root);
    }

    remove_program_root(program_root, current_exe)?;
    Ok(())
}

fn copy_payload(payload: &Path, program_root: &Path, cancel: Option<&AtomicBool>) -> Result<()> {
    check_cancel(cancel)?;
    if !payload.is_dir() {
        return Err(anyhow!("载荷目录不存在：{}", payload.display()));
    }
    let exe_src = ["voicelet.exe", "Voicelet.exe"]
        .iter()
        .map(|n| payload.join(n))
        .find(|p| p.is_file())
        .ok_or_else(|| anyhow!("载荷缺少 voicelet.exe：{}", payload.display()))?;
    std::fs::copy(&exe_src, program_root.join("Voicelet.exe"))
        .with_context(|| format!("复制主程序失败：{}", exe_src.display()))?;

    for name in [
        "WebView2Loader.dll",
        "THIRD_PARTY_NOTICES.txt",
        "README.txt",
    ] {
        let src = payload.join(name);
        if src.is_file() {
            std::fs::copy(&src, program_root.join(name))
                .with_context(|| format!("复制 {name} 失败"))?;
        }
    }
    for dir in ["runtime", "ui", "packs"] {
        let src = payload.join(dir);
        if !src.is_dir() {
            return Err(anyhow!("载荷缺少 {dir}/：{}", payload.display()));
        }
        copy_dir_all(&src, &program_root.join(dir), cancel)?;
    }
    Ok(())
}

fn copy_dir_all(src: &Path, dst: &Path, cancel: Option<&AtomicBool>) -> Result<()> {
    check_cancel(cancel)?;
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        check_cancel(cancel)?;
        let entry = entry?;
        let ty = entry.file_type()?;
        let target = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_all(&entry.path(), &target, cancel)?;
        } else if ty.is_file() {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

fn shortcut_dir(scope: &str, desktop: bool) -> Result<PathBuf> {
    use windows::Win32::UI::Shell::{
        FOLDERID_CommonPrograms, FOLDERID_Desktop, FOLDERID_Programs, FOLDERID_PublicDesktop,
    };
    let id = match (scope == "all-users", desktop) {
        (false, true) => &FOLDERID_Desktop,
        (false, false) => &FOLDERID_Programs,
        (true, true) => &FOLDERID_PublicDesktop,
        (true, false) => &FOLDERID_CommonPrograms,
    };
    known_folder(id)
}

fn known_folder(id: &windows::core::GUID) -> Result<PathBuf> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{SHGetKnownFolderPath, KF_FLAG_DEFAULT};
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).context("读取系统文件夹失败")?;
        let s = p.to_string().context("系统文件夹路径无效")?;
        CoTaskMemFree(Some(p.0 as *const _));
        Ok(PathBuf::from(s))
    }
}

fn create_shortcut(dir: &Path, name: &str, target: &Path) -> Result<PathBuf> {
    use windows::core::{Interface, GUID, HSTRING, PCWSTR};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::IShellLinkW;
    std::fs::create_dir_all(dir)?;
    let lnk = dir.join(format!("{name}.lnk"));
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    unsafe {
        let clsid = GUID::from_u128(0x00021401_0000_0000_c000_000000000046);
        let link: IShellLinkW = CoCreateInstance(&clsid, None, CLSCTX_INPROC_SERVER)?;
        let target_h = HSTRING::from(target.display().to_string());
        let work_h = HSTRING::from(
            target
                .parent()
                .map(|p| p.display().to_string())
                .unwrap_or_default(),
        );
        let desc_h = HSTRING::from("Voicelet 本地离线语音输入");
        let icon_h = HSTRING::from(target.display().to_string());
        link.SetPath(PCWSTR(target_h.as_ptr()))?;
        link.SetWorkingDirectory(PCWSTR(work_h.as_ptr()))?;
        link.SetDescription(PCWSTR(desc_h.as_ptr()))?;
        link.SetIconLocation(PCWSTR(icon_h.as_ptr()), 0)?;
        let file: IPersistFile = link.cast()?;
        let lnk_h = HSTRING::from(lnk.display().to_string());
        file.Save(PCWSTR(lnk_h.as_ptr()), true)?;
    }
    Ok(lnk)
}

fn uninstall_key(scope: &str) -> String {
    if scope == "all-users" {
        format!(r"HKLM\{UNINSTALL_KEY}")
    } else {
        format!(r"HKCU\{UNINSTALL_KEY}")
    }
}

fn write_uninstall_key(scope: &str, info: &InstallInfo, uninstall_exe: &Path) -> Result<()> {
    let key = uninstall_key(scope);
    let icon = PathBuf::from(&info.install_root).join("Voicelet.exe");
    let values = [
        ("DisplayName", PRODUCT.to_string()),
        ("DisplayVersion", info.version.clone()),
        ("Publisher", PRODUCT.to_string()),
        ("DisplayIcon", icon.display().to_string()),
        ("InstallLocation", info.install_root.clone()),
        (
            "UninstallString",
            format!("\"{}\"", uninstall_exe.display()),
        ),
        (
            "QuietUninstallString",
            format!("\"{}\" --silent", uninstall_exe.display()),
        ),
        ("NoModify", "1".into()),
        ("NoRepair", "1".into()),
    ];
    for (name, value) in values {
        reg(&["add", &key, "/v", name, "/t", "REG_SZ", "/d", &value, "/f"])?;
    }
    Ok(())
}

fn remove_uninstall_key(scope: &str) -> Result<()> {
    reg(&["delete", &uninstall_key(scope), "/f"])
}

fn write_autostart(target: &Path) -> Result<()> {
    let key = format!(r"HKCU\{AUTOSTART_KEY}");
    reg(&[
        "add",
        &key,
        "/v",
        AUTOSTART_VALUE,
        "/t",
        "REG_SZ",
        "/d",
        &format!("\"{}\" --autostart", target.display()),
        "/f",
    ])
}

fn remove_autostart() -> Result<()> {
    let key = format!(r"HKCU\{AUTOSTART_KEY}");
    reg(&["delete", &key, "/v", AUTOSTART_VALUE, "/f"])
}

fn reg(args: &[&str]) -> Result<()> {
    let out = Command::new("reg.exe")
        .args(args)
        .output()
        .context("调用 reg.exe 失败")?;
    if out.status.success() {
        Ok(())
    } else {
        Err(anyhow!(
            "reg.exe 失败：{}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

fn remove_program_root(program_root: &Path, current_exe: &Path) -> Result<()> {
    for entry in std::fs::read_dir(program_root)
        .with_context(|| format!("读取程序目录失败：{}", program_root.display()))?
    {
        let entry = entry?;
        let path = entry.path();
        if path == current_exe {
            continue;
        }
        if entry.file_type()?.is_dir() {
            let _ = std::fs::remove_dir_all(&path);
        } else {
            let _ = std::fs::remove_file(&path);
        }
    }
    let _ = std::fs::remove_dir(program_root);
    schedule_self_delete(current_exe);
    Ok(())
}

fn schedule_self_delete(path: &Path) {
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_DELAY_UNTIL_REBOOT};
    if !path.exists() {
        return;
    }
    let h = windows::core::HSTRING::from(path.display().to_string());
    unsafe {
        let _ = MoveFileExW(PCWSTR(h.as_ptr()), None, MOVEFILE_DELAY_UNTIL_REBOOT);
    }
}

fn webview2_present() -> bool {
    const CLIENTS: &[&str] = &[
        r"HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
        r"HKCU\Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
    ];
    CLIENTS.iter().any(|key| {
        Command::new("reg.exe")
            .args(["query", key, "/v", "pv"])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    })
}

fn now_local() -> String {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    )
}

/// 把当前卸载器复制到临时目录并启动清理，避免“正在运行的 exe 删不掉”。
pub fn relaunch_cleanup(program_root: &Path, keep_data: bool) -> Result<()> {
    let current = std::env::current_exe().context("读取卸载器路径失败")?;
    let temp = std::env::temp_dir().join(format!("voicelet-uninstall-{}.exe", std::process::id()));
    std::fs::copy(&current, &temp).context("复制临时卸载器失败")?;
    Command::new(&temp)
        .arg("--cleanup")
        .arg(program_root)
        .arg(if keep_data { "keep" } else { "delete" })
        .spawn()
        .context("启动临时卸载器失败")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_shortcut_in_temp() {
        let dir = std::env::temp_dir().join(format!("voicelet-lnk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let target = dir.join("Voicelet.exe");
        std::fs::write(&target, b"x").unwrap();
        let lnk = create_shortcut(&dir, "Voicelet", &target).unwrap();
        assert!(lnk.is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn install_job_honors_cancel() {
        let base = std::env::temp_dir().join(format!("voicelet-cancel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let payload = base.join("payload");
        std::fs::create_dir_all(payload.join("runtime")).unwrap();
        std::fs::create_dir_all(payload.join("ui")).unwrap();
        std::fs::create_dir_all(payload.join("packs")).unwrap();
        std::fs::write(payload.join("voicelet.exe"), b"x").unwrap();
        let program = base.join("program");
        let data = base.join("data");
        let req = InstallRequest {
            program_root: program.clone(),
            data_root: data,
            scope: "per-user".into(),
            payload,
            uninstaller: None,
            uninstaller_bytes: Some(vec![1]),
            webview2_installer: None,
            desktop: false,
            startmenu: false,
            autostart: false,
            installer_kind: "full".into(),
            version: "0.0.0".into(),
            cancel: None,
        };
        let job = InstallJob::start(req);
        job.cancel();
        let mut done = None;
        for _ in 0..100 {
            if let Some(InstallMsg::Done(res)) = job.try_recv() {
                done = Some(res);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let err = done
            .expect("job did not finish")
            .expect_err("cancel should fail");
        assert!(err.contains("用户取消安装"), "{err}");
        assert!(!program.exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn uninstall_key_scope() {
        assert!(uninstall_key("per-user").starts_with("HKCU\\"));
        assert!(uninstall_key("all-users").starts_with("HKLM\\"));
    }
}

#[derive(Debug)]
pub enum InstallMsg {
    Progress(f32, String),
    Done(Result<InstallReport, String>),
}

pub struct InstallJob {
    rx: std::sync::mpsc::Receiver<InstallMsg>,
    handle: Option<std::thread::JoinHandle<()>>,
    cancel: Arc<AtomicBool>,
}

impl InstallJob {
    pub fn start(mut req: InstallRequest) -> Self {
        let cancel = Arc::new(AtomicBool::new(false));
        req.cancel = Some(cancel.clone());
        let (tx, rx) = std::sync::mpsc::channel();
        let handle = std::thread::spawn(move || {
            let mut cb = |pct: f32, stage: &str| {
                let _ = tx.send(InstallMsg::Progress(pct, stage.to_string()));
            };
            let res = install(&req, &mut cb).map_err(|e| format!("{e:#}"));
            let _ = tx.send(InstallMsg::Done(res));
        });
        Self {
            rx,
            handle: Some(handle),
            cancel,
        }
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    pub fn try_recv(&self) -> Option<InstallMsg> {
        self.rx.try_recv().ok()
    }
}

impl Drop for InstallJob {
    fn drop(&mut self) {
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

#[derive(Clone, Debug, serde::Deserialize)]
pub struct ManifestAsset {
    pub name: String,
    #[serde(default)]
    pub kind: String,
    pub url: String,
    #[serde(default)]
    pub bytes: u64,
    #[serde(default)]
    pub sha256: String,
}

#[derive(Clone, Debug, serde::Deserialize)]
pub struct Manifest {
    pub version: String,
    #[serde(default)]
    pub assets: Vec<ManifestAsset>,
}

#[derive(Clone, Debug)]
pub struct OnlineRequest {
    pub manifest_url: String,
    pub program_root: PathBuf,
    pub data_root: PathBuf,
    pub scope: String,
    pub desktop: bool,
    pub startmenu: bool,
    pub autostart: bool,
    pub uninstaller_bytes: Option<Vec<u8>>,
    pub cancel: Option<Arc<AtomicBool>>,
}

/// 在线安装：下载 manifest → 选 payload 资产 → 校验 SHA256 → 解压 → 调 install。
pub fn online_install(
    req: &OnlineRequest,
    progress: &mut dyn FnMut(f32, &str),
) -> Result<InstallReport> {
    let temp = std::env::temp_dir().join(format!("voicelet-online-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp);
    std::fs::create_dir_all(&temp)?;
    progress(5.0, "正在读取版本清单…");
    let manifest_path = temp.join("manifest.json");
    curl(&req.manifest_url, &manifest_path, req.cancel.as_deref())?;
    let manifest: Manifest = serde_json::from_slice(&std::fs::read(&manifest_path)?)
        .context("manifest.json 解析失败")?;
    let asset = manifest
        .assets
        .iter()
        .find(|a| a.kind == "payload" || a.name.contains("payload"))
        .ok_or_else(|| anyhow!("manifest 中没有 payload 资产"))?;
    progress(15.0, "正在下载安装载荷…");
    let zip = temp.join("payload.zip");
    curl(&asset.url, &zip, req.cancel.as_deref())?;
    if !asset.sha256.is_empty() {
        progress(55.0, "正在校验安装载荷…");
        verify_sha256(&zip, &asset.sha256)?;
    }
    progress(65.0, "正在解压安装载荷…");
    let extracted = temp.join("payload");
    std::fs::create_dir_all(&extracted)?;
    let tar_status = Command::new("tar.exe")
        .args([
            "-xf",
            &zip.display().to_string(),
            "-C",
            &extracted.display().to_string(),
        ])
        .status()
        .context("调用 tar.exe 解压失败")?;
    if !tar_status.success() {
        return Err(anyhow!("解压 payload.zip 失败"));
    }
    let payload =
        if extracted.join("voicelet.exe").is_file() || extracted.join("Voicelet.exe").is_file() {
            extracted.clone()
        } else {
            std::fs::read_dir(&extracted)?
                .flatten()
                .map(|e| e.path())
                .find(|p| p.join("voicelet.exe").is_file() || p.join("Voicelet.exe").is_file())
                .ok_or_else(|| anyhow!("payload.zip 中找不到 voicelet.exe"))?
        };
    progress(78.0, "正在安装程序文件…");
    let uninstaller = payload.join("uninstall.exe");
    let install_req = InstallRequest {
        program_root: req.program_root.clone(),
        data_root: req.data_root.clone(),
        scope: req.scope.clone(),
        payload,
        uninstaller: uninstaller.is_file().then_some(uninstaller),
        desktop: req.desktop,
        startmenu: req.startmenu,
        autostart: req.autostart,
        uninstaller_bytes: req.uninstaller_bytes.clone(),
        webview2_installer: None,
        installer_kind: "online".into(),
        version: manifest.version.clone(),
        cancel: req.cancel.clone(),
    };
    let report = install(&install_req, progress)?;
    let _ = std::fs::remove_dir_all(&temp);
    Ok(report)
}

fn curl(url: &str, dst: &Path, cancel: Option<&AtomicBool>) -> Result<()> {
    let mut child = Command::new("curl.exe")
        .args([
            "-L",
            "--fail",
            "--retry",
            "3",
            "--connect-timeout",
            "20",
            "-o",
            &dst.display().to_string(),
            url,
        ])
        .spawn()
        .context("调用 curl.exe 失败")?;
    loop {
        check_cancel(cancel)?;
        match child.try_wait().context("等待 curl.exe 失败")? {
            Some(status) if status.success() => return Ok(()),
            Some(_) => return Err(anyhow!("下载失败：{url}")),
            None => std::thread::sleep(std::time::Duration::from_millis(100)),
        }
    }
}

fn verify_sha256(path: &Path, want: &str) -> Result<()> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut f = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let got = format!("{:x}", hasher.finalize());
    if got.eq_ignore_ascii_case(want) {
        Ok(())
    } else {
        Err(anyhow!("payload SHA256 不匹配：期望 {want}，实际 {got}"))
    }
}

impl InstallJob {
    pub fn start_online(mut req: OnlineRequest) -> Self {
        let cancel = Arc::new(AtomicBool::new(false));
        req.cancel = Some(cancel.clone());
        let (tx, rx) = std::sync::mpsc::channel();
        let handle = std::thread::spawn(move || {
            let mut cb = |pct: f32, stage: &str| {
                let _ = tx.send(InstallMsg::Progress(pct, stage.to_string()));
            };
            let res = online_install(&req, &mut cb).map_err(|e| format!("{e:#}"));
            let _ = tx.send(InstallMsg::Done(res));
        });
        Self {
            rx,
            handle: Some(handle),
            cancel,
        }
    }
}

/// 读取安装器自身尾部的 payload bundle（完整安装器 SFX）。
/// 格式：bundle.zip + magic "VLSETUP1" + u64 LE 长度。
pub fn embedded_payload() -> Option<PathBuf> {
    use std::io::{Read, Seek, SeekFrom};
    let exe = std::env::current_exe().ok()?;
    let mut f = std::fs::File::open(&exe).ok()?;
    let len = f.metadata().ok()?.len();
    if len < 16 {
        return None;
    }
    f.seek(SeekFrom::End(-16)).ok()?;
    let mut tail = [0u8; 16];
    f.read_exact(&mut tail).ok()?;
    if &tail[..8] != b"VLSETUP1" {
        return None;
    }
    let zip_len = u64::from_le_bytes(tail[8..16].try_into().ok()?);
    if zip_len == 0 || zip_len + 16 > len {
        return None;
    }
    f.seek(SeekFrom::Start(len - 16 - zip_len)).ok()?;
    let mut zip = vec![0u8; zip_len as usize];
    f.read_exact(&mut zip).ok()?;
    let temp = std::env::temp_dir().join(format!("voicelet-sfx-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp);
    std::fs::create_dir_all(&temp).ok()?;
    let zip_path = temp.join("bundle.zip");
    std::fs::write(&zip_path, &zip).ok()?;
    let status = Command::new("tar.exe")
        .args([
            "-xf",
            &zip_path.display().to_string(),
            "-C",
            &temp.display().to_string(),
        ])
        .status()
        .ok()?;
    if !status.success() {
        return None;
    }
    let payload = temp.join("payload");
    Some(if payload.is_dir() { payload } else { temp })
}
