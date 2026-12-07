//! Voicelet 共享原生 UI：Direct2D/DirectComposition 渲染、主题、文字与绘制原语。
//! 安装器/卸载器不依赖 WebView2，只依赖这一层。

pub mod draw;
pub mod render;
pub mod setup;
pub mod setup_draw;
pub mod setup_window;
pub mod text;
pub mod theme;

pub use render::Renderer;

/// 打包时由 VOICELET_UNINSTALLER 注入；源码构建为空。
pub const EMBEDDED_UNINSTALLER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/uninstall.exe"));
