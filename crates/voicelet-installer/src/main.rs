#![windows_subsystem = "windows"]

use std::path::PathBuf;

fn arg(name: &str) -> Option<String> {
    std::env::args().find_map(|a| a.strip_prefix(&format!("{name}=")).map(|v| v.to_string()))
}

fn flag(name: &str) -> bool {
    std::env::args().any(|a| a == name)
}

fn release_version() -> String {
    option_env!("VOICELET_RELEASE_TAG")
        .map(|t| {
            t.trim_start_matches('v')
                .trim_start_matches('V')
                .to_string()
        })
        .unwrap_or_else(|| voicelet_shared::VERSION.to_string())
}

fn main() -> anyhow::Result<()> {
    if flag("--install-silent") {
        return install_silent();
    }
    if flag("--online-silent") {
        return online_silent();
    }
    voicelet_ui::setup_window::run()
}

fn install_silent() -> anyhow::Result<()> {
    let payload = arg("--payload")
        .map(PathBuf::from)
        .or_else(voicelet_install_core::embedded_payload)
        .ok_or_else(|| anyhow::anyhow!("缺少 --payload，且安装器尾部没有内嵌载荷"))?;
    let program_root = match arg("--path") {
        Some(p) => PathBuf::from(p),
        None => std::env::var("LOCALAPPDATA")
            .map(|b| PathBuf::from(b).join("Programs").join("Voicelet"))
            .map_err(|_| anyhow::anyhow!("缺少 --path，且无法读取 LOCALAPPDATA"))?,
    };
    let data_root = arg("--data").map(PathBuf::from).unwrap_or_else(|| {
        std::env::var("LOCALAPPDATA")
            .map(|b| PathBuf::from(b).join("Voicelet"))
            .unwrap_or_else(|_| program_root.clone())
    });
    let scope = arg("--scope").unwrap_or_else(|| "per-user".into());
    let uninstaller = arg("--uninstaller").map(PathBuf::from).or_else(|| {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("voicelet-uninstall.exe")))
    });
    let webview2_installer = arg("--webview2").map(PathBuf::from).or_else(|| {
        payload
            .parent()
            .map(|p| p.join("MicrosoftEdgeWebView2RuntimeInstallerX64.exe"))
            .filter(|p| p.is_file())
    });
    let req = voicelet_install_core::InstallRequest {
        program_root,
        data_root,
        scope,
        payload,
        uninstaller,
        uninstaller_bytes: Some(voicelet_ui::EMBEDDED_UNINSTALLER.to_vec()),
        webview2_installer,
        desktop: !flag("--no-desktop"),
        startmenu: !flag("--no-startmenu"),
        autostart: flag("--autostart"),
        installer_kind: if flag("--online") {
            "online".into()
        } else {
            "full".into()
        },
        version: release_version(),
        cancel: None,
    };
    let mut progress = |pct: f32, stage: &str| eprintln!("{pct:>5.1}% {stage}");
    let report = voicelet_install_core::install(&req, &mut progress)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "ok": true,
            "program_root": report.program_root.display().to_string(),
            "data_root": report.data_root.display().to_string(),
            "desktop": report.desktop_shortcut.map(|p| p.display().to_string()),
            "start_menu": report.start_menu_shortcut.map(|p| p.display().to_string()),
            "uninstall_key": report.uninstall_key,
        }))?
    );
    Ok(())
}

fn online_silent() -> anyhow::Result<()> {
    let manifest_url = arg("--manifest").ok_or_else(|| anyhow::anyhow!("缺少 --manifest"))?;
    let program_root = PathBuf::from(arg("--path").ok_or_else(|| anyhow::anyhow!("缺少 --path"))?);
    let data_root = arg("--data").map(PathBuf::from).unwrap_or_else(|| {
        std::env::var("LOCALAPPDATA")
            .map(|b| PathBuf::from(b).join("Voicelet"))
            .unwrap_or_else(|_| program_root.clone())
    });
    let req = voicelet_install_core::OnlineRequest {
        manifest_url,
        program_root,
        data_root,
        scope: arg("--scope").unwrap_or_else(|| "per-user".into()),
        uninstaller_bytes: Some(voicelet_ui::EMBEDDED_UNINSTALLER.to_vec()),
        desktop: !flag("--no-desktop"),
        startmenu: !flag("--no-startmenu"),
        autostart: flag("--autostart"),
        cancel: None,
    };
    let mut progress = |pct: f32, stage: &str| eprintln!("{pct:>5.1}% {stage}");
    let report = voicelet_install_core::online_install(&req, &mut progress)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "ok": true,
            "program_root": report.program_root.display().to_string(),
            "data_root": report.data_root.display().to_string(),
        }))?
    );
    Ok(())
}
