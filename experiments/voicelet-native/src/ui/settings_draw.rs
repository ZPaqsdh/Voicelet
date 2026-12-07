//! B4.1 通用设置页绘制：标题栏/侧栏/四组卡片。所有坐标 DIP，严格按 `app/ui/index.html`。

use windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE;
use windows_numerics::Vector2;

use super::render::Renderer;
use super::settings::{self, SettingsLayout, SettingsState};
use super::theme;

impl Renderer {
    pub fn draw_settings(&mut self, state: &SettingsState) -> anyhow::Result<()> {
        if self.width == 0 || self.height == 0 {
            return Ok(());
        }
        let l = self.begin_frame()?;
        let gl = settings::layout(l.card, state.scroll_y);
        self.draw_settings_titlebar(&l, state);
        self.draw_settings_sidebar(&l, &gl);
        unsafe {
            self.rt.PushAxisAlignedClip(
                &super::render::to_rect(gl.viewport),
                D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            );
        }
        self.draw_settings_content(&gl, state);
        unsafe {
            self.rt.PopAxisAlignedClip();
        }
        self.draw_settings_scrollbar(&gl);
        self.end_frame()
    }

    fn draw_settings_titlebar(&mut self, l: &theme::Layout, state: &SettingsState) {
        // 原版标题栏是白底；覆盖 begin_frame 的通用标题。
        let radius = if self.full_bleed { 0.0 } else { theme::RADIUS };
        self.fill_round(
            theme::Rect {
                x: l.card.x,
                y: l.card.y,
                w: l.card.w,
                h: theme::TITLEBAR_H + 12.0,
            },
            radius,
            theme::WHITE,
        );
        self.fill_rect(
            theme::Rect {
                x: l.card.x,
                y: l.card.y + theme::TITLEBAR_H,
                w: l.card.w,
                h: 12.0,
            },
            theme::WHITE,
        );
        self.line(
            Vector2::new(l.card.x, l.card.y + theme::TITLEBAR_H + 0.5),
            Vector2::new(l.card.right(), l.card.y + theme::TITLEBAR_H + 0.5),
            theme::BORDER,
            1.0,
        );

        let logo = theme::Rect {
            x: l.card.x + 16.0,
            y: l.card.y + 10.0,
            w: 26.0,
            h: 26.0,
        };
        self.fill_round(logo, 8.0, theme::PRIMARY);
        self.mic_icon(
            theme::Rect {
                x: logo.x + 7.0,
                y: logo.y + 5.0,
                w: 12.0,
                h: 16.0,
            },
            theme::PRIMARY_FG,
        );
        self.text(
            &self.set_name.clone(),
            "MiniVoco",
            theme::Rect {
                x: logo.right() + 10.0,
                y: l.card.y + 13.0,
                w: 120.0,
                h: 20.0,
            },
            theme::TEXT,
        );

        // 状态胶囊从右往左排。
        let mut right = l.min.x - 14.0;
        let y = l.card.y + 10.0;
        right = self.status_pill(
            right,
            100.0,
            y,
            &state.model.status_hotkey(),
            false,
            false,
            false,
        );
        right = self.status_pill(
            right,
            76.0,
            y,
            &state.model.device_short,
            false,
            false,
            false,
        );
        right = self.status_pill(right, 54.0, y, &state.model.compute, true, false, false);
        right = self.status_pill(right, 122.0, y, &state.model.engine, false, false, false);
        let ready_left = self.status_pill(right, 56.0, y, "就绪", false, false, true);
        for row in 0..3 {
            for col in 0..4 {
                self.circle(
                    Vector2::new(
                        ready_left - 18.0 + col as f32 * 5.0,
                        y + 8.0 + row as f32 * 5.0,
                    ),
                    1.4,
                    theme::Color::rgb(228, 228, 231),
                    0.0,
                );
            }
        }

        // 窗口按钮（覆盖通用按钮）。
        self.window_button(&l.min, 0);
        self.window_button(&l.max, 1);
        self.window_button(&l.close, 2);
    }

