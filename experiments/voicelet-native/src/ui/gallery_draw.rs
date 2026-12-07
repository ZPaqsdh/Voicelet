//! B3 组件画廊绘制：按钮/开关/复选/单选/分段/下拉/输入示例/表格/热力/Counter/Toast/Modal/Scrollbar。
//! 所有坐标使用 DIP；滚动内容在 viewport clip 内绘制，浮层在 clip 外。

use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE,
};
use windows::Win32::Graphics::DirectWrite::{IDWriteTextFormat, DWRITE_MEASURING_MODE_NATURAL};
use windows_numerics::Vector2;

use super::gallery::{self, GalleryLayout, GalleryState, WidgetId};
use super::render::{draw_simple_text, rounded, to_d2d, to_rect, Renderer};
use super::theme;

impl Renderer {
    pub fn draw_gallery(&mut self, state: &GalleryState) -> anyhow::Result<()> {
        if self.width == 0 || self.height == 0 {
            return Ok(());
        }
        let l = self.begin_frame()?;
        let layout = gallery::layout(
            l.card,
            state.scroll_y,
            state.select_open,
            state.modal_open,
            state.table_rows.len(),
            state.toasts.len(),
        );
        let now = gallery::now_ms();

        self.draw_nav(&l);
        self.draw_header(&layout);
        unsafe {
            self.rt
                .PushAxisAlignedClip(&to_rect(layout.viewport), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
        self.draw_content(&l, &layout, state, now);
        unsafe {
            self.rt.PopAxisAlignedClip();
        }
        self.draw_scrollbar(&layout, state);
        if state.select_open {
            self.draw_select_list(&layout, state);
        }
        self.draw_toasts(&l, &layout, state);
        if state.modal_open {
            self.draw_modal(&l, &layout, state);
        }
        self.end_frame()
    }

    fn draw_header(&mut self, gl: &GalleryLayout) {
        let x = gl.viewport.x;
        let w = gl.viewport.w;
        self.text(
            &self.h1_fmt.clone(),
            "B3 · 原生组件库",
            theme::Rect {
                x,
                y: gl.viewport.y - gallery::HEADER_H + 8.0,
                w,
                h: 34.0,
            },
            theme::TEXT,
        );
        self.text(
            &self.body_fmt.clone(),
            "按钮 / 开关 / 下拉 / 表格 / 热力 / Toast / Modal · 纯 Direct2D 绘制",
            theme::Rect {
                x,
                y: gl.viewport.y - gallery::HEADER_H + 44.0,
                w: w - 180.0,
                h: 22.0,
            },
            theme::MUTED,
        );
        let badge = theme::Rect {
            x: x + w - 148.0,
            y: gl.viewport.y - gallery::HEADER_H + 12.0,
            w: 148.0,
            h: 28.0,
        };
        self.fill_round(badge, 14.0, theme::Color::rgb(238, 242, 255));
        self.text_center(
            &self.center_small_fmt.clone(),
            "组件画廊 · 30%",
            badge,
            theme::ACCENT,
        );
    }

    fn draw_nav(&mut self, l: &theme::Layout) {
        let x = l.card.x + gallery::NAV_W;
        self.line(
            Vector2::new(x, l.card.y + theme::TITLEBAR_H),
            Vector2::new(x, l.card.bottom()),
            theme::BORDER,
            1.0,
        );
        let labels = ["组件画廊", "文本输入", "设置", "历史"];
        let nav = gallery::layout(l.card, 0.0, false, false, 4, 0).nav;
        for (i, r) in nav.iter().enumerate() {
            let active = i == 0;
            if active {
                self.fill_round(*r, 8.0, theme::Color::rgb(238, 242, 255));
                self.fill_rect(
                    theme::Rect {
                        x: r.x,
                        y: r.y + 11.0,
                        w: 3.0,
                        h: 22.0,
                    },
                    theme::ACCENT,
                );
            }
            let color = if active { theme::ACCENT } else { theme::MUTED };
            let icon = theme::Rect {
                x: r.x + 16.0,
                y: r.y + 14.0,
                w: 16.0,
                h: 16.0,
            };
            self.stroke_round(icon, 4.0, color, 1.5);
            match i {
                0 => {
                    self.fill_rect(
                        theme::Rect {
                            x: icon.x + 4.0,
                            y: icon.y + 4.0,
                            w: 8.0,
                            h: 8.0,
                        },
                        color,
                    );
                }
                1 => {
                    self.line(
                        Vector2::new(icon.x + 4.0, icon.y + 5.0),
                        Vector2::new(icon.x + 12.0, icon.y + 5.0),
                        color,
                        1.2,
                    );
                    self.line(
                        Vector2::new(icon.x + 8.0, icon.y + 5.0),
                        Vector2::new(icon.x + 8.0, icon.y + 13.0),
                        color,
                        1.2,
                    );
                }
                2 => {
                    self.circle(Vector2::new(icon.x + 8.0, icon.y + 8.0), 3.0, color, 1.2);
                }
                _ => {
                    self.circle(Vector2::new(icon.x + 8.0, icon.y + 8.0), 5.0, color, 1.2);
                    self.line(
                        Vector2::new(icon.x + 8.0, icon.y + 8.0),
                        Vector2::new(icon.x + 8.0, icon.y + 4.0),
                        color,
                        1.2,
                    );
                }
            }
            self.text(
                &self.body_fmt.clone(),
                labels[i],
                theme::Rect {
                    x: r.x + 44.0,
                    y: r.y + 11.0,
                    w: r.w - 50.0,
                    h: 22.0,
                },
                color,
            );
        }
    }

    fn draw_content(
        &mut self,
        _l: &theme::Layout,
        gl: &GalleryLayout,
        state: &GalleryState,
        now: u64,
    ) {
        let y0 = gl.viewport.y - state.scroll_y;
        let x = gl.viewport.x;
        let w = gl.viewport.w;

        // 分区标题与分隔线。
        self.section(y0 + 2.0, x, w, "按钮与标签");
        self.section(y0 + 108.0, x, w, "表单控件");
        self.section(y0 + 408.0, x, w, "数据与列表");
        self.section(y0 + 888.0, x, w, "浮层与反馈");

        let focused = state.focused();
        self.button(
            &gl.primary,
            "主操作",
            BtnKind::Primary,
            state,
            focused,
            WidgetId::Primary,
        );
        self.button(
            &gl.ghost,
            "次要操作",
            BtnKind::Ghost,
            state,
            focused,
            WidgetId::Ghost,
        );
        self.button(
            &gl.gray,
            "灰色按钮",
            BtnKind::Gray,
            state,
            focused,
            WidgetId::Gray,
        );
        self.button(
            &gl.danger,
            "危险操作",
            BtnKind::Danger,
            state,
            focused,
            WidgetId::Danger,
        );
        self.button(&gl.icon, "", BtnKind::Icon, state, focused, WidgetId::Icon);
        let disabled = theme::Rect {
            x: gl.icon.right() + 12.0,
            y: gl.icon.y,
            w: 96.0,
            h: 34.0,
        };
        self.fill_round(disabled, 8.0, theme::Color::rgb(244, 244, 245));
        self.text_center(&self.center_fmt.clone(), "不可用", disabled, theme::FAINT);

        // Pills / Tag / Keycap。
        let py = y0 + 78.0;
        self.pill(
            theme::Rect {
                x,
                y: py,
                w: 58.0,
                h: 22.0,
            },
            "默认",
            theme::MUTED,
        );
        self.pill(
            theme::Rect {
                x: x + 66.0,
                y: py,
                w: 58.0,
                h: 22.0,
            },
            "强调",
            theme::ACCENT,
        );
        self.pill(
            theme::Rect {
                x: x + 132.0,
                y: py,
                w: 58.0,
                h: 22.0,
            },
            "成功",
            theme::Color::rgb(21, 128, 61),
        );
        self.pill(
            theme::Rect {
                x: x + 198.0,
                y: py,
                w: 58.0,
                h: 22.0,
            },
            "危险",
            theme::Color::rgb(185, 28, 28),
        );
        let keycap = theme::Rect {
            x: x + 272.0,
            y: py,
            w: 44.0,
            h: 22.0,
        };
        self.stroke_round(keycap, 5.0, theme::BORDER, 1.0);
        self.text_center(&self.center_small_fmt.clone(), "⌘ K", keycap, theme::MUTED);

        // 开关。
        self.switch(gl, state, focused);
        // 复选框。
        self.checkbox(
            gl.check_a,
            "自动复制",
            state.check_a,
            state,
            focused,
            WidgetId::CheckA,
        );
        self.checkbox(
            gl.check_b,
            "显示悬浮球",
            state.check_b,
            state,
            focused,
            WidgetId::CheckB,
        );
        // 单选。
        for (i, label) in ["浅色", "深色", "跟随系统"].iter().enumerate() {
            self.radio(
                gl.radios[i],
                label,
                state.radio == i,
                state,
                focused,
                radio_id(i),
            );
        }
        // 分段。
        let seg = theme::Rect {
            x: gl.segs[0].x,
            y: gl.segs[0].y,
            w: gl.segs[2].right() - gl.segs[0].x,
            h: 32.0,
        };
        self.fill_round(seg, 8.0, theme::Color::rgb(238, 238, 242));
        for (i, label) in ["录音", "识别", "完成"].iter().enumerate() {
            let r = gl.segs[i];
            if state.segment == i {
                self.fill_round(
                    theme::Rect {
                        x: r.x + 2.0,
                        y: r.y + 2.0,
                        w: r.w - 4.0,
                        h: r.h - 4.0,
                    },
                    6.0,
                    theme::FIELD_BG,
                );
                self.stroke_round(
                    theme::Rect {
                        x: r.x + 2.0,
                        y: r.y + 2.0,
                        w: r.w - 4.0,
                        h: r.h - 4.0,
                    },
                    6.0,
                    theme::BORDER,
                    1.0,
                );
            }
            self.text_center(
                &self.label_fmt.clone(),
                label,
                r,
                if state.segment == i {
                    theme::TEXT
                } else {
                    theme::MUTED
                },
            );
            if focused == segment_id(i) {
                self.focus_ring(r, 6.0);
            }
        }

        // 下拉框（列表在 clip 外单独画）。
        let hover = state.hover == Some(WidgetId::Select);
        self.fill_round(
            gl.select,
            8.0,
            if hover {
                theme::Color::rgb(252, 252, 253)
            } else {
                theme::FIELD_BG
            },
        );
        self.stroke_round(gl.select, 8.0, theme::BORDER, 1.0);
        self.text(
            &self.body_fmt.clone(),
            gallery::SELECT_OPTIONS[state.select_index],
            theme::Rect {
                x: gl.select.x + 12.0,
                y: gl.select.y + 9.0,
                w: gl.select.w - 36.0,
                h: 20.0,
            },
            theme::TEXT,
        );
        self.chevron(Vector2::new(gl.select.right() - 18.0, gl.select.y + 16.0));
        if focused == WidgetId::Select {
            self.focus_ring(gl.select, 8.0);
        }
        self.text(
            &self.caption_fmt.clone(),
            "点击展开 · ↑↓ 选择 · Enter 确认",
            theme::Rect {
                x: gl.select.x,
                y: gl.select.y - 20.0,
                w: 320.0,
                h: 16.0,
            },
            theme::FAINT,
        );

        // TextInput 示例（完整输入在 B2 页，点击进入）。
        let hover = state.hover == Some(WidgetId::TextDemo);
        self.fill_round(
            gl.text_demo,
            8.0,
            if hover {
                theme::Color::rgb(252, 252, 253)
            } else {
                theme::FIELD_BG
            },
        );
        self.stroke_round(gl.text_demo, 8.0, theme::BORDER, 1.0);
        self.text(
            &self.body_fmt.clone(),
            "MiniVoco 原生输入",
            theme::Rect {
                x: gl.text_demo.x + 12.0,
                y: gl.text_demo.y + 9.0,
                w: gl.text_demo.w - 120.0,
                h: 20.0,
            },
            theme::TEXT,
        );
        self.text_center(
            &self.center_small_fmt.clone(),
            "B2 LIVE →",
            theme::Rect {
                x: gl.text_demo.right() - 92.0,
                y: gl.text_demo.y + 11.0,
                w: 78.0,
                h: 18.0,
            },
            theme::ACCENT,
        );
        if focused == WidgetId::TextDemo {
            self.focus_ring(gl.text_demo, 8.0);
        }
        self.text(
            &self.caption_fmt.clone(),
            "TextInput：光标/选区/IME/剪贴板已在 B2 验证，点此进入",
            theme::Rect {
                x: gl.text_demo.x,
                y: gl.text_demo.y - 20.0,
                w: 520.0,
                h: 16.0,
            },
            theme::FAINT,
        );

        // 表格。
        self.table(gl, state);
        // 热力图。
        self.heatmap(gl);
        // Counter。
        self.counter(gl, state, now);

        // 浮层触发按钮。
        self.button(
            &gl.toast_btn,
            "显示 Toast",
            BtnKind::Ghost,
            state,
            focused,
            WidgetId::ToastBtn,
        );
        self.button(
            &gl.modal_btn,
            "打开 Modal",
            BtnKind::Gray,
            state,
            focused,
            WidgetId::ModalBtn,
        );
        self.text(
            &self.caption_fmt.clone(),
            "Toast 2.5s 自动消失；Modal 内 Tab 切换、Esc 关闭",
            theme::Rect {
                x: gl.modal_btn.right() + 16.0,
                y: gl.modal_btn.y + 9.0,
                w: 360.0,
                h: 18.0,
            },
            theme::FAINT,
        );

        // 内容底部留白。
        self.fill_rect(
            theme::Rect {
                x,
                y: y0 + 980.0,
                w: 1.0,
                h: 1.0,
            },
            theme::CARD_BG,
        );
    }

    fn section(&mut self, y: f32, x: f32, w: f32, title: &str) {
        self.text(
            &self.h2_fmt.clone(),
            title,
            theme::Rect { x, y, w, h: 24.0 },
            theme::TEXT,
        );
        self.line(
            Vector2::new(x, y + 32.0),
            Vector2::new(x + w - 16.0, y + 32.0),
            theme::BORDER,
            1.0,
        );
    }

    fn button(
        &mut self,
        r: &theme::Rect,
        label: &str,
        kind: BtnKind,
        state: &GalleryState,
        focused: WidgetId,
        id: WidgetId,
    ) {
        let hovered = state.hover == Some(id);
        let pressed = state.pressed == Some(id);
        let (bg, fg) = match kind {
            BtnKind::Primary => (
                if hovered {
                    theme::Color::rgb(59, 130, 246)
                } else {
                    theme::ACCENT
                },
                theme::Color::rgb(255, 255, 255),
            ),
            BtnKind::Ghost => (
                if hovered {
                    theme::Color::rgb(244, 244, 246)
                } else {
                    theme::FIELD_BG
                },
                theme::TEXT,
            ),
            BtnKind::Gray => (
                if hovered {
                    theme::Color::rgb(236, 236, 239)
                } else {
                    theme::Color::rgb(244, 244, 245)
                },
                theme::TEXT,
            ),
            BtnKind::Danger => (
                if hovered {
                    theme::Color::rgb(239, 68, 68)
                } else {
                    theme::Color::rgb(220, 38, 38)
                },
                theme::Color::rgb(255, 255, 255),
            ),
            BtnKind::Icon => (
                if hovered {
                    theme::Color::rgb(236, 236, 239)
                } else {
                    theme::Color::rgb(244, 244, 245)
                },
                theme::TEXT,
            ),
        };
        let rr = theme::Rect {
            x: r.x,
            y: r.y + if pressed { 1.0 } else { 0.0 },
            w: r.w,
            h: r.h,
        };
        self.fill_round(rr, 8.0, bg);
        if matches!(kind, BtnKind::Ghost) {
            self.stroke_round(rr, 8.0, theme::BORDER, 1.0);
        }
        if kind == BtnKind::Icon {
            self.line(
                Vector2::new(rr.x + 13.0, rr.y + 17.0),
                Vector2::new(rr.x + 25.0, rr.y + 17.0),
                fg,
                1.6,
            );
            self.line(
                Vector2::new(rr.x + 19.0, rr.y + 11.0),
                Vector2::new(rr.x + 19.0, rr.y + 23.0),
                fg,
                1.6,
            );
        } else {
            self.text_center(&self.center_fmt.clone(), label, rr, fg);
        }
        if focused == id {
            self.focus_ring(*r, 8.0);
        }
    }

    fn pill(&mut self, r: theme::Rect, label: &str, color: theme::Color) {
        self.fill_round(
            r,
            11.0,
            theme::Color {
                r: color.r,
                g: color.g,
                b: color.b,
                a: 0.10,
            },
        );
        self.text_center(&self.center_small_fmt.clone(), label, r, color);
    }

    fn switch(&mut self, gl: &GalleryLayout, state: &GalleryState, focused: WidgetId) {
        let r = gl.switch;
        let track = theme::Rect {
            x: r.x,
            y: r.y + 2.0,
            w: 38.0,
            h: 22.0,
        };
        let bg = if state.switch_on {
            theme::ACCENT
        } else {
            theme::Color::rgb(212, 212, 216)
        };
        self.fill_round(track, 11.0, bg);
        let kx = if state.switch_on {
            track.x + 18.0
        } else {
            track.x + 2.0
        };
        self.circle(
            Vector2::new(kx + 9.0, track.y + 11.0),
            9.0,
            theme::Color::rgb(255, 255, 255),
            0.0,
        );
        self.text(
            &self.body_fmt.clone(),
            "开机自启",
            theme::Rect {
                x: r.x + 52.0,
                y: r.y + 3.0,
                w: r.w - 56.0,
                h: 22.0,
            },
            theme::TEXT,
        );
        if focused == WidgetId::Switch {
            self.focus_ring(
                theme::Rect {
                    x: r.x,
                    y: r.y,
                    w: 150.0,
                    h: 26.0,
                },
                8.0,
            );
        }
    }

    fn checkbox(
        &mut self,
        r: theme::Rect,
        label: &str,
        checked: bool,
        state: &GalleryState,
        focused: WidgetId,
        id: WidgetId,
    ) {
        let box_r = theme::Rect {
            x: r.x,
            y: r.y + 3.0,
            w: 18.0,
            h: 18.0,
        };
        if checked {
            self.fill_round(box_r, 4.0, theme::ACCENT);
            self.path_check(
                box_r.x + 4.0,
                box_r.y + 9.0,
                box_r.x + 8.0,
                box_r.y + 13.0,
                box_r.x + 14.0,
                box_r.y + 6.0,
            );
        } else {
            self.stroke_round(box_r, 4.0, theme::BORDER, 1.2);
        }
        self.text(
            &self.body_fmt.clone(),
            label,
            theme::Rect {
                x: r.x + 26.0,
                y: r.y + 1.0,
                w: r.w - 26.0,
                h: 22.0,
            },
            theme::TEXT,
        );
        if focused == id {
            self.focus_ring(
                theme::Rect {
                    x: r.x,
                    y: r.y,
                    w: r.w,
                    h: 24.0,
                },
                6.0,
            );
        }
        let _ = state;
    }

    fn radio(
        &mut self,
        r: theme::Rect,
        label: &str,
        selected: bool,
        state: &GalleryState,
        focused: WidgetId,
        id: WidgetId,
    ) {
        let c = Vector2::new(r.x + 9.0, r.y + 12.0);
        if selected {
            self.circle(c, 8.0, theme::ACCENT, 0.0);
            self.circle(c, 3.2, theme::Color::rgb(255, 255, 255), 0.0);
        } else {
            self.circle(c, 8.0, theme::Color::rgb(255, 255, 255), 0.0);
            self.circle(c, 8.0, theme::Color::rgb(212, 212, 216), 1.2);
        }
        self.text(
            &self.body_fmt.clone(),
            label,
            theme::Rect {
                x: r.x + 24.0,
                y: r.y + 1.0,
                w: r.w - 24.0,
                h: 22.0,
            },
            theme::TEXT,
        );
        if focused == id {
            self.focus_ring(
                theme::Rect {
                    x: r.x,
                    y: r.y,
                    w: r.w,
                    h: 24.0,
                },
                6.0,
            );
        }
        let _ = state;
    }

    pub(super) fn chevron(&mut self, p: Vector2) {
        self.line(
            Vector2::new(p.X - 4.0, p.Y - 2.0),
            Vector2::new(p.X, p.Y + 2.0),
            theme::MUTED,
            1.4,
        );
        self.line(
            Vector2::new(p.X, p.Y + 2.0),
            Vector2::new(p.X + 4.0, p.Y - 2.0),
            theme::MUTED,
            1.4,
        );
    }

    fn table(&mut self, gl: &GalleryLayout, state: &GalleryState) {
        let r = gl.table;
        self.fill_round(r, 10.0, theme::FIELD_BG);
        self.stroke_round(r, 10.0, theme::BORDER, 1.0);
        self.text(
            &self.label_fmt.clone(),
            "最近识别",
            theme::Rect {
                x: r.x + 16.0,
                y: r.y + 12.0,
                w: 120.0,
                h: 20.0,
            },
            theme::TEXT,
        );
        self.text(
            &self.caption_fmt.clone(),
            &format!("{} 条 · 查看全部 →", state.table_rows.len()),
            theme::Rect {
                x: r.right() - 150.0,
                y: r.y + 14.0,
                w: 134.0,
                h: 18.0,
            },
            theme::ACCENT,
        );
        self.line(
            Vector2::new(r.x + 16.0, r.y + 36.0),
            Vector2::new(r.right() - 16.0, r.y + 36.0),
            theme::BORDER,
            1.0,
        );
        if state.table_rows.is_empty() {
            self.text_center(
                &self.body_fmt.clone(),
                "暂无识别记录",
                theme::Rect {
                    x: r.x,
                    y: r.y + 70.0,
                    w: r.w,
                    h: 40.0,
                },
                theme::FAINT,
            );
            return;
        }
        for (i, row) in state.table_rows.iter().enumerate().take(4) {
            let ry = r.y + 40.0 + i as f32 * 34.0;
            let row_r = theme::Rect {
                x: r.x + 8.0,
                y: ry,
                w: r.w - 16.0,
                h: 30.0,
            };
            if state.delete_confirm == Some(i) {
                self.fill_round(row_r, 6.0, theme::Color::rgb(254, 242, 242));
            } else if i % 2 == 1 {
                self.fill_rect(row_r, theme::Color::rgb(252, 252, 253));
            }
            self.text(
                &self.status_fmt.clone(),
                &row.text,
                theme::Rect {
                    x: row_r.x + 8.0,
                    y: ry + 7.0,
                    w: row_r.w - 160.0,
                    h: 18.0,
                },
                theme::TEXT,
            );
            self.text_center(
                &self.caption_fmt.clone(),
                &row.time,
                theme::Rect {
                    x: row_r.right() - 120.0,
                    y: ry + 8.0,
                    w: 58.0,
                    h: 16.0,
                },
                theme::FAINT,
            );
            if let Some(d) = gl.deletes[i] {
                self.trash(d);
            }
            if state.delete_confirm == Some(i) {
                let (cancel, confirm) = gallery::delete_buttons(r, i);
                self.fill_round(cancel, 5.0, theme::Color::rgb(244, 244, 245));
                self.text_center(&self.center_small_fmt.clone(), "取消", cancel, theme::MUTED);
                self.fill_round(confirm, 5.0, theme::Color::rgb(220, 38, 38));
                self.text_center(
                    &self.center_small_fmt.clone(),
                    "删除",
                    confirm,
                    theme::Color::rgb(255, 255, 255),
                );
            }
        }
    }

    fn heatmap(&mut self, gl: &GalleryLayout) {
        let r = gl.heatmap;
        self.text(
            &self.label_fmt.clone(),
            "52 周热力图 · 示例 26 周",
            theme::Rect {
                x: r.x,
                y: r.y,
                w: 300.0,
                h: 20.0,
            },
            theme::TEXT,
        );
        let cell = 10.0;
        let gap = 3.0;
        let ox = r.x;
        let oy = r.y + 26.0;
        for week in 0..26 {
            for day in 0..7 {
                let v = ((week * 7 + day) * 37 % 5) as usize;
                let c = match v {
                    0 => theme::Color::rgb(236, 253, 245),
                    1 => theme::Color::rgb(209, 250, 229),
                    2 => theme::Color::rgb(167, 243, 208),
                    3 => theme::Color::rgb(52, 211, 153),
                    _ => theme::Color::rgb(4, 120, 87),
                };
                self.fill_round(
                    theme::Rect {
                        x: ox + week as f32 * (cell + gap),
                        y: oy + day as f32 * (cell + gap),
                        w: cell,
                        h: cell,
                    },
                    2.0,
                    c,
                );
            }
        }
        self.text(
            &self.caption_fmt.clone(),
            "少 ▢▢▢ 多",
            theme::Rect {
                x: ox + 26.0 * (cell + gap) + 12.0,
                y: oy + 30.0,
                w: 100.0,
                h: 16.0,
            },
            theme::FAINT,
        );
    }

    fn counter(&mut self, gl: &GalleryLayout, state: &GalleryState, now: u64) {
        let r = gl.counter;
        self.text(
            &self.big_fmt.clone(),
            &state.counter_display(now).to_string(),
            theme::Rect {
                x: r.x,
                y: r.y,
                w: 150.0,
                h: 44.0,
            },
            theme::TEXT,
        );
        self.text(
            &self.caption_fmt.clone(),
            "累计上屏字数 · Counter",
            theme::Rect {
                x: r.x,
                y: r.y + 46.0,
                w: 220.0,
                h: 16.0,
            },
            theme::FAINT,
        );
        let btn = theme::Rect {
            x: r.x + 180.0,
            y: r.y + 8.0,
            w: 104.0,
            h: 34.0,
        };
        self.fill_round(btn, 8.0, theme::Color::rgb(244, 244, 245));
        self.text_center(&self.center_fmt.clone(), "刷新 +37", btn, theme::TEXT);
        if state.focused() == WidgetId::Counter {
            self.focus_ring(
                theme::Rect {
                    x: r.x,
                    y: r.y,
                    w: 292.0,
                    h: 64.0,
                },
                8.0,
            );
        }
    }

    fn draw_select_list(&mut self, gl: &GalleryLayout, state: &GalleryState) {
        let first = gl.select_options[0];
        let list = theme::Rect {
            x: first.x,
            y: first.y,
            w: first.w,
            h: 96.0,
        };
        self.fill_round(list.expand(2.0), 8.0, theme::Color::rgba(0, 0, 0, 0.08));
        self.fill_round(list, 8.0, theme::FIELD_BG);
        self.stroke_round(list, 8.0, theme::BORDER, 1.0);
        for (i, opt) in gl.select_options.iter().enumerate() {
            if i == state.select_index {
                self.fill_round(
                    theme::Rect {
                        x: opt.x + 2.0,
                        y: opt.y + 2.0,
                        w: opt.w - 4.0,
                        h: opt.h - 4.0,
                    },
                    5.0,
                    theme::Color::rgb(238, 242, 255),
                );
            }
            self.text(
                &self.body_fmt.clone(),
                gallery::SELECT_OPTIONS[i],
                theme::Rect {
                    x: opt.x + 12.0,
                    y: opt.y + 7.0,
                    w: opt.w - 40.0,
                    h: 20.0,
                },
                if i == state.select_index {
                    theme::ACCENT
                } else {
                    theme::TEXT
                },
            );
            if i == state.select_index {
                self.path_check(
                    opt.right() - 22.0,
                    opt.y + 16.0,
                    opt.right() - 18.0,
                    opt.y + 20.0,
                    opt.right() - 10.0,
                    opt.y + 12.0,
                );
            }
        }
    }

    fn draw_scrollbar(&mut self, gl: &GalleryLayout, state: &GalleryState) {
        let _ = state;
        self.fill_round(gl.scrollbar, 4.0, theme::Color::rgba(0, 0, 0, 0.04));
        self.fill_round(gl.thumb, 2.0, theme::Color::rgba(0, 0, 0, 0.18));
    }

    fn draw_toasts(&mut self, l: &theme::Layout, gl: &GalleryLayout, state: &GalleryState) {
        for (i, toast) in state.toasts.iter().enumerate().take(3) {
            let r = theme::Rect {
                x: l.card.right() - 324.0,
                y: l.card.y + theme::TITLEBAR_H + 14.0 + i as f32 * 54.0,
                w: 300.0,
                h: 46.0,
            };
            self.fill_round(r.expand(3.0), 10.0, theme::Color::rgba(0, 0, 0, 0.10));
            self.fill_round(r, 9.0, theme::FIELD_BG);
            self.stroke_round(r, 9.0, theme::BORDER, 1.0);
            self.fill_round(
                theme::Rect {
                    x: r.x,
                    y: r.y + 8.0,
                    w: 3.0,
                    h: 30.0,
                },
                1.5,
                theme::ACCENT,
            );
            self.text(
                &self.status_fmt.clone(),
                &toast.text,
                theme::Rect {
                    x: r.x + 14.0,
                    y: r.y + 14.0,
                    w: r.w - 48.0,
                    h: 18.0,
                },
                theme::TEXT,
            );
            let c = gl.toast_closes[i];
            let cx = c.x + 9.0;
            let cy = c.y + 9.0;
            self.line(
                Vector2::new(cx - 4.0, cy - 4.0),
                Vector2::new(cx + 4.0, cy + 4.0),
                theme::FAINT,
                1.3,
            );
            self.line(
                Vector2::new(cx + 4.0, cy - 4.0),
                Vector2::new(cx - 4.0, cy + 4.0),
                theme::FAINT,
                1.3,
            );
        }
    }

    fn draw_modal(&mut self, l: &theme::Layout, gl: &GalleryLayout, state: &GalleryState) {
        let overlay = theme::Rect {
            x: l.card.x,
            y: l.card.y + theme::TITLEBAR_H,
            w: l.card.w,
            h: l.card.h - theme::TITLEBAR_H,
        };
        self.fill_rect(overlay, theme::Color::rgba(0, 0, 0, 0.35));
        let w = 420.0;
        let h = 220.0;
        let r = theme::Rect {
            x: l.card.x + (l.card.w - w) * 0.5,
            y: l.card.y + (l.card.h - h) * 0.5,
            w,
            h,
        };
        self.fill_round(r.expand(6.0), 16.0, theme::Color::rgba(0, 0, 0, 0.18));
        self.fill_round(r, 12.0, theme::FIELD_BG);
        self.stroke_round(r, 12.0, theme::BORDER, 1.0);
        self.text(
            &self.h2_fmt.clone(),
            "确认操作",
            theme::Rect {
                x: r.x + 24.0,
                y: r.y + 22.0,
                w: r.w - 48.0,
                h: 28.0,
            },
            theme::TEXT,
        );
        self.text(
            &self.body_fmt.clone(),
            "这是原生 Modal：Tab 在按钮间切换，Esc 关闭。",
            theme::Rect {
                x: r.x + 24.0,
                y: r.y + 62.0,
                w: r.w - 48.0,
                h: 42.0,
            },
            theme::MUTED,
        );
        self.fill_round(gl.modal_cancel, 8.0, theme::Color::rgb(244, 244, 245));
        self.text_center(
            &self.center_fmt.clone(),
            "取消",
            gl.modal_cancel,
            theme::TEXT,
        );
        self.fill_round(gl.modal_confirm, 8.0, theme::ACCENT);
        self.text_center(
            &self.center_fmt.clone(),
            "确认",
            gl.modal_confirm,
            theme::Color::rgb(255, 255, 255),
        );
        if state.modal_focus == 0 {
            self.focus_ring(gl.modal_cancel, 8.0);
        } else {
            self.focus_ring(gl.modal_confirm, 8.0);
        }
    }

    // ---- 基础绘制 ----

    pub(super) fn text(
        &mut self,
        fmt: &IDWriteTextFormat,
        s: &str,
        r: theme::Rect,
        c: theme::Color,
    ) {
        unsafe {
            self.brush.SetColor(&to_d2d(c));
        }
        draw_simple_text(&self.rt, &self.brush, fmt, s, &to_rect(r));
    }

    pub(super) fn text_center(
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

    pub(super) fn fill_rect(&mut self, r: theme::Rect, c: theme::Color) {
        unsafe {
            self.brush.SetColor(&to_d2d(c));
        }
        unsafe {
            self.rt.FillRectangle(&to_rect(r) as *const _, &self.brush);
        }
    }

    pub(super) fn fill_round(&mut self, r: theme::Rect, radius: f32, c: theme::Color) {
        unsafe {
            self.brush.SetColor(&to_d2d(c));
        }
        unsafe {
            self.rt
                .FillRoundedRectangle(&rounded(r, radius), &self.brush);
        }
    }

    pub(super) fn stroke_round(
        &mut self,
        r: theme::Rect,
        radius: f32,
        c: theme::Color,
        width: f32,
    ) {
        unsafe {
            self.brush.SetColor(&to_d2d(c));
        }
        unsafe {
            self.rt
                .DrawRoundedRectangle(&rounded(r, radius), &self.brush, width, None);
        }
    }

    pub(super) fn line(&mut self, a: Vector2, b: Vector2, c: theme::Color, width: f32) {
        unsafe {
            self.brush.SetColor(&to_d2d(c));
        }
        unsafe {
            self.rt.DrawLine(a, b, &self.brush, width, None);
        }
    }

    pub(super) fn circle(&mut self, center: Vector2, radius: f32, c: theme::Color, stroke: f32) {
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

    pub(super) fn focus_ring(&mut self, r: theme::Rect, radius: f32) {
        let rr = theme::Rect {
            x: r.x - 2.0,
            y: r.y - 2.0,
            w: r.w + 4.0,
            h: r.h + 4.0,
        };
        self.stroke_round(rr, radius + 2.0, theme::ACCENT, 1.5);
    }

    pub(super) fn path_check(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x3: f32, y3: f32) {
        self.line(
            Vector2::new(x1, y1),
            Vector2::new(x2, y2),
            theme::Color::rgb(255, 255, 255),
            1.6,
        );
        self.line(
            Vector2::new(x2, y2),
            Vector2::new(x3, y3),
            theme::Color::rgb(255, 255, 255),
            1.6,
        );
    }

    fn trash(&mut self, r: theme::Rect) {
        let c = theme::MUTED;
        self.line(
            Vector2::new(r.x + 7.0, r.y + 7.0),
            Vector2::new(r.x + 19.0, r.y + 7.0),
            c,
            1.3,
        );
        self.line(
            Vector2::new(r.x + 10.0, r.y + 5.0),
            Vector2::new(r.x + 16.0, r.y + 5.0),
            c,
            1.3,
        );
        self.stroke_round(
            theme::Rect {
                x: r.x + 8.0,
                y: r.y + 10.0,
                w: 10.0,
                h: 10.0,
            },
            2.0,
            c,
            1.2,
        );
        self.line(
            Vector2::new(r.x + 11.0, r.y + 13.0),
            Vector2::new(r.x + 11.0, r.y + 17.0),
            c,
            1.0,
        );
        self.line(
            Vector2::new(r.x + 15.0, r.y + 13.0),
            Vector2::new(r.x + 15.0, r.y + 17.0),
            c,
            1.0,
        );
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BtnKind {
    Primary,
    Ghost,
    Gray,
    Danger,
    Icon,
}

fn radio_id(i: usize) -> WidgetId {
    match i {
        0 => WidgetId::Radio1,
        1 => WidgetId::Radio2,
        _ => WidgetId::Radio3,
    }
}

fn segment_id(i: usize) -> WidgetId {
    match i {
        0 => WidgetId::Seg1,
        1 => WidgetId::Seg2,
        _ => WidgetId::Seg3,
    }
}
