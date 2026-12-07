//! B3 组件画廊：状态与布局（DIP）。绘制在 render.rs，事件在 window.rs。
//! 目标：把原生组件（按钮/开关/复选/单选/分段/下拉/表格/热力/Toast/Modal/滚动）做成可复用样式。

use super::theme;

pub const NAV_W: f32 = 188.0;
pub const HEADER_H: f32 = 74.0;
pub const CONTENT_H: f32 = 1040.0;
pub const SELECT_OPTIONS: [&str; 3] = ["SenseVoice Small", "Qwen3-ASR 1.7B", "FireRedASR AED-L"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WidgetId {
    Primary,
    Ghost,
    Gray,
    Danger,
    Icon,
    TextDemo,
    Switch,
    CheckA,
    CheckB,
    Radio1,
    Radio2,
    Radio3,
    Seg1,
    Seg2,
    Seg3,
    Select,
    Counter,
    ToastBtn,
    ModalBtn,
}

/// Tab 焦点顺序（导航用鼠标；内容控件走键盘）。
pub const TAB_ORDER: [WidgetId; 19] = [
    WidgetId::Primary,
    WidgetId::Ghost,
    WidgetId::Gray,
    WidgetId::Danger,
    WidgetId::Icon,
    WidgetId::TextDemo,
    WidgetId::Switch,
    WidgetId::CheckA,
    WidgetId::CheckB,
    WidgetId::Radio1,
    WidgetId::Radio2,
    WidgetId::Radio3,
    WidgetId::Seg1,
    WidgetId::Seg2,
    WidgetId::Seg3,
    WidgetId::Select,
    WidgetId::Counter,
    WidgetId::ToastBtn,
    WidgetId::ModalBtn,
];

impl WidgetId {
    pub fn label(self) -> &'static str {
        match self {
            WidgetId::Primary => "primary-button",
            WidgetId::Ghost => "ghost-button",
            WidgetId::Gray => "gray-button",
            WidgetId::Danger => "danger-button",
            WidgetId::Icon => "icon-button",
            WidgetId::TextDemo => "text-input",
            WidgetId::Switch => "switch",
            WidgetId::CheckA => "checkbox-a",
            WidgetId::CheckB => "checkbox-b",
            WidgetId::Radio1 => "radio-1",
            WidgetId::Radio2 => "radio-2",
            WidgetId::Radio3 => "radio-3",
            WidgetId::Seg1 => "segment-1",
            WidgetId::Seg2 => "segment-2",
            WidgetId::Seg3 => "segment-3",
            WidgetId::Select => "select",
            WidgetId::Counter => "counter-button",
            WidgetId::ToastBtn => "toast-button",
            WidgetId::ModalBtn => "modal-button",
        }
    }
}

#[derive(Clone, Debug)]
pub struct TableRow {
    pub text: String,
    pub time: String,
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub text: String,
    pub born_ms: u64,
}

pub struct GalleryState {
    pub scroll_y: f32,
    pub focus: usize,
    pub hover: Option<WidgetId>,
    pub pressed: Option<WidgetId>,
    pub switch_on: bool,
    pub check_a: bool,
    pub check_b: bool,
    pub radio: usize,
    pub segment: usize,
    pub select_open: bool,
    pub select_index: usize,
    pub modal_open: bool,
    pub modal_focus: usize,
    pub toasts: Vec<Toast>,
    pub table_rows: Vec<TableRow>,
    pub delete_confirm: Option<usize>,
    pub counter: u32,
    pub counter_target: u32,
    pub counter_start_ms: u64,
    pub last_action: String,
}

