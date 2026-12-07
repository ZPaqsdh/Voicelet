//! 安装器 UI 的 Direct2D 绘制（780×600，单窗口七页）。

use windows_numerics::Vector2;

use super::render::Renderer;
use super::setup::{self, InstallMode, Page, SetupState};
use super::theme::{self, Color, Rect};

fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

impl Renderer {
    pub fn draw_setup(&mut self, state: &SetupState) -> anyhow::Result<()> {
        if self.width == 0 || self.height == 0 {
            return Ok(());
        }
        let _ = self.begin_frame()?;
        let l = setup::layout();
        self.fill_rect(r(0.0, 0.0, setup::DW, setup::DH), Color::rgb(246, 247, 249));
        self.draw_setup_titlebar(state, &l);
        match state.page {
            Page::Welcome => self.draw_welcome(state, &l),
            Page::License => self.draw_license(state, &l),
            Page::Location => self.draw_location(state, &l),
            Page::Options => self.draw_options(state, &l),
            Page::Env => self.draw_env(state, &l),
            Page::Progress => self.draw_progress(state, &l),
            Page::Done => self.draw_done(state, &l),
        }
        self.draw_setup_footer(state, &l);
        self.end_frame()
    }

    fn draw_setup_titlebar(&mut self, _state: &SetupState, l: &setup::Layout) {
        let dark = Color::rgb(22, 22, 25);
        self.fill_rect(r(0.0, 0.0, setup::DW, setup::TITLE_H), dark);
        let title_logo = r(16.0, 9.0, 24.0, 24.0);
        if !self.draw_logo_bitmap(title_logo) {
            self.setup_logo(title_logo, Color::rgb(22, 22, 25), theme::WHITE);
        }
        self.text(
            &self.set_name.clone(),
            "Voicelet 安装程序",
            r(50.0, 9.0, 240.0, 24.0),
            Color::rgb(245, 245, 246),
        );
        self.text(
            &self.set_small.clone(),
            &format!("v{} · 安装程序", setup::APP_VERSION),
            r(250.0, 12.0, 220.0, 18.0),
            Color::rgb(150, 150, 158),
        );
        // 最小化 / 关闭
        self.fill_round(l.min, 6.0, Color::rgb(38, 38, 43));
        self.line(
            Vector2::new(l.min.x + 10.0, l.min.y + 14.0),
            Vector2::new(l.min.right() - 10.0, l.min.y + 14.0),
            Color::rgb(220, 220, 224),
            1.2,
        );
        self.fill_round(l.close, 6.0, Color::rgb(38, 38, 43));
        self.line(
            Vector2::new(l.close.x + 10.0, l.close.y + 9.0),
            Vector2::new(l.close.right() - 10.0, l.close.bottom() - 9.0),
            Color::rgb(220, 220, 224),
            1.2,
        );
        self.line(
            Vector2::new(l.close.right() - 10.0, l.close.y + 9.0),
            Vector2::new(l.close.x + 10.0, l.close.bottom() - 9.0),
            Color::rgb(220, 220, 224),
            1.2,
        );
    }

    fn page_head(&mut self, title: &str, sub: &str) {
        self.text(
            &self.set_h2.clone(),
            title,
            r(36.0, 62.0, 700.0, 30.0),
            theme::TEXT,
        );
        self.text(
            &self.set_sub.clone(),
            sub,
            r(36.0, 94.0, 700.0, 20.0),
            theme::MUTED,
        );
    }

