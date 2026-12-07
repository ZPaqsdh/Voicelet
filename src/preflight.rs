//! 原生环境预检：在创建任何 WebView 之前确认“这台机器能不能把界面跑起来”。
//! 结果同时供 `--preflight-json`、首启欢迎页和安装器/启动器使用。
use serde::Serialize;
use std::path::{Path, PathBuf};
use voicelet_shared::paths::{self, Paths};

#[derive(Serialize, Clone)]
pub struct Check {
    pub id: &'static str,
    pub label: &'static str,
    /// pass / warn / fail
    pub state: &'static str,
    pub detail: String,
}

#[derive(Serialize, Clone)]
pub struct Report {
    pub ok: bool,
    pub root: String,
    pub data_root: String,
    pub model_root: String,
    pub installed: bool,
    pub exe_root: String,
    pub os: String,
    pub webview2: Option<String>,
    pub free_gb: f64,
    pub devices: Vec<String>,
    pub sayall: bool,
    pub vocotype: bool,
    pub checks: Vec<Check>,
}

pub fn resolve_paths(exe_root: &Path) -> anyhow::Result<Paths> {
    paths::resolve(exe_root).map_err(|e| anyhow::anyhow!(e))
}

#[allow(dead_code)]
pub fn resolve_root(exe_root: &Path) -> anyhow::Result<PathBuf> {
    resolve_paths(exe_root).map(|p| p.program_root)
}

pub fn run(paths: &Paths, exe_root: &Path) -> Report {
    let root = &paths.program_root;
    let data_root = &paths.data_root;
    let mut checks = Vec::new();
    let os = os_version();
    let webview2 = webview2_version();
    let free_gb = disk_free_gb(data_root);
    let devices = crate::audio::list_input_devices();
    let sayall = process_running(&["sayall.exe", "sayall"]);
    let vocotype = process_running(&["vocotype.exe", "vocotype"]);

    // 1. 程序根
    let root_ok = root.join("runtime").is_dir() && root.join("ui").is_dir();
    checks.push(Check {
        id: "root",
        label: "程序目录",
        state: if root_ok { "pass" } else { "fail" },
        detail: if root_ok {
            root.display().to_string()
        } else {
            format!("{} 缺少 runtime/ 或 ui/", root.display())
        },
    });

    // 2. 运行时文件
    let runtime_files = ["sherpa-onnx-offline.exe", "onnxruntime.dll"]
        .iter()
        .all(|f| root.join("runtime").join(f).is_file());
    let loader = root.join("WebView2Loader.dll").is_file()
        || root.join("runtime").join("WebView2Loader.dll").is_file();
    let ui_ok = root.join("ui").join("index.html").is_file();
    checks.push(Check {
        id: "runtime",
        label: "识别运行时",
        state: if runtime_files && loader && ui_ok {
            "pass"
        } else {
            "fail"
        },
        detail: format!("runtime={} loader={} ui={}", runtime_files, loader, ui_ok),
    });

    // 3. WebView2
    checks.push(webview2_check(webview2.clone()));

    // 4. Windows 版本（RtlGetVersion 不受 manifest 影响）
    let (os_ok, os_state) = match os_version_build(&os) {
        Some(build) if build >= 17134 => (true, "pass"),
        Some(_) => (false, "fail"),
        None => (true, "warn"),
    };
    checks.push(Check {
        id: "windows",
        label: "Windows 版本",
        state: os_state,
        detail: if os_ok {
            os.clone()
        } else {
            format!("{os}；需要 Windows 10 1803+ / Windows 11 x64")
        },
    });

    // 5. 目录可写（只测 data 根；失败不猜权限原因）
    let writable = if root_ok {
        dir_writable(data_root)
    } else {
        false
    };
    checks.push(Check {
        id: "writable",
        label: "数据目录可写",
        state: if writable { "pass" } else { "fail" },
        detail: if writable {
            data_root.join("data").display().to_string()
        } else {
            format!("{} 不可写", data_root.join("data").display())
        },
    });

    // 6. 磁盘余量（软阈值；模型下载前还要再查一次）
    checks.push(Check {
        id: "disk",
        label: "磁盘空间",
        state: if free_gb < 1.0 {
            "fail"
        } else if free_gb < 3.0 {
            "warn"
        } else {
            "pass"
        },
        detail: format!("{free_gb:.1} GB 可用"),
    });

    // 7. 音频（只显示，不阻断启动；首启麦克风页会再做真实检测）
    let cable = devices
        .iter()
        .any(|d| d.to_lowercase().contains("cable output"));
    checks.push(Check {
        id: "audio",
        label: "输入设备",
        state: if devices.is_empty() { "warn" } else { "pass" },
        detail: format!(
            "{} 个设备{}",
            devices.len(),
            if cable {
                " · 已发现 CABLE Output"
            } else {
                ""
            }
        ),
    });

    checks.push(Check {
        id: "sayall",
        label: "SayAll 链路",
        state: if sayall { "pass" } else { "warn" },
        detail: if sayall {
            "SayAll 正在运行".into()
        } else {
            "未检测到 SayAll；可改用系统麦克风".into()
        },
    });

    checks.push(Check {
        id: "vocotype",
        label: "热键冲突提示",
        state: if vocotype { "warn" } else { "pass" },
        detail: if vocotype {
            "VocoType 正在运行；右 Alt 可能同时触发".into()
        } else {
            "未检测到 VocoType".into()
        },
    });

    let ok = checks.iter().all(|c| c.state != "fail");
    Report {
        ok,
        root: root.display().to_string(),
        data_root: data_root.display().to_string(),
        model_root: paths.model_root.display().to_string(),
        installed: paths.installed,
        exe_root: exe_root.display().to_string(),
        os,
        webview2,
        free_gb,
        devices,
        sayall,
        vocotype,
        checks,
    }
}