    fn status_pill(
        &mut self,
        right: f32,
        width: f32,
        y: f32,
        label: &str,
        grey: bool,
        _unused2: bool,
        ready: bool,
    ) -> f32 {
        let x = right - width;
        let r = theme::Rect {
            x,
            y,
            w: width,
            h: 26.0,
        };
        if ready {
            self.fill_round(r, 13.0, theme::OK_BG);
            self.stroke_round(r, 13.0, theme::OK_BORDER, 1.0);
            self.circle(Vector2::new(r.x + 11.0, r.y + 13.0), 3.0, theme::OK, 0.0);
            self.text(
                &self.set_pill.clone(),
                label,
                theme::Rect {
                    x: r.x + 18.0,
                    y: r.y + 5.0,
                    w: 34.0,
                    h: 16.0,
                },
                theme::OK,
            );
        } else {
            self.fill_round(r, 13.0, if grey { theme::ACCENT_UI } else { theme::WHITE });
            self.crisp_stroke(r, 13.0, theme::BORDER);
            self.text_center(
                &self.set_pill_c.clone(),
                label,
                theme::Rect {
                    x: r.x + 4.0,
                    y: r.y,
                    w: width - 8.0,
                    h: 26.0,
                },
                theme::TEXT,
            );
        }
        x - 6.0
    }

    fn window_button(&mut self, r: &theme::Rect, kind: u8) {
        // 原版按钮透明；图标 1.3px 线。
        let cx = r.x + r.w * 0.5;
        let cy = r.y + r.h * 0.5;
        match kind {
            0 => self.line(
                Vector2::new(cx - 5.0, cy),
                Vector2::new(cx + 5.0, cy),
                theme::MUTED,
                1.3,
            ),
            1 => self.stroke_round(
                theme::Rect {
                    x: cx - 4.0,
                    y: cy - 4.0,
                    w: 8.0,
                    h: 8.0,
                },
                1.0,
                theme::MUTED,
                1.3,
            ),
            _ => {
                self.line(
                    Vector2::new(cx - 4.0, cy - 4.0),
                    Vector2::new(cx + 4.0, cy + 4.0),
                    theme::MUTED,
                    1.3,
                );
                self.line(
                    Vector2::new(cx + 4.0, cy - 4.0),
                    Vector2::new(cx - 4.0, cy + 4.0),
                    theme::MUTED,
                    1.3,
                );
            }
        }
    }

    fn draw_settings_sidebar(&mut self, l: &theme::Layout, gl: &SettingsLayout) {
        let side = theme::Rect {
            x: l.card.x,
            y: l.card.y + theme::TITLEBAR_H,
            w: settings::SIDEBAR_W - 1.0,
            h: l.card.h - theme::TITLEBAR_H,
        };
        self.fill_rect(side, theme::SIDE);
        self.line(
            Vector2::new(side.right() + 0.5, side.y),
            Vector2::new(side.right() + 0.5, side.bottom()),
            theme::BORDER,
            1.0,
        );
        let labels = ["通用设置", "识别历史", "热词与纠错", "关于"];
        for (i, r) in gl.nav.iter().enumerate() {
            let active = i == 0;
            if active {
                self.fill_round(*r, 8.0, theme::ACCENT_UI);
                self.fill_rect(
                    theme::Rect {
                        x: l.card.x + 2.0,
                        y: r.y + 8.0,
                        w: 3.0,
                        h: 22.0,
                    },
                    theme::PRIMARY,
                );
            }
            let color = if active { theme::TEXT } else { theme::MUTED };
            self.nav_icon(
                i,
                theme::Rect {
                    x: r.x + 10.0,
                    y: r.y + 11.0,
                    w: 16.0,
                    h: 16.0,
                },
                color,
            );
            self.text(
                &(if active {
                    self.set_h3.clone()
                } else {
                    self.set_body.clone()
                }),
                labels[i],
                theme::Rect {
                    x: r.x + 36.0,
                    y: r.y + 7.0,
                    w: r.w - 40.0,
                    h: 22.0,
                },
                color,
            );
        }
    }

