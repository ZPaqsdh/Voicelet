//! 轻量更新检查：只查 GitHub Releases，一天最多一次；失败静默，不自动安装。

use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering as AO};
use std::time::{SystemTime, UNIX_EPOCH};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Release {
    #[serde(default)]
    pub tag_name: String,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub html_url: String,
    #[serde(default)]
    pub body: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Update {
    pub version: String,
    pub url: String,
    pub notes: String,
    /// 更新包字节数（0 = 清单未提供）
    pub bytes: u64,
    /// 更新包 SHA-256（空 = 清单未提供）
    pub sha256: String,
    pub channel: String,
    pub asset_name: String,
    pub asset_kind: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Update(Update),
    /// 自动检查时命中用户跳过过的版本（手动检查仍返回 Update）
    Skipped(String),
    Current,
    Throttled,
    Failed,
}

/// Release 里的 `manifest.json`（schema v1/v2 都兼容解析）。
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct ManifestAsset {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub bytes: u64,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub signature: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Manifest {
    #[serde(default)]
    pub schema_version: u32,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub channel: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub release_notes: String,
    #[serde(default)]
    pub min_webview2: String,
    #[serde(default)]
    pub assets: Vec<ManifestAsset>,
}

/// 从清单里挑一个可下载的更新资产：优先 update，其次 installer，再次 payload。
fn manifest_asset(m: &Manifest) -> Option<&ManifestAsset> {
    for kind in ["update", "installer", "payload"] {
        if let Some(a) = m
            .assets
            .iter()
            .find(|a| a.kind == kind && !a.url.is_empty())
        {
            return Some(a);
        }
    }
    m.assets.iter().find(|a| !a.url.is_empty())
}

fn manifest_channel_allowed(current_channel: &str, manifest_channel: &str) -> bool {
    if manifest_channel.is_empty() || current_channel != "stable" {
        return true;
    }
    manifest_channel == "stable"
}

fn update_from_manifest(m: &Manifest, current_channel: &str) -> Update {
    let asset = manifest_asset(m);
    let notes = if !m.release_notes.trim().is_empty() {
        m.release_notes.clone()
    } else {
        m.notes.clone()
    };
    Update {
        version: m.version.trim().trim_start_matches('v').to_string(),
        url: asset.map(|a| a.url.clone()).unwrap_or_default(),
        notes,
        bytes: asset.map(|a| a.bytes).unwrap_or(0),
        sha256: asset.map(|a| a.sha256.clone()).unwrap_or_default(),
        channel: if m.channel.is_empty() {
            current_channel.to_string()
        } else {
            m.channel.clone()
        },
        asset_name: asset.map(|a| a.name.clone()).unwrap_or_default(),
        asset_kind: asset.map(|a| a.kind.clone()).unwrap_or_default(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Ver {
    core: (u32, u32, u32),
    pre: Option<(String, u32)>,
}

fn parse_ver(raw: &str) -> Option<Ver> {
    let s = raw.trim().trim_start_matches('v');
    let (core, pre) = match s.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (s, None),
    };
    let mut it = core.split('.');
    let a = it.next()?.parse().ok()?;
    let b = it.next()?.parse().ok()?;
    let c = it.next()?.parse().ok()?;
    if it.next().is_some() {
        return None;
    }
    let pre = pre.and_then(|p| {
        let mut it = p.split('.');
        let kind = it.next()?.to_ascii_lowercase();
        let n = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
        Some((kind, n))
    });
    Some(Ver {
        core: (a, b, c),
        pre,
    })
}

fn cmp_ver(a: &Ver, b: &Ver) -> Ordering {
    match a.core.cmp(&b.core) {
        Ordering::Equal => {}
        o => return o,
    }
    match (&a.pre, &b.pre) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some((ka, na)), Some((kb, nb))) => ka.cmp(kb).then(na.cmp(nb)),
    }
}

fn is_newer(current: &str, remote: &str) -> bool {
    match (parse_ver(current), parse_ver(remote)) {
        (Some(c), Some(r)) => cmp_ver(&r, &c) == Ordering::Greater,
        _ => false,
    }
}

pub fn pick_update(current: &str, channel: &str, releases: &[Release]) -> Option<Update> {
    let mut best: Option<(Ver, &Release)> = None;
    for r in releases {
        if r.tag_name.is_empty() {
            continue;
        }
        if channel == "stable" && r.prerelease {
            continue;
        }
        let Some(v) = parse_ver(&r.tag_name) else {
            continue;
        };
        if !is_newer(current, &r.tag_name) {
            continue;
        }
        if best
            .as_ref()
            .map(|(bv, _)| cmp_ver(&v, bv) == Ordering::Greater)
            .unwrap_or(true)
        {
            best = Some((v, r));
        }
    }
    best.map(|(_, r)| Update {
        version: r.tag_name.trim_start_matches('v').to_string(),
        url: r.html_url.clone(),
        notes: r.body.clone(),
        bytes: 0,
        sha256: String::new(),
        channel: channel.to_string(),
        asset_name: String::new(),
        asset_kind: String::new(),
    })
}

#[derive(Default, Serialize, Deserialize)]
struct State {
    #[serde(default)]
    last_check: u64,
    #[serde(default)]
    skipped: String,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn fetch_text(url: &str, data_root: &Path) -> Option<String> {
    let tmp = data_root.join("update-check.json.tmp");
    let _ = std::fs::create_dir_all(data_root);
    let status = Command::new("curl.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-fsSL",
            "--max-time",
            "6",
            "-A",
            "Voicelet-update-check",
            "-o",
            &tmp.to_string_lossy(),
            url,
        ])
        .status()
        .ok()?;
    if !status.success() {
        let _ = std::fs::remove_file(&tmp);
        return None;
    }
    let text = std::fs::read_to_string(&tmp).ok()?;
    let _ = std::fs::remove_file(&tmp);
    Some(text)
}

fn save_state(state_path: &Path, state: &State) {
    if let Ok(text) = serde_json::to_string(state) {
        let tmp = state_path.with_extension("json.tmp");
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, state_path);
        }
    }
}