impl GalleryState {
    pub fn new() -> Self {
        Self {
            scroll_y: 0.0,
            focus: 0,
            hover: None,
            pressed: None,
            switch_on: true,
            check_a: true,
            check_b: false,
            radio: 1,
            segment: 0,
            select_open: false,
            select_index: 0,
            modal_open: false,
            modal_focus: 0,
            toasts: Vec::new(),
            table_rows: vec![
                TableRow {
                    text: "你好，MiniVoco 原生输入".into(),
                    time: "14:32".into(),
                },
                TableRow {
                    text: "今天的会议安排在下午三点".into(),
                    time: "13:58".into(),
                },
                TableRow {
                    text: "继续完善原生 UI 组件库".into(),
                    time: "11:20".into(),
                },
                TableRow {
                    text: "识别准确率测试：微软拼音".into(),
                    time: "09:05".into(),
                },
            ],
            delete_confirm: None,
            counter: 1286,
            counter_target: 1286,
            counter_start_ms: 0,
            last_action: "ready".into(),
        }
    }

    pub fn focused(&self) -> WidgetId {
        TAB_ORDER[self.focus.min(TAB_ORDER.len() - 1)]
    }

    pub fn focus_next(&mut self, back: bool) {
        let n = TAB_ORDER.len();
        self.focus = if back {
            (self.focus + n - 1) % n
        } else {
            (self.focus + 1) % n
        };
    }

    pub fn set_focus(&mut self, id: WidgetId) {
        if let Some(i) = TAB_ORDER.iter().position(|x| *x == id) {
            self.focus = i;
        }
    }

    pub fn clamp_scroll(&mut self, viewport_h: f32) {
        let max = (CONTENT_H - viewport_h).max(0.0);
        self.scroll_y = self.scroll_y.clamp(0.0, max);
    }

    pub fn show_toast(&mut self, text: &str, now: u64) {
        self.toasts.push(Toast {
            text: text.into(),
            born_ms: now,
        });
        if self.toasts.len() > 3 {
            self.toasts.remove(0);
        }
        self.last_action = text.into();
    }

    pub fn expire_toasts(&mut self, now: u64, ttl_ms: u64) -> bool {
        let before = self.toasts.len();
        self.toasts
            .retain(|t| now.saturating_sub(t.born_ms) < ttl_ms);
        self.toasts.len() != before
    }

    pub fn counter_display(&self, now: u64) -> u32 {
        if self.counter_start_ms == 0 || self.counter >= self.counter_target {
            return self.counter;
        }
        let elapsed = now.saturating_sub(self.counter_start_ms).min(420) as f32 / 420.0;
        let eased = 1.0 - (1.0 - elapsed) * (1.0 - elapsed);
        let from = self.counter as f32;
        let to = self.counter_target as f32;
        (from + (to - from) * eased).round() as u32
    }

    pub fn counter_animating(&self, now: u64) -> bool {
        self.counter_start_ms != 0
            && self.counter < self.counter_target
            && now.saturating_sub(self.counter_start_ms) < 420
    }
}

pub struct GalleryLayout {
    pub nav: [theme::Rect; 4],
    pub primary: theme::Rect,
    pub ghost: theme::Rect,
    pub gray: theme::Rect,
    pub danger: theme::Rect,
    pub icon: theme::Rect,
    pub text_demo: theme::Rect,
    pub switch: theme::Rect,
    pub check_a: theme::Rect,
    pub check_b: theme::Rect,
    pub radios: [theme::Rect; 3],
    pub segs: [theme::Rect; 3],
    pub select: theme::Rect,
    pub table: theme::Rect,
    pub deletes: [Option<theme::Rect>; 4],
    pub heatmap: theme::Rect,
    pub counter: theme::Rect,
    pub toast_btn: theme::Rect,
    pub modal_btn: theme::Rect,
    pub viewport: theme::Rect,
    pub scrollbar: theme::Rect,
    pub thumb: theme::Rect,
    pub select_options: [theme::Rect; 3],
    pub modal_cancel: theme::Rect,
    pub modal_confirm: theme::Rect,
    pub toast_closes: [theme::Rect; 3],
}

