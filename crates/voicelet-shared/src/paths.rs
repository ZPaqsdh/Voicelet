//! 三根解析：程序根 / 用户数据根 / 模型根。
//! 安装版以 install.json 标记；便携版以 exe 目录为数据根。

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const INSTALL_JSON: &str = "install.json";

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct InstallInfo {
    pub schema_version: u32,
    pub product: String,
    pub version: String,
    pub channel: String,
    pub scope: String,
    pub install_root: String,
    pub data_root: String,
    pub model_root: String,
    pub installer_kind: String,
    pub payload_sha256: String,
    pub webview2_mode: String,
    pub autostart: bool,
    pub desktop_shortcut: bool,
    pub start_menu_shortcut: bool,
    pub uninstall_key: String,
    pub installed_at: String,
}

#[derive(Clone, Debug)]
pub struct Paths {
    pub program_root: PathBuf,
    pub data_root: PathBuf,
    pub model_root: PathBuf,
    pub installed: bool,
    pub install: Option<InstallInfo>,
}

impl Paths {
    pub fn portable(root: &Path) -> Self {
        Self {
            program_root: root.to_path_buf(),
            data_root: root.to_path_buf(),
            model_root: root.join("models"),
            installed: false,
            install: None,
        }
    }
}

pub fn read_install_info(program_root: &Path) -> Option<InstallInfo> {
    let text = std::fs::read_to_string(program_root.join(INSTALL_JSON)).ok()?;
    let text = text.trim_start_matches('\u{feff}');
    serde_json::from_str(text).ok()
}

/// 解析三根：
/// - `VOICELET_PROGRAM_ROOT` / `VOICELET_DATA_ROOT` 仅测试覆盖；
/// - 程序根有 install.json = 安装版，数据根 `%LOCALAPPDATA%\Voicelet`；
/// - 没有 install.json = 便携版，数据根 = 程序根。
pub fn resolve(exe_root: &Path) -> Result<Paths, String> {
    let env_program = std::env::var("VOICELET_PROGRAM_ROOT")
        .or_else(|_| std::env::var("VOICELET_ROOT"))
        .ok()
        .map(PathBuf::from);
    let program_root = match env_program {
        Some(p) if p.join("runtime").is_dir() && p.join("ui").is_dir() => p,
        Some(p) => {
            return Err(format!(
                "VOICELET_PROGRAM_ROOT 缺少 runtime/ 或 ui/：{}",
                p.display()
            ))
        }
        None => {
            if exe_root.join("runtime").is_dir() && exe_root.join("ui").is_dir() {
                exe_root.to_path_buf()
            } else {
                return Err(format!(
                    "找不到 runtime/ 或 ui/。Voicelet 需要从完整目录启动；当前 exe 目录：{}",
                    exe_root.display()
                ));
            }
        }
    };

    let install = read_install_info(&program_root);
    let installed = install.is_some();
    let data_root = if let Ok(p) = std::env::var("VOICELET_DATA_ROOT") {
        PathBuf::from(p)
    } else if installed {
        let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| {
            program_root
                .parent()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| r"C:\Users\Public".into())
        });
        PathBuf::from(base).join("Voicelet")
    } else {
        program_root.clone()
    };
    let model_root = data_root.join("models");

    Ok(Paths {
        program_root,
        data_root,
        model_root,
        installed,
        install,
    })
}

