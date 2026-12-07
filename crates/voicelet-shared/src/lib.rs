//! Voicelet 主程序、安装器、卸载器共用的薄层。
//! 只放版本、路径、install.json、环境探测等轻量内容，不放 asr/audio。

pub mod paths;

/// 与 workspace/Cargo 版本保持同源。
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn version() -> &'static str {
    VERSION
}

/// 预览门禁：预览关闭时永远允许；预览开启时必须找到模型。
pub fn preview_gate(preview_on: bool, model_present: bool) -> bool {
    !preview_on || model_present
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_gate_allows_when_off() {
        assert!(preview_gate(false, false));
        assert!(preview_gate(false, true));
    }

    #[test]
    fn preview_gate_requires_model_when_on() {
        assert!(!preview_gate(true, false));
        assert!(preview_gate(true, true));
    }
}