/// 记录“跳过此版本”（自动检查不再提示；手动检查仍会显示）。
pub fn skip_version(data_root: &Path, version: &str) {
    let _ = std::fs::create_dir_all(data_root);
    let state_path = data_root.join("update-check.json");
    let mut state = std::fs::read_to_string(&state_path)
        .ok()
        .and_then(|s| serde_json::from_str::<State>(&s).ok())
        .unwrap_or_default();
    state.skipped = version.trim().trim_start_matches('v').to_string();
    save_state(&state_path, &state);
}

fn mark_checked(state_path: &Path, state: &mut State, now: u64) {
    state.last_check = now;
    save_state(state_path, state);
}

fn finish_manifest(
    state_path: &Path,
    state: &mut State,
    manifest: &Manifest,
    current: &str,
    channel: &str,
    ignore_skipped: bool,
    now: u64,
) -> Outcome {
    mark_checked(state_path, state, now);
    if !manifest_channel_allowed(channel, &manifest.channel) {
        return Outcome::Current;
    }
    if !is_newer(current, &manifest.version) {
        return Outcome::Current;
    }
    let u = update_from_manifest(manifest, channel);
    if !ignore_skipped && state.skipped == u.version {
        return Outcome::Skipped(u.version);
    }
    Outcome::Update(u)
}