    fn draw_welcome(&mut self, _state: &SetupState, _l: &setup::Layout) {
        let band = r(0.0, setup::TITLE_H, setup::DW, 150.0);
        self.fill_rect(band, Color::rgb(22, 22, 25));
        self.circle(
            Vector2::new(690.0, 78.0),
            138.0,
            Color::rgba(37, 99, 235, 0.16),
            0.0,
        );
        self.circle(
            Vector2::new(735.0, 168.0),
            74.0,
            Color::rgba(255, 255, 255, 0.05),
            0.0,
        );
        self.fill_rect(
            r(0.0, setup::TITLE_H + 149.0, setup::DW, 1.0),
            Color::rgb(48, 48, 56),
        );
        let welcome_logo = r(44.0, 70.0, 64.0, 64.0);
        if !self.draw_logo_bitmap(welcome_logo) {
            self.setup_logo(welcome_logo, Color::rgb(22, 22, 25), theme::WHITE);
        }
        self.text(
            &self.h1_fmt.clone(),
            "Voicelet",
            r(126.0, 68.0, 360.0, 38.0),
            theme::WHITE,
        );
        self.text(
            &self.set_sub.clone(),
            "本地离线语音输入 · 说完，字就到了",
            r(128.0, 104.0, 480.0, 22.0),
            Color::rgb(165, 165, 172),
        );
        self.text(
            &self.set_small.clone(),
            "Voicelet 安装程序",
            r(128.0, 128.0, 420.0, 18.0),
            Color::rgb(120, 120, 128),
        );

        let bx = 44.0;
        let by = 222.0;
        self.text(
            &self.set_h2.clone(),
            "安装内容",
            r(bx, by, 300.0, 26.0),
            theme::TEXT,
        );
        let rows = [
            ("程序文件", "voicelet.exe、WebView2Loader、runtime、ui"),
            ("数据位置", "当前用户 / 全机安装分别使用可写数据目录"),
            ("默认模型", "安装包不含模型，首启按需下载 SenseVoice"),
            ("安装器形态", "在线 / 离线双形态共用这一套界面"),
        ];
        for (i, (k, v)) in rows.iter().enumerate() {
            let y = by + 44.0 + i as f32 * 38.0;
            self.fill_round(r(bx, y, 20.0, 20.0), 6.0, theme::ACCENT);
            self.setup_check_mark(bx + 5.0, y + 6.0, theme::WHITE);
            self.text(
                &self.set_body.clone(),
                k,
                r(bx + 32.0, y - 1.0, 90.0, 22.0),
                theme::TEXT,
            );
            self.text(
                &self.set_sub.clone(),
                v,
                r(bx + 128.0, y, 560.0, 22.0),
                theme::MUTED,
            );
        }
    }

    fn draw_license(&mut self, state: &SetupState, l: &setup::Layout) {
        self.page_head(
            "许可协议",
            "Voicelet 采用 Apache License 2.0；安装器本身不收集数据。",
        );
        self.fill_round(l.license_box, 12.0, theme::WHITE);
        self.stroke_round(l.license_box, 12.0, theme::BORDER, 1.0);
        let text = [
            "Apache License, Version 2.0",
            "",
            "Copyright 2026 Voicelet contributors",
            "",
            "Licensed under the Apache License, Version 2.0 (the \"License\");",
            "you may not use this file except in compliance with the License.",
            "You may obtain a copy of the License at",
            "    http://www.apache.org/licenses/LICENSE-2.0",
            "",
            "Unless required by applicable law or agreed to in writing, software",
            "distributed under the License is distributed on an \"AS IS\" BASIS,",
            "WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.",
            "",
            "继续即表示同意 Apache-2.0 许可证；安装器只会在你选择的目录写入程序文件。",
        ];
        for (i, line) in text.iter().enumerate() {
            self.text(
                &self.set_small.clone(),
                line,
                r(54.0, 172.0 + i as f32 * 18.5, setup::DW - 108.0, 18.5),
                if i == 0 { theme::TEXT } else { theme::MUTED },
            );
        }
        self.setup_checkbox(
            l.license_check,
            state.accepted,
            "我接受 Apache-2.0 许可协议",
        );
    }

    fn draw_location(&mut self, state: &SetupState, l: &setup::Layout) {
        self.page_head(
            "安装位置",
            "默认仅为你安装，不弹 UAC；全机安装需要管理员权限。",
        );
        self.setup_mode_card(
            l.mode_user,
            state.mode == InstallMode::PerUser,
            "仅为我安装",
            "当前用户 · 无需管理员",
        );
        self.setup_mode_card(
            l.mode_all,
            state.mode == InstallMode::AllUsers,
            "为所有用户安装",
            "Program Files · 需要 UAC",
        );

        self.fill_round(l.path_row, 10.0, theme::WHITE);
        self.stroke_round(l.path_row, 10.0, theme::BORDER, 1.0);
        self.text(
            &self.set_mono.clone(),
            &state.path,
            r(50.0, 286.0, setup::DW - 190.0, 24.0),
            theme::TEXT,
        );
        self.setup_ghost_button(l.browse, "浏览…", true);
        self.text(
            &self.set_small.clone(),
            &format!(
                "目标磁盘可用 {:.1} GB · 程序约 60 MB；模型首启下载",
                state.env.free_gb
            ),
            r(36.0, 330.0, setup::DW - 72.0, 20.0),
            theme::MUTED,
        );
        if state.mode == InstallMode::AllUsers {
            self.setup_note_bar(
                r(36.0, 362.0, setup::DW - 72.0, 34.0),
                "全机安装会把程序放到 Program Files；配置/日志/模型仍写入当前用户可写目录。",
                Color::rgb(255, 247, 236),
                Color::rgb(154, 93, 0),
            );
        } else {
            self.setup_note_bar(
                r(36.0, 362.0, setup::DW - 72.0, 34.0),
                "程序与数据都在当前用户目录；卸载默认保留 config/data/models。",
                Color::rgb(240, 247, 240),
                Color::rgb(28, 92, 28),
            );
        }
    }

