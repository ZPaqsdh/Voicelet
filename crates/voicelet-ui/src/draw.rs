//! 基础绘制原语：文字、矩形、圆角矩形、线、圆。
//! 这些方法原先在 gallery_draw.rs 里，被安装器与历史原生 UI 共用，现抽到共享 UI crate。

use windows::Win32::Graphics::Direct2D::{D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE};
use windows::Win32::Graphics::DirectWrite::{IDWriteTextFormat, DWRITE_MEASURING_MODE_NATURAL};
use windows_numerics::Vector2;

use crate::render::{draw_simple_text, rounded, to_d2d, to_rect, Renderer};
use crate::theme;

impl Renderer {
    pub fn text(&mut self, fmt: &IDWriteTextFormat, s: &str, r: theme::Rect, c: theme::Color) {
        unsafe {
            self.brush.SetColor(&to_d2d(c));
        }
        draw_simple_text(&self.rt, &self.brush, fmt, s, &to_rect(r));
    }

    pub fn text_center(
        &mut self,
        fmt: &IDWriteTextFormat,
        s: &str,
        r: theme::Rect,
        c: theme::Color,
    ) {
        let mut w = s.encode_utf16().collect::<Vec<_>>();
        unsafe {
            self.brush.SetColor(&to_d2d(c));
        }
        unsafe {
            self.rt.DrawText(
                &w,
                fmt,
                &to_rect(r) as *const _,
                &self.brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
        w.clear();
    }

    pub fn fill_rect(&mut self, r: theme::Rect, c: theme::Color) {
        unsafe {
            self.brush.SetColor(&to_d2d(c));
        }
        unsafe {
            self.rt.FillRectangle(&to_rect(r) as *const _, &self.brush);
        }
    }

    pub fn fill_round(&mut self, r: theme::Rect, radius: f32, c: theme::Color) {
        unsafe {
            self.brush.SetColor(&to_d2d(c));
        }
        unsafe {
            self.rt
                .FillRoundedRectangle(&rounded(r, radius), &self.brush);
        }
    }

    pub fn stroke_round(&mut self, r: theme::Rect, radius: f32, c: theme::Color, width: f32) {
        unsafe {
            self.brush.SetColor(&to_d2d(c));
        }
        unsafe {
            self.rt
                .DrawRoundedRectangle(&rounded(r, radius), &self.brush, width, None);
        }
    }

    pub fn line(&mut self, a: Vector2, b: Vector2, c: theme::Color, width: f32) {
        unsafe {
            self.brush.SetColor(&to_d2d(c));
        }
        unsafe {
            self.rt.DrawLine(a, b, &self.brush, width, None);
        }
    }

    pub fn circle(&mut self, center: Vector2, radius: f32, c: theme::Color, stroke: f32) {
        let e = D2D1_ELLIPSE {
            point: center,
            radiusX: radius,
            radiusY: radius,
        };
        unsafe {
            self.brush.SetColor(&to_d2d(c));
        }
        unsafe {
            if stroke > 0.0 {
                self.rt
                    .DrawEllipse(&e as *const _, &self.brush, stroke, None);
            } else {
                self.rt.FillEllipse(&e as *const _, &self.brush);
            }
        }
    }
}