pub fn show_fatal(report: &Report) {
    let mut msg = String::from("Voicelet 缺少运行条件，无法启动：\n\n");
    for c in &report.checks {
        if c.state == "fail" {
            msg.push_str(&format!("· {}：{}\n", c.label, c.detail));
        }
    }
    msg.push_str("\n修复后重新启动 Voicelet。");
    message_box(&msg, "Voicelet 无法启动");
}

fn message_box(text: &str, title: &str) {
    use windows::core::PCWSTR;
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    let t = wide(text);
    let c = wide(title);
    unsafe {
        let _ = MessageBoxW(
            None,
            PCWSTR(t.as_ptr()),
            PCWSTR(c.as_ptr()),
            MB_OK | MB_ICONERROR,
        );
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn dir_writable(root: &Path) -> bool {
    let dir = root.join("data");
    if std::fs::create_dir_all(&dir).is_err() {
        return false;
    }
    let probe = dir.join(".voicelet-write-test");
    let ok = std::fs::write(&probe, b"ok").is_ok();
    let _ = std::fs::remove_file(probe);
    ok
}

fn disk_free_gb(root: &Path) -> f64 {
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let s = root.display().to_string();
    let volume = if s.len() >= 3 && s.as_bytes()[1] == b':' {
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

fn os_version() -> String {
    let build = os_version_build_raw();
    match build {
        Some((major, minor, b)) => format!("Windows {major}.{minor}.{b}"),
        None => "Windows（版本未知）".into(),
    }
}

fn os_version_build(s: &str) -> Option<u32> {
    s.rsplit('.').next().and_then(|x| x.parse().ok())
}

fn os_version_build_raw() -> Option<(u32, u32, u32)> {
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
    unsafe {
        let lib = libloading::Library::new("ntdll.dll").ok()?;
        let f: libloading::Symbol<RtlGetVersion> = lib.get(b"RtlGetVersion\0").ok()?;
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
    }
}

fn webview2_check(webview2: Option<String>) -> Check {
    Check {
        id: "webview2",
        label: "WebView2 运行时",
        state: if webview2.is_some() { "pass" } else { "fail" },
        detail: webview2
            .unwrap_or_else(|| "未安装；Voicelet 需要 Microsoft WebView2 Runtime".into()),
    }
}

fn webview2_version() -> Option<String> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegGetValueW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RRF_SUBKEY_WOW6432KEY,
        RRF_SUBKEY_WOW6464KEY,
    };
    const KEY: &str =
        r"Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    let key = wide(KEY);
    let val = wide("pv");
    for hkey in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        for flag in [RRF_SUBKEY_WOW6432KEY, RRF_SUBKEY_WOW6464KEY] {
            let mut buf = [0u16; 512];
            let mut size = (buf.len() * 2) as u32;
            unsafe {
                let r = RegGetValueW(
                    hkey,
                    PCWSTR(key.as_ptr()),
                    PCWSTR(val.as_ptr()),
                    RRF_RT_REG_SZ | flag,
                    None,
                    Some(buf.as_mut_ptr() as *mut _),
                    Some(&mut size),
                );
                if r.is_ok() {
                    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
                    let s = String::from_utf16_lossy(&buf[..len]).trim().to_string();
                    if !s.is_empty() {
                        return Some(s);
                    }
                }
            }
        }
    }
    None
}

fn process_running(names: &[&str]) -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    let mut found = false;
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
                    let name = String::from_utf16_lossy(&e.szExeFile[..len]).to_ascii_lowercase();
                    if names.iter().any(|n| name == *n) {
                        found = true;
                        break;
                    }
                    if Process32NextW(snap, &mut e).is_err() {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snap);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn webview2_missing_is_fail() {
        let c = webview2_check(None);
        assert_eq!(c.state, "fail");
        assert!(c.detail.contains("未安装"), "{}", c.detail);
    }

    #[test]
    fn webview2_present_is_pass() {
        let c = webview2_check(Some("1.2.3".into()));
        assert_eq!(c.state, "pass");
        assert_eq!(c.detail, "1.2.3");
    }
}
