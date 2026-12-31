//! 录音起停、采样队列、长句/SayAll 衔接与识别结果处理。
//! 自 main.rs 拆出（S1.2 第 2 步，行为不变）。

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering as AO};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;

use crate::{
    append_log, asr, audio, compute, config, correct, deliver_ime_primary, download, live_asr,
    log_cfg_error, long_asr, now_cn, preview_diff, sayall, set_eco_qos, textnorm, vad, App, Cmd,
    Shared, HK_DOWN, HK_HOLD, HK_RELEASE_TICKS, HK_STARTED, OFFLINE_FINAL_THREADS, REC_FROM_HOTKEY,
    REC_TICKS,
};

pub(crate) struct QueuedUtterance {
    samples: Vec<f32>,
    rate: u32,
    seq: u64,
    preview_text: String,
    hotwords: Vec<config::Hotword>,
    long_rx: Option<Receiver<long_asr::LongMsg>>,
    final_slot: Option<Arc<std::sync::Mutex<Option<live_asr::StreamFinal>>>>,
}
impl App {
    pub(crate) fn start_rec(&mut self) {
        use std::sync::atomic::Ordering;
        let rec_t0 = std::time::Instant::now();
        let _ = set_eco_qos(false);
        // 钩子只对“热键触发”置位；球/托盘/测试进来是 false，不参与松开补偿。
        REC_FROM_HOTKEY.store(HK_STARTED.swap(false, Ordering::SeqCst), Ordering::SeqCst);
        // 松开确认窗口期内又按下：视为抖动/续按，取消即将执行的停止，同一段录音继续。
        if self.release_stop_at.is_some()
            && REC_FROM_HOTKEY.load(Ordering::SeqCst)
            && self.shared.rec_active.load(Ordering::SeqCst)
        {
            self.release_stop_at = None;
            self.release_voice_seen = false;
            let _ = append_log(
                &self.shared.root,
                &format!(
                    "[{}] [hotkey] 松开确认期内再次按下 → 取消停止，继续录音",
                    now_cn().0
                ),
            );
            return;
        }
        let _ = append_log(
            &self.shared.root,
            &format!("[{}] trigger StartRec", now_cn().0),
        );
        self.rec_phys_seen = false;
        self.rec_watch_off_logged = false;
        if REC_FROM_HOTKEY.load(Ordering::SeqCst)
            && HK_HOLD.load(Ordering::Relaxed)
            && self.shared.rec_active.load(Ordering::SeqCst)
        {
            let _ = append_log(
                &self.shared.root,
                &format!("[{}] [hotkey] 录音中再次按下 → 停止", now_cn().0),
            );
            let _ = self.dispatch(Cmd::StopRec);
            return;
        }
        let preview_on_now = self.preview_mode();
        if self.shared.rec_busy.load(Ordering::SeqCst) && !preview_on_now {
            let _ = append_log(
                &self.shared.root,
                &format!("[{}] trigger StartRec rejected (busy)", now_cn().0),
            );
            self.eval("__realToast('正在识别，请稍等')");
            return;
        }
        let (dev, preview_on, model_dir, engine, sayall_on) = {
            let c = self.shared.cfg.lock().unwrap();
            (
                c.settings.dev.clone(),
                c.settings.desktop_preview,
                c.model_dir(&self.shared.root),
                c.settings.engine.clone(),
                c.settings.sayall_mode,
            )
        };
        let check = asr::check(&engine, &model_dir);
        if !(check.has_model && check.has_tokens) {
            let name = download::spec(&engine).map(|s| s.name).unwrap_or("识别");
            let msg = format!("{name} 模型未就绪，请先下载或选择模型目录");
            let _ = append_log(
                &self.shared.root,
                &format!("[{}] [model] StartRec rejected: {msg}", now_cn().0),
            );
            self.eval(&format!(
                "__realToast({},'err')",
                serde_json::to_string(&msg).unwrap()
            ));
            self.eval("__realState('idle')");
            return;
        }
        if !voicelet_shared::preview_gate(
            preview_on,
            live_asr::find_preview_model(&model_dir).is_some(),
        ) {
            let msg = "预览模型未下载，已阻止预览录音；请先在设置页下载预览模型";
            let _ = append_log(
                &self.shared.root,
                &format!(
                    "[{}] [preview] StartRec rejected: model missing",
                    now_cn().0
                ),
            );
            self.eval(&format!(
                "__realToast({},'err')",
                serde_json::to_string(&msg).unwrap()
            ));
            self.eval("__realState('idle')");
            self.push_preview_model();
            return;
        }
        self.session_hotwords = self.shared.effective_hotwords();
        self.shared.offline.preload(
            &engine,
            &self.shared.program_root,
            &model_dir,
            OFFLINE_FINAL_THREADS,
        );
        compute::ensure_preload(&self.shared, &engine, &model_dir);
        if self.shared.rec_active.swap(true, Ordering::SeqCst) {
            return;
        } // 去重：热键/球/胶囊
        self.rec_seq = self.rec_seq.wrapping_add(1);
        if !self.preview_pasted && !self.preview_final_text.trim().is_empty() {
            let text = self.preview_final_text.clone();
            let seq = self.preview_seq;
            self.queue_pending_paste(seq, text);
        }
        if preview_on && self.live.is_none() {
            // 首次/关闭预启动后的第一句：流式引擎马上会重新加载，先回到“未就绪”
            self.preview_engine_ok = None;
        }
        // 先把语音条亮出来（内部会收起文字窗），声卡初始化再在后台完成；
        // 否则用户按住后长时间看不到反馈。
        self.show_bar("rec", "正在聆听");
        self.eval("__realState('rec')");
        self.set_orb("rec");
        if let Some(it) = &self.tray_rec_item {
            it.set_text("停止录音");
        }
        // 流式模型常驻：识别与预览窗解耦，终稿直接用于上屏。
        let stream_model = live_asr::find_preview_model(&model_dir).is_some();
        if stream_model && self.live.is_none() {
            self.live = Some(live_asr::LivePreview::spawn(
                self.shared.program_root.clone(),
                model_dir.clone(),
                self.tx.clone(),
                self.final_slot.clone(),
            ));
        }
        if stream_model {
            self.preview_seq = self.preview_seq.wrapping_add(1);
            self.last_preview.clear();
        }
        let mut g = self.shared.rec.lock().unwrap();
        // 换了输入设备就重建采集流（否则整个进程都还用旧设备）
        if g.as_ref().map(|r| r.pref != dev).unwrap_or(true) {
            *g = None;
        }
        let mut rec_built = false;
        if g.is_none() {
            match audio::Recorder::new(&dev) {
                Ok(r) => {
                    sayall::attach_to_recorder(&self.shared, &r);
                    *g = Some(r);
                    rec_built = true;
                }
                Err(e) => {
                    self.shared.rec_active.store(false, Ordering::SeqCst);
                    let msg = format!("录音设备错误: {e}");
                    self.eval(&format!(
                        "__realToast({},'err')",
                        serde_json::to_string(&msg).unwrap()
                    ));
                    drop(g);
                    self.eval("__realState('idle')");
                    self.show_bar("err", &msg);
                    self.set_orb("err");
                    if let Some(it) = &self.tray_rec_item {
                        it.set_text("开始录音");
                    }
                    return;
                }
            }
        }
        let cable_dev = g
            .as_ref()
            .map(|r| r.device_name.to_ascii_lowercase().contains("cable output"))
            .unwrap_or(false);
        let sayall_rec = sayall_on && cable_dev;
        if let Some(r) = g.as_ref() {
            let seed: Vec<f32> = if sayall_rec {
                sayall::take_preroll(&self.shared, r.rate)
            } else {
                Vec::new()
            };
            let preroll_ms = (seed.len() as u64 * 1000 / r.rate.max(1) as u64) as usize;
            if !seed.is_empty() {
                let peak = seed.iter().fold(0.0f32, |m, &s| m.max(s.abs()));
                let _ = append_log(
                    &self.shared.root,
                    &format!(
                        "[{}] [sayall] 预录 {}ms peak={:.3}",
                        now_cn().0,
                        preroll_ms,
                        peak
                    ),
                );
            }
            let caps = asr::caps(&engine);
            // 流式可用时不再启动离线长音频后台，避免两份识别同时跑。
            if !preview_on && caps.max_ms > 0 && !stream_model {
                let session = long_asr::start(
                    self.shared.root.clone(),
                    self.shared.program_root.clone(),
                    model_dir.clone(),
                    engine.clone(),
                    self.rec_seq,
                    r.rate,
                );
                if !seed.is_empty() {
                    let _ = session.audio_tx.try_send(audio::AudioChunk {
                        seq: self.rec_seq,
                        samples: seed.clone(),
                    });
                }
                r.set_seg_tap(Some(session.audio_tx.clone()), self.rec_seq);
                self.long = Some(session);
            }
            if stream_model {
                if let Some(live) = &self.live {
                    r.set_tap(Some(live.audio_tx()), self.preview_seq);
                    if !seed.is_empty() {
                        live.start_with_preroll(self.preview_seq, r.rate, &seed);
                    } else {
                        live.start(self.preview_seq, r.rate);
                    }
                    let _ = append_log(
                        &self.shared.root,
                        &format!(
                            "[{}] [preview] tap start seq={}",
                            now_cn().0,
                            self.preview_seq
                        ),
                    );
                }
            }
            if !seed.is_empty() {
                r.start_with_preroll(&seed);
            } else {
                r.start();
            }
            let _ = append_log(
                &self.shared.root,
                &format!(
                    "[{}] [rec] seq={} started ready={}ms built={} dev={} sayall={} preroll={}ms",
                    now_cn().0,
                    self.preview_seq,
                    rec_t0.elapsed().as_millis(),
                    rec_built,
                    dev,
                    sayall_rec,
                    preroll_ms
                ),
            );
        }
        drop(g);
    }