    fn draw_options(&mut self, state: &SetupState, l: &setup::Layout) {
        self.page_head("安装选项", "快捷方式与自启动都可以在安装后修改。");
        self.setup_checkbox(l.opt_desktop, state.desktop, "创建桌面快捷方式");
        self.setup_checkbox(l.opt_start, state.startmenu, "创建开始菜单项");
        self.setup_checkbox(
            l.opt_autostart,
            state.autostart,
            "开机自启动（默认关闭，写 HKCU Run）",
        );
        let webview = match &state.env.webview2 {
            Some(v) => format!("WebView2 运行时：已安装 {v}"),
            None => "WebView2 运行时：未安装；离线包将内置 WebView2 安装器".into(),
        };
        self.setup_note_bar(
            r(36.0, 300.0, setup::DW - 72.0, 34.0),
            &webview,
            if state.env.webview2.is_some() {
                Color::rgb(240, 247, 240)
            } else {
                Color::rgb(255, 247, 236)
            },
            if state.env.webview2.is_some() {
                Color::rgb(28, 92, 28)
            } else {
                Color::rgb(154, 93, 0)
            },
        );
        self.text(
            &self.set_small.clone(),
            "安装器会创建快捷方式和卸载项；全机安装会请求管理员权限。",
            r(36.0, 350.0, setup::DW - 72.0, 20.0),
            theme::FAINT,
        );
    }

    fn draw_env(&mut self, state: &SetupState, l: &setup::Layout) {
        self.page_head("环境检测", "安装前确认运行条件；失败项会给出原因。");
        let e = &state.env;
        let rows = [
            (
                "Windows",
                e.windows.trim_start_matches("Windows ").to_string(),
                true,
            ),
            (
                "WebView2",
                e.webview2
                    .clone()
                    .unwrap_or_else(|| "未安装（离线包内置安装器）".into()),
                e.webview2.is_some(),
            ),
            (
                "磁盘",
                format!("可用 {:.1} GB", e.free_gb),
                e.free_gb >= 1.0,
            ),
            (
                "输入设备",
                if e.audio.is_empty() {
                    "未发现输入设备".into()
                } else {
                    format!("{} 个 · {}", e.audio.len(), e.audio[0])
                },
                !e.audio.is_empty(),
            ),
            (
                "已安装版本",
                e.installed
                    .as_ref()
                    .map(|(v, _)| v.clone())
                    .unwrap_or_else(|| "未安装".into()),
                true,
            ),
        ];
        for (i, (label, value, ok)) in rows.iter().enumerate() {
            let rect = l.env_rows[i];
            self.fill_round(rect, 9.0, theme::WHITE);
            self.stroke_round(rect, 9.0, theme::BORDER, 1.0);
            self.text(
                &self.set_body.clone(),
                label,
                r(rect.x + 14.0, rect.y + 6.0, 120.0, 22.0),
                theme::TEXT,
            );
            self.text(
                &self.set_sub.clone(),
                value,
                r(rect.x + 140.0, rect.y + 7.0, rect.w - 210.0, 20.0),
                theme::MUTED,
            );
            let color = if *ok {
                theme::OK
            } else {
                Color::rgb(180, 83, 9)
            };
            self.circle(
                Vector2::new(rect.right() - 24.0, rect.y + 17.0),
                6.0,
                color,
                0.0,
            );
        }
        if let Some(err) = &state.install_error {
            self.setup_note_bar(
                r(36.0, 386.0, setup::DW - 72.0, 32.0),
                &format!("安装失败：{err}"),
                Color::rgb(255, 241, 241),
                Color::rgb(185, 28, 28),
            );
        } else if e.running {
            self.setup_note_bar(
                r(36.0, 386.0, setup::DW - 72.0, 32.0),
                "检测到 Voicelet 正在运行；安装前请先退出。",
                Color::rgb(255, 247, 236),
                Color::rgb(154, 93, 0),
            );
        }
        self.setup_ghost_button(l.refresh, "重新检测", true);
    }

