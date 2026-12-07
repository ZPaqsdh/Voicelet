//! 开机自启动：只写 HKCU\...\Run，无需管理员。
use anyhow::{bail, Context, Result};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;

use crate::brand;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = brand::AUTOSTART_NEW;
const LEGACY_VALUE_NAME: &str = brand::AUTOSTART_LEGACY;

fn reg(args: &[&str]) -> std::io::Result<std::process::Output> {
    Command::new("reg.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args(args)
        .output()
}

fn query_named(name: &str) -> bool {
    reg(&["query", RUN_KEY, "/v", name])
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn query_named_value(name: &str) -> Option<String> {
    let o = reg(&["query", RUN_KEY, "/v", name]).ok()?;
    if !o.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&o.stdout);
    for line in text.lines() {
        let line = line.trim();
        let upper = line.to_ascii_uppercase();
        for marker in ["REG_EXPAND_SZ", "REG_SZ"] {
            if let Some(pos) = upper.find(marker) {
                let rest = line[pos + marker.len()..].trim();
                if !rest.is_empty() {
                    return Some(rest.to_string());
                }
            }
        }
    }
    None
}

fn set_named(name: &str, exe: &Path) -> Result<()> {
    let command = format!("\"{}\" --autostart", exe.display());
    let o = reg(&[
        "add", RUN_KEY, "/v", name, "/t", "REG_SZ", "/d", &command, "/f",
    ])
    .context("无法启动 reg.exe")?;
    if !o.status.success() {
        let detail = String::from_utf8_lossy(&o.stderr).trim().to_string();
        bail!("写入开机自启动失败：{detail}");
    }
    Ok(())
}

fn delete_named(name: &str) -> Result<()> {
    if !query_named(name) {
        return Ok(());
    }
    let o = reg(&["delete", RUN_KEY, "/v", name, "/f"]).context("无法启动 reg.exe")?;
    if !o.status.success() {
        let detail = String::from_utf8_lossy(&o.stderr).trim().to_string();
        bail!("关闭开机自启动失败：{detail}");
    }
    Ok(())
}

pub fn is_enabled() -> bool {
    query_named(VALUE_NAME)
}

pub fn set_enabled(enabled: bool, exe: &Path) -> Result<()> {
    if enabled {
        set_named(VALUE_NAME, exe)
    } else {
        delete_named(VALUE_NAME)
    }
}

/// 旧版 MiniVoco 的 HKCU Run 值迁移到 Voicelet。
///
/// 只在“旧值存在、且命令指向 minivoco.exe”时自动迁移；用户手工改过的陌生路径
/// 只记录、不覆盖，避免把用户的自定义启动项弄丢。
pub fn migrate_legacy(exe: &Path, data_dir: &Path) -> Result<Option<String>> {
    let Some(old_command) = query_named_value(LEGACY_VALUE_NAME) else {
        return Ok(None);
    };
    if query_named_value(VALUE_NAME).is_some() {
        // 新值已存在：只清理旧值，绝不覆盖新值。
        if old_command.to_ascii_lowercase().contains("minivoco.exe") {
            delete_named(LEGACY_VALUE_NAME)?;
        }
        return Ok(Some("新值已存在，已清理旧值".to_string()));
    }
    if !old_command.to_ascii_lowercase().contains("minivoco.exe") {
        return Ok(Some(format!(
            "旧值指向非 MiniVoco 路径，未自动迁移：{old_command}"
        )));
    }

    set_named(VALUE_NAME, exe)?;
    if !query_named(VALUE_NAME) {
        bail!("写入开机自启动后回读失败");
    }
    delete_named(LEGACY_VALUE_NAME)?;

    std::fs::create_dir_all(data_dir)?;
    let snapshot = serde_json::json!({
        "at": std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
        "old_name": LEGACY_VALUE_NAME,
        "old_command": old_command,
        "new_name": VALUE_NAME,
        "new_command": format!("\"{}\" --autostart", exe.display()),
        "exe": exe.display().to_string(),
    });
    std::fs::write(
        data_dir.join("rebrand-migration.json"),
        serde_json::to_vec_pretty(&snapshot)?,
    )?;
    Ok(Some("旧自启动值已迁移到 Voicelet".to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_value_roundtrip_uses_temp_name() {
        let name = format!("VoiceletTest-{}", std::process::id());
        let _ = delete_named(&name);
        assert!(!query_named(&name));
        let exe = Path::new(r"C:\VoiceletTest\voicelet.exe");
        set_named(&name, exe).unwrap();
        assert!(query_named(&name));
        assert!(query_named_value(&name).unwrap().contains("voicelet.exe"));
        delete_named(&name).unwrap();
        assert!(!query_named(&name));
    }
}