    pub(crate) fn stop_rec(&mut self) {
        use std::sync::atomic::Ordering;
        self.release_stop_at = None;
        self.release_voice_seen = false;
        // 抬起事件可能没来（补偿路径 / 球触发 / 托盘触发），这里统一清钩子状态，
        // 否则下一次按下会被 HK_DOWN 判成“重复按下”而不触发。
        HK_DOWN.store(false, Ordering::SeqCst);
        REC_FROM_HOTKEY.store(false, Ordering::SeqCst);
        HK_RELEASE_TICKS.store(0, Ordering::SeqCst);
        REC_TICKS.store(0, Ordering::SeqCst);
        let _ = append_log(
            &self.shared.root,
            &format!("[{}] trigger StopRec", now_cn().0),
        );
        if !self.shared.rec_active.swap(false, Ordering::SeqCst) {
            return;
        } // 去重
          // 从停下这一刻就进入 busy，堵住“停下→开线程”之间再起一段的竞态。
        self.shared.rec_busy.store(true, Ordering::SeqCst);
        self.stop_at = Some(std::time::Instant::now());
        // 流式终稿就绪时不再进入“识别中”阶段：语音条停在“正在听…”，
        // 终稿一到直接上屏；只有离线兜底才显示处理中。
        let stream_ok = self.live.is_some() && self.preview_engine_ok != Some(false);
        if !stream_ok {
            // 先切圆圈/停波形，再复制音频 buffer；否则松键后还会看到波形残留
            self.eval("__realState('busy')");
            self.show_bar("busy", "识别中…");
            self.set_orb("busy");
        }
        if let Some(it) = &self.tray_rec_item {
            it.set_text("开始录音");
        }
        let (samples, rate, dropped) = {
            let g = self.shared.rec.lock().unwrap();
            if let Some(r) = g.as_ref() {
                r.set_tap(None, 0);
                r.set_seg_tap(None, 0);
            }
            if let Some(live) = &self.live {
                live.stop(self.preview_seq);
            }
            match g.as_ref() {
                Some(r) => {
                    let dropped = r.take_dropped();
                    (r.stop(), r.rate, dropped)
                }
                None => (vec![], 48000, 0),
            }
        };
        if dropped > 0 {
            let _ = append_log(
                &self.shared.root,
                &format!(
                    "[{}] [preview] tap dropped {} chunks seq={}",
                    now_cn().0,
                    dropped,
                    self.preview_seq
                ),
            );
        }
        let long_rx = self.long.take().map(|s| {
            let _ = s.stop_tx.send(());
            s.result_rx
        });
        if samples.len() < 1600 {
            self.shared.rec_busy.store(false, Ordering::SeqCst);
            self.preview_seq = self.preview_seq.wrapping_add(1);
            let _ = append_log(
                &self.shared.root,
                &format!(
                    "[{}] [utterance] ignored (silent): too-short-recording samples={}",
                    now_cn().0,
                    samples.len()
                ),
            );
            self.eval("__realState('idle')");
            if let Some(s) = &mut self.stream {
                s.cancel();
            }
            self.hide_bar();
            self.set_orb("idle");
            self.last_preview.clear();
            self.sync_eco();
            return;
        }
        let sh = self.shared.clone();
        let tx = self.tx.clone();
        let pseq = self.preview_seq;
        let ptext = self.last_preview.clone();
        let session_hotwords = self.session_hotwords.clone();
        let final_slot = self.final_slot.clone();
        let preview_on = self.shared.cfg.lock().unwrap().settings.desktop_preview;
        if preview_on {
            self.asr_pending.fetch_add(1, AO::SeqCst);
            if self
                .asr_tx
                .send(QueuedUtterance {
                    samples,
                    rate,
                    seq: pseq,
                    preview_text: ptext,
                    hotwords: session_hotwords.clone(),
                    long_rx,
                    final_slot: Some(final_slot),
                })
                .is_err()
            {
                self.asr_pending.fetch_sub(1, AO::SeqCst);
                self.shared.rec_busy.store(false, AO::SeqCst);
                self.eval("__realState('idle','识别队列异常');__realToast('识别队列异常','err')");
                return;
            }
            self.try_drain_pending_pastes();
            return;
        }
        let finished = Arc::new(AtomicBool::new(false));
        let cancel = Arc::new(AtomicBool::new(false));
        let (done_tx, done_rx) = std::sync::mpsc::channel::<()>();
        {
            let sh_wd = sh.clone();
            let tx_wd = tx.clone();
            let finished_wd = finished.clone();
            let cancel_wd = cancel.clone();
            std::thread::spawn(move || {
                if done_rx
                    .recv_timeout(std::time::Duration::from_secs(45))
                    .is_ok()
                {
                    return;
                }
                if finished_wd
                    .compare_exchange(false, true, AO::SeqCst, AO::SeqCst)
                    .is_err()
                {
                    return;
                }
                cancel_wd.store(true, AO::SeqCst);
                sh_wd.rec_busy.store(false, AO::SeqCst);
                let msg = "识别超时（45秒）· 已停止，未上屏".to_string();
                let _ = append_log(&sh_wd.root, &format!("[{}] [watchdog] {msg}", now_cn().0));
                let _ = tx_wd.send(Cmd::UtteranceError {
                    seq: pseq,
                    msg,
                    from_queue: false,
                    silent: false,
                });
                let _ = tx_wd.send(Cmd::RecBusyDone);
            });
            let sh_worker = sh.clone();
            let tx_worker = tx.clone();
            let finished_worker = finished.clone();
            let cancel_worker = cancel.clone();
            let hotwords_worker = session_hotwords;
            std::thread::spawn(move || {
                let res = process_utterance(
                    &sh_worker,
                    &samples,
                    rate,
                    pseq,
                    &ptext,
                    &hotwords_worker,
                    long_rx,
                    Some(final_slot),
                    &cancel_worker,
                    false,
                );
                if finished_worker
                    .compare_exchange(false, true, AO::SeqCst, AO::SeqCst)
                    .is_err()
                {
                    let _ = append_log(
                        &sh_worker.root,
                        &format!(
                            "[{}] [utterance] late result ignored after timeout",
                            now_cn().0
                        ),
                    );
                    let _ = done_tx.send(());
                    return;
                }
                match res {
                    Ok((js, _nchars, _ms)) => {
                        let _ = tx_worker.send(Cmd::Eval(js));
                        let _ = tx_worker.send(Cmd::RecBusyDone);
                    }
                    Err(e) => {
                        let silent = is_silent_utterance(&e);
                        let msg = format!("{e}");
                        let _ = tx_worker.send(Cmd::UtteranceError {
                            seq: pseq,
                            msg,
                            from_queue: false,
                            silent,
                        });
                        let _ = tx_worker.send(Cmd::RecBusyDone);
                    }
                }
                let _ = done_tx.send(());
            });
        }
    }

