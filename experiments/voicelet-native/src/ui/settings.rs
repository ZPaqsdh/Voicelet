//! B4.1 通用设置页：配置快照 + 布局（DIP）。
//! 基线是 `app/ui/index.html` 的 p-set 页面；绘制在 settings_draw.rs。

use std::path::PathBuf;

use super::theme;

pub const SIDEBAR_W: f32 = 196.0;
pub const CONTENT_PAD_X: f32 = 28.0;
pub const CONTENT_PAD_TOP: f32 = 24.0;
pub const PAGE_HEAD_H: f32 = 66.0;
pub const GROUP_GAP: f32 = 17.0;
pub const GROUP_RADIUS: f32 = 10.0;
pub const GROUP_PAD: f32 = 16.0;

pub const GROUP_HEIGHTS: [f32; 4] = [153.0, 215.0, 246.0, 189.0];
pub const GROUP_TOPS: [f32; 4] = [0.0, 169.0, 400.0, 662.0];
pub const CONTENT_H: f32 = 941.0;

#[derive(Clone, Debug)]
pub struct SettingsModel {
    pub config_path: PathBuf,
    pub root: PathBuf,
    pub hotkey_label: String,
    pub mode_hold: bool,
    pub device_full: String,
    pub device_short: String,
    pub engine: String,
    pub compute: String,
    pub model_dir: String,
    pub download_dir: String,
    pub downloaded: bool,
    pub orb_on: bool,
    pub out_type: bool,
    pub speed: String,
    pub fallback: bool,
    pub punc: bool,
}

impl SettingsModel {
    pub fn load() -> Self {
        let config_path = find_config();
        let root = config_path
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."))
            .to_path_buf();
        let mut model = Self {
            config_path: config_path.clone(),
            root: root.clone(),
            hotkey_label: "左Alt".into(),
            mode_hold: true,
            device_full: "默认输入设备".into(),
            device_short: "麦克风".into(),
            engine: "SenseVoice-Small".into(),
            compute: "CPU".into(),
            model_dir: root.join("models").display().to_string(),
            download_dir: root.join("models").display().to_string(),
            downloaded: true,
            orb_on: false,
            out_type: true,
            speed: "标准".into(),
            fallback: true,
            punc: true,
        };
        if let Ok(text) = std::fs::read_to_string(&config_path) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                let s = &v["settings"];
                if let Some(h) = s["hotkey"]["label"].as_str() {
                    if !h.is_empty() {
                        model.hotkey_label = h.to_string();
                    }
                }
                model.mode_hold = s["mode"].as_str().unwrap_or("hold") == "hold";
                if let Some(d) = s["dev"].as_str() {
                    if !d.is_empty() {
                        model.device_full = d.to_string();
                        model.device_short = d.split(" (").next().unwrap_or(d).to_string();
                    }
                }
                model.engine = match s["engine"].as_str().unwrap_or("sensevoice") {
                    "qwen" => "Qwen3-ASR 1.7B",
                    "firered" => "FireRedASR AED-L",
                    _ => "SenseVoice-Small",
                }
                .into();
                model.compute = if s["compute"].as_str().unwrap_or("cpu") == "cuda" {
                    "CUDA"
                } else {
                    "CPU"
                }
                .into();
                if let Some(mdir) = s["mdir"].as_str() {
                    if !mdir.is_empty() {
                        model.model_dir = mdir.to_string();
                        model.download_dir = mdir.to_string();
                    }
                }
                model.orb_on = s["orb"].as_bool().unwrap_or(false);
                model.out_type = s["out"].as_str().unwrap_or("type") == "type";
                model.speed = match s["speed"].as_str().unwrap_or("normal") {
                    "slow" => "慢",
                    "fast" => "快",
                    _ => "标准",
                }
                .into();
                model.fallback = s["fallback"].as_bool().unwrap_or(true);
                model.punc = s["punc"].as_bool().unwrap_or(true);
            }
        }
        let model_path = PathBuf::from(&model.model_dir);
        model.downloaded = has_model(&model_path, 0);
        model
    }

    pub fn status_hotkey(&self) -> String {
        format!(
            "{} {}",
            self.hotkey_label,
            if self.mode_hold { "按住" } else { "切换" }
        )
    }
}

fn has_model(dir: &std::path::Path, depth: u32) -> bool {
    if dir.join("model.int8.onnx").exists() && dir.join("tokens.txt").exists() {
        return true;
    }
    if depth >= 2 {
        return false;
    }
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() && has_model(&p, depth + 1) {
                return true;
            }
        }
    }
    false
}