/// 检查更新（带选项版）：`force` 绕过 24 小时节流（手动检查），`ignore_skipped` 忽略“跳过此版本”。
pub fn check_with(
    data_root: &Path,
    current: &str,
    channel: &str,
    repo: &str,
    url_override: Option<&str>,
    force: bool,
    ignore_skipped: bool,
) -> Outcome {
    let state_path = data_root.join("update-check.json");
    let mut state = std::fs::read_to_string(&state_path)
        .ok()
        .and_then(|s| serde_json::from_str::<State>(&s).ok())
        .unwrap_or_default();
    let now = now_secs();
    let env_force = std::env::var("VOICELET_UPDATE_FORCE").ok().as_deref() == Some("1");
    let force = force || env_force;
    if !force && now.saturating_sub(state.last_check) < 86_400 {
        return Outcome::Throttled;
    }
    let url = url_override
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("https://api.github.com/repos/{repo}/releases?per_page=20"));
    let Some(text) = fetch_text(&url, data_root) else {
        return Outcome::Failed;
    };
    // 1) 直接是 manifest.json（新格式，含资产 url/bytes/sha256）
    if let Ok(manifest) = serde_json::from_str::<Manifest>(&text) {
        if !manifest.version.trim().is_empty() {
            return finish_manifest(
                &state_path,
                &mut state,
                &manifest,
                current,
                channel,
                ignore_skipped,
                now,
            );
        }
    }
    // 2) 仍是 GitHub Releases API 列表（兼容旧配置）
    let Ok(releases) = serde_json::from_str::<Vec<Release>>(&text) else {
        return Outcome::Failed;
    };
    let mut picked = pick_update(current, channel, &releases);
    // 有更新时优先取其 Release 附件里的 manifest.json（拿到可下载资产与校验信息）
    if url_override.is_none() {
        if let Some(u) = &picked {
            if let Some(rel) = releases
                .iter()
                .find(|r| r.tag_name.trim_start_matches('v') == u.version)
            {
                let murl = format!(
                    "https://github.com/{repo}/releases/download/{}/manifest.json",
                    rel.tag_name
                );
                if let Some(mtxt) = fetch_text(&murl, data_root) {
                    if let Ok(manifest) = serde_json::from_str::<Manifest>(&mtxt) {
                        if !manifest.version.trim().is_empty()
                            && manifest_channel_allowed(channel, &manifest.channel)
                            && is_newer(current, &manifest.version)
                        {
                            picked = Some(update_from_manifest(&manifest, channel));
                        }
                    }
                }
            }
        }
    }
    mark_checked(&state_path, &mut state, now);
    match picked {
        Some(u) => {
            if !ignore_skipped && state.skipped == u.version {
                Outcome::Skipped(u.version)
            } else {
                Outcome::Update(u)
            }
        }
        None => Outcome::Current,
    }
}

/// 检查更新。不抛错、不阻塞 UI；结果用于关于页状态提示。
#[allow(dead_code)]
pub fn check(
    data_root: &Path,
    current: &str,
    channel: &str,
    repo: &str,
    url_override: Option<&str>,
) -> Outcome {
    check_with(
        data_root,
        current,
        channel,
        repo,
        url_override,
        false,
        false,
    )
}

static UPDATE_CANCEL: AtomicBool = AtomicBool::new(false);
static UPDATE_DOWNLOADING: AtomicBool = AtomicBool::new(false);

pub fn cancel_download() {
    UPDATE_CANCEL.store(true, AO::SeqCst);
}

pub fn is_downloading() -> bool {
    UPDATE_DOWNLOADING.load(AO::SeqCst)
}