pub fn layout(
    card: theme::Rect,
    scroll_y: f32,
    select_open: bool,
    modal_open: bool,
    rows: usize,
    toast_count: usize,
) -> GalleryLayout {
    let _ = (select_open, modal_open);
    let content_x = card.x + NAV_W + 32.0;
    let content_w = (card.right() - 32.0 - content_x).max(320.0);
    let header_y = card.y + theme::TITLEBAR_H + 18.0;
    let viewport_y = header_y + HEADER_H;
    let viewport = theme::Rect {
        x: content_x,
        y: viewport_y,
        w: content_w,
        h: (card.bottom() - 32.0 - viewport_y).max(120.0),
    };
    let y0 = viewport.y - scroll_y;

    let nav_x = card.x + 12.0;
    let nav_w = NAV_W - 24.0;
    let nav_y = card.y + theme::TITLEBAR_H + 24.0;
    let nav = [
        theme::Rect {
            x: nav_x,
            y: nav_y,
            w: nav_w,
            h: 44.0,
        },
        theme::Rect {
            x: nav_x,
            y: nav_y + 48.0,
            w: nav_w,
            h: 44.0,
        },
        theme::Rect {
            x: nav_x,
            y: nav_y + 96.0,
            w: nav_w,
            h: 44.0,
        },
        theme::Rect {
            x: nav_x,
            y: nav_y + 144.0,
            w: nav_w,
            h: 44.0,
        },
    ];

    let btn_y = y0 + 34.0;
    let primary = theme::Rect {
        x: content_x,
        y: btn_y,
        w: 104.0,
        h: 34.0,
    };
    let ghost = theme::Rect {
        x: content_x + 116.0,
        y: btn_y,
        w: 96.0,
        h: 34.0,
    };
    let gray = theme::Rect {
        x: content_x + 224.0,
        y: btn_y,
        w: 96.0,
        h: 34.0,
    };
    let danger = theme::Rect {
        x: content_x + 332.0,
        y: btn_y,
        w: 96.0,
        h: 34.0,
    };
    let icon = theme::Rect {
        x: content_x + 440.0,
        y: btn_y,
        w: 38.0,
        h: 34.0,
    };

    let form_y = y0 + 132.0;
    let text_demo = theme::Rect {
        x: content_x + 320.0,
        y: form_y + 220.0,
        w: 420.0,
        h: 36.0,
    };
    let switch = theme::Rect {
        x: content_x,
        y: form_y + 32.0,
        w: 170.0,
        h: 26.0,
    };
    let check_a = theme::Rect {
        x: content_x,
        y: form_y + 70.0,
        w: 140.0,
        h: 24.0,
    };
    let check_b = theme::Rect {
        x: content_x + 160.0,
        y: form_y + 70.0,
        w: 140.0,
        h: 24.0,
    };
    let radios = [
        theme::Rect {
            x: content_x,
            y: form_y + 108.0,
            w: 116.0,
            h: 24.0,
        },
        theme::Rect {
            x: content_x + 124.0,
            y: form_y + 108.0,
            w: 116.0,
            h: 24.0,
        },
        theme::Rect {
            x: content_x + 248.0,
            y: form_y + 108.0,
            w: 130.0,
            h: 24.0,
        },
    ];
    let segs = [
        theme::Rect {
            x: content_x,
            y: form_y + 148.0,
            w: 74.0,
            h: 32.0,
        },
        theme::Rect {
            x: content_x + 74.0,
            y: form_y + 148.0,
            w: 74.0,
            h: 32.0,
        },
        theme::Rect {
            x: content_x + 148.0,
            y: form_y + 148.0,
            w: 74.0,
            h: 32.0,
        },
    ];
    let select = theme::Rect {
        x: content_x,
        y: form_y + 220.0,
        w: 300.0,
        h: 36.0,
    };

    let data_y = y0 + 440.0;
    let table = theme::Rect {
        x: content_x,
        y: data_y + 28.0,
        w: (content_w - 16.0).min(720.0),
        h: 196.0,
    };
    let heatmap = theme::Rect {
        x: content_x,
        y: table.bottom() + 26.0,
        w: 380.0,
        h: 104.0,
    };
    let counter = theme::Rect {
        x: content_x,
        y: heatmap.bottom() + 22.0,
        w: 300.0,
        h: 64.0,
    };

    let overlay_y = y0 + 920.0;
    let toast_btn = theme::Rect {
        x: content_x,
        y: overlay_y + 28.0,
        w: 126.0,
        h: 34.0,
    };
    let modal_btn = theme::Rect {
        x: content_x + 140.0,
        y: overlay_y + 28.0,
        w: 126.0,
        h: 34.0,
    };

    let mut deletes = [None; 4];
    for i in 0..rows.min(4) {
        deletes[i] = Some(theme::Rect {
            x: table.right() - 36.0,
            y: table.y + 40.0 + i as f32 * 34.0,
            w: 26.0,
            h: 26.0,
        });
    }

    let sb_x = content_x + content_w - 8.0;
    let scrollbar = theme::Rect {
        x: sb_x,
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

    let opt_y = select.bottom() + 4.0;
    let select_options = [
        theme::Rect {
            x: select.x,
            y: opt_y,
            w: select.w,
            h: 32.0,
        },
        theme::Rect {
            x: select.x,
            y: opt_y + 32.0,
            w: select.w,
            h: 32.0,
        },
        theme::Rect {
            x: select.x,
            y: opt_y + 64.0,
            w: select.w,
            h: 32.0,
        },
    ];

    let modal_w = 420.0;
    let modal_h = 220.0;
    let modal_x = card.x + (card.w - modal_w) * 0.5;
    let modal_y = card.y + (card.h - modal_h) * 0.5;
    let modal_cancel = theme::Rect {
        x: modal_x + modal_w - 208.0,
        y: modal_y + modal_h - 56.0,
        w: 92.0,
        h: 34.0,
    };
    let modal_confirm = theme::Rect {
        x: modal_x + modal_w - 104.0,
        y: modal_y + modal_h - 56.0,
        w: 92.0,
        h: 34.0,
    };

    let mut toast_closes = [theme::Rect::default(); 3];
    for i in 0..toast_count.min(3) {
        toast_closes[i] = theme::Rect {
            x: card.right() - 34.0,
            y: card.y + theme::TITLEBAR_H + 14.0 + i as f32 * 54.0 + 22.0,
            w: 18.0,
            h: 18.0,
        };
    }

    GalleryLayout {
        nav,
        primary,
        ghost,
        gray,
        danger,
        icon,
        text_demo,
        switch,
        check_a,
        check_b,
        radios,
        segs,
        select,
        table,
        deletes,
        heatmap,
        counter,
        toast_btn,
        modal_btn,
        viewport,
        scrollbar,
        thumb,
        select_options,
        modal_cancel,
        modal_confirm,
        toast_closes,
    }
}

impl GalleryLayout {
    pub fn rect_of(&self, id: WidgetId) -> theme::Rect {
        match id {
            WidgetId::Primary => self.primary,
            WidgetId::Ghost => self.ghost,
            WidgetId::Gray => self.gray,
            WidgetId::Danger => self.danger,
            WidgetId::Icon => self.icon,
            WidgetId::TextDemo => self.text_demo,
            WidgetId::Switch => self.switch,
            WidgetId::CheckA => self.check_a,
            WidgetId::CheckB => self.check_b,
            WidgetId::Radio1 => self.radios[0],
            WidgetId::Radio2 => self.radios[1],
            WidgetId::Radio3 => self.radios[2],
            WidgetId::Seg1 => self.segs[0],
            WidgetId::Seg2 => self.segs[1],
            WidgetId::Seg3 => self.segs[2],
            WidgetId::Select => self.select,
            WidgetId::Counter => self.counter,
            WidgetId::ToastBtn => self.toast_btn,
            WidgetId::ModalBtn => self.modal_btn,
        }
    }
}

pub fn delete_buttons(table: theme::Rect, row: usize) -> (theme::Rect, theme::Rect) {
    let ry = table.y + 40.0 + row as f32 * 34.0;
    (
        theme::Rect {
            x: table.right() - 170.0,
            y: ry + 2.0,
            w: 52.0,
            h: 26.0,
        },
        theme::Rect {
            x: table.right() - 110.0,
            y: ry + 2.0,
            w: 52.0,
            h: 26.0,
        },
    )
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
