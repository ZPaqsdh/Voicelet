//! 预览状态机驱动、预览投递编排与 Preview* 命令分发。
//! 自 main.rs 拆出（S1.2 第 3 步，行为不变）；stream.rs 只保留浮层渲染与几何。

use std::sync::atomic::Ordering as AO;

use crate::{
    append_log, caret, compute, config, deliver_preview_text, live_asr, now_cn, output,
    preview_diff, stream, textnorm, App, Cmd, OFFLINE_FINAL_THREADS,
};

pub(crate) struct PendingPaste {
    text: String,
    seq: u64,
}

impl App {
    pub(crate) fn show_preview_arm(&mut self, msg: &str) {
        let (theme, pos, anim, reduce_motion) = {
            let c = self.shared.cfg.lock().unwrap();
            (
                c.settings.theme.clone(),
                c.settings.preview_pos.clone(),
                if self.preview_demo {
                    self.preview_anim.clone()
                } else {
                    c.settings.preview_anim.clone()
                },
                c.settings.reduce_motion,
            )
        };
        self.preview_target = caret::foreground_hwnd();
        let _ = append_log(
            &self.shared.root,
            &format!(
                "[{}] [preview] target {}",
                now_cn().0,
                caret::hwnd_info(self.preview_target)
            ),
        );
        self.preview_anim = match anim.as_str() {
            "collapse" => "collapse",
            "float" => "float",
            "delayed" => "delayed",
            "keep" => "keep",
            _ => "float",
        }
        .into();
        self.preview_final_text.clear();
        self.preview_send_started = false;
        self.preview_pasted = false;
        self.preview_paste_result = None;
        self.preview_anim_done = false;
        self.preview_delivered = None;
        self.stop_at = None;
        self.preview_armed_at = Some(std::time::Instant::now());
        if let Some(s) = &mut self.stream {
            s.show_arm(&stream::ArmCfg {
                theme,
                pos,
                anim: self.preview_anim.clone(),
                msg: msg.to_string(),
                reduce_motion,
                warm: self.preview_engine_ok.is_none(),
            });
        }
    }

    pub(crate) fn show_preview_finalizing(&mut self, msg: &str) {
        if let Some(s) = &mut self.stream {
            s.finalizing(msg);
        }
    }

    pub(crate) fn show_preview_text(&mut self, text: &str) {
        if self.overlay_mode() != config::DesktopMode::Preview {
            self.hide_stream();
            return;
        }
        self.hide_bar();
        if let Some(s) = &mut self.stream {
            s.show_text(text);
        }
    }

    pub(crate) fn show_preview_error(&mut self, msg: &str) {
        if self.overlay_mode() != config::DesktopMode::Preview {
            return;
        }
        self.hide_bar();
        if let Some(s) = &mut self.stream {
            s.show_error(msg);
        }
    }

    pub(crate) fn finish_preview(&mut self, ok: bool) {
        if self.overlay_mode() != config::DesktopMode::Preview {
            return;
        }
        if let Some(s) = &mut self.stream {
            s.finish(ok);
        }
    }

