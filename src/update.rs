//! 轻量更新检查：只查 GitHub Releases，一天最多一次；失败静默，不自动安装。

use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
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
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Update(Update),
    Current,
    Throttled,
    Failed,
}

impl Outcome {
    pub fn as_str(&self) -> &'static str {
        match self {
            Outcome::Update(_) => "update",
            Outcome::Current => "current",
            Outcome::Throttled => "throttled",
            Outcome::Failed => "failed",
        }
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

fn fetch(url: &str, data_root: &Path) -> Option<Vec<Release>> {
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
    serde_json::from_str::<Vec<Release>>(&text).ok()
}

/// 检查更新。不抛错、不阻塞 UI；结果用于关于页状态提示。
pub fn check(
    data_root: &Path,
    current: &str,
    channel: &str,
    repo: &str,
    url_override: Option<&str>,
) -> Outcome {
    let state_path = data_root.join("update-check.json");
    let mut state = std::fs::read_to_string(&state_path)
        .ok()
        .and_then(|s| serde_json::from_str::<State>(&s).ok())
        .unwrap_or_default();
    let now = now_secs();
    let force = std::env::var("VOICELET_UPDATE_FORCE").ok().as_deref() == Some("1");
    if !force && now.saturating_sub(state.last_check) < 86_400 {
        return Outcome::Throttled;
    }
    let url = url_override
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("https://api.github.com/repos/{repo}/releases?per_page=20"));
    let Some(releases) = fetch(&url, data_root) else {
        return Outcome::Failed;
    };
    state.last_check = now;
    if let Ok(text) = serde_json::to_string(&state) {
        let tmp = data_root.join("update-check.json.tmp");
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, &state_path);
        }
    }
    pick_update(current, channel, &releases)
        .map(Outcome::Update)
        .unwrap_or(Outcome::Current)
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