    fn draw_progress(&mut self, state: &SetupState, l: &setup::Layout) {
        self.page_head(
            "正在安装",
            "安装器正在执行：复制载荷 → 写 install.json → 快捷方式/卸载项。",
        );
        self.text(
            &self.h1_fmt.clone(),
            &format!("{:.0}%", state.progress),
            r(36.0, 176.0, 300.0, 58.0),
            theme::ACCENT,
        );
        self.text(
            &self.set_sub.clone(),
            "Voicelet 正在准备运行环境",
            r(196.0, 196.0, 500.0, 24.0),
            theme::MUTED,
        );
        self.fill_round(l.progress_bar, 6.0, theme::INPUT);
        let fill = r(
            l.progress_bar.x,
            l.progress_bar.y,
            l.progress_bar.w * state.progress / 100.0,
            l.progress_bar.h,
        );
        if fill.w > 0.0 {
            self.fill_round(fill, 6.0, theme::ACCENT);
        }
        self.text(
            &self.set_body.clone(),
            &state.stage,
            r(36.0, 292.0, setup::DW - 72.0, 24.0),
            theme::TEXT,
        );
        self.text(
            &self.set_small.clone(),
            "安装完成后可在程序目录启动 Voicelet；卸载默认保留用户数据。",
            r(36.0, 330.0, setup::DW - 72.0, 40.0),
            theme::FAINT,
        );
    }

    fn draw_done(&mut self, state: &SetupState, _l: &setup::Layout) {
        self.text(
            &self.big_fmt.clone(),
            "完成",
            r(36.0, 196.0, 400.0, 52.0),
            theme::TEXT,
        );
        self.text(
            &self.set_small.clone(),
            &format!("已安装到：{}", state.path),
            r(36.0, 258.0, setup::DW - 72.0, 40.0),
            theme::FAINT,
        );
    }

    fn draw_setup_footer(&mut self, state: &SetupState, l: &setup::Layout) {
        self.fill_rect(
            r(0.0, setup::DH - setup::FOOTER_H, setup::DW, setup::FOOTER_H),
            theme::WHITE,
        );
        self.line(
            Vector2::new(0.0, setup::DH - setup::FOOTER_H + 0.5),
            Vector2::new(setup::DW, setup::DH - setup::FOOTER_H + 0.5),
            theme::BORDER,
            1.0,
        );
        let pages = 7;
        let active = match state.page {
            Page::Welcome => 0,
            Page::License => 1,
            Page::Location => 2,
            Page::Options => 3,
            Page::Env => 4,
            Page::Progress => 5,
            Page::Done => 6,
        };
        let total_w = (pages as f32 - 1.0) * 14.0;
        let start = if state.page == Page::Done {
            150.0
        } else {
            (setup::DW - total_w) / 2.0
        };
        for i in 0..pages {
            let c = if i == active {
                theme::ACCENT
            } else {
                theme::INPUT
            };
            self.circle(
                Vector2::new(start + i as f32 * 14.0, setup::DH - 37.0),
                if i == active { 3.5 } else { 2.5 },
                c,
                0.0,
            );
        }
        if state.page != Page::Welcome && state.page != Page::Progress && state.page != Page::Done {
            self.setup_ghost_button(l.back, "上一步", true);
        }
        if state.page == Page::Done {
            self.setup_ghost_button(l.done_finish, "完成", true);
            self.setup_primary_button(l.done_launch, "完成并启动", true);
        } else if state.page != Page::Progress {
            let label = match state.page {
                Page::Welcome => "开始安装",
                Page::Env => "安装",
                _ => "下一步",
            };
            self.setup_primary_button(l.next, label, state.can_next());
        } else {
            self.setup_ghost_button(l.back, "取消安装", true);
            self.text(
                &self.set_small.clone(),
                "安装中…",
                r(setup::DW - 150.0, setup::DH - 44.0, 110.0, 20.0),
                theme::MUTED,
            );
        }
    }

    // ---- 基础组件 ----
    fn setup_primary_button(&mut self, rect: Rect, label: &str, enabled: bool) {
        let bg = if enabled {
            Color::rgb(24, 24, 27)
        } else {
            Color::rgb(228, 228, 231)
        };
        self.fill_round(rect, 9.0, bg);
        self.text_center(
            &self.set_btn_c.clone(),
            label,
            rect,
            if enabled { theme::WHITE } else { theme::FAINT },
        );
    }