    fn nav_icon(&mut self, kind: usize, r: theme::Rect, c: theme::Color) {
        match kind {
            0 => {
                for (i, y) in [4.0f32, 8.0, 12.0].iter().enumerate() {
                    self.line(
                        Vector2::new(r.x + 2.0, r.y + y),
                        Vector2::new(r.x + 14.0, r.y + y),
                        c,
                        1.3,
                    );
                    let x = if i % 2 == 0 { r.x + 5.0 } else { r.x + 10.0 };
                    self.circle(Vector2::new(x, r.y + y), 1.6, c, 0.0);
                }
            }
            1 => {
                self.circle(Vector2::new(r.x + 8.0, r.y + 8.0), 6.0, c, 1.4);
                self.line(
                    Vector2::new(r.x + 8.0, r.y + 8.0),
                    Vector2::new(r.x + 8.0, r.y + 4.0),
                    c,
                    1.2,
                );
                self.line(
                    Vector2::new(r.x + 8.0, r.y + 8.0),
                    Vector2::new(r.x + 11.0, r.y + 9.0),
                    c,
                    1.2,
                );
            }
            2 => {
                self.line(
                    Vector2::new(r.x + 8.0, r.y + 2.0),
                    Vector2::new(r.x + 8.0, r.y + 14.0),
                    c,
                    1.2,
                );
                self.line(
                    Vector2::new(r.x + 2.0, r.y + 8.0),
                    Vector2::new(r.x + 14.0, r.y + 8.0),
                    c,
                    1.2,
                );
                self.line(
                    Vector2::new(r.x + 4.0, r.y + 4.0),
                    Vector2::new(r.x + 12.0, r.y + 12.0),
                    c,
                    1.0,
                );
            }
            _ => {
                self.circle(Vector2::new(r.x + 8.0, r.y + 8.0), 6.5, c, 1.3);
                self.line(
                    Vector2::new(r.x + 8.0, r.y + 6.5),
                    Vector2::new(r.x + 8.0, r.y + 11.0),
                    c,
                    1.5,
                );
                self.circle(Vector2::new(r.x + 8.0, r.y + 4.2), 1.0, c, 0.0);
            }
        }
    }