fn find_config() -> PathBuf {
    if let Ok(root) = std::env::var("MINIVOCO_ROOT") {
        let p = PathBuf::from(root).join("config.json");
        if p.exists() {
            return p;
        }
    }
    let fixed = PathBuf::from(r"D:\AAA\APP\Voicelet\app\config.json");
    if fixed.exists() {
        return fixed;
    }
    if let Ok(exe) = std::env::current_exe() {
        for anc in exe.ancestors() {
            let p = anc.join("app/config.json");
            if p.exists() {
                return p;
            }
            let p = anc.join("config.json");
            if p.exists() {
                return p;
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        for rel in ["app/config.json", "config.json"] {
            let p = cwd.join(rel);
            if p.exists() {
                return p;
            }
        }
    }
    fixed
}

#[derive(Clone, Debug)]
pub struct SettingsState {
    pub model: SettingsModel,
    pub scroll_y: f32,
    pub hover: Option<WidgetId>,
    pub pressed: Option<WidgetId>,
    pub focus: Option<WidgetId>,
    pub recording: bool,
    pub level: u32,
    pub level_fill: f32,
    pub toast: Option<(String, u64)>,
}

impl SettingsState {
    pub fn new() -> Self {
        Self {
            model: SettingsModel::load(),
            scroll_y: 0.0,
            hover: None,
            pressed: None,
            focus: None,
            recording: false,
            level: 0,
            level_fill: 0.42,
            toast: None,
        }
    }

    pub fn clamp_scroll(&mut self, viewport_h: f32) {
        let max = (CONTENT_H - viewport_h).max(0.0);
        self.scroll_y = self.scroll_y.clamp(0.0, max);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WidgetId {
    RecordHotkey,
    ModeHold,
    ModeToggle,
    DeviceSelect,
    TestLevel,
    OrbSwitch,
    EngineSelect,
    Browse,
    OutputType,
    OutputPaste,
    SpeedSelect,
    FallbackSwitch,
    PuncSwitch,
}

pub struct SettingsLayout {
    pub viewport: theme::Rect,
    pub page_head: theme::Rect,
    pub groups: [theme::Rect; 4],
    pub nav: [theme::Rect; 4],
    pub hotkey_keycap: theme::Rect,
    pub record_btn: theme::Rect,
    pub mode_hold: theme::Rect,
    pub mode_toggle: theme::Rect,
    pub device_select: theme::Rect,
    pub level_btn: theme::Rect,
    pub meter: theme::Rect,
    pub orb_switch: theme::Rect,
    pub engine_select: theme::Rect,
    pub browse_btn: theme::Rect,
    pub model_input: theme::Rect,
    pub out_type: theme::Rect,
    pub out_paste: theme::Rect,
    pub speed_select: theme::Rect,
    pub fallback_switch: theme::Rect,
    pub punc_switch: theme::Rect,
    pub scrollbar: theme::Rect,
    pub thumb: theme::Rect,
}

pub fn layout(card: theme::Rect, scroll_y: f32) -> SettingsLayout {
    let viewport = theme::Rect {
        x: card.x + SIDEBAR_W,
        y: card.y + theme::TITLEBAR_H,
        w: (card.w - SIDEBAR_W).max(320.0),
        h: (card.h - theme::TITLEBAR_H).max(200.0),
    };
    let content_top = viewport.y + CONTENT_PAD_TOP - scroll_y;
    let group_x = card.x + SIDEBAR_W + CONTENT_PAD_X;
    let group_w = (card.w - SIDEBAR_W - 8.0 - CONTENT_PAD_X * 2.0).max(400.0);
    let mut groups = [theme::Rect::default(); 4];
    for i in 0..4 {
        groups[i] = theme::Rect {
            x: group_x,
            y: content_top + PAGE_HEAD_H + GROUP_TOPS[i],
            w: group_w,
            h: GROUP_HEIGHTS[i],
        };
    }
    let page_head = theme::Rect {
        x: group_x,
        y: content_top,
        w: group_w,
        h: PAGE_HEAD_H,
    };
    let nav_y = card.y + theme::TITLEBAR_H + 16.0;
    let mut nav = [theme::Rect::default(); 4];
    for i in 0..4 {
        nav[i] = theme::Rect {
            x: card.x + 12.0,
            y: nav_y + i as f32 * 40.0,
            w: SIDEBAR_W - 24.0,
            h: 38.0,
        };
    }

    let g1 = groups[0];
    let g2 = groups[1];
    let g3 = groups[2];
    let g4 = groups[3];
    let ctrl_x = g1.x + GROUP_PAD + 110.0 + 12.0;
    let hotkey_keycap = theme::Rect {
        x: ctrl_x,
        y: g1.y + 52.0,
        w: 60.0,
        h: 30.0,
    };
    let record_btn = theme::Rect {
        x: hotkey_keycap.right() + 13.0,
        y: g1.y + 49.0,
        w: 95.0,
        h: 36.0,
    };
    let mode_hold = theme::Rect {
        x: ctrl_x,
        y: g1.y + 100.0,
        w: 78.0,
        h: 32.0,
    };
    let mode_toggle = theme::Rect {
        x: mode_hold.right() + 2.0,
        y: g1.y + 100.0,
        w: 130.0,
        h: 32.0,
    };

    let g2_right = g2.right() - GROUP_PAD;
    let level_btn = theme::Rect {
        x: g2_right - 90.0,
        y: g2.y + 51.0,
        w: 90.0,
        h: 36.0,
    };
    let device_select = theme::Rect {
        x: ctrl_x,
        y: g2.y + 51.0,
        w: level_btn.x - 8.0 - ctrl_x,
        h: 36.0,
    };
    let meter = theme::Rect {
        x: ctrl_x,
        y: g2.y + 94.0,
        w: 300.0,
        h: 7.0,
    };
    let orb_switch = theme::Rect {
        x: ctrl_x,
        y: g2.y + 176.0,
        w: 38.0,
        h: 22.0,
    };

    let engine_select = theme::Rect {
        x: g3.x + GROUP_PAD,
        y: g3.y + 49.0,
        w: 330.0,
        h: 36.0,
    };
    let browse_btn = theme::Rect {
        x: g3.right() - 9.0 - 66.0,
        y: g3.y + 143.0,
        w: 66.0,
        h: 36.0,
    };
    let model_input = theme::Rect {
        x: ctrl_x + 6.0,
        y: g3.y + 143.0,
        w: browse_btn.x - 8.0 - (ctrl_x + 6.0),
        h: 36.0,
    };

    let out_seg_w = 222.0;
    let out_type = theme::Rect {
        x: ctrl_x + 3.0,
        y: g4.y + 52.0,
        w: 111.0,
        h: 30.0,
    };
    let out_paste = theme::Rect {
        x: out_type.right() + 2.0,
        y: g4.y + 52.0,
        w: out_seg_w - out_type.w - 4.0,
        h: 30.0,
    };
    let speed_select = theme::Rect {
        x: ctrl_x,
        y: g4.y + 90.0,
        w: 190.0,
        h: 36.0,
    };
    let fallback_switch = theme::Rect {
        x: ctrl_x,
        y: g4.y + 134.0,
        w: 38.0,
        h: 22.0,
    };
    let punc_switch = theme::Rect {
        x: ctrl_x,
        y: g4.y + 166.0,
        w: 38.0,
        h: 22.0,
    };

    let scrollbar = theme::Rect {
        x: card.right() - 8.0,
        y: viewport.y,
        w: 8.0,
        h: viewport.h,
    };
    let max_scroll = (CONTENT_H - viewport.h).max(0.0);
    let thumb_h = if max_scroll <= 0.0 {
        viewport.h
    } else {
        (viewport.h * (viewport.h / CONTENT_H).min(1.0)).max(40.0)
    };
    let thumb_y = if max_scroll <= 0.0 {
        viewport.y
    } else {
        viewport.y + (viewport.h - thumb_h) * (scroll_y / max_scroll).clamp(0.0, 1.0)
    };
    let thumb = theme::Rect {
        x: scrollbar.x + 2.0,
        y: thumb_y,
        w: 4.0,
        h: thumb_h,
    };

    SettingsLayout {
        viewport,
        page_head,
        groups,
        nav,
        hotkey_keycap,
        record_btn,
        mode_hold,
        mode_toggle,
        device_select,
        level_btn,
        meter,
        orb_switch,
        engine_select,
        browse_btn,
        model_input,
        out_type,
        out_paste,
        speed_select,
        fallback_switch,
        punc_switch,
        scrollbar,
        thumb,
    }
}

impl SettingsLayout {
    pub fn rect_of(&self, id: WidgetId) -> theme::Rect {
        match id {
            WidgetId::RecordHotkey => theme::Rect {
                x: self.record_btn.x,
                y: self.record_btn.y,
                w: self.record_btn.w,
                h: self.record_btn.h,
            },
            WidgetId::ModeHold => self.mode_hold,
            WidgetId::ModeToggle => self.mode_toggle,
            WidgetId::DeviceSelect => self.device_select,
            WidgetId::TestLevel => self.level_btn,
            WidgetId::OrbSwitch => self.orb_switch,
            WidgetId::EngineSelect => self.engine_select,
            WidgetId::Browse => self.browse_btn,
            WidgetId::OutputType => self.out_type,
            WidgetId::OutputPaste => self.out_paste,
            WidgetId::SpeedSelect => self.speed_select,
            WidgetId::FallbackSwitch => self.fallback_switch,
            WidgetId::PuncSwitch => self.punc_switch,
        }
    }
}
