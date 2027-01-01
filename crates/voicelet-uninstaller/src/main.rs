#![windows_subsystem = "windows"]

use std::path::{Path, PathBuf};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::UI::Shell::{
    IsUserAnAdmin, ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, IDYES, MB_ICONERROR, MB_ICONQUESTION, MB_YESNO, SW_SHOWNORMAL,
};

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(|s| s.as_str()) == Some("--cleanup") {
        let root = args
            .get(2)
            .map(PathBuf::from)
            .ok_or_else(|| anyhow::anyhow!("缺少程序根"))?;
        let keep = args.get(3).map(|s| s == "keep").unwrap_or(true);
        let current = std::env::current_exe()?;
        voicelet_install_core::uninstall(&root, keep, &current)?;
        return Ok(());
    }
    if args.get(1).map(|s| s.as_str()) == Some("--purge") {
        let root = args
            .get(2)
            .map(PathBuf::from)
            .ok_or_else(|| anyhow::anyhow!("缺少程序根"))?;
        for _ in 0..40 {
            if !root.exists() {
                break;
            }
            let _ = std::fs::remove_dir_all(&root);
            if !root.exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(150));
        }
        return Ok(());
    }

    let program_root = std::env::current_exe()?
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| anyhow::anyhow!("无法定位程序目录"))?;
    if args.get(1).map(|s| s.as_str()) == Some("--silent") {
        let info = voicelet_shared::paths::read_install_info(&program_root)
            .ok_or_else(|| anyhow::anyhow!("找不到 install.json，无法卸载"))?;
        let current = std::env::current_exe()?;
        let keep_data = true;
        if info.scope == "all-users" && !elevated() {
            relaunch_cleanup_elevated(&program_root, keep_data)?;
        } else {
            voicelet_install_core::uninstall(&program_root, keep_data, &current)?;
            spawn_purge(&program_root)?;
        }
        return Ok(());
    }
    if voicelet_shared::paths::read_install_info(&program_root).is_none() {
        msg(
            "找不到 install.json；请从程序目录运行卸载器。",
            MB_ICONERROR,
        );
        return Ok(());
    }

    if !ask("确定卸载 Voicelet？\n\n卸载会关闭程序、删除快捷方式与卸载项。")
    {
        return Ok(());
    }
    let keep_data = ask("是否保留用户数据（配置/历史/模型）？\n\n是 = 保留；否 = 删除。");
    let info = voicelet_shared::paths::read_install_info(&program_root).unwrap_or_default();
    if info.scope == "all-users" && !elevated() {
        relaunch_cleanup_elevated(&program_root, keep_data)?;
    } else {
        voicelet_install_core::relaunch_cleanup(&program_root, keep_data)?;
    }
    Ok(())
}

fn spawn_purge(program_root: &Path) -> anyhow::Result<()> {
    let current = std::env::current_exe()?;
    let temp = std::env::temp_dir().join(format!(
        "voicelet-uninstall-purge-{}.exe",
        std::process::id()
    ));
    std::fs::copy(&current, &temp)?;
    std::process::Command::new(&temp)
        .arg("--purge")
        .arg(program_root)
        .spawn()?;
    Ok(())
}

fn ask(text: &str) -> bool {
    let h = HSTRING::from(text);
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(h.as_ptr()),
            w!("Voicelet 卸载"),
            MB_YESNO | MB_ICONQUESTION,
        ) == IDYES
    }
}

fn msg(text: &str, flags: windows::Win32::UI::WindowsAndMessaging::MESSAGEBOX_STYLE) {
    let h = HSTRING::from(text);
    unsafe {
        MessageBoxW(None, PCWSTR(h.as_ptr()), w!("Voicelet 卸载"), flags);
    }
}

fn elevated() -> bool {
    unsafe { IsUserAnAdmin().as_bool() }
}

fn relaunch_cleanup_elevated(program_root: &Path, keep_data: bool) -> anyhow::Result<()> {
    let current = std::env::current_exe()?;
    let temp = std::env::temp_dir().join(format!(
        "voicelet-uninstall-elev-{}.exe",
        std::process::id()
    ));
    std::fs::copy(&current, &temp)?;
    let params = format!(
        "--cleanup \"{}\" {}",
        program_root.display(),
        if keep_data { "keep" } else { "delete" }
    );
    let exe_h = HSTRING::from(temp.display().to_string());
    let params_h = HSTRING::from(params);
    let verb = w!("runas");
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(exe_h.as_ptr()),
        lpParameters: PCWSTR(params_h.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe {
        ShellExecuteExW(&mut info).map_err(|e| anyhow::anyhow!("请求管理员权限失败：{e}"))?;
        if !info.hProcess.is_invalid() {
            let _ = windows::Win32::Foundation::CloseHandle(info.hProcess);
        }
    }
    Ok(())
}