    fn draw_settings_content(&mut self, gl: &SettingsLayout, state: &SettingsState) {
        self.text(
            &self.set_h2.clone(),
            "通用设置",
            theme::Rect {
                x: gl.page_head.x,
                y: gl.page_head.y + 5.0,
                w: gl.page_head.w,
                h: 24.0,
            },
            theme::TEXT,
        );
        self.text(
            &self.set_sub.clone(),
            "改动即时生效并自动保存到本机 config.json",
            theme::Rect {
                x: gl.page_head.x,
                y: gl.page_head.y + 32.0,
                w: gl.page_head.w,
                h: 18.0,
            },
            theme::MUTED,
        );

        for g in gl.groups.iter() {
            self.fill_round(*g, settings::GROUP_RADIUS, theme::WHITE);
            self.crisp_stroke(*g, settings::GROUP_RADIUS, theme::BORDER);
        }

        let g1 = gl.groups[0];
        let g2 = gl.groups[1];
        let g3 = gl.groups[2];
        let g4 = gl.groups[3];
        let lx = g1.x + settings::GROUP_PAD;
        let ctrl_x = gl.hotkey_keycap.x;

        // ---- 触发热键 ----
        self.keyboard_icon(theme::Rect {
            x: lx,
            y: g1.y + 18.0,
            w: 16.0,
            h: 16.0,
        });
        self.text(
            &self.set_h3.clone(),
            "触发热键",
            theme::Rect {
                x: lx + 23.0,
                y: g1.y + 19.0,
                w: 70.0,
                h: 20.0,
            },
            theme::TEXT,
        );
        self.text(
            &self.set_tag.clone(),
            "全局生效 · 支持任意单键与组合键",
            theme::Rect {
                x: g1.x + 101.0,
                y: g1.y + 21.0,
                w: 320.0,
                h: 16.0,
            },
            theme::FAINT,
        );
        self.row_label_center(
            theme::Rect {
                x: lx,
                y: gl.record_btn.y,
                w: 110.0,
                h: gl.record_btn.h,
            },
            "当前热键",
        );
        self.keycap(gl.hotkey_keycap, &state.model.hotkey_label);
        self.ghost_button(
            gl.record_btn,
            if state.recording {
                "按下任意键…"
            } else {
                "录制新热键"
            },
        );
        self.text(
            &self.set_small.clone(),
            "点击后按下任意键或组合键，Esc 取消",
            theme::Rect {
                x: gl.record_btn.right() + 12.0,
                y: g1.y + 59.0,
                w: 300.0,
                h: 18.0,
            },
            theme::FAINT,
        );
        self.row_label_center(
            theme::Rect {
                x: lx,
                y: g1.y + 97.0,
                w: 110.0,
                h: 38.0,
            },
            "触发模式",
        );
        let seg = theme::Rect {
            x: gl.mode_hold.x - 3.0,
            y: g1.y + 97.0,
            w: gl.mode_toggle.right() - gl.mode_hold.x + 6.0,
            h: 38.0,
        };
        self.seg_widths(
            seg,
            &[("按住说话", 78.0), ("按一次开/再按关", 130.0)],
            if state.model.mode_hold { 0 } else { 1 },
        );

        // ---- 音频输入 ----
        self.mic_icon(
            theme::Rect {
                x: lx,
                y: g2.y + 18.0,
                w: 16.0,
                h: 16.0,
            },
            theme::TEXT,
        );
        self.text(
            &self.set_h3.clone(),
            "音频输入",
            theme::Rect {
                x: lx + 23.0,
                y: g2.y + 19.0,
                w: 80.0,
                h: 20.0,
            },
            theme::TEXT,
        );
        self.row_label_center(
            theme::Rect {
                x: lx,
                y: gl.device_select.y,
                w: 110.0,
                h: gl.device_select.h,
            },
            "输入设备",
        );
        self.select(gl.device_select, &state.model.device_full);
        self.ghost_button(gl.level_btn, "测试电平");
        self.row_label(lx, g2.y + 100.0, "输入电平");
        self.meter(gl.meter, state.level_fill, state.level);
        self.note(
            theme::Rect {
                x: g2.x + 16.0,
                y: g2.y + 130.0,
                w: g2.w - 32.0,
                h: 31.0,
            },
            "SayAll 与 VB-Cable 链路保持不变；本程序只从所选设备取声。",
        );
        self.row_label_center(
            theme::Rect {
                x: lx,
                y: gl.orb_switch.y,
                w: 110.0,
                h: gl.orb_switch.h,
            },
            "悬浮状态球",
        );
        self.settings_switch(gl.orb_switch, state.model.orb_on);
        self.text(
            &self.set_small.clone(),
            "桌面常驻点阵球 · 左键录音 / 右键菜单 / 可拖动",
            theme::Rect {
                x: gl.orb_switch.right() + 12.0,
                y: gl.orb_switch.y + 2.0,
                w: 420.0,
                h: 18.0,
            },
            theme::MUTED,
        );

        // ---- 识别引擎 ----
        self.engine_icon(theme::Rect {
            x: lx,
            y: g3.y + 18.0,
            w: 16.0,
            h: 16.0,
        });
        self.text(
            &self.set_h3.clone(),
            "识别引擎",
            theme::Rect {
                x: lx + 23.0,
                y: g3.y + 19.0,
                w: 80.0,
                h: 20.0,
            },
            theme::TEXT,
        );
        self.text(
            &self.set_tag.clone(),
            "模型默认存软件根目录，可自定义路径",
            theme::Rect {
                x: g3.x + 101.0,
                y: g3.y + 21.0,
                w: 360.0,
                h: 16.0,
            },
            theme::FAINT,
        );
        self.engine_pill(
            gl.engine_select,
            &state.model.engine,
            state.model.downloaded,
        );
        self.note(
            theme::Rect {
                x: g3.x + 16.0,
                y: g3.y + 89.0,
                w: g3.w - 32.0,
                h: 31.0,
            },
            &format!("下载至： {}", state.model.download_dir),
        );
        self.row_label_center(
            theme::Rect {
                x: lx,
                y: gl.model_input.y,
                w: 110.0,
                h: gl.model_input.h,
            },
            "模型目录",
        );
        self.input(gl.model_input, &state.model.model_dir);
        self.ghost_button(gl.browse_btn, "浏览");
        self.row_label_center(
            theme::Rect {
                x: lx,
                y: g3.y + 190.0,
                w: 110.0,
                h: 30.0,
            },
            "计算设备",
        );
        self.keycap(
            theme::Rect {
                x: ctrl_x + 6.0,
                y: g3.y + 190.0,
                w: 48.0,
                h: 30.0,
            },
            "CPU",
        );
        self.text(
            &self.set_small.clone(),
            "GPU(CUDA) 后续版本开放",
            theme::Rect {
                x: ctrl_x + 66.0,
                y: g3.y + 197.0,
                w: 240.0,
                h: 18.0,
            },
            theme::FAINT,
        );

        // ---- 文字输出 ----
        self.text_icon(theme::Rect {
            x: lx,
            y: g4.y + 18.0,
            w: 16.0,
            h: 16.0,
        });
        self.text(
            &self.set_h3.clone(),
            "文字输出",
            theme::Rect {
                x: lx + 23.0,
                y: g4.y + 19.0,
                w: 80.0,
                h: 20.0,
            },
            theme::TEXT,
        );
        self.row_label_center(
            theme::Rect {
                x: lx,
                y: g4.y + 52.0,
                w: 110.0,
                h: 36.0,
            },
            "输出方式",
        );
        let oseg = theme::Rect {
            x: gl.out_type.x - 3.0,
            y: gl.out_type.y - 3.0,
            w: gl.out_paste.right() - gl.out_type.x + 6.0,
            h: 36.0,
        };
        self.seg(
            oseg,
            &["模拟打字（直输）", "剪贴板粘贴"],
            if state.model.out_type { 0 } else { 1 },
        );
        self.row_label_center(
            theme::Rect {
                x: lx,
                y: gl.speed_select.y,
                w: 110.0,
                h: gl.speed_select.h,
            },
            "打字速度",
        );
        self.select(gl.speed_select, &state.model.speed);
        self.row_label_center(
            theme::Rect {
                x: lx,
                y: gl.fallback_switch.y,
                w: 110.0,
                h: gl.fallback_switch.h,
            },
            "失败回退",
        );
        self.settings_switch(gl.fallback_switch, state.model.fallback);
        self.text(
            &self.set_small.clone(),
            "直输失败时自动改用剪贴板粘贴",
            theme::Rect {
                x: gl.fallback_switch.right() + 12.0,
                y: g4.y + 130.0,
                w: 300.0,
                h: 18.0,
            },
            theme::MUTED,
        );
        self.row_label_center(
            theme::Rect {
                x: lx,
                y: gl.punc_switch.y,
                w: 110.0,
                h: gl.punc_switch.h,
            },
            "句尾处理",
        );
        self.settings_switch(gl.punc_switch, state.model.punc);
        self.text(
            &self.set_small.clone(),
            "保留自动标点",
            theme::Rect {
                x: gl.punc_switch.right() + 12.0,
                y: g4.y + 162.0,
                w: 200.0,
                h: 18.0,
            },
            theme::MUTED,
        );
    }