    /// 静默放弃当前录音（modifier-only 组合键取消）：停采集/流式、收 UI，不识别也不提示。
    /// 故意不清 HK_DOWN 等热键状态：右 Alt 可能还按着，清掉会让自动重复的 DOWN 变成一次新录音。
    pub(crate) fn abandon_recording(&mut self) {
        use std::sync::atomic::Ordering;
        self.release_stop_at = None;
        if !self.shared.rec_active.swap(false, Ordering::SeqCst) {
            return;
        }
        // live.stop 必须用被放弃这句的原 seq；随后再把 preview_seq 前移，让旧句收尾消息作废。
        let old_seq = self.preview_seq;
        {
            let g = self.shared.rec.lock().unwrap();
            if let Some(r) = g.as_ref() {
                r.set_tap(None, 0);
                r.set_seg_tap(None, 0);
                let _ = r.stop();
            }
            if let Some(live) = &self.live {
                live.stop(old_seq);
            }
        }
        self.preview_seq = self.preview_seq.wrapping_add(1);
        if let Some(s) = self.long.take() {
            let _ = s.stop_tx.send(());
        }
        self.last_preview.clear();
        self.eval("__realState('idle')");
        if let Some(s) = &mut self.stream {
            s.cancel();
        }
        self.hide_bar();
        self.set_orb("idle");
        if let Some(it) = &self.tray_rec_item {
            it.set_text("开始录音");
        }
        self.sync_eco();
    }
}

/// 自动听模式（SayAll 模式）：CABLE Output 从纯零变成有音频流（SayAll 按键开始推流）
/// 就起录，不等音量达到语音阈值。SayAll 1.9.95+ 已不再写旧文本诊断日志，只能靠音频本身。
/// 按住说话期间 CABLE 有麦克风底噪；SayAll 真正停止后 CABLE 变为纯零。
/// 停顿期间不停止，纯零保持约 1.8 秒才定稿：1 秒会在自然停顿处把一句切成两段、
/// 刚定稿完又立刻弹第二次；1.8 秒可覆盖实测约 1 秒的 SayAll 流间零隙，又明显短于 8 秒。
pub(crate) const AUTO_SPEECH_LEVEL: f32 = 0.02;
/// 连续非零音频帧达到这个数才起录，防单帧数字毛刺；2 帧约 20–40ms，基本无感。
pub(crate) const AUTO_ONSET_FRAMES: u32 = 2;
pub(crate) const AUTO_STREAM_ZERO_LEVEL: f32 = 0.00001;
pub(crate) const AUTO_STREAM_END_GRACE_MS: u64 = 1800;
pub(crate) const AUTO_FRAME_STALL_MS: u64 = 8000;