fn sha256_file(path: &Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let mut f = std::fs::File::open(path).map_err(|e| format!("打开更新包失败：{e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f
            .read(&mut buf)
            .map_err(|e| format!("读取更新包失败：{e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

/// 校验下载文件的大小与 SHA-256（空值跳过对应校验）。
pub fn verify_file(path: &Path, bytes: u64, sha256: &str) -> Result<(), String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("找不到更新包：{e}"))?;
    if bytes > 0 && meta.len() != bytes {
        return Err(format!(
            "更新包大小不符（应为 {bytes} 字节，实际 {} 字节）",
            meta.len()
        ));
    }
    if !sha256.trim().is_empty() {
        let got = sha256_file(path)?;
        if !got.eq_ignore_ascii_case(sha256.trim()) {
            return Err("更新包 SHA-256 校验未通过，已拒绝安装".into());
        }
    }
    Ok(())
}

fn safe_name(name: &str, url: &str, version: &str) -> String {
    let raw = if !name.trim().is_empty() {
        name.trim().to_string()
    } else if let Some(last) = url.rsplit('/').next() {
        last.split('?').next().unwrap_or("").to_string()
    } else {
        String::new()
    };
    let cleaned: String = raw
        .chars()
        .filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .collect();
    if cleaned.is_empty() {
        format!("Voicelet-{version}-update.bin")
    } else {
        cleaned
    }
}

/// 应用内下载更新包到数据根 `updates/<版本>/`，带进度回调、取消与校验。
/// 返回最终文件路径；校验失败会删掉文件并返回错误。
pub fn download_update<F: FnMut(u64, u64)>(
    data_root: &Path,
    update: &Update,
    mut progress: F,
) -> Result<std::path::PathBuf, String> {
    if update.url.trim().is_empty() || !update.url.starts_with("http") {
        return Err("更新清单没有提供可下载的地址".into());
    }
    if update.sha256.trim().is_empty() || update.bytes == 0 {
        return Err("更新清单缺少文件大小或 SHA-256，已拒绝下载".into());
    }
    let dir = data_root
        .join("updates")
        .join(update.version.trim().trim_start_matches('v'));
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建更新目录失败：{e}"))?;
    let name = safe_name(&update.asset_name, &update.url, &update.version);
    let final_path = dir.join(&name);
    if final_path.is_file() {
        if verify_file(&final_path, update.bytes, &update.sha256).is_ok() {
            progress(update.bytes, update.bytes);
            return Ok(final_path);
        }
        let _ = std::fs::remove_file(&final_path);
    }
    let part = dir.join(format!("{name}.part"));
    let _ = std::fs::remove_file(&part);
    UPDATE_CANCEL.store(false, AO::SeqCst);
    UPDATE_DOWNLOADING.store(true, AO::SeqCst);
    let child = Command::new("curl.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-fsSL",
            "--connect-timeout",
            "15",
            "--retry",
            "0",
            "-o",
            &part.to_string_lossy(),
            &update.url,
        ])
        .spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) => {
            UPDATE_DOWNLOADING.store(false, AO::SeqCst);
            return Err(format!("无法启动下载：{e}"));
        }
    };
    let mut last_emit = 0u64;
    let result = loop {
        if UPDATE_CANCEL.load(AO::SeqCst) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(&part);
            break Err("CANCELLED".to_string());
        }
        let done = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        if done != last_emit || done >= update.bytes {
            last_emit = done;
            progress(done.min(update.bytes), update.bytes);
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                if status.success() {
                    break Ok(());
                }
                let _ = std::fs::remove_file(&part);
                break Err("下载失败：网络错误或服务器不可用".to_string());
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(80)),
            Err(e) => {
                let _ = std::fs::remove_file(&part);
                break Err(format!("等待下载进程失败：{e}"));
            }
        }
    };
    UPDATE_DOWNLOADING.store(false, AO::SeqCst);
    result?;
    let done = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    progress(done.min(update.bytes), update.bytes);
    if let Err(e) = verify_file(&part, update.bytes, &update.sha256) {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    std::fs::rename(&part, &final_path).map_err(|e| format!("保存更新包失败：{e}"))?;
    Ok(final_path)
}

fn check_installer_path(path: &Path) -> Result<(), String> {
    if !path.is_file() {
        return Err("更新包不存在，请重新下载".into());
    }
    let is_exe = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.eq_ignore_ascii_case("exe"))
        .unwrap_or(false);
    if !is_exe {
        return Err("当前更新包不是可执行的安装程序".into());
    }
    Ok(())
}

