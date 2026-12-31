use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HotkeyCfg {
    #[serde(default)]
    pub mods: Vec<String>,
    #[serde(default = "d_code")]
    pub code: String,
    #[serde(default = "d_label")]
    pub label: String,
    #[serde(default = "d_true", alias = "modifierOnly")]
    pub modifier_only: bool,
}
fn d_code() -> String {
    "AltRight".into()
}
fn d_label() -> String {
    "右Alt".into()
}
fn d_true() -> bool {
    true
}
impl Default for HotkeyCfg {
    fn default() -> Self {
        Self {
            mods: vec![],
            code: d_code(),
            label: d_label(),
            modifier_only: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub hotkey: HotkeyCfg,
    pub mode: String,
    pub dev: String,
    /// SayAll 模式：配合 SayAll 的右 Alt 热键起停，常驻预录 CABLE Output 最近 0.5 秒（默认关闭）
    #[serde(default, alias = "wireless_mode")]
    pub sayall_mode: bool,
    pub engine: String,
    pub compute: String,
    pub out: String,
    pub speed: String,
    pub fallback: bool,
    /// 英文句首/专名/缩写大小写（默认开启）
    #[serde(default = "d_true")]
    pub en_cap: bool,
    /// 自动标点：按停顿补逗号、句末标点；不自动换行（默认开启）
    #[serde(default = "d_true")]
    pub auto_punc: bool,
    /// 汉语数字转阿拉伯；单位词保留（默认开启）
    #[serde(default = "d_true")]
    pub arabic_num: bool,
    pub fuzzy: bool,
    pub learn: bool,
    pub llm: bool,
    pub mdir: String,
    pub theme: String,
    /// 桌面悬浮状态球开关
    pub orb: bool,
    /// 桌面语音条开关（默认开启；与文字预览框互斥）
    #[serde(default = "d_true")]
    pub desktop_bar: bool,
    /// 桌面文字预览框开关（默认关闭；仅剪贴板输出）
    #[serde(default)]
    pub desktop_preview: bool,
    /// 预览框位置：bottom（任务栏上方）/ caret（跟随光标，不可用时回退 bottom）
    #[serde(default = "d_preview_pos")]
    pub preview_pos: String,
    /// 发送动画：collapse / float / delayed（最终默认上浮模糊淡出；纸飞机已移除）
    #[serde(default = "d_preview_anim")]
    pub preview_anim: String,
    /// 减小动效：关闭常驻动画与过渡，降低 WebView2 空闲渲染（默认关闭）
    #[serde(default)]
    pub reduce_motion: bool,
    /// 模型预启动：启动后在后台预先加载识别模型；关闭后首次说话时才加载（默认开启）
    #[serde(default = "d_true")]
    pub preload_models: bool,
    /// 自动检查更新：启动后台检查，每天最多一次；关闭后只保留手动检查（默认开启）
    #[serde(default = "d_true")]
    pub auto_update: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            hotkey: HotkeyCfg::default(),
            mode: "hold".into(),
            dev: "cable".into(),
            sayall_mode: false,
            engine: "sensevoice".into(),
            compute: "auto".into(),
            out: "type".into(),
            speed: "normal".into(),
            fallback: true,
            en_cap: true,
            auto_punc: true,
            arabic_num: true,
            fuzzy: true,
            learn: true,
            llm: false,
            mdir: String::new(),
            theme: "light".into(),
            orb: false,
            desktop_bar: true,
            desktop_preview: false,
            preview_pos: "bottom".into(),
            preview_anim: "float".into(),
            reduce_motion: false,
            preload_models: true,
            auto_update: true,
        }
    }
}

fn d_preview_pos() -> String {
    "bottom".into()
}
fn d_preview_anim() -> String {
    "float".into()
}

/// 桌面浮层模式：语音条 / 文字预览框 / 都不显示。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DesktopMode {
    None,
    Bar,
    Preview,
}