    fn row_label(&mut self, x: f32, y: f32, text: &str) {
        self.text(
            &self.set_body.clone(),
            text,
            theme::Rect {
                x,
                y,
                w: 110.0,
                h: 20.0,
            },
            theme::MUTED,
        );
    }

    fn row_label_center(&mut self, r: theme::Rect, text: &str) {
        self.text(&self.set_body_c.clone(), text, r, theme::MUTED);
    }

    fn ghost_button(&mut self, r: theme::Rect, text: &str) {
        self.fill_round(r, 8.0, theme::WHITE);
        self.crisp_stroke(r, 8.0, theme::BORDER);
        self.text_center(&self.set_btn_c.clone(), text, r, theme::TEXT);
    }

    fn select(&mut self, r: theme::Rect, text: &str) {
        self.fill_round(r, 8.0, theme::WHITE);
        self.crisp_stroke(r, 8.0, theme::INPUT);
        self.text(
            &self.set_body.clone(),
            text,
            theme::Rect {
                x: r.x + 12.0,
                y: r.y + 9.0,
                w: r.w - 42.0,
                h: 20.0,
            },
            theme::TEXT,
        );
        self.settings_chevron(Vector2::new(r.right() - 18.0, r.y + 18.0));
    }

    fn engine_pill(&mut self, r: theme::Rect, text: &str, downloaded: bool) {
        self.fill_round(r, r.h * 0.5, theme::WHITE);
        self.crisp_stroke(r, r.h * 0.5, theme::BORDER);
        self.text(
            &self.set_h3.clone(),
            text,
            theme::Rect {
                x: r.x + 14.0,
                y: r.y + 9.0,
                w: r.w - 120.0,
                h: 20.0,
            },
            theme::TEXT,
        );
        let br = theme::Rect {
            x: r.right() - 92.0,
            y: r.y + 8.0,
            w: 50.0,
            h: 20.0,
        };
        self.fill_round(br, 10.0, theme::WHITE);
        self.crisp_stroke(br, 10.0, theme::BORDER);
        self.text_center(
            &self.set_tag.clone(),
            if downloaded { "已下载" } else { "未下载" },
            br,
            theme::FAINT,
        );
        self.settings_chevron(Vector2::new(r.right() - 18.0, r.y + 18.0));
    }