/// 自动听模式：语音帧电平是否达到“开始说话”的阈值。
pub(crate) fn auto_frame_level(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let rms = (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt();
    (rms * 3.0).min(1.0)
}

/// 自动听是否应当发起一次录音：需自动模式、当前未录且不在识别中、听到说话。
pub(crate) fn auto_should_start(
    auto_mode: bool,
    rec_active: bool,
    rec_busy: bool,
    loud: bool,
) -> bool {
    auto_mode && !rec_active && !rec_busy && loud
}

/// 语音流是否仍活着：不按键模式下 SayAll 停止写 CABLE 后，CPAL 帧为纯零。
pub(crate) fn auto_stream_is_alive(samples: &[f32]) -> bool {
    samples.iter().any(|s| s.abs() > AUTO_STREAM_ZERO_LEVEL)
}

/// 自动听是否应当定稿：自动模式、正在录音、尚未发过停止、CABLE 纯零已达宽限。
pub(crate) fn auto_should_stop(
    auto_mode: bool,
    rec_active: bool,
    stop_sent: bool,
    stream_zero_ms: u64,
) -> bool {
    auto_mode && rec_active && !stop_sent && stream_zero_ms >= AUTO_STREAM_END_GRACE_MS
}

pub(crate) const OFFLINE_FINAL_BUDGET_DEFAULT_MS: u64 = 2200;

pub(crate) fn offline_final_budget_ms() -> u64 {
    std::env::var("VOICELET_FINAL_BUDGET_MS")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or(OFFLINE_FINAL_BUDGET_DEFAULT_MS)
}

/// 启动/换设备后提前打开录音流，避免第一次按热键时同步建流吞掉开头一两个字。
pub(crate) fn prewarm_recorder(sh: &Arc<Shared>) {
    let dev = sh.cfg.lock().unwrap().settings.dev.clone();
    let sh2 = sh.clone();
    let _ = std::thread::Builder::new()
        .name("voicelet-rec-prewarm".into())
        .spawn(move || {
            let t0 = std::time::Instant::now();
            match audio::Recorder::new(&dev) {
                Ok(r) => {
                    if crate::sayall::attach_to_recorder(&sh2, &r) {
                        let _ = append_log(
                            &sh2.root,
                            &format!(
                                "[{}] [sayall] 监听已挂到录音器 dev={}",
                                now_cn().0,
                                r.device_name
                            ),
                        );
                    }
                    {
                        let mut g = sh2.rec.lock().unwrap();
                        if g.as_ref().map(|x| x.pref != dev).unwrap_or(true) {
                            *g = Some(r);
                        }
                    }
                    let _ = append_log(
                        &sh2.root,
                        &format!(
                            "[{}] [rec] prewarm dev={} {}ms",
                            now_cn().0,
                            dev,
                            t0.elapsed().as_millis()
                        ),
                    );
                }
                Err(e) => {
                    let _ = append_log(
                        &sh2.root,
                        &format!("[{}] [rec] prewarm FAILED dev={}: {e}", now_cn().0, dev),
                    );
                }
            }
        });
}

pub(crate) fn asr_queue_worker(
    rx: mpsc::Receiver<QueuedUtterance>,
    sh: Arc<Shared>,
    tx: Sender<Cmd>,
    pending: Arc<AtomicUsize>,
) {
    while let Ok(u) = rx.recv() {
        let cancel = AtomicBool::new(false);
        match process_utterance(
            &sh,
            &u.samples,
            u.rate,
            u.seq,
            &u.preview_text,
            &u.hotwords,
            u.long_rx,
            u.final_slot,
            &cancel,
            true,
        ) {
            Ok((js, _n, _ms)) => {
                let _ = tx.send(Cmd::Eval(js));
            }
            Err(e) => {
                let silent = is_silent_utterance(&e);
                let msg = format!("{e}");
                let _ = tx.send(Cmd::UtteranceError {
                    seq: u.seq,
                    msg,
                    from_queue: true,
                    silent,
                });
            }
        }
        if pending.fetch_sub(1, AO::SeqCst) == 1 {
            let _ = tx.send(Cmd::RecBusyDone);
        }
    }
}

/// 等流式终稿进槽（live worker 在识别收尾时写入），非空才算数；超时返回 None。
pub(crate) fn wait_stream_final(
    slot: &Arc<std::sync::Mutex<Option<live_asr::StreamFinal>>>,
    seq: u64,
    timeout: std::time::Duration,
) -> Option<live_asr::PartialResult> {
    let start = std::time::Instant::now();
    loop {
        {
            let g = match slot.lock() {
                Ok(g) => g,
                Err(_) => return None,
            };
            if let Some((s, r)) = g.as_ref() {
                if *s == seq && !r.text.trim().is_empty() {
                    return Some(r.clone());
                }
            }
        }
        if start.elapsed() >= timeout {
            return None;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

/// 极短且无预览字的轻触（如 290ms 轻碰）：结果为空时静默忽略，不弹红字也不回退 CPU 白等。
/// 只看有效声段（active/voiced），不看总录音时长（长按里带一段极小噪声/语气也照样静默）。
pub(crate) fn tiny_silent_utterance(preview_chars: usize, voiced_ms: u32, active_ms: u32) -> bool {
    preview_chars == 0 && voiced_ms < 400 && active_ms <= 600
}

/// 低电平轻碰/气声：门禁未放行、峰值低于起说阈值、有效段不足 400ms、总活动不足 600ms。
/// 即使预览模型碰巧出了几个字，也不该用“没听清 · 再说一遍”红字打扰用户。
pub(crate) fn low_level_blip(
    gate_accepted: bool,
    peak: f32,
    voiced_ms: u32,
    active_ms: u32,
) -> bool {
    !gate_accepted && peak < AUTO_SPEECH_LEVEL && voiced_ms < 400 && active_ms <= 600
}

/// 静默忽略标记：只落日志并复位 UI，不弹红字（极短误触/无声/空结果）。
#[derive(Debug)]
struct SilentUtterance(&'static str);
impl std::fmt::Display for SilentUtterance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}
impl std::error::Error for SilentUtterance {}
pub(crate) fn silent_utterance(reason: &'static str) -> anyhow::Error {
    anyhow::Error::new(SilentUtterance(reason))
}
pub(crate) fn is_silent_utterance(e: &anyhow::Error) -> bool {
    e.downcast_ref::<SilentUtterance>().is_some()
}

/// 离线定稿是否把音频裁到 VAD 语音段：流式已出字、短促旁路放行或短录音都不裁；
/// 只有长录音且 VAD 有 ≥1s 的明确浊音才裁，避免低电平/底噪偏高时 voiced 只框到
/// 几百毫秒、把整段话裁没（吞字）。
/// 旧句失败提示只在“它仍是最新句且当前没在录音”时展示；
/// 否则（新一句已开始/正在听）只记日志，不弹 toast/不动 UI。
pub(crate) fn should_surface_utterance_error(seq: u64, current_seq: u64, rec_active: bool) -> bool {
    seq == current_seq && !rec_active
}

pub(crate) fn should_trim_offline(
    gate_accepted: bool,
    voiced_ms: u32,
    preview_chars: usize,
    full_ms: u64,
) -> bool {
    gate_accepted && preview_chars < 2 && voiced_ms >= 1000 && full_ms > 12_000
}

/// 离线定稿结果是否明显比预览短（疑似吞字）：明显短就拒绝，回退到流式/预览。
/// 实测放开这条（按前缀/格式化后字数比较）会把 GPU Qwen 的误识短句（如“思求”）
/// 当成正确离线结果放行；在 GPU 引擎质量未修前必须保留原保守拒稿。
pub(crate) fn offline_result_too_short(final_chars: usize, preview_chars: usize) -> bool {
    preview_chars >= 4 && final_chars + 2 < preview_chars
}

/// 长句（≥8s）且预览已经出字可用：直接走流式终稿快出（不再等离线 Qwen 1–1.5s）。
pub(crate) const FAST_STREAM_MIN_MS: u64 = 8_000;
pub(crate) fn fast_stream_eligible(
    preview_mode: bool,
    preview_usable: bool,
    audio_ms: u64,
    engine: &str,
) -> bool {
    preview_mode && preview_usable && audio_ms >= FAST_STREAM_MIN_MS && engine == "qwen"
}

pub(crate) fn process_utterance(
    sh: &Arc<Shared>,
    samples: &[f32],
    rate: u32,
    preview_seq: u64,
    preview_text: &str,
    hotwords: &[config::Hotword],
    long_rx: Option<Receiver<long_asr::LongMsg>>,
    final_slot: Option<Arc<std::sync::Mutex<Option<live_asr::StreamFinal>>>>,
    cancel: &AtomicBool,
    queued: bool,
) -> anyhow::Result<(String, usize, u64)> {
    let root = sh.root.clone();
    let check_cancel = || -> anyhow::Result<()> {
        if cancel.load(AO::Relaxed) {
            anyhow::bail!("识别已取消")
        }
        Ok(())
    };
    let (cfg_snapshot, model_dir) = {
        let g = sh.cfg.lock().unwrap();
        (g.clone(), g.model_dir(&root))
    };
    let opts = textnorm::Opts {
        auto_punc: cfg_snapshot.settings.auto_punc,
        arabic_num: cfg_snapshot.settings.arabic_num,
        en_cap: cfg_snapshot.settings.en_cap,
        fuzzy: cfg_snapshot.settings.fuzzy,
    };
    let s16_full = asr::resample_to_16k(samples, rate);
    // 人声门禁：不再用“整段峰值 > 0.003”放行底噪/键盘敲击。
    // 噪声底 + 过零率 + 自相关浊音，没人声就不进 ASR（也就不会编出「嗯」）。
    let gate = vad::analyze(&s16_full, 16000);
    let preview_chars = preview_text
        .trim()
        .chars()
        .filter(|c| !c.is_whitespace())
        .count();
    let _ = append_log(
        &root,
        &format!(
            "[{}] [gate] peak={:.4} floor={:.4} active={}ms voiced={}ms accepted={} preview={}字",
            now_cn().0,
            gate.peak,
            gate.floor,
            gate.active_ms,
            gate.voiced_ms,
            gate.accepted,
            preview_chars
        ),
    );
    let rescue = vad::preview_rescue(preview_text, gate.peak);
    if !gate.accepted && !rescue {
        let _ = append_log(
            &root,
            &format!(
                "[{}] [utterance] silent ignore no-voice (active={}ms voiced={}ms peak={:.4} preview={}字)",
                now_cn().0,
                gate.active_ms,
                gate.voiced_ms,
                gate.peak,
                preview_chars
            ),
        );
        return Err(silent_utterance("no-voice"));
    }
    if !gate.accepted {
        let _ = append_log(
            &root,
            &format!(
                "[{}] [gate] preview rescue preview={}字 peak={:.4}",
                now_cn().0,
                preview_chars,
                gate.peak
            ),
        );
    }
    let full_ms = s16_full.len() as u64 * 1000 / 16000;
    let s16 = if should_trim_offline(gate.accepted, gate.voiced_ms, preview_chars, full_ms) {
        gate.trim(&s16_full)
    } else {
        s16_full.as_slice()
    };
    if s16.is_empty() {
        return Err(silent_utterance("empty-audio"));
    }
    let audio_ms = s16.len() as u64 * 1000 / 16000;
    check_cancel()?;
    let offline_engine = cfg_snapshot.settings.engine.clone();
    let caps_pre = asr::caps(&offline_engine);
    let budget_ms = offline_final_budget_ms();
    let preview_mode_now =
        cfg_snapshot.settings.desktop_preview && cfg_snapshot.settings.out == "clip";
    let preview_usable = preview_chars >= 10 && !asr::degenerate(preview_text.trim());
    let fast_stream_pre =
        fast_stream_eligible(preview_mode_now, preview_usable, audio_ms, &offline_engine);
    // 快出通道：长句且预览可用时不等离线 Qwen（否则 10–20s 句松手后要等 1–1.5s）；
    // 直接等流式终稿（≤500ms），拿不到再用预览文本兜底，不进 CPU recognize_full。
    let offline_eligible = !fast_stream_pre
        && budget_ms > 0
        && matches!(offline_engine.as_str(), "sensevoice" | "qwen" | "firered")
        && (caps_pre.max_ms == 0 || audio_ms <= caps_pre.max_ms as u64)
        && crate::download::find_model(&offline_engine, &model_dir).is_some();
    // 先发起进程内离线定稿（与等流式终稿并行），不阻塞录音线程。
    // 计算设备路由：GPU 就绪且允许时走自研 GPU 管线，否则走 CPU 离线 worker；
    // GPU 允许但未加载时顺带催一次预热（预热完成后下一句自动走 GPU）。
    let offline_req = if offline_eligible {
        let compute_mode = cfg_snapshot.settings.compute.clone();
        if compute::gpu_allowed(&compute_mode, &offline_engine) && !sh.gpu.is_ready() {
            compute::ensure_preload(sh, &offline_engine, &model_dir);
        }
        let cpu_start = || {
            sh.offline
                .start_recognize(
                    preview_seq,
                    s16.to_vec(),
                    16000,
                    &offline_engine,
                    &sh.program_root,
                    &model_dir,
                    OFFLINE_FINAL_THREADS,
                )
                .map(|rx| {
                    compute::FinalJob::new(
                        compute::FinalRx::Cpu(rx),
                        compute::Source::Cpu,
                        &offline_engine,
                        budget_ms,
                    )
                })
        };
        if compute::use_gpu(&compute_mode, &offline_engine, sh.gpu.is_ready()) {
            match sh
                .gpu
                .start_recognize(preview_seq, &offline_engine, s16.to_vec(), 16000)
            {
                Some(rx) => Some(compute::FinalJob::new(
                    compute::FinalRx::Gpu(rx),
                    compute::Source::Gpu,
                    &offline_engine,
                    budget_ms,
                )),
                // GPU 线程已不在 → 当前句直接改走 CPU
                None => cpu_start(),
            }
        } else {
            cpu_start()
        }
    } else {
        None
    };
    // 流式终稿通常松手后几十毫秒内进槽；快出句给 500ms，其余 250ms，拿不到才退回离线识别。
    let wait_ms: u64 = if fast_stream_pre { 500 } else { 250 };
    let stream_start = std::time::Instant::now();
    let stream_final = match &final_slot {
        Some(slot) => {
            wait_stream_final(slot, preview_seq, std::time::Duration::from_millis(wait_ms))
        }
        None => None,
    };
    let stream_ms = stream_start.elapsed().as_millis() as u64;
    let asr = asr::Asr::locate(&sh.program_root, &model_dir, &cfg_snapshot.settings.engine)?;
    let caps = asr::caps(&cfg_snapshot.settings.engine);
    let long_result = if let Some(rx) = long_rx {
        let mut parts = Vec::new();
        let mut done = false;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                let _ = append_log(&root, &format!("[{}] [long] wait timeout", now_cn().0));
                break;
            }
            match rx.recv_timeout(left) {
                Ok(long_asr::LongMsg::Part(p)) => parts.push(p),
                Ok(long_asr::LongMsg::Done) => {
                    done = true;
                    break;
                }
                Ok(long_asr::LongMsg::Error(e)) => {
                    let _ =
                        append_log(&root, &format!("[{}] [long] worker error: {e}", now_cn().0));
                    break;
                }
                Err(_) => break,
            }
        }
        if done && !parts.is_empty() {
            let rec = asr::stitch(&parts);
            let _ = append_log(
                &root,
                &format!(
                    "[{}] [long] use parts={} chars={}",
                    now_cn().0,
                    parts.len(),
                    rec.text.chars().filter(|c| !c.is_whitespace()).count()
                ),
            );
            Some(rec)
        } else {
            None
        }
    } else {
        None
    };
    std::fs::create_dir_all(root.join("data"))?;
    let stream_ok = stream_final
        .as_ref()
        .map(|sf| !sf.text.trim().is_empty() && !asr::degenerate(&sf.text))
        .unwrap_or(false);
    let mut raw = String::new();
    let mut tokens: Vec<String> = Vec::new();
    let mut ts: Vec<f32> = Vec::new();
    let mut ms = 0u64;
    let mut offline_used = false;
    if offline_req.is_some() && preview_mode_now {
        let _ = sh.tx_cmd.send(Cmd::Bar {
            st: "busy".into(),
            msg: String::new(),
        });
    }
    if let Some(mut job) = offline_req {
        let eng = job.engine.clone();
        let (res, source) = job.wait(|why| {
            let _ = append_log(
                &root,
                &format!(
                    "[{}] [gpu] final failed ({}), 当前句改派 CPU engine={} audio={}ms",
                    now_cn().0,
                    why,
                    offline_engine,
                    audio_ms
                ),
            );
            sh.offline
                .start_recognize(
                    preview_seq,
                    s16.to_vec(),
                    16000,
                    &offline_engine,
                    &sh.program_root,
                    &model_dir,
                    OFFLINE_FINAL_THREADS,
                )
                .map(compute::FinalRx::Cpu)
        });
        let src = source.as_str();
        match res {
            Ok(compute::FinalReply::Ok {
                seq: s,
                text: txt,
                elapsed_ms,
            }) if s == preview_seq
                && !txt.text.trim().is_empty()
                && !asr::degenerate(&txt.text) =>
            {
                let final_chars = txt.text.chars().filter(|c| !c.is_whitespace()).count();
                if offline_result_too_short(final_chars, preview_chars) {
                    // 离线结果比预览少太多，多半是音频被裁短/识别退化；别用它覆盖预览，走回退。
                    let _ = append_log(
                        &root,
                        &format!(
                            "[{}] [asr] final engine={} source={} rejected-short ms={} chars={} preview={} -> fallback",
                            now_cn().0,
                            eng,
                            src,
                            elapsed_ms,
                            final_chars,
                            preview_chars
                        ),
                    );
                } else {
                    raw = txt.text;
                    tokens = txt.tokens;
                    ts = txt.timestamps;
                    ms = txt.ms;
                    offline_used = true;
                    let _ = append_log(
                        &root,
                        &format!(
                            "[{}] [asr] final engine={} source={} inproc=ok ms={} wait={}ms audio={}ms chars={} stream_ref={}",
                            now_cn().0,
                            eng,
                            src,
                            elapsed_ms,
                            job.elapsed().as_millis(),
                            audio_ms,
                            raw.chars().filter(|c| !c.is_whitespace()).count(),
                            stream_ok
                        ),
                    );
                }
            }
            Ok(compute::FinalReply::Ok { .. }) => {
                let _ = append_log(
                    &root,
                    &format!(
                        "[{}] [asr] final engine={} source={} rejected seq/empty -> fallback",
                        now_cn().0,
                        eng,
                        src
                    ),
                );
            }
            Ok(compute::FinalReply::Err {
                seq,
                msg,
                elapsed_ms,
            }) => {
                let _ = append_log(
                    &root,
                    &format!(
                        "[{}] [asr] final engine={} source={} seq={} FAILED ms={} err={} -> fallback",
                        now_cn().0,
                        eng,
                        src,
                        seq,
                        elapsed_ms,
                        msg.chars().take(160).collect::<String>()
                    ),
                );
            }
            Err(e) => {
                let why = match e {
                    compute::WaitErr::Timeout => "timeout",
                    compute::WaitErr::Disconnected => "disconnected",
                };
                let _ = append_log(
                    &root,
                    &format!(
                        "[{}] [asr] final engine={} source={} {} budget={}ms -> fallback",
                        now_cn().0,
                        eng,
                        src,
                        why,
                        budget_ms
                    ),
                );
            }
        }
    }
    if !offline_used {
        if stream_ok {
            let sf = stream_final.expect("stream_ok checked above");
            raw = sf.text;
            tokens = sf.tokens;
            ts = sf.timestamps;
            ms = stream_ms;
            let _ = append_log(
                &root,
                &format!(
                    "[{}] [asr] fast stream seq={} engine=stream audio={}ms chars={}",
                    now_cn().0,
                    preview_seq,
                    audio_ms,
                    raw.chars().filter(|c| !c.is_whitespace()).count()
                ),
            );
        } else if let Some(lr) = long_result {
            raw = lr.text;
            tokens = lr.tokens;
            ts = lr.ts;
            ms = lr.ms;
        } else if cfg_snapshot.settings.engine == "qwen" && audio_ms >= 28_000 && preview_usable {
            raw = preview_text.trim().to_string();
            tokens = Vec::new();
            ts = Vec::new();
            ms = 0;
            let _ = append_log(
                &root,
                &format!(
                    "[{}] [asr] skip engine=qwen audio={}ms fallback=preview-fast",
                    now_cn().0,
                    audio_ms
                ),
            );
        } else if fast_stream_pre {
            // 长句快出通道：流式终稿 500ms 没进槽 → 用预览文本兜底，绝不掉进 CPU Qwen 长时间等待。
            raw = preview_text.trim().to_string();
            tokens = Vec::new();
            ts = Vec::new();
            ms = 0;
            let _ = append_log(
                &root,
                &format!(
                    "[{}] [asr] skip engine=qwen audio={}ms fallback=preview-fast (fast-stream miss)",
                    now_cn().0,
                    audio_ms
                ),
            );
        } else if tiny_silent_utterance(preview_chars, gate.voiced_ms, gate.active_ms)
            || low_level_blip(gate.accepted, gate.peak, gate.voiced_ms, gate.active_ms)
        {
            let _ = append_log(
                &root,
                &format!(
                    "[{}] [asr] silent ignore tiny/quiet empty audio={}ms voiced={}ms (skip CPU fallback)",
                    now_cn().0,
                    audio_ms,
                    gate.voiced_ms
                ),
            );
            return Err(silent_utterance("tiny-empty"));
        } else {
            let _ = append_log(
                &root,
                &format!(
                    "[{}] [asr] start engine={} audio={}ms timeout=30000ms",
                    now_cn().0,
                    cfg_snapshot.settings.engine,
                    audio_ms
                ),
            );
            let rec = if caps.max_ms > 0 && audio_ms > caps.max_ms as u64 {
                asr.recognize_segmented_samples(s16, caps)?
            } else {
                asr.recognize_samples(s16)?
            };
            let _ = append_log(&root, &format!("[{}] [asr] done ms={}", now_cn().0, rec.ms));
            check_cancel()?;
            raw = rec.text;
            tokens = rec.tokens;
            ts = rec.ts;
            ms = rec.ms;
        }
    }
    let bad = asr::degenerate(&raw)
        || asr::long_audio_degenerate(&cfg_snapshot.settings.engine, audio_ms, &raw, preview_chars);
    if bad && preview_usable {
        let _ = append_log(
            &root,
            &format!(
                "[{}] [asr] fallback=preview engine={} audio={}ms raw={}字 preview={}字",
                now_cn().0,
                cfg_snapshot.settings.engine,
                audio_ms,
                raw.chars().filter(|c| !c.is_whitespace()).count(),
                preview_chars
            ),
        );
        raw = preview_text.trim().to_string();
        tokens.clear();
        ts.clear();
    } else if bad {
        if tiny_silent_utterance(preview_chars, gate.voiced_ms, gate.active_ms) {
            let _ = append_log(
                &root,
                &format!(
                    "[{}] [asr] silent ignore tiny/quiet degenerate audio={}ms voiced={}ms",
                    now_cn().0,
                    audio_ms,
                    gate.voiced_ms
                ),
            );
            return Err(silent_utterance("tiny-bad"));
        }
        match asr::Asr::locate(&sh.program_root, &model_dir, "sensevoice")
            .and_then(|fb| fb.recognize_samples(s16))
        {
            Ok(fb) => {
                let _ = append_log(
                    &root,
                    &format!(
                        "[{}] [asr] fallback=sensevoice engine={} audio={}ms",
                        now_cn().0,
                        cfg_snapshot.settings.engine,
                        audio_ms
                    ),
                );
                raw = fb.text;
                tokens = fb.tokens;
                ts = fb.ts;
                ms = fb.ms;
            }
            Err(e) => {
                let _ = append_log(
                    &root,
                    &format!("[{}] [asr] fallback=sensevoice failed: {e}", now_cn().0),
                );
            }
        }
        if asr::degenerate(&raw) {
            if tiny_silent_utterance(preview_chars, gate.voiced_ms, gate.active_ms)
                || low_level_blip(gate.accepted, gate.peak, gate.voiced_ms, gate.active_ms)
            {
                return Err(silent_utterance("tiny-bad"));
            }
            anyhow::bail!("没听清 · 再说一遍");
        }
    }
    if raw.trim().is_empty() {
        if tiny_silent_utterance(preview_chars, gate.voiced_ms, gate.active_ms)
            || low_level_blip(gate.accepted, gate.peak, gate.voiced_ms, gate.active_ms)
        {
            let _ = append_log(
                &root,
                &format!(
                    "[{}] [asr] silent ignore tiny/quiet empty audio={}ms voiced={}ms",
                    now_cn().0,
                    audio_ms,
                    gate.voiced_ms
                ),
            );
            return Err(silent_utterance("tiny-empty"));
        }
        let _ = append_log(
            &root,
            &format!("[{}] 模型无输出（有电平但没听清），未上屏", now_cn().0),
        );
        anyhow::bail!("没听清 · 再说一遍");
    }
    // 窄兜底：只有“嗯/呃/啊…”且浊音不足 400ms，多半是叹气/噪声被模型填词。
    if vad::filler_only(raw.trim()) && gate.voiced_ms < 400 {
        let _ = append_log(
            &root,
            &format!(
                "[{}] [gate] 仅语气词且浊音不足（voiced={}ms），未上屏",
                now_cn().0,
                gate.voiced_ms
            ),
        );
        if tiny_silent_utterance(preview_chars, gate.voiced_ms, gate.active_ms)
            || low_level_blip(gate.accepted, gate.peak, gate.voiced_ms, gate.active_ms)
        {
            return Err(silent_utterance("tiny-filler"));
        }
        anyhow::bail!("没听清 · 再说一遍");
    }
    let (text, changes) = textnorm::normalize(&raw, &tokens, &ts, &opts, hotwords);
    check_cancel()?;
    let preview_mode = cfg_snapshot.settings.desktop_preview && cfg_snapshot.settings.out == "clip";
    let _ = append_log(
        &root,
        &format!(
            "[{}] [out] start mode={} chars={}",
            now_cn().0,
            if preview_mode {
                "preview"
            } else {
                cfg_snapshot.settings.out.as_str()
            },
            text.chars().count()
        ),
    );
    let mut delivery_mode: &'static str = if preview_mode { "preview" } else { "" };
    if preview_mode {
        check_cancel()?;
        let spans = preview_diff::build(preview_text, &text, &changes);
        let _ = sh.tx_cmd.send(Cmd::PreviewFinal {
            seq: preview_seq,
            text: text.clone(),
            hot: spans.hot,
            weak: spans.weak,
        });
        let _ = append_log(
            &root,
            &format!(
                "[{}] 预览定稿 {}字 纠错{}处（等待发送动画/粘贴）",
                now_cn().0,
                text.chars().count(),
                changes.len()
            ),
        );
    } else {
        check_cancel()?;
        let tx_typing = sh.tx_typing.clone();
        let _ = tx_typing.send(format!(
            "window.__streamStart&&window.__streamStart({})",
            serde_json::to_string(&text).unwrap_or_else(|_| "\"\"".into())
        ));
        let _ = sh.tx_cmd.send(Cmd::StreamStart(text.clone()));
        let deliver_start = std::time::Instant::now();
        let res = deliver_ime_primary(&text, 0, &root, cfg_snapshot.settings.fallback);
        let deliver_ms = deliver_start.elapsed().as_millis();
        let stream_ok = res.is_ok();
        delivery_mode = if stream_ok { "ime" } else { "" };
        let _ = tx_typing.send(format!(
            "window.__streamEnd&&window.__streamEnd({});window.__typing&&window.__typing(0,0)",
            if stream_ok { "true" } else { "false" }
        ));
        let _ = sh.tx_cmd.send(Cmd::StreamEnd { ok: stream_ok });
        if let Err(e) = res {
            let _ = append_log(&root, &format!("[{}] 文字输出失败：{e}", now_cn().0));
            return Err(e);
        }
        let _ = append_log(
            &root,
            &format!(
                "[{}] 上屏 {}字 mode={} speed={} 用时{}ms",
                now_cn().0,
                text.chars().count(),
                cfg_snapshot.settings.out,
                cfg_snapshot.settings.speed,
                deliver_ms
            ),
        );
    }
    // 勾必须在“文字真正投递完成”这一刻出现；预览模式由预览窗自己的 Sending/Done
    // 负责，这里的 Bar ok 只用于把 orb/主状态切回 idle。
    let _ = sh.tx_cmd.send(Cmd::Bar {
        st: "ok".into(),
        msg: String::new(),
    });
    let now = now_cn();
    let engine_name = download::spec(&cfg_snapshot.settings.engine)
        .map(|s| s.name)
        .unwrap_or("SenseVoice-Small");
    let device_name = match cfg_snapshot.settings.dev.as_str() {
        "cable" => "CABLE Output".to_string(),
        "usb" => "USB Audio".to_string(),
        "realtek" => "Realtek".to_string(),
        other => other.to_string(),
    };
    let entry = config::HistEntry {
        ts: now.0.clone(),
        date: now.1.clone(),
        dur: s16.len() as f64 / 16000.0,
        engine: engine_name.into(),
        device: device_name,
        ms,
        text: text.clone(),
        fix: changes.len() as u32,
    };
    {
        let mut g = sh.cfg.lock().unwrap();
        g.history.insert(0, entry.clone());
        if g.history.len() > 100 {
            g.history.pop();
        }
        // 词库命中计数：只统计已加载词包里的 Hotword; 手动热词 src="手动" 不参与。
        for c in &changes {
            if let Some(p) = g
                .packs
                .iter_mut()
                .find(|p| format!("词包:{}@{}", p.name, p.version) == c.src)
            {
                p.hits = p.hits.saturating_add(1);
            }
        }
        if let Err(e) = g.save(&root) {
            log_cfg_error(&root, "保存识别历史", &e);
        }
    }
    let detail = correct::summarize(&changes);
    let _ = append_log(
        &root,
        &format!(
            "[{}] 识别完成 {}ms 纠错{}处 输出{}字 {}",
            now.0,
            ms,
            changes.len(),
            text.chars().count(),
            if detail.is_empty() {
                String::new()
            } else {
                format!("| {detail}")
            }
        ),
    );
    let chars = text.chars().count();
    let delivery_payload = format!("{{\"mode\":\"{}\",\"chars\":{}}}", delivery_mode, chars);
    let state_msg = format!("完成 · 耗时{ms}ms");
    let state_js = if queued {
        String::new()
    } else {
        format!(
            ";__realState('idle',{})",
            serde_json::to_string(&state_msg).unwrap()
        )
    };
    Ok((
        format!(
            "__realResult({}, {}){}",
            serde_json::to_string(&entry).unwrap(),
            delivery_payload,
            state_js
        ),
        chars,
        ms,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_trim_never_cuts_when_preview_has_words() {
        // 2026-12-15 吞字现场：4s 录音 preview=12字，但 voiced 只框到 140ms → 不能再裁。
        assert!(!should_trim_offline(true, 140, 12, 4000));
        assert!(!should_trim_offline(true, 140, 0, 4000));
        assert!(!should_trim_offline(true, 600, 0, 8000));
        // 长录音但 voiced 只有几百毫秒（低电平假浊音，如 19:08 的 220ms）也不裁。
        assert!(!should_trim_offline(true, 220, 0, 20000));
        assert!(!should_trim_offline(true, 600, 0, 20000));
        assert!(!should_trim_offline(true, 600, 1, 20000));
        // 长录音且明确浊音 ≥1s 才裁；有流式预览字则不裁；未放行不裁。
        assert!(should_trim_offline(true, 1500, 0, 20000));
        assert!(should_trim_offline(true, 1000, 1, 20000));
        assert!(!should_trim_offline(true, 1500, 2, 20000));
        assert!(!should_trim_offline(false, 1500, 0, 20000));
    }

    #[test]
    fn offline_short_result_rejected() {
        assert!(offline_result_too_short(4, 12));
        assert!(!offline_result_too_short(12, 12));
        assert!(!offline_result_too_short(10, 12));
        assert!(!offline_result_too_short(3, 5));
    }

    #[test]
    fn offline_trim_requires_confident_voiced_ms() {
        assert!(!should_trim_offline(true, 220, 0, 20_000));
        assert!(!should_trim_offline(true, 999, 0, 20_000));
        assert!(should_trim_offline(true, 1000, 0, 20_000));
    }

    #[test]
    fn utterance_error_surfaces_only_for_current_idle_sentence() {
        // 当前句、没在录音 → 正常提示
        assert!(should_surface_utterance_error(7, 7, false));
        // 旧句错误（新一句已开始）→ 抑制
        assert!(!should_surface_utterance_error(6, 7, false));
        // 正在录音（不管 seq 是否碰巧相同）→ 抑制
        assert!(!should_surface_utterance_error(7, 7, true));
        assert!(!should_surface_utterance_error(6, 7, true));
    }

    #[test]
    fn auto_listen_level_and_silence_gating() {
        let silence = vec![0.0f32; 1600];
        assert_eq!(auto_frame_level(&[]), 0.0);
        assert!(auto_frame_level(&silence) < AUTO_SPEECH_LEVEL);
        let speech: Vec<f32> = (0..1600)
            .map(|i| 0.08 * (std::f32::consts::TAU * i as f32 / 160.0).sin())
            .collect();
        assert!(auto_frame_level(&speech) >= AUTO_SPEECH_LEVEL);
        // 电平兜底起录：自动模式、未录、识别空闲、听到说话，四条缺一不可
        assert!(auto_should_start(true, false, false, true));
        assert!(!auto_should_start(false, false, false, true));
        assert!(!auto_should_start(true, true, false, true));
        assert!(!auto_should_start(true, false, true, true));
        assert!(!auto_should_start(true, false, false, false));
        // 停顿（底噪非零）不算流结束；CABLE 纯零满 1 秒才定稿
        assert!(auto_stream_is_alive(&speech));
        assert!(auto_stream_is_alive(&[0.0, 0.0001, 0.0]));
        assert!(!auto_stream_is_alive(&silence));
        assert!(auto_should_stop(
            true,
            true,
            false,
            AUTO_STREAM_END_GRACE_MS
        ));
        assert!(!auto_should_stop(
            true,
            true,
            false,
            AUTO_STREAM_END_GRACE_MS - 1
        ));
        assert!(!auto_should_stop(true, true, true, 9000));
        assert!(!auto_should_stop(false, true, false, 9000));
        // 1.0–1.7 秒零隙是实测 SayAll 自然停顿；不能在这里切断成两段。
        assert!(!auto_should_stop(true, true, false, 1200));
    }

    #[test]
    fn fast_stream_eligible_table() {
        // 长句（≥8s）+ 预览可用 + preview 模式 + qwen → 走流式终稿快出
        assert!(fast_stream_eligible(true, true, 8_000, "qwen"));
        assert!(fast_stream_eligible(true, true, 16_000, "qwen"));
        // 短句、预览不可用、非 preview 模式、非 qwen → 维持原离线定稿
        assert!(!fast_stream_eligible(true, true, 7_999, "qwen"));
        assert!(!fast_stream_eligible(true, false, 16_000, "qwen"));
        assert!(!fast_stream_eligible(false, true, 16_000, "qwen"));
        assert!(!fast_stream_eligible(true, true, 16_000, "sensevoice"));
        assert!(!fast_stream_eligible(true, true, 16_000, "firered"));
    }

    #[test]
    fn tiny_silent_utterance_table() {
        // 2026-12-19 现场：290ms 低电平轻触（preview=0, voiced=290, active=290）→ 静默忽略
        assert!(tiny_silent_utterance(0, 290, 290));
        assert!(tiny_silent_utterance(0, 390, 500));
        // 浊音够长 / 有效段更长 / 有预览字 → 不是 tiny（结果为空仍按正常错误或正常输出）
        assert!(!tiny_silent_utterance(0, 440, 500));
        assert!(!tiny_silent_utterance(0, 760, 770));
        assert!(!tiny_silent_utterance(0, 400, 500));
        assert!(!tiny_silent_utterance(0, 300, 700));
        assert!(!tiny_silent_utterance(1, 100, 300));
        assert!(!tiny_silent_utterance(5, 0, 300));
    }

    #[test]
    fn low_level_blip_is_silent_but_real_speech_is_not() {
        // 2026-12-23 现场：preview=4 字、peak=0.0058、voiced=120ms、active=120ms、gate 未放行
        assert!(low_level_blip(false, 0.0058, 120, 120));
        assert!(low_level_blip(false, 0.019, 390, 600));
        // 门禁放行 / 峰值够大 / 有效段够长 / 活动够长 → 不是轻碰，仍走正常错误或结果。
        assert!(!low_level_blip(true, 0.0058, 120, 120));
        assert!(!low_level_blip(false, 0.02, 120, 120));
        assert!(!low_level_blip(false, 0.0058, 400, 120));
        assert!(!low_level_blip(false, 0.0058, 120, 601));
    }
}
