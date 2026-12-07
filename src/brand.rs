//! 品牌常量单一真源。改名时只改这里，避免字符串散落。

pub const SLUG: &str = "voicelet";
pub const DISPLAY_NAME: &str = "Voicelet";
pub const DESCRIPTION: &str =
    "Voicelet - local offline voice typing for Windows (Rust + WebView2 + sherpa-onnx)";

pub const TITLE_MAIN: &str = "Voicelet";
pub const TITLE_BAR: &str = "Voicelet Status";
pub const TITLE_ORB: &str = "Voicelet Orb";
pub const TITLE_PREVIEW: &str = "Voicelet Preview";
pub const TOOLTIP: &str = "Voicelet · 本地离线语音输入";
pub const SUBTITLE: &str = "本地离线语音输入";

pub const LOG_FILE: &str = "voicelet.log";
pub const LEGACY_LOG_FILE: &str = "minivoco.log";

pub const MUTEX_NEW: &str = r"Local\Voicelet-singleton";
pub const MUTEX_LEGACY: &str = r"Local\MiniVoco-singleton";

pub const AUTOSTART_NEW: &str = "Voicelet";
pub const AUTOSTART_LEGACY: &str = "MiniVoco";

/// 旧版主窗标题，仅用于升级窗口期查找/激活旧实例。
pub const LEGACY_TITLE: &str = "MiniVoco";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_and_slug_stay_together() {
        assert_eq!(env!("CARGO_PKG_NAME"), SLUG);
    }

    #[test]
    fn legacy_identity_is_distinct_and_compatibility_only() {
        assert_ne!(TITLE_MAIN, LEGACY_TITLE);
        assert_ne!(MUTEX_NEW, MUTEX_LEGACY);
        assert_ne!(AUTOSTART_NEW, AUTOSTART_LEGACY);
        assert_ne!(LOG_FILE, LEGACY_LOG_FILE);
    }

    #[test]
    fn visible_ui_has_no_old_brand() {
        let index = include_str!("../app/ui/index.html");
        let preview = include_str!("../app/ui/preview.html");
        assert!(index.contains(DISPLAY_NAME));
        assert!(index.contains("voicelet.log"));
        assert!(!index.contains("MiniVoco"));
        assert!(!index.contains("minivoco"));
        assert!(preview.contains("Voicelet Preview"));
        assert!(!preview.contains("MiniVoco"));
    }
}