impl Settings {
    /// preview 优先；两者同时为 true 时按预览处理（normalize 会落盘纠正）。
    pub fn desktop_mode(&self) -> DesktopMode {
        if self.desktop_preview {
            DesktopMode::Preview
        } else if self.desktop_bar {
            DesktopMode::Bar
        } else {
            DesktopMode::None
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Hotword {
    #[serde(default)]
    pub word: String,
    #[serde(default)]
    pub wrong: String,
    #[serde(default)]
    pub py: String,
    #[serde(default = "d_src")]
    pub src: String,
    /// 仅大小写差异的专名/缩写：匹配时不区分大小写
    #[serde(default)]
    pub ci: bool,
    /// 是否参与拼音模糊匹配；基础包默认关闭，只做 wrong 精确替换
    #[serde(default = "d_true")]
    pub fuzzy: bool,
}
fn d_src() -> String {
    "手动".into()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HistEntry {
    #[serde(default)]
    pub ts: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub dur: f64,
    #[serde(default)]
    pub engine: String,
    #[serde(default)]
    pub device: String,
    #[serde(default)]
    pub ms: u64,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub fix: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Candidate {
    #[serde(default)]
    pub wrong: String,
    #[serde(default)]
    pub right: String,
    #[serde(default = "d_one")]
    pub count: u32,
}
fn d_one() -> u32 {
    1
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct PackMeta {
    pub id: String,
    pub name: String,
    pub version: String,
    pub license: String,
    pub description: String,
    /// builtin | download | user
    pub source: String,
    pub enabled: bool,
    /// 单段文件名；禁止绝对路径和 ..
    pub file: String,
    pub count: usize,
    /// v1 只允许 replace；suggest 预留
    pub mode: String,
    /// 累计命中次数（仅本地统计，用于词库页显示是否真的用上）
    pub hits: u64,
}
impl Default for PackMeta {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            version: "1".into(),
            license: String::new(),
            description: String::new(),
            source: "user".into(),
            enabled: true,
            file: String::new(),
            count: 0,
            mode: "replace".into(),
            hits: 0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
#[derive(Default)]
pub struct Config {
    pub onboarded: bool,
    pub settings: Settings,
    pub hotwords: Vec<Hotword>,
    pub packs: Vec<PackMeta>,
    pub history: Vec<HistEntry>,
    pub candidates: Vec<Candidate>,
    pub downloaded: Downloaded,
    #[serde(default)]
    pub logs: Vec<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Downloaded {
    pub sensevoice: bool,
    pub qwen: bool,
    pub firered: bool,
    #[serde(default)]
    pub preview: bool,
}
impl Default for Downloaded {
    fn default() -> Self {
        Self {
            sensevoice: true,
            qwen: false,
            firered: false,
            preview: false,
        }
    }
}

impl Downloaded {
    /// 返回是否发生变化，便于只在状态不同步时落盘。
    pub fn set(&mut self, engine: &str, value: bool) -> bool {
        let slot = match engine {
            "sensevoice" => &mut self.sensevoice,
            "qwen" => &mut self.qwen,
            "firered" => &mut self.firered,
            "preview" => &mut self.preview,
            _ => return false,
        };
        if *slot == value {
            false
        } else {
            *slot = value;
            true
        }
    }
}

fn valid_pack_file(file: &str) -> bool {
    let f = file.trim();
    !f.is_empty()
        && !f.starts_with('/')
        && !f.starts_with('\\')
        && !f.contains('/')
        && !f.contains('\\')
        && !f.contains("..")
        && !f.chars().any(|c| c.is_control())
}

impl Config {
    /// 内置基础包永远存在；仅补缺失项，保留用户对 enabled 的选择。
    pub fn ensure_builtin_packs(&mut self) -> bool {
        const BUILTIN: &[(&str, &str, &str)] = &[
            ("base-chat", "基础聊天", "base-chat.vpack"),
            ("base-office", "办公常用", "base-office.vpack"),
        ];
        let mut changed = false;
        for (id, name, file) in BUILTIN {
            if let Some(p) = self.packs.iter_mut().find(|p| p.id == *id) {
                if p.source != "builtin" {
                    p.source = "builtin".into();
                    changed = true;
                }
                if p.file.is_empty() {
                    p.file = file.to_string();
                    changed = true;
                }
                if p.name.is_empty() {
                    p.name = name.to_string();
                    changed = true;
                }
                continue;
            }
            self.packs.push(PackMeta {
                id: id.to_string(),
                name: name.to_string(),
                version: "1".into(),
                license: "CC0-1.0".into(),
                description: "内置基础词包".into(),
                source: "builtin".into(),
                enabled: true,
                file: file.to_string(),
                count: 0,
                mode: "replace".into(),
                hits: 0,
            });
            changed = true;
        }
        changed
    }

    /// 学习候选自动进“我的热词”，不再等用户逐条点“采纳”。
    /// 前端“历史修正”点保存时已算好候选；后端保存配置时直接收下：
    /// - `settings.learn` 关闭时不学习，候选原样保留；
    /// - 仅大小写差异的英文按不区分大小写去重并标 `ci`；
    /// - 自动学习词默认参与拼音模糊；来源统一记“自动学习”。
    ///
    /// 返回本次新增的 `(错写, 正确)`，供日志/提示使用。
    pub fn auto_adopt_candidates(&mut self) -> Vec<(String, String)> {
        if !self.settings.learn || self.candidates.is_empty() {
            return vec![];
        }
        let pending = std::mem::take(&mut self.candidates);
        let mut added = Vec::new();
        for c in pending {
            let wrong = c.wrong.trim().to_string();
            let right = c.right.trim().to_string();
            if wrong.is_empty() || right.is_empty() || wrong == right {
                continue;
            }
            let ci = (wrong.chars().any(|ch| ch.is_ascii_alphabetic())
                || right.chars().any(|ch| ch.is_ascii_alphabetic()))
                && wrong.eq_ignore_ascii_case(&right)
                && wrong != right;
            let exists = self.hotwords.iter().any(|h| {
                (h.word == right && h.wrong == wrong)
                    || (ci
                        && h.word.eq_ignore_ascii_case(&right)
                        && h.wrong.eq_ignore_ascii_case(&wrong))
            });
            if exists {
                continue;
            }
            self.hotwords.push(Hotword {
                word: right.clone(),
                wrong: wrong.clone(),
                py: String::new(),
                src: "自动学习".into(),
                ci,
                fuzzy: true,
            });
            added.push((wrong, right));
        }
        added
    }
}

/// 配置加载报告：用于把“主文件损坏、从备份恢复”之类的情况写进日志。
#[derive(Clone, Debug, Default)]
pub struct LoadReport {
    pub recovered_from_backup: bool,
    pub primary_error: Option<String>,
    /// normalize 是否纠正过内容（含桌面浮层互斥/预览强制剪贴板）。
    pub normalized: bool,
}

impl Config {
    /// 只取配置，不关心恢复来源；CLI 自测等可继续用这个入口。
    pub fn load(root: &Path) -> Self {
        Self::load_with_report(root).0
    }

    /// 主配置损坏时回退到 config.json.bak；两边都坏才用默认值。
    pub fn load_with_report(root: &Path) -> (Self, LoadReport) {
        let primary = root.join("config.json");
        let backup = root.join("config.json.bak");
        let mut report = LoadReport::default();
        for (path, is_backup) in [(&primary, false), (&backup, true)] {
            let Ok(text) = std::fs::read_to_string(path) else {
                continue;
            };
            match serde_json::from_str::<Config>(&text) {
                Ok(mut c) => {
                    report.normalized = c.normalize();
                    if is_backup {
                        report.recovered_from_backup = true;
                        // 备份可用时把主配置补回来，避免下次继续走回退路径。
                        let _ = std::fs::copy(path, &primary);
                    }
                    return (c, report);
                }
                Err(e) => {
                    if !is_backup {
                        report.primary_error = Some(e.to_string());
                    }
                }
            }
        }
        (Self::default(), report)
    }

    /// 丢弃空/坏条目并按 {word,wrong} 去重，避免一条坏数据拖垮整份配置。
    /// 返回是否发生了任何纠正（桌面浮层互斥也在这里收口）。
    pub fn normalize(&mut self) -> bool {
        let mut changed = false;
        if hotkey_block_reason(&self.settings.hotkey).is_some() {
            self.settings.hotkey = HotkeyCfg::default();
            changed = true;
        }
        // 旧的 mode=auto 是临时 UI 选项；自动监听现在只属于 SayAll 模式。
        // 老配置迁回 hold，并确保 sayall_mode 打开，界面上不再出现第三个触发模式。
        if self.settings.mode == "auto" {
            self.settings.mode = "hold".into();
            if !self.settings.sayall_mode {
                self.settings.sayall_mode = true;
            }
            changed = true;
        }
        let before_hot = self.hotwords.len();
        self.hotwords.retain(|h| !h.word.trim().is_empty());
        let mut seen = std::collections::HashSet::<(String, String)>::new();
        self.hotwords
            .retain(|h| seen.insert((h.word.clone(), h.wrong.clone())));
        let before_cand = self.candidates.len();
        self.candidates
            .retain(|c| !c.wrong.trim().is_empty() && !c.right.trim().is_empty());
        let before_hist = self.history.len();
        self.history.retain(|h| !h.text.trim().is_empty());
        let before_packs = self.packs.len();
        let mut seen_pack = std::collections::HashSet::new();
        self.packs.retain(|p| {
            let id = p.id.trim();
            if id.is_empty()
                || p.name.trim().is_empty()
                || !valid_pack_file(&p.file)
                || (!p.mode.is_empty() && p.mode != "replace")
            {
                return false;
            }
            seen_pack.insert(id.to_string())
        });
        for p in &mut self.packs {
            if p.mode.is_empty() {
                p.mode = "replace".into();
            }
            if p.source.is_empty() {
                p.source = "user".into();
            }
        }
        changed |= self.ensure_builtin_packs();
        changed = changed
            || before_hot != self.hotwords.len()
            || before_cand != self.candidates.len()
            || before_hist != self.history.len()
            || before_packs != self.packs.len();

        // 桌面浮层互斥：preview 优先，且预览只允许剪贴板输出。
        if self.settings.desktop_preview {
            if self.settings.desktop_bar {
                self.settings.desktop_bar = false;
                changed = true;
            }
            if self.settings.out != "clip" {
                self.settings.out = "clip".into();
                changed = true;
            }
        }
        if !matches!(self.settings.preview_pos.as_str(), "bottom" | "caret") {
            self.settings.preview_pos = "bottom".into();
            changed = true;
        }
        if !matches!(
            self.settings.preview_anim.as_str(),
            "collapse" | "float" | "delayed" | "keep"
        ) {
            self.settings.preview_anim = "float".into();
            changed = true;
        }
        changed
    }

    /// 原子写：先写 tmp + fsync，备份旧文件，再 rename 覆盖。
    /// 这样即使进程被杀，也不会留下被截断的 config.json。
    pub fn save(&self, root: &Path) -> anyhow::Result<()> {
        let mut normalized = self.clone();
        let _ = normalized.normalize();
        let json = serde_json::to_string_pretty(&normalized)?;
        let p = root.join("config.json");
        let bak = root.join("config.json.bak");
        let tmp = root.join("config.json.tmp");
        {
            use std::io::Write;
            let mut f = std::fs::File::create(&tmp)?;
            f.write_all(json.as_bytes())?;
            f.sync_all()?;
        }
        if p.exists() {
            // 备份失败不应该阻断主保存；备份只是额外保险。
            let _ = std::fs::copy(&p, &bak);
        }
        if let Err(e) = std::fs::rename(&tmp, &p) {
            let _ = std::fs::remove_file(&tmp);
            return Err(e.into());
        }
        Ok(())
    }

    pub fn model_dir(&self, root: &Path) -> PathBuf {
        if self.settings.mdir.is_empty() {
            root.join("models")
        } else {
            PathBuf::from(&self.settings.mdir)
        }
    }
}

fn hotkey_mod_family(s: &str) -> Option<&'static str> {
    match s {
        "Ctrl" | "ControlLeft" | "ControlRight" | "右Ctrl" => Some("ctrl"),
        "Shift" | "ShiftLeft" | "ShiftRight" | "右Shift" => Some("shift"),
        "Alt" | "AltLeft" | "AltRight" | "左Alt" | "右Alt" => Some("alt"),
        "Win" | "MetaLeft" | "MetaRight" => Some("win"),
        _ => None,
    }
}

/// 系统/输入法保留组合与非法热键的统一拒绝表；前端 `validateHotkey` 与这里保持同表。
pub fn hotkey_block_reason(hk: &HotkeyCfg) -> Option<&'static str> {
    let code = hk.code.as_str();
    if code.is_empty() && hk.mods.is_empty() {
        return Some("需要按下一个键或组合键");
    }
    let has = |wanted: &str| hk.mods.iter().any(|m| hotkey_mod_family(m) == Some(wanted));
    if has("win") || code.starts_with("Meta") {
        return Some("Win 组合键被系统占用，换一个");
    }
    if code == "Escape" {
        return Some("Esc 会用于关闭窗口，不能做说话键");
    }
    if code == "Tab" && (has("alt") || has("ctrl")) {
        return Some("Alt/Ctrl+Tab 是系统切窗键，换一个");
    }
    if code == "F4" && has("alt") {
        return Some("Alt+F4 会关闭窗口，换一个");
    }
    if code == "F10" && has("shift") {
        return Some("Shift+F10 是系统菜单键，换一个");
    }
    if code == "Space" && has("alt") {
        return Some("Alt+Space 是系统菜单键，换一个");
    }
    if code == "Space" && has("ctrl") {
        return Some("Ctrl+Space 是输入法切换键，换一个");
    }
    if code == "Space" && has("shift") {
        return Some("Shift+Space 是输入法全角切换键，换一个");
    }
    if code == "Delete" && has("ctrl") && has("alt") {
        return Some("Ctrl+Alt+Delete 被系统占用，换一个");
    }
    if hk.modifier_only || hotkey_mod_family(code).is_some() {
        let mut families = std::collections::BTreeSet::new();
        for m in &hk.mods {
            if let Some(f) = hotkey_mod_family(m) {
                families.insert(f);
            }
        }
        if let Some(f) = hotkey_mod_family(code) {
            families.insert(f);
        }
        if families.len() > 1 {
            return Some("Alt+Shift / Ctrl+Shift 是输入法切换键，换一个");
        }
    }
    None
}

/// 把前端热键 {mods,code} 转成 global-hotkey 可解析字符串，如 "Ctrl+Shift+KeyV" / "AltRight"
pub fn hotkey_string(hk: &HotkeyCfg) -> String {
    // 纯修饰键热键（如右Alt）：直接用该键 code，避免 "Alt+AltRight" 双修饰
    if hk.modifier_only || hk.mods.is_empty() {
        return hk.code.clone();
    }
    let mut parts: Vec<String> = Vec::new();
    for m in &hk.mods {
        let t = match m.as_str() {
            "Ctrl" | "ControlLeft" => "Ctrl",
            "右Ctrl" | "ControlRight" => "Ctrl",
            "Shift" | "ShiftLeft" => "Shift",
            "右Shift" | "ShiftRight" => "Shift",
            "Alt" | "AltLeft" | "左Alt" => "Alt",
            "右Alt" | "AltRight" => "Alt",
            "Win" | "MetaLeft" | "MetaRight" => "Super",
            other => other,
        };
        parts.push(t.into());
    }
    parts.push(hk.code.clone());
    parts.join("+")
}

/// 修饰键位（与 settings.hotkey.mods 对应）
pub const MOD_CTRL: u32 = 1;
pub const MOD_SHIFT: u32 = 2;
pub const MOD_ALT: u32 = 4;
pub const MOD_WIN: u32 = 8;

/// 前端 KeyboardEvent.code -> Win32 虚拟键码
pub fn code_to_vk(code: &str) -> u16 {
    match code {
        "AltRight" => 0xA5,
        "AltLeft" | "Alt" => 0xA4,
        "ControlRight" => 0xA3,
        "ControlLeft" | "Ctrl" => 0xA2,
        "ShiftRight" => 0xA1,
        "ShiftLeft" | "Shift" => 0xA0,
        "MetaRight" | "Win" => 0x5C,
        "MetaLeft" => 0x5B,
        "Delete" => 0x2E,
        "Backspace" => 0x08,
        "Space" => 0x20,
        "Tab" => 0x09,
        "Enter" => 0x0D,
        "Escape" => 0x1B,
        "ArrowUp" => 0x26,
        "ArrowDown" => 0x28,
        "ArrowLeft" => 0x25,
        "ArrowRight" => 0x27,
        "Insert" => 0x2D,
        "Home" => 0x24,
        "End" => 0x23,
        "PageUp" => 0x21,
        "PageDown" => 0x22,
        "CapsLock" => 0x14,
        other => {
            if let Some(rest) = other.strip_prefix("Key") {
                let b = rest.as_bytes();
                if b.len() == 1 && b[0].is_ascii_uppercase() {
                    return b[0] as u16; // 'A'..'Z' == VK_A..VK_Z
                }
            }
            if let Some(rest) = other.strip_prefix("Digit") {
                if let Ok(n) = rest.parse::<u16>() {
                    return 0x30 + n; // VK_0..VK_9
                }
            }
            if let Some(rest) = other.strip_prefix("Numpad") {
                if let Ok(n) = rest.parse::<u16>() {
                    if n <= 9 {
                        return 0x60 + n;
                    }
                }
            }
            if let Some(rest) = other.strip_prefix('F') {
                if let Ok(n) = rest.parse::<u16>() {
                    if (1..=24).contains(&n) {
                        return 0x70 + n - 1;
                    }
                }
            }
            0
        }
    }
}

/// 主键 + 需要按住的修饰键位
pub fn hotkey_vk(hk: &HotkeyCfg) -> (u16, u32) {
    let vk = code_to_vk(&hk.code);
    if hk.modifier_only {
        return (vk, 0);
    }
    let mut mods = 0u32;
    for m in &hk.mods {
        mods |= match m.as_str() {
            "Ctrl" | "ControlLeft" | "ControlRight" | "右Ctrl" => MOD_CTRL,
            "Shift" | "ShiftLeft" | "ShiftRight" | "右Shift" => MOD_SHIFT,
            "Alt" | "AltLeft" | "AltRight" | "左Alt" | "右Alt" => MOD_ALT,
            "Win" | "MetaLeft" | "MetaRight" => MOD_WIN,
            _ => 0,
        };
    }
    (vk, mods)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_orb_is_off() {
        assert!(!Settings::default().orb);
    }

    #[test]
    fn default_english_capitalization_is_on() {
        assert!(Settings::default().en_cap);
    }

    #[test]
    fn default_text_normalization_is_on() {
        assert!(Settings::default().auto_punc);
        assert!(Settings::default().arabic_num);
    }

    #[test]
    fn legacy_plane_anim_migrates_to_float() {
        let mut c = Config::default();
        c.settings.preview_anim = "plane".into();
        assert!(c.normalize());
        assert_eq!(c.settings.preview_anim, "float");
    }

    #[test]
    fn preview_anim_defaults_to_float_and_invalid_falls_back() {
        assert_eq!(Settings::default().preview_anim, "float");
        let legacy: Settings = serde_json::from_str(r#"{"out":"type"}"#).unwrap();
        assert_eq!(legacy.preview_anim, "float");
        let mut c = Config::default();
        c.settings.preview_anim = "bogus".into();
        assert!(c.normalize());
        assert_eq!(c.settings.preview_anim, "float");
        c.settings.preview_anim = "keep".into();
        let _ = c.normalize();
        assert_eq!(c.settings.preview_anim, "keep");
    }

    #[test]
    fn preload_models_defaults_true_and_roundtrips() {
        let mut v = serde_json::to_value(Config::default()).unwrap();
        v["settings"]
            .as_object_mut()
            .unwrap()
            .remove("preload_models");
        let c: Config = serde_json::from_value(v).unwrap();
        assert!(c.settings.preload_models);
        let mut c = Config::default();
        c.normalize();
        c.settings.preload_models = false;
        let back: Config = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert!(!back.settings.preload_models);
    }

    #[test]
    fn sayall_mode_defaults_false_and_roundtrips() {
        let mut v = serde_json::to_value(Config::default()).unwrap();
        v["settings"].as_object_mut().unwrap().remove("sayall_mode");
        let c: Config = serde_json::from_value(v).unwrap();
        assert!(!c.settings.sayall_mode);
        let mut c = Config::default();
        c.settings.sayall_mode = true;
        let back: Config = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert!(back.settings.sayall_mode);
    }

    #[test]
    fn sayall_mode_reads_legacy_wireless_key() {
        let mut v = serde_json::to_value(Config::default()).unwrap();
        let obj = v["settings"].as_object_mut().unwrap();
        obj.remove("sayall_mode");
        obj.insert("wireless_mode".into(), serde_json::Value::Bool(true));
        let c: Config = serde_json::from_value(v).unwrap();
        assert!(c.settings.sayall_mode);
    }

    #[test]
    fn auto_mode_turns_on_sayall_listening() {
        let mut c = Config::default();
        c.settings.mode = "auto".into();
        c.settings.sayall_mode = false;
        assert!(c.normalize());
        assert_eq!(c.settings.mode, "hold");
        assert!(c.settings.sayall_mode);
        assert!(!c.normalize());
    }

    #[test]
    fn reduce_motion_defaults_false_and_roundtrips() {
        let mut v = serde_json::to_value(Config::default()).unwrap();
        v["settings"]
            .as_object_mut()
            .unwrap()
            .remove("reduce_motion");
        let c: Config = serde_json::from_value(v).unwrap();
        assert!(!c.settings.reduce_motion);
        let mut c = Config::default();
        c.settings.reduce_motion = true;
        let v = serde_json::to_value(&c).unwrap();
        let back: Config = serde_json::from_value(v).unwrap();
        assert!(back.settings.reduce_motion);
    }

    #[test]
    fn old_settings_without_textnorm_default_on_and_false_roundtrips() {
        let s: Settings = serde_json::from_str(r#"{"out":"type"}"#).unwrap();
        assert!(s.auto_punc);
        assert!(s.arabic_num);
        let mut s2 = Settings::default();
        s2.auto_punc = false;
        s2.arabic_num = false;
        let json = serde_json::to_string(&s2).unwrap();
        let back: Settings = serde_json::from_str(&json).unwrap();
        assert!(!back.auto_punc);
        assert!(!back.arabic_num);
    }

    #[test]
    fn hotkey_cfg_accepts_camel_and_writes_snake() {
        let hk: HotkeyCfg = serde_json::from_str(
            r#"{"mods":["ControlLeft","ShiftLeft"],"code":"KeyV","label":"Ctrl + Shift + V","modifierOnly":false}"#,
        )
        .unwrap();
        assert!(!hk.modifier_only);
        let out = serde_json::to_string(&hk).unwrap();
        assert!(out.contains("\"modifier_only\":false"), "{out}");
        assert!(!out.contains("modifierOnly"), "{out}");
    }

    #[test]
    fn reserved_hotkeys_are_rejected() {
        let mk = |code: &str, mods: &[&str], mo: bool| HotkeyCfg {
            mods: mods.iter().map(|s| (*s).to_string()).collect(),
            code: code.into(),
            label: String::new(),
            modifier_only: mo,
        };
        assert!(hotkey_block_reason(&HotkeyCfg::default()).is_none());
        assert!(hotkey_block_reason(&mk("AltLeft", &["AltLeft"], true)).is_none());
        assert!(hotkey_block_reason(&mk("KeyV", &["Ctrl", "Alt"], false)).is_none());
        for hk in [
            mk("KeyX", &["Win"], false),
            mk("Escape", &[], false),
            mk("Tab", &["Alt"], false),
            mk("F4", &["Alt"], false),
            mk("F10", &["Shift"], false),
            mk("Space", &["Alt"], false),
            mk("Space", &["Ctrl"], false),
            mk("Space", &["Shift"], false),
            mk("Delete", &["Ctrl", "Alt"], false),
            mk("ShiftLeft", &["Shift", "Alt"], true),
            mk("ControlLeft", &["Ctrl", "Shift"], true),
        ] {
            assert!(
                hotkey_block_reason(&hk).is_some(),
                "should reject {:?} + {:?}",
                hk.mods,
                hk.code
            );
        }
    }

    #[test]
    fn combo_hotkey_vk_keeps_modifiers() {
        let hk = HotkeyCfg {
            mods: vec!["ControlLeft".into(), "ShiftLeft".into()],
            code: "KeyV".into(),
            label: "Ctrl + Shift + V".into(),
            modifier_only: false,
        };
        let (vk, mods) = hotkey_vk(&hk);
        assert_eq!(vk, 'V' as u16);
        assert_eq!(mods, MOD_CTRL | MOD_SHIFT);
    }

    #[test]
    fn pure_modifier_vk_has_no_mods() {
        let hk = HotkeyCfg::default();
        let (vk, mods) = hotkey_vk(&hk);
        assert_eq!(vk, 0xA5);
        assert_eq!(mods, 0);
    }

    fn temp_root(name: &str) -> PathBuf {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let p = std::env::temp_dir().join(format!(
            "minivoco-cfg-{name}-{}-{stamp}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn downloaded_preview_state_roundtrips() {
        let mut d = Downloaded::default();
        assert!(!d.preview);
        assert!(d.set("preview", true));
        assert!(d.preview);
        assert!(!d.set("preview", true));
        let json = serde_json::to_string(&d).unwrap();
        let back: Downloaded = serde_json::from_str(&json).unwrap();
        assert!(back.preview);
    }

    #[test]
    fn save_roundtrip_keeps_hotwords_and_cleans_tmp() {
        let root = temp_root("roundtrip");
        let mut c = Config::default();
        c.hotwords.push(Hotword {
            word: "GitHub".into(),
            wrong: "get hub".into(),
            py: String::new(),
            src: "手动".into(),
            ci: false,
            fuzzy: true,
        });
        c.candidates.push(Candidate {
            wrong: "get hub".into(),
            right: "GitHub".into(),
            count: 2,
        });
        c.history.push(HistEntry {
            ts: "12:00:00".into(),
            date: "2026-11-23".into(),
            dur: 1.2,
            engine: "SenseVoice-Small".into(),
            device: "CPU".into(),
            ms: 900,
            text: "测试".into(),
            fix: 0,
        });
        c.save(&root).unwrap();
        assert!(!root.join("config.json.tmp").exists());
        let (loaded, report) = Config::load_with_report(&root);
        assert!(!report.recovered_from_backup);
        assert_eq!(loaded.hotwords.len(), 1);
        assert_eq!(loaded.hotwords[0].word, "GitHub");
        assert_eq!(loaded.candidates.len(), 1);
        assert_eq!(loaded.history.len(), 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn corrupt_primary_recovers_from_backup() {
        let root = temp_root("backup");
        let mut good = Config::default();
        good.hotwords.push(Hotword {
            word: "Skill".into(),
            wrong: String::new(),
            py: String::new(),
            src: "手动".into(),
            ci: false,
            fuzzy: true,
        });
        good.save(&root).unwrap();
        std::fs::copy(root.join("config.json"), root.join("config.json.bak")).unwrap();
        std::fs::write(root.join("config.json"), b"{ broken json").unwrap();
        let (loaded, report) = Config::load_with_report(&root);
        assert!(report.recovered_from_backup);
        assert!(report.primary_error.is_some());
        assert_eq!(loaded.hotwords.len(), 1);
        assert_eq!(loaded.hotwords[0].word, "Skill");
        assert!(root.join("config.json").is_file());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn bad_history_does_not_block_hotword_save() {
        let root = temp_root("bad-history");
        let json = r#"{
          "hotwords":[{"word":"Agent"}],
          "history":[{"ts":"12:00:00","text":"只有部分字段"}],
          "candidates":[{"wrong":"","right":""}]
        }"#;
        let mut c: Config = serde_json::from_str(json).unwrap();
        let _ = c.normalize();
        assert_eq!(c.hotwords.len(), 1);
        assert!(!c.hotwords[0].ci); // 旧配置没有 ci 字段时回落 false
        assert_eq!(c.candidates.len(), 0); // 空候选丢弃
        assert_eq!(c.history.len(), 1); // 有正文的历史保留，字段用默认值补齐
        c.save(&root).unwrap();
        let (loaded, _) = Config::load_with_report(&root);
        assert_eq!(loaded.hotwords[0].word, "Agent");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn default_config_seeds_builtin_packs() {
        let mut c = Config::default();
        assert!(c.normalize());
        assert!(c.packs.iter().any(|p| p.id == "base-chat" && p.enabled));
        assert!(c.packs.iter().any(|p| p.id == "base-office"));
        assert!(c.packs.iter().all(|p| p.source == "builtin"));
    }

    #[test]
    fn old_config_without_packs_gets_builtins() {
        let json = r#"{"settings":{},"hotwords":[{"word":"千问"}]}"#;
        let mut c: Config = serde_json::from_str(json).unwrap();
        assert!(c.packs.is_empty());
        let _ = c.normalize();
        assert_eq!(c.hotwords.len(), 1);
        assert_eq!(c.packs.len(), 2);
    }

    #[test]
    fn pack_enabled_survives_and_invalid_entries_drop() {
        let mut c = Config::default();
        c.ensure_builtin_packs();
        let chat = c.packs.iter_mut().find(|p| p.id == "base-chat").unwrap();
        chat.enabled = false;
        c.packs.push(PackMeta {
            id: "user-one".into(),
            name: "自定义".into(),
            version: "2".into(),
            license: "CC0-1.0".into(),
            description: String::new(),
            source: "user".into(),
            enabled: true,
            file: "user-one.vpack".into(),
            count: 1,
            mode: "replace".into(),
            hits: 0,
        });
        c.packs.push(PackMeta {
            id: "bad".into(),
            name: "坏路径".into(),
            file: "../escape.vpack".into(),
            ..PackMeta::default()
        });
        let _ = c.normalize();
        assert!(
            !c.packs
                .iter()
                .find(|p| p.id == "base-chat")
                .unwrap()
                .enabled
        );
        assert!(c.packs.iter().any(|p| p.id == "user-one"));
        assert!(!c.packs.iter().any(|p| p.id == "bad"));
    }

    #[test]
    fn normalize_drops_empty_and_duplicate_hotwords() {
        let mut c = Config::default();
        c.hotwords = vec![
            Hotword {
                word: "  ".into(),
                wrong: String::new(),
                py: String::new(),
                src: "手动".into(),
                ci: false,
                fuzzy: true,
            },
            Hotword {
                word: "GitHub".into(),
                wrong: "get hub".into(),
                py: String::new(),
                src: "手动".into(),
                ci: false,
                fuzzy: true,
            },
            Hotword {
                word: "GitHub".into(),
                wrong: "get hub".into(),
                py: String::new(),
                src: "导入".into(),
                ci: false,
                fuzzy: true,
            },
            Hotword {
                word: "GitHub".into(),
                wrong: "getub".into(),
                py: String::new(),
                src: "手动".into(),
                ci: false,
                fuzzy: true,
            },
        ];
        let _ = c.normalize();
        assert_eq!(c.hotwords.len(), 2);
        assert_eq!(c.hotwords[0].wrong, "get hub");
        assert_eq!(c.hotwords[1].wrong, "getub");
    }

    #[test]
    fn default_desktop_bar_on_preview_off() {
        let s = Settings::default();
        assert!(s.desktop_bar);
        assert!(!s.desktop_preview);
        assert_eq!(s.desktop_mode(), DesktopMode::Bar);
    }

    #[test]
    fn old_settings_without_desktop_fields_default_to_bar() {
        let json = r#"{"out":"type","speed":"normal"}"#;
        let s: Settings = serde_json::from_str(json).unwrap();
        assert!(s.desktop_bar);
        assert!(!s.desktop_preview);
        assert_eq!(s.desktop_mode(), DesktopMode::Bar);
    }

    #[test]
    fn preview_forces_clip_and_bar_off() {
        let mut c = Config::default();
        c.settings.desktop_bar = true;
        c.settings.desktop_preview = true;
        c.settings.out = "type".into();
        let changed = c.normalize();
        assert!(changed);
        assert!(!c.settings.desktop_bar);
        assert!(c.settings.desktop_preview);
        assert_eq!(c.settings.out, "clip");
        assert_eq!(c.settings.desktop_mode(), DesktopMode::Preview);
    }

    #[test]
    fn preview_off_keeps_clip_and_both_off_is_none() {
        let mut c = Config::default();
        c.settings.desktop_preview = true;
        c.settings.out = "type".into();
        assert!(c.normalize());
        c.settings.desktop_preview = false;
        // 关闭预览不自动回退 type
        let again = c.normalize();
        assert!(!again);
        assert_eq!(c.settings.out, "clip");
        c.settings.desktop_bar = false;
        assert!(!c.normalize());
        assert_eq!(c.settings.desktop_mode(), DesktopMode::None);
    }

    #[test]
    fn save_roundtrip_corrects_preview_type() {
        let root = temp_root("overlay-normalize");
        let mut c = Config::default();
        c.settings.desktop_bar = true;
        c.settings.desktop_preview = true;
        c.settings.out = "type".into();
        c.save(&root).unwrap();
        let (loaded, _) = Config::load_with_report(&root);
        assert!(!loaded.settings.desktop_bar);
        assert!(loaded.settings.desktop_preview);
        assert_eq!(loaded.settings.out, "clip");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn auto_adopt_candidates_adds_automatically_and_respects_learn_switch() {
        let mut c = Config::default();
        c.hotwords.clear();
        c.candidates = vec![
            Candidate {
                wrong: " 反诉 ".into(),
                right: " 反思 ".into(),
                count: 2,
            },
            Candidate {
                wrong: "github".into(),
                right: "GitHub".into(),
                count: 1,
            },
            Candidate {
                wrong: "".into(),
                right: "无效".into(),
                count: 1,
            },
        ];
        let added = c.auto_adopt_candidates();
        assert_eq!(
            added,
            vec![
                ("反诉".to_string(), "反思".to_string()),
                ("github".to_string(), "GitHub".to_string())
            ]
        );
        assert!(c.candidates.is_empty());
        let fan = c
            .hotwords
            .iter()
            .find(|h| h.word == "反思")
            .expect("反思 adopted");
        assert_eq!(fan.wrong, "反诉");
        assert_eq!(fan.src, "自动学习");
        assert!(fan.fuzzy && !fan.ci);
        let gh = c
            .hotwords
            .iter()
            .find(|h| h.word == "GitHub")
            .expect("GitHub adopted");
        assert!(gh.ci && gh.fuzzy);

        // 重复候选不再生成重复词
        c.candidates.push(Candidate {
            wrong: "github".into(),
            right: "GITHUB".into(),
            count: 1,
        });
        assert!(c.auto_adopt_candidates().is_empty());
        assert!(c.candidates.is_empty());

        // 关闭学习：不采纳、也不清掉候选
        c.settings.learn = false;
        c.candidates.push(Candidate {
            wrong: "在么".into(),
            right: "在吗".into(),
            count: 1,
        });
        assert!(c.auto_adopt_candidates().is_empty());
        assert_eq!(c.candidates.len(), 1);
        assert_eq!(c.candidates[0].right, "在吗");
    }
}