/// 校验通过后把更新包交给安装器：先让调用方退出 Voicelet，约 1 秒后再由系统启动下载好的 exe
/// （不自行覆盖正在运行的 Voicelet；这样安装器启动时不会看到 Voicelet 仍在运行而拦下安装）。
pub fn schedule_installer_after_exit(path: &Path) -> Result<(), String> {
    check_installer_path(path)?;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        // 路径走环境变量传给子进程，避免带空格/引号的路径在命令行里转义出错。
        let script =
            "Start-Sleep -Milliseconds 1200; Start-Process -FilePath $env:VOICELET_PENDING_INSTALLER";
        Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                script,
            ])
            .env("VOICELET_PENDING_INSTALLER", path)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("无法准备启动安装程序：{e}"))
    }
    #[cfg(not(windows))]
    {
        Err("仅支持 Windows".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedule_installer_validates_path() {
        let dir =
            std::env::temp_dir().join(format!("voicelet-update-sched-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let missing = dir.join("missing.exe");
        assert!(schedule_installer_after_exit(&missing).is_err());
        let txt = dir.join("not-installer.txt");
        std::fs::write(&txt, b"x").unwrap();
        assert!(schedule_installer_after_exit(&txt).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn release(tag: &str, pre: bool) -> Release {
        Release {
            tag_name: tag.into(),
            prerelease: pre,
            html_url: format!("https://github.com/ZPaqsdh/Voicelet/releases/tag/{tag}"),
            body: "notes".into(),
        }
    }

    #[test]
    fn version_ordering() {
        assert!(is_newer("0.2.0-beta.3", "0.2.0-beta.4"));
        assert!(is_newer("0.2.0-beta.4", "0.2.0"));
        assert!(!is_newer("0.2.0", "0.2.0-beta.4"));
        assert!(!is_newer("0.2.0", "0.2.0"));
        assert!(is_newer("0.1.9", "0.2.0"));
    }

    #[test]
    fn channel_filtering() {
        let releases = vec![release("v0.2.0-beta.4", true), release("v0.2.0", false)];
        assert_eq!(
            pick_update("0.2.0-beta.3", "beta", &releases)
                .map(|u| u.version)
                .as_deref(),
            Some("0.2.0")
        );
        assert_eq!(
            pick_update("0.2.0-beta.3", "stable", &releases)
                .map(|u| u.version)
                .as_deref(),
            Some("0.2.0")
        );
        assert!(pick_update("0.2.0", "stable", &[release("v0.2.0-beta.5", true)]).is_none());
    }

    #[test]
    fn picks_highest_newer() {
        let releases = vec![
            release("v0.2.0-beta.4", true),
            release("v0.2.0-beta.5", true),
            release("v0.2.0", false),
        ];
        let u = pick_update("0.2.0-beta.3", "beta", &releases).unwrap();
        assert_eq!(u.version, "0.2.0");
        assert!(u.url.ends_with("/v0.2.0"));
    }

    #[test]
    fn fetch_fixture_and_throttle() {
        let root = std::env::temp_dir().join(format!("voicelet-update-{}", std::process::id()));
        let data = root.join("data");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&data).unwrap();
        let fixture = root.join("releases.json");
        let json = r#"[{"tag_name":"v0.2.0-beta.5","prerelease":true,"html_url":"https://github.com/ZPaqsdh/Voicelet/releases/tag/v0.2.0-beta.5","body":"fix"}]"#;
        std::fs::write(&fixture, json).unwrap();
        let url = format!("file:///{}", fixture.to_string_lossy().replace('\\', "/"));
        let first = check(
            &data,
            "0.2.0-beta.4",
            "beta",
            "ZPaqsdh/Voicelet",
            Some(&url),
        );
        match &first {
            Outcome::Update(u) => assert_eq!(u.version, "0.2.0-beta.5"),
            other => panic!("expected update, got {other:?}"),
        }
        assert_eq!(
            check(
                &data,
                "0.2.0-beta.4",
                "beta",
                "ZPaqsdh/Voicelet",
                Some(&url)
            ),
            Outcome::Throttled
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn outcome_current_and_failed() {
        let root = std::env::temp_dir().join(format!("voicelet-update-cur-{}", std::process::id()));
        let data = root.join("data");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&data).unwrap();
        let fixture = root.join("releases.json");
        std::fs::write(
            &fixture,
            r#"[{"tag_name":"v0.2.0-beta.3","prerelease":true,"html_url":"https://github.com/ZPaqsdh/Voicelet/releases/tag/v0.2.0-beta.3","body":""}]"#,
        )
        .unwrap();
        let url = format!("file:///{}", fixture.to_string_lossy().replace('\\', "/"));
        let missing = format!(
            "file:///{}",
            root.join("missing.json")
                .to_string_lossy()
                .replace('\\', "/")
        );
        assert_eq!(
            check(
                &data,
                "0.2.0-beta.4",
                "beta",
                "ZPaqsdh/Voicelet",
                Some(&missing)
            ),
            Outcome::Failed
        );
        assert_eq!(
            check(
                &data,
                "0.2.0-beta.4",
                "beta",
                "ZPaqsdh/Voicelet",
                Some(&url)
            ),
            Outcome::Current
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn manifest_v2_fields_and_skip_semantics() {
        let root = std::env::temp_dir().join(format!("voicelet-manifest-{}", std::process::id()));
        let data = root.join("data");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&data).unwrap();
        let fixture = root.join("manifest.json");
        let json = r#"{
            "schema_version": 2,
            "version": "0.3.0",
            "channel": "stable",
            "notes": "安装器说明",
            "release_notes": "这是 0.3.0 的更新说明。\n第二行",
            "assets": [
                {"name":"payload.zip","kind":"payload","url":"https://example.com/p.zip","bytes":10,"sha256":"aa"},
                {"name":"Voicelet-0.3.0-setup.exe","kind":"update","url":"https://example.com/setup.exe","bytes":123,"sha256":"bb"}
            ]
        }"#;
        std::fs::write(&fixture, json).unwrap();
        let url = format!("file:///{}", fixture.to_string_lossy().replace('\\', "/"));
        let outcome = check_with(
            &data,
            "0.2.3",
            "stable",
            "ZPaqsdh/Voicelet",
            Some(&url),
            true,
            true,
        );
        match outcome {
            Outcome::Update(u) => {
                assert_eq!(u.version, "0.3.0");
                assert_eq!(u.notes, "这是 0.3.0 的更新说明。\n第二行");
                assert_eq!(u.url, "https://example.com/setup.exe");
                assert_eq!(u.bytes, 123);
                assert_eq!(u.sha256, "bb");
                assert_eq!(u.asset_name, "Voicelet-0.3.0-setup.exe");
                assert_eq!(u.asset_kind, "update");
            }
            other => panic!("expected manifest update, got {other:?}"),
        }
        // 已是最新版本
        assert_eq!(
            check_with(
                &data,
                "0.3.0",
                "stable",
                "ZPaqsdh/Voicelet",
                Some(&url),
                true,
                true
            ),
            Outcome::Current
        );
        // 跳过版本：自动检查返回 Skipped，手动检查仍返回 Update
        skip_version(&data, "0.3.0");
        assert_eq!(
            check_with(
                &data,
                "0.2.3",
                "stable",
                "ZPaqsdh/Voicelet",
                Some(&url),
                true,
                false
            ),
            Outcome::Skipped("0.3.0".into())
        );
        match check_with(
            &data,
            "0.2.3",
            "stable",
            "ZPaqsdh/Voicelet",
            Some(&url),
            true,
            true,
        ) {
            Outcome::Update(u) => assert_eq!(u.version, "0.3.0"),
            other => panic!("manual check should ignore skipped, got {other:?}"),
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn verify_file_checks_size_and_sha256() {
        let root = std::env::temp_dir().join(format!("voicelet-verify-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let p = root.join("a.bin");
        std::fs::write(&p, b"hello").unwrap();
        let good = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";
        assert!(verify_file(&p, 5, good).is_ok());
        assert!(verify_file(&p, 6, good).unwrap_err().contains("大小不符"));
        assert!(verify_file(&p, 5, "deadbeef")
            .unwrap_err()
            .contains("SHA-256"));
        let _ = std::fs::remove_dir_all(&root);
    }

    fn serve_once(body: Vec<u8>) -> (String, std::thread::JoinHandle<()>) {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&body);
            }
        });
        (format!("http://{addr}/voicelet-update.bin"), handle)
    }

    #[test]
    fn download_update_verifies_and_saves_under_data_root() {
        use sha2::{Digest, Sha256};
        let root = std::env::temp_dir().join(format!("voicelet-dl-{}", std::process::id()));
        let data = root.join("data");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&data).unwrap();
        let payload = b"voicelet-update-demo-payload-0123456789".to_vec();
        let good = format!("{:x}", Sha256::digest(&payload));
        let (url, handle) = serve_once(payload.clone());
        let update = Update {
            version: "0.3.0".into(),
            url,
            notes: "n".into(),
            bytes: payload.len() as u64,
            sha256: good.clone(),
            channel: "stable".into(),
            asset_name: "Voicelet-0.3.0-setup.exe".into(),
            asset_kind: "update".into(),
        };
        let mut seen = 0u64;
        let path = super::download_update(&data, &update, |done, _total| seen = done).unwrap();
        handle.join().unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), payload);
        assert!(seen > 0);
        assert!(path.display().to_string().contains("updates"));
        // 错误 SHA-256 被拒绝且最终文件不落盘
        let (url2, handle2) = serve_once(b"other-bytes".to_vec());
        let bad = Update {
            url: url2,
            bytes: 11,
            sha256: "deadbeef".into(),
            asset_name: "bad.exe".into(),
            ..update.clone()
        };
        let err = super::download_update(&data, &bad, |_, _| {}).unwrap_err();
        handle2.join().unwrap();
        assert!(err.contains("SHA-256"), "err={err}");
        assert!(!data.join("updates").join("0.3.0").join("bad.exe").exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