    fn input(&mut self, r: theme::Rect, text: &str) {
        self.fill_round(r, 8.0, theme::WHITE);
        self.crisp_stroke(r, 8.0, theme::INPUT);
        self.text(
            &self.set_body.clone(),
            text,
            theme::Rect {
                x: r.x + 12.0,
                y: r.y + 9.0,
                w: r.w - 20.0,
                h: 20.0,
            },
            theme::TEXT,
        );
    }

    fn keycap(&mut self, r: theme::Rect, text: &str) {
        self.fill_round(r, 8.0, theme::ACCENT_UI);
        self.crisp_stroke(r, 8.0, theme::BORDER_STRONG);
        self.line(
            Vector2::new(r.x + 1.0, r.bottom() - 1.0),
            Vector2::new(r.right() - 1.0, r.bottom() - 1.0),
            theme::BORDER_STRONG,
            2.0,
        );
        self.text_center(&self.set_mono_c.clone(), text, r, theme::TEXT);
    }

    fn seg(&mut self, track: theme::Rect, labels: &[&str], selected: usize) {
        self.fill_round(track, 9.0, theme::ACCENT_UI);
        self.crisp_stroke(track, 9.0, theme::BORDER);
        let inner = theme::Rect {
            x: track.x + 3.0,
            y: track.y + 3.0,
            w: track.w - 6.0,
            h: track.h - 6.0,
        };
        let n = labels.len() as f32;
        let seg_w = inner.w / n;
        for (i, label) in labels.iter().enumerate() {
            let r = theme::Rect {
                x: inner.x + i as f32 * seg_w,
                y: inner.y,
                w: seg_w,
                h: inner.h,
            };
            if i == selected {
                self.fill_round(
                    theme::Rect {
                        x: r.x + 1.0,
                        y: r.y,
                        w: r.w - 2.0,
                        h: r.h,
                    },
                    7.0,
                    theme::WHITE,
                );
                self.crisp_stroke(
                    theme::Rect {
                        x: r.x + 1.0,
                        y: r.y,
                        w: r.w - 2.0,
                        h: r.h,
                    },
                    7.0,
                    theme::BORDER,
                );
                self.text_center(&self.set_seg_b.clone(), label, r, theme::TEXT);
            } else {
                self.text_center(&self.set_seg_c.clone(), label, r, theme::MUTED);
            }
        }
    }

    fn settings_switch(&mut self, r: theme::Rect, on: bool) {
        self.fill_round(r, 11.0, if on { theme::PRIMARY } else { theme::INPUT });
        let kx = if on { r.x + 18.0 } else { r.x + 2.0 };
        self.circle(Vector2::new(kx + 9.0, r.y + 11.0), 9.0, theme::WHITE, 0.0);
    }

    fn note(&mut self, r: theme::Rect, text: &str) {
        self.fill_round(r, 8.0, theme::ACCENT_UI);
        self.text(
            &self.set_small.clone(),
            text,
            theme::Rect {
                x: r.x + 12.0,
                y: r.y + 8.0,
                w: r.w - 24.0,
                h: 18.0,
            },
            theme::MUTED,
        );
    }

    fn meter(&mut self, r: theme::Rect, fill: f32, pct: u32) {
        self.fill_round(r, 4.0, theme::ACCENT_UI);
        let w = (r.w * fill.clamp(0.0, 1.0)).max(0.0);
        if w > 0.0 {
            self.fill_round(
                theme::Rect {
                    x: r.x,
                    y: r.y,
                    w,
                    h: r.h,
                },
                4.0,
                theme::PRIMARY,
            );
        }
        self.text(
            &self.set_small.clone(),
            &format!("{pct}%"),
            theme::Rect {
                x: r.right() + 12.0,
                y: r.y - 6.0,
                w: 60.0,
                h: 18.0,
            },
            theme::FAINT,
        );
    }

    fn crisp_stroke(&mut self, r: theme::Rect, radius: f32, c: theme::Color) {
        let rr = theme::Rect {
            x: r.x + 0.5,
            y: r.y + 0.5,
            w: r.w - 1.0,
            h: r.h - 1.0,
        };
        self.stroke_round(rr, (radius - 0.5).max(0.0), c, 1.0);
    }

