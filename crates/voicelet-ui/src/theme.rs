//! B1 原型令牌：只覆盖原生窗口地基需要的颜色/尺寸。
//! 正式组件库（B3）会在此基础上扩展；这里不引入业务状态。

#[derive(Clone, Copy, Debug, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x <= self.right() && y >= self.y && y <= self.bottom()
    }
    pub fn expand(&self, d: f32) -> Rect {
        Rect {
            x: self.x - d,
            y: self.y - d,
            w: self.w + d * 2.0,
            h: self.h + d * 2.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Color {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a: 1.0,
        }
    }
    pub const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Self {
        Color {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a,
        }
    }
}

pub const MARGIN: f32 = 24.0;
pub const RADIUS: f32 = 12.0;
pub const TITLEBAR_H: f32 = 46.0;
pub const BTN_W: f32 = 34.0;
pub const BTN_H: f32 = 28.0;
pub const BTN_GAP: f32 = 2.0;
pub const BTN_PAD_RIGHT: f32 = 16.0;

pub const CARD_BG: Color = Color::rgb(250, 250, 250);
pub const WHITE: Color = Color::rgb(255, 255, 255);
pub const SIDE: Color = Color::rgb(250, 250, 250);
pub const PRIMARY: Color = Color::rgb(24, 24, 27);
pub const PRIMARY_FG: Color = Color::rgb(250, 250, 250);
pub const ACCENT_UI: Color = Color::rgb(244, 244, 245);
pub const INPUT: Color = Color::rgb(228, 228, 231);
pub const BORDER_STRONG: Color = Color::rgb(212, 212, 216);
pub const OK: Color = Color::rgb(22, 163, 74);
pub const OK_BG: Color = Color::rgb(240, 253, 244);
pub const OK_BORDER: Color = Color::rgb(187, 247, 208);
pub const REC: Color = Color::rgb(220, 38, 38);
pub const BORDER: Color = Color::rgb(228, 228, 231);
pub const TEXT: Color = Color::rgb(9, 9, 11);
pub const MUTED: Color = Color::rgb(113, 113, 122);
pub const FAINT: Color = Color::rgb(161, 161, 170);
pub const SHADOW: Color = Color::rgba(0, 0, 0, 0.20);
pub const ACCENT: Color = Color::rgb(37, 99, 235);
pub const FIELD_BG: Color = Color::rgb(255, 255, 255);
pub const SELECTION: Color = Color::rgba(37, 99, 235, 0.30);
pub const FIELD_PAD_X: f32 = 12.0;
pub const FIELD_PAD_Y: f32 = 9.0;

pub struct Layout {
    pub card: Rect,
    pub titlebar: Rect,
    pub min: Rect,
    pub max: Rect,
    pub close: Rect,
    pub h1: Rect,
    pub subtitle: Rect,
    pub single_label: Rect,
    pub single: Rect,
    pub multi_label: Rect,
    pub multi: Rect,
    pub status: Rect,
}

/// 逻辑像素布局：窗口四周留 24px 透明边距，卡片随窗口伸缩。
pub fn layout(viewport_w: f32, viewport_h: f32) -> Layout {
    layout_with_margin(viewport_w, viewport_h, MARGIN)
}

/// margin=0 用于最大化/全屏：卡片铺满窗口，不留透明缝。
pub fn layout_with_margin(viewport_w: f32, viewport_h: f32, margin: f32) -> Layout {
    let card = Rect {
        x: margin,
        y: margin,
        w: (viewport_w - margin * 2.0).max(320.0),
        h: (viewport_h - margin * 2.0).max(240.0),
    };
    let by = card.y + (TITLEBAR_H - BTN_H) * 0.5;
    let close = Rect {
        x: card.right() - BTN_PAD_RIGHT - BTN_W,
        y: by,
        w: BTN_W,
        h: BTN_H,
    };
    let max = Rect {
        x: close.x - BTN_W - BTN_GAP,
        y: by,
        w: BTN_W,
        h: BTN_H,
    };
    let min = Rect {
        x: max.x - BTN_W - BTN_GAP,
        y: by,
        w: BTN_W,
        h: BTN_H,
    };

    let inner_x = card.x + 40.0;
    let inner_w = (card.w - 80.0).max(200.0);
    let h1 = Rect {
        x: inner_x,
        y: card.y + 92.0,
        w: inner_w,
        h: 38.0,
    };
    let subtitle = Rect {
        x: inner_x,
        y: card.y + 132.0,
        w: inner_w,
        h: 22.0,
    };
    let single_label = Rect {
        x: inner_x,
        y: card.y + 188.0,
        w: inner_w,
        h: 20.0,
    };
    let single_w = (inner_w * 0.58).clamp(240.0, 600.0);
    let single = Rect {
        x: inner_x,
        y: card.y + 212.0,
        w: single_w,
        h: 44.0,
    };
    let multi_label = Rect {
        x: inner_x,
        y: card.y + 278.0,
        w: inner_w,
        h: 20.0,
    };
    let multi_h = (card.h - 470.0).max(110.0);
    let multi = Rect {
        x: inner_x,
        y: card.y + 302.0,
        w: inner_w,
        h: multi_h,
    };
    let status = Rect {
        x: inner_x,
        y: multi.bottom() + 10.0,
        w: inner_w,
        h: 20.0,
    };

    Layout {
        card,
        titlebar: Rect {
            x: card.x,
            y: card.y,
            w: card.w,
            h: TITLEBAR_H,
        },
        min,
        max,
        close,
        h1,
        subtitle,
        single_label,
        single,
        multi_label,
        multi,
        status,
    }
}