/// 安装版首次启动：程序根有旧 config/data 时复制到数据根，只复制不删除。
pub fn migrate_from_program_root(paths: &Paths) -> Result<bool, String> {
    if !paths.installed || paths.data_root == paths.program_root {
        return Ok(false);
    }
    let marker = paths.data_root.join(".migrated-from-program-root");
    if marker.exists() {
        return Ok(false);
    }
    let src_cfg = paths.program_root.join("config.json");
    let dst_cfg = paths.data_root.join("config.json");
    if dst_cfg.exists() || !src_cfg.is_file() {
        return Ok(false);
    }
    std::fs::create_dir_all(&paths.data_root).map_err(|e| format!("创建数据根失败：{e}"))?;
    std::fs::copy(&src_cfg, &dst_cfg).map_err(|e| format!("复制 config.json 失败：{e}"))?;
    let src_bak = paths.program_root.join("config.json.bak");
    if src_bak.is_file() {
        let _ = std::fs::copy(&src_bak, paths.data_root.join("config.json.bak"));
    }
    let src_data = paths.program_root.join("data");
    let dst_data = paths.data_root.join("data");
    if src_data.is_dir() {
        let _ = std::fs::create_dir_all(&dst_data);
        let src = src_data.join("history.jsonl");
        if src.is_file() {
            let _ = std::fs::copy(&src, dst_data.join("history.jsonl"));
        }
        let src_logs = src_data.join("logs");
        if src_logs.is_dir() {
            let dst_logs = dst_data.join("logs");
            let _ = std::fs::create_dir_all(&dst_logs);
            if let Ok(rd) = std::fs::read_dir(&src_logs) {
                for e in rd.flatten() {
                    if e.path().is_file() {
                        let _ = std::fs::copy(e.path(), dst_logs.join(e.file_name()));
                    }
                }
            }
        }
    }
    let _ = std::fs::write(&marker, "copied");
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("voicelet-paths-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn portable_uses_exe_root_for_all_roots() {
        let root = temp_root("portable");
        std::fs::create_dir_all(root.join("runtime")).unwrap();
        std::fs::create_dir_all(root.join("ui")).unwrap();
        let p = resolve(&root).unwrap();
        assert!(!p.installed);
        assert_eq!(p.program_root, root);
        assert_eq!(p.data_root, root);
        assert_eq!(p.model_root, root.join("models"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn install_json_switches_to_user_data_root() {
        let root = temp_root("installed");
        std::fs::create_dir_all(root.join("runtime")).unwrap();
        std::fs::create_dir_all(root.join("ui")).unwrap();
        std::fs::write(
            root.join(INSTALL_JSON),
            r#"{"product":"Voicelet","version":"0.2.0"}"#,
        )
        .unwrap();
        let p = resolve(&root).unwrap();
        assert!(p.installed);
        assert_eq!(p.program_root, root);
        assert_eq!(
            p.data_root,
            PathBuf::from(std::env::var("LOCALAPPDATA").unwrap()).join("Voicelet")
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn install_json_with_bom_is_still_detected() {
        let root = temp_root("installed-bom");
        std::fs::create_dir_all(root.join("runtime")).unwrap();
        std::fs::create_dir_all(root.join("ui")).unwrap();
        let mut body = String::from_utf8(vec![0xEF, 0xBB, 0xBF]).unwrap();
        body.push_str("{\"product\":\"Voicelet\",\"version\":\"0.2.0\"}");
        std::fs::write(root.join(INSTALL_JSON), body).unwrap();
        let p = resolve(&root).unwrap();
        assert!(p.installed);
        assert_eq!(p.install.as_ref().unwrap().version, "0.2.0");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn migration_copies_config_and_history_once() {
        let program = temp_root("migrate-program");
        let data = temp_root("migrate-data");
        std::fs::create_dir_all(program.join("runtime")).unwrap();
        std::fs::create_dir_all(program.join("ui")).unwrap();
        std::fs::create_dir_all(program.join("data")).unwrap();
        std::fs::write(program.join("config.json"), "{}").unwrap();
        std::fs::write(program.join("data/history.jsonl"), "x\n").unwrap();
        std::fs::write(program.join("data/last.wav"), b"wav").unwrap();
        std::fs::write(program.join(INSTALL_JSON), "{}").unwrap();
        let paths = Paths {
            program_root: program.clone(),
            data_root: data.clone(),
            model_root: data.join("models"),
            installed: true,
            install: None,
        };
        assert!(migrate_from_program_root(&paths).unwrap());
        assert!(data.join("config.json").is_file());
        assert!(data.join("data/history.jsonl").is_file());
        assert!(!data.join("data/last.wav").exists());
        assert!(!migrate_from_program_root(&paths).unwrap());
        let _ = std::fs::remove_dir_all(&program);
        let _ = std::fs::remove_dir_all(&data);
    }
}