    fn seg_widths(&mut self, track: theme::Rect, labels: &[(&str, f32)], selected: usize) {
        self.fill_round(track, 9.0, theme::ACCENT_UI);
        self.crisp_stroke(track, 9.0, theme::BORDER);
        let mut x = track.x + 3.0;
        for (i, (label, w)) in labels.iter().enumerate() {
            let r = theme::Rect {
                x,
                y: track.y + 3.0,
                w: *w,
                h: track.h - 6.0,
            };
            if i == selected {
                self.fill_round(
                    theme::Rect {
                        x: r.x + 1.0,
                        y: r.y,
                        w: r.w - 2.0,
                        h: r.h,
                    },
                    7.0,
                    theme::WHITE,
                );
                self.crisp_stroke(
                    theme::Rect {
                        x: r.x + 1.0,
                        y: r.y,
                        w: r.w - 2.0,
                        h: r.h,
                    },
                    7.0,
                    theme::BORDER,
                );
                self.text_center(&self.set_seg_b.clone(), label, r, theme::TEXT);
            } else {
                self.text_center(&self.set_seg_c.clone(), label, r, theme::MUTED);
            }
            x += *w + 2.0;
        }
    }

    fn settings_chevron(&mut self, p: Vector2) {
        self.line(
            Vector2::new(p.X - 4.0, p.Y - 2.0),
            Vector2::new(p.X, p.Y + 2.0),
            theme::MUTED,
            1.3,
        );
        self.line(
            Vector2::new(p.X, p.Y + 2.0),
            Vector2::new(p.X + 4.0, p.Y - 2.0),
            theme::MUTED,
            1.3,
        );
    }

    fn keyboard_icon(&mut self, r: theme::Rect) {
        self.stroke_round(
            theme::Rect {
                x: r.x + 1.0,
                y: r.y + 4.0,
                w: 14.0,
                h: 10.0,
            },
            2.0,
            theme::TEXT,
            1.3,
        );
        for i in 0..3 {
            self.line(
                Vector2::new(r.x + 4.0 + i as f32 * 3.5, r.y + 11.0),
                Vector2::new(r.x + 5.5 + i as f32 * 3.5, r.y + 11.0),
                theme::TEXT,
                1.0,
            );
        }
    }

    fn mic_icon(&mut self, r: theme::Rect, c: theme::Color) {
        self.stroke_round(
            theme::Rect {
                x: r.x + 4.0,
                y: r.y + 1.0,
                w: 8.0,
                h: 10.0,
            },
            4.0,
            c,
            1.3,
        );
        self.line(
            Vector2::new(r.x + 8.0, r.y + 11.0),
            Vector2::new(r.x + 8.0, r.y + 15.0),
            c,
            1.3,
        );
        self.line(
            Vector2::new(r.x + 5.0, r.y + 15.0),
            Vector2::new(r.x + 11.0, r.y + 15.0),
            c,
            1.3,
        );
    }

    fn engine_icon(&mut self, r: theme::Rect) {
        self.stroke_round(
            theme::Rect {
                x: r.x + 2.0,
                y: r.y + 2.0,
                w: 12.0,
                h: 12.0,
            },
            2.0,
            theme::TEXT,
            1.3,
        );
        self.stroke_round(
            theme::Rect {
                x: r.x + 6.0,
                y: r.y + 6.0,
                w: 4.0,
                h: 4.0,
            },
            1.0,
            theme::TEXT,
            1.1,
        );
    }

    fn text_icon(&mut self, r: theme::Rect) {
        self.line(
            Vector2::new(r.x + 3.0, r.y + 3.0),
            Vector2::new(r.x + 13.0, r.y + 3.0),
            theme::TEXT,
            1.4,
        );
        self.line(
            Vector2::new(r.x + 8.0, r.y + 3.0),
            Vector2::new(r.x + 8.0, r.y + 13.0),
            theme::TEXT,
            1.4,
        );
    }

    fn draw_settings_scrollbar(&mut self, gl: &SettingsLayout) {
        self.fill_round(gl.scrollbar, 4.0, theme::Color::rgba(0, 0, 0, 0.03));
        self.fill_round(gl.thumb, 2.0, theme::BORDER_STRONG);
    }
}