    pub(crate) fn start_preview_demo(&mut self) {
        self.preview_seq = 1;
        self.preview_pasted = false;
        self.preview_send_started = false;
        self.preview_paste_result = None;
        self.preview_anim_done = false;
        self.preview_delivered = None;
        self.show_preview_arm("正在聆听");
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let steps = [
                (1000u64, "你好"),
                (700, "你好世界"),
                (700, "你好世界今天"),
                (700, "你好世界今天天气不错"),
                (800, "你好世界今天天气不错我们出去玩吧"),
            ];
            for (ms, text) in steps {
                std::thread::sleep(std::time::Duration::from_millis(ms));
                let _ = tx.send(Cmd::PreviewPartial {
                    seq: 1,
                    text: text.into(),
                    tokens: Vec::new(),
                    ts: Vec::new(),
                });
            }
            std::thread::sleep(std::time::Duration::from_millis(900));
            let _ = tx.send(Cmd::PreviewFinal {
                seq: 1,
                text: "你好，世界，今天天气不错，我们出去玩吧。".into(),
                hot: vec![(0, 2)],
                weak: vec![(2, 4), (16, 18)],
            });
        });
    }

    pub(crate) fn start_preview_delivery(&mut self, seq: u64, delay_ms: u64) {
        if seq != self.preview_seq || self.preview_pasted {
            return;
        }
        self.preview_pasted = true;
        let text = self.preview_final_text.clone();
        let target = self.preview_target;
        let root = self.shared.root.clone();
        let tx = self.tx.clone();
        let demo = self.preview_demo;
        let fallback = self.shared.cfg.lock().unwrap().settings.fallback;
        let _ = std::thread::Builder::new()
            .name("voicelet-pv-deliver".into())
            .spawn(move || {
                if delay_ms > 0 {
                    std::thread::sleep(std::time::Duration::from_millis(delay_ms));
                }
                let t0 = std::time::Instant::now();
                let (ok, msg) = if demo {
                    (true, "演示发送".to_string())
                } else {
                    deliver_preview_text(&text, target, &root, fallback)
                };
                let deliver_ms = t0.elapsed().as_millis() as u64;
                let _ = append_log(
                    &root,
                    &format!(
                        "[{}] [quick] deliver done seq={} ms={deliver_ms}",
                        now_cn().0,
                        seq
                    ),
                );
                let _ = tx.send(Cmd::PreviewDelivered {
                    seq,
                    ok,
                    msg,
                    ms: deliver_ms,
                });
            });
    }

    /// 勾必须等两件事都完成：发送动画播完 + 文本真的由 TSF 输入法提交/兼容回退落字成功。
    pub(crate) fn try_finish_preview_ui(&mut self) {
        if !self.preview_send_started || !self.preview_anim_done {
            return;
        }
        let Some((ok, msg)) = self.preview_delivered.take() else {
            return;
        };
        self.preview_anim_done = false;
        if let Some(s) = &mut self.stream {
            s.done(ok, &msg);
        }
        let _ = append_log(
            &self.shared.root,
            &format!(
                "[{}] [preview] ui done seq={} ok={} {}",
                now_cn().0,
                self.preview_seq,
                ok,
                msg
            ),
        );
    }

    pub(crate) fn queue_pending_paste(&mut self, seq: u64, text: String) {
        if text.trim().is_empty() || !self.pending_paste_seqs.insert(seq) {
            return;
        }
        let _ = append_log(
            &self.shared.root,
            &format!(
                "[{}] [queue] hold seq={} {}字",
                now_cn().0,
                seq,
                text.chars().count()
            ),
        );
        self.pending_pastes.push_back(PendingPaste { text, seq });
    }

    pub(crate) fn schedule_drain(&self) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            for _ in 0..30 {
                std::thread::sleep(std::time::Duration::from_millis(100));
                if !caret::alt_down() {
                    let _ = tx.send(Cmd::DrainPending);
                    break;
                }
            }
        });
    }

    pub(crate) fn try_drain_pending_pastes(&mut self) {
        if self.pending_pastes.is_empty() {
            return;
        }
        use std::sync::atomic::Ordering;
        if self.shared.rec_active.load(Ordering::SeqCst) {
            return;
        }
        if caret::alt_down() {
            self.schedule_drain();
            return;
        }
        while let Some(p) = self.pending_pastes.pop_front() {
            let fg = caret::foreground_hwnd();
            if fg == 0 {
                let _ = output::copy_text(&p.text);
                let _ = append_log(
                    &self.shared.root,
                    &format!("[{}] [queue] copy seq={} no-foreground", now_cn().0, p.seq),
                );
                continue;
            }
            let fallback = self.shared.cfg.lock().unwrap().settings.fallback;
            let res = if crate::ime_delivery::try_ime_deliver(&p.text, fg, &self.shared.root) {
                Ok(())
            } else if !fallback {
                Err(anyhow::anyhow!("输入法式上屏不可用，且未开启失败回退"))
            } else {
                let focus = caret::focus_hwnd(fg).unwrap_or(0);
                if focus != 0 {
                    output::paste_to_control(&p.text, focus)
                } else {
                    output::paste_text(&p.text)
                }
            };
            match res {
                Ok(()) => {
                    let _ = append_log(
                        &self.shared.root,
                        &format!(
                            "[{}] [queue] paste seq={} {}字 target={}",
                            now_cn().0,
                            p.seq,
                            p.text.chars().count(),
                            caret::hwnd_info(fg)
                        ),
                    );
                }
                Err(e) => {
                    let _ = output::copy_text(&p.text);
                    let _ = append_log(
                        &self.shared.root,
                        &format!(
                            "[{}] [queue] paste failed seq={}：{e}（已复制）",
                            now_cn().0,
                            p.seq
                        ),
                    );
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(60));
        }
    }

    pub(crate) fn handle_preview_engine(&mut self, ok: bool, msg: String) {
        self.preview_engine_ok = Some(ok);
        let model = {
            let c = self.shared.cfg.lock().unwrap();
            live_asr::find_preview_model(&c.model_dir(&self.shared.root))
        };
        let _ = append_log(
            &self.shared.root,
            &format!(
                "[{}] [preview] 流式引擎{} model={} current={} {}",
                now_cn().0,
                if ok { "就绪" } else { "失败" },
                model
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default(),
                model
                    .as_ref()
                    .map(|p| live_asr::is_current_preview_model(p))
                    .unwrap_or(false),
                msg
            ),
        );
        if ok {
            let (eng, mdir, preload) = {
                let c = self.shared.cfg.lock().unwrap();
                (
                    c.settings.engine.clone(),
                    c.model_dir(&self.shared.root),
                    c.settings.preload_models,
                )
            };
            if preload {
                self.shared.offline.preload(
                    &eng,
                    &self.shared.program_root,
                    &mdir,
                    OFFLINE_FINAL_THREADS,
                );
                compute::sync_preload(&self.shared, &eng, &mdir);
            }
            if let Some(s) = &mut self.stream {
                s.warm_ready();
            }
            self.sync_eco();
            self.push_preview_model();
        } else {
            let text = format!("预览引擎启动失败：{msg}");
            self.eval(&format!(
                        "__realToast({},'err');window.__previewEngineError&&window.__previewEngineError({})",
                        serde_json::to_string(&text).unwrap(),
                        serde_json::to_string(&text).unwrap()
                    ));
            if let Some(s) = &mut self.stream {
                s.warm_failed(&text);
            }
            self.push_preview_model();
        }
    }

    pub(crate) fn handle_preview_partial(
        &mut self,
        seq: u64,
        text: String,
        tokens: Vec<String>,
        ts: Vec<f32>,
    ) {
        if seq != self.preview_seq {
            return;
        }
        let (hw, auto_punc, fuzzy) = {
            let c = self.shared.cfg.lock().unwrap();
            (
                self.session_hotwords.clone(),
                c.settings.auto_punc,
                c.settings.fuzzy,
            )
        };
        let (text, changes) =
            textnorm::format_preview_live_with_changes(&text, &tokens, &ts, &hw, auto_punc, fuzzy);
        let hot = preview_diff::hot_spans_for(&text, &changes);
        let first = self.last_preview.is_empty() && !text.is_empty();
        self.last_preview = text.clone();
        if self.preview_mode() {
            if let Some(s) = &mut self.stream {
                s.partial(&text, &hot);
            }
        }
        if first {
            let first_ms = self
                .preview_armed_at
                .map(|t| t.elapsed().as_millis())
                .unwrap_or(0);
            let _ = append_log(
                &self.shared.root,
                &format!(
                    "[{}] [preview] first partial seq={} {}字 first_ms={}",
                    now_cn().0,
                    seq,
                    text.chars().count(),
                    first_ms
                ),
            );
        }
    }

    pub(crate) fn handle_preview_finished(&mut self, seq: u64, text: String) {
        if seq == self.preview_seq {
            let had_partial = !self.last_preview.trim().is_empty();
            let _ = append_log(
                &self.shared.root,
                &format!(
                    "[{}] [preview] finished seq={} {}字 partial={}",
                    now_cn().0,
                    seq,
                    text.chars().count(),
                    if had_partial { "hit" } else { "miss" }
                ),
            );
            self.last_preview = text.clone();
            let preview_on = self.preview_mode();
            if !had_partial && !text.trim().is_empty() {
                if preview_on {
                    if let Some(s) = &mut self.stream {
                        s.partial(&text, &[]);
                    }
                }
                let _ = append_log(
                    &self.shared.root,
                    &format!(
                        "[{}] [preview] partial backfill seq={} {}字",
                        now_cn().0,
                        seq,
                        text.chars().count()
                    ),
                );
            }
            if !text.trim().is_empty() && self.preview_final_text.is_empty() {
                if preview_on {
                    if let Some(s) = &mut self.stream {
                        s.draft(&text);
                    }
                }
                let _ = append_log(
                    &self.shared.root,
                    &format!(
                        "[{}] [preview] draft seq={} {}字",
                        now_cn().0,
                        seq,
                        text.chars().count()
                    ),
                );
            }
        }
    }

    pub(crate) fn handle_preview_error(&mut self, seq: u64, msg: String) {
        if seq == self.preview_seq {
            let _ = append_log(
                &self.shared.root,
                &format!("[{}] [preview] error seq={} {}", now_cn().0, seq, msg),
            );
            self.show_preview_error(&msg);
        }
    }

    pub(crate) fn handle_preview_final(
        &mut self,
        seq: u64,
        text: String,
        hot: Vec<(usize, usize)>,
        weak: Vec<(usize, usize)>,
    ) {
        if seq != self.preview_seq {
            self.queue_pending_paste(seq, text);
            self.try_drain_pending_pastes();
            return;
        }
        self.preview_final_text = text.clone();
        if let Some(s) = &mut self.stream {
            s.show_final(&text, &hot, &weak);
        } else {
            self.show_preview_error("预览窗不可用");
            return;
        }
        // 流式终稿已在手，直接进发送/粘贴，不再等 450ms 动画。
        let tx = self.tx.clone();
        let _ = tx.send(Cmd::PreviewStartSend(seq));
    }

    pub(crate) fn handle_preview_start_send(&mut self, seq: u64) {
        if seq != self.preview_seq {
            let text = self.preview_final_text.clone();
            self.queue_pending_paste(seq, text);
            self.preview_final_text.clear();
            self.try_drain_pending_pastes();
            return;
        }
        if self.preview_send_started {
            return;
        }
        if self.preview_final_text.is_empty() {
            self.show_preview_error("预览定稿为空");
            return;
        }
        self.preview_send_started = true;
        self.preview_anim_done = false;
        self.preview_delivered = None;
        let anim = self.preview_anim.clone();
        if let Some(s) = &mut self.stream {
            s.send(&anim);
        }
        let delay = if anim == "delayed" { 420 } else { 0 };
        self.start_preview_delivery(seq, delay);
    }

    pub(crate) fn handle_preview_delivered(&mut self, seq: u64, ok: bool, msg: String, ms: u64) {
        if seq != self.preview_seq {
            return;
        }
        if let Some(t0) = self.stop_at.take() {
            let _ = append_log(
                &self.shared.root,
                &format!(
                    "[{}] [quick] stop→paste {}ms",
                    now_cn().0,
                    t0.elapsed().as_millis()
                ),
            );
        }
        self.preview_paste_result = Some((ok, msg.clone()));
        self.preview_delivered = Some((ok, msg.clone()));
        let _ = append_log(
            &self.shared.root,
            &format!(
                "[{}] [preview] delivered seq={} ok={} ms={} {}",
                now_cn().0,
                seq,
                ok,
                ms,
                msg
            ),
        );
        self.try_finish_preview_ui();
    }

    pub(crate) fn handle_preview_send_done(&mut self, anim: String) {
        let _ = append_log(
            &self.shared.root,
            &format!("[{}] [preview] anim done {}", now_cn().0, anim),
        );
        self.preview_anim_done = true;
        self.try_finish_preview_ui();
    }

    pub(crate) fn handle_preview_ready(&mut self) {
        let _ = append_log(
            &self.shared.root,
            &format!("[{}] [preview] webview ready", now_cn().0),
        );
        let replay = self.shared.rec_active.load(AO::SeqCst) && self.preview_mode();
        if let Some(s) = &mut self.stream {
            if replay && s.visible() {
                s.replay_after_ready();
                let _ = append_log(
                    &self.shared.root,
                    &format!("[{}] [preview] arm replay ready", now_cn().0),
                );
            } else if !s.visible() {
                s.ensure_hidden();
                s.set_reduce_motion(true);
            }
        }
    }

    pub(crate) fn handle_preview_hide(&mut self, seq: u64) {
        if let Some(s) = &mut self.stream {
            s.hide_if_seq(seq);
        }
    }
}