    fn setup_ghost_button(&mut self, rect: Rect, label: &str, enabled: bool) {
        self.fill_round(rect, 9.0, theme::WHITE);
        self.stroke_round(rect, 9.0, theme::BORDER, 1.0);
        self.text_center(
            &self.set_btn_c.clone(),
            label,
            rect,
            if enabled { theme::TEXT } else { theme::FAINT },
        );
    }

    fn setup_checkbox(&mut self, rect: Rect, checked: bool, label: &str) {
        let boxr = r(rect.x, rect.y + 4.0, 20.0, 20.0);
        if checked {
            self.fill_round(boxr, 6.0, theme::ACCENT);
            self.setup_check_mark(boxr.x + 5.0, boxr.y + 6.0, theme::WHITE);
        } else {
            self.fill_round(boxr, 6.0, theme::WHITE);
            self.stroke_round(boxr, 6.0, theme::BORDER_STRONG, 1.2);
        }
        self.text(
            &self.set_body.clone(),
            label,
            r(rect.x + 32.0, rect.y + 3.0, rect.w - 32.0, 22.0),
            theme::TEXT,
        );
    }

    fn setup_mode_card(&mut self, rect: Rect, selected: bool, title: &str, sub: &str) {
        self.fill_round(
            rect,
            11.0,
            if selected {
                Color::rgb(246, 249, 255)
            } else {
                theme::WHITE
            },
        );
        self.stroke_round(
            rect,
            11.0,
            if selected {
                theme::ACCENT
            } else {
                theme::BORDER
            },
            if selected { 1.6 } else { 1.0 },
        );
        let cx = rect.right() - 26.0;
        let cy = rect.y + 24.0;
        self.circle(
            Vector2::new(cx, cy),
            8.0,
            if selected {
                theme::ACCENT
            } else {
                theme::BORDER_STRONG
            },
            1.5,
        );
        if selected {
            self.circle(Vector2::new(cx, cy), 4.0, theme::ACCENT, 0.0);
        }
        self.text(
            &self.set_body.clone(),
            title,
            r(rect.x + 18.0, rect.y + 14.0, rect.w - 54.0, 24.0),
            theme::TEXT,
        );
        self.text(
            &self.set_small.clone(),
            sub,
            r(rect.x + 18.0, rect.y + 44.0, rect.w - 54.0, 20.0),
            theme::MUTED,
        );
    }

    fn setup_note_bar(&mut self, rect: Rect, text: &str, bg: Color, fg: Color) {
        self.fill_round(rect, 9.0, bg);
        self.circle(
            Vector2::new(rect.x + 16.0, rect.y + rect.h / 2.0),
            4.0,
            fg,
            0.0,
        );
        self.text(
            &self.set_small.clone(),
            text,
            r(rect.x + 28.0, rect.y + 6.0, rect.w - 40.0, rect.h - 10.0),
            fg,
        );
    }

    fn setup_check_mark(&mut self, x: f32, y: f32, color: Color) {
        self.line(
            Vector2::new(x, y + 4.0),
            Vector2::new(x + 4.0, y + 8.0),
            color,
            2.0,
        );
        self.line(
            Vector2::new(x + 4.0, y + 8.0),
            Vector2::new(x + 11.0, y + 1.0),
            color,
            2.0,
        );
    }

    fn setup_logo(&mut self, rect: Rect, bg: Color, fg: Color) {
        self.fill_round(rect, 9.0, bg);
        let bubble = r(
            rect.x + rect.w * 0.18,
            rect.y + rect.h * 0.22,
            rect.w * 0.64,
            rect.h * 0.44,
        );
        self.fill_round(bubble, rect.w * 0.18, fg);
        let dot = (rect.w * 0.055).max(1.5);
        for i in 0..3 {
            self.circle(
                Vector2::new(
                    bubble.x + bubble.w * (0.25 + i as f32 * 0.25),
                    bubble.y + bubble.h * 0.5,
                ),
                dot,
                bg,
                0.0,
            );
        }
        self.line(
            Vector2::new(bubble.x + bubble.w * 0.26, bubble.bottom() - 1.0),
            Vector2::new(bubble.x + bubble.w * 0.18, bubble.bottom() + rect.h * 0.13),
            fg,
            2.0,
        );
    }
}
