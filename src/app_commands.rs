//! 命令枚举、命令/状态辅助方法与非 UI 命令分发。
//! 自 main.rs 拆出（S1.2 第 5 步，行为不变）。

use std::collections::{HashSet, VecDeque};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering as AO};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use tray_icon::menu::MenuItem;
use winit::window::{Window, WindowId};

use crate::{
    append_log, asr, audio, autostart, bar, brand, compute, config, correct, deliver_ime_primary,
    download, hotkey_binding_changed, lexicon, live_asr, log_cfg_error, log_cfg_error_text,
    long_asr, mem_mb, now_cn, offline_worker, orb, pick_folder, preflight, prewarm_recorder,
    release_confirm_ms, sayall, set_eco_qos, should_schedule_release_stop,
    should_surface_utterance_error, stream, update, PendingPaste, QueuedUtterance, HK_DOWN,
    HK_OTHER_KEY, HK_REC_ID, HK_RELEASE_TICKS, OFFLINE_FINAL_THREADS, REC_FROM_HOTKEY, REC_TICKS,
    SAYALL_GEN, SAYALL_MODE,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Cmd {
    Eval(String),
    StartRec,
    StopRec,
    /// 按住模式的热键抬起：进入松开确认窗口（不立刻停）。
    ReleaseRec,
    ToggleRec,
    SaveConfig(String),
    Log(String),
    Reset,
    GetConfig,
    PackImport {
        text: String,
        force: bool,
    },
    PackSetEnabled {
        id: String,
        enabled: bool,
    },
    PackDelete {
        id: String,
    },
    PackEntries {
        id: String,
    },
    TextTry {
        text: String,
    },
    ListDevices,
    Mem,
    MicTest,
    MicProbe(String),
    BrowseDir,
    PickModelDir,
    ValidateModelDir(String),
    ShowWindow,
    HideWindow,
    Exit,
    ReregisterHotkey,
    Output(String),
    Copy(String),
    OpenUrl(String),
    StreamStart(String),
    StreamProgress {
        done: usize,
        total: usize,
    },
    StreamEnd {
        ok: bool,
    },
    ExportHistory,
    Download(String, Option<usize>, bool),
    DownloadProgress {
        engine: String,
        pct: f64,
        done: u64,
        total: u64,
        msg: String,
    },
    CancelDownload,
    DownloadDone {
        engine: String,
        ok: bool,
        msg: String,
    },
    GetModel,
    GetAutostart,
    SetAutostart(bool),
    OrbClick(bool),
    OrbMenu,
    OrbIdle(u32),
    RecBusyDone,
    BarHide(u64),
    CancelRec {
        rec_id: u64,
    },
    OrbDragStart,
    OrbMove(i32, i32),
    OrbMoveEnd,
    OrbHide,
    WinDragStart,
    WinMove(i32, i32),
    WinDragEnd,
    WinMin,
    WinMax,
    WinClose,
    Bar {
        st: String,
        msg: String,
    },
    /// 一段录音识别失败：由主线程按 seq/当前是否新录音统一决定弹不弹（防旧句提示落到新句）。
    UtteranceError {
        seq: u64,
        msg: String,
        /// true = 预览队列 worker（沿用原表现：toast + 预览窗错误）；false = 普通 worker/看门狗。
        from_queue: bool,
        /// true = 静默忽略（极短误触/无声/空结果）：只记日志并回 idle，不弹红字。
        silent: bool,
    },
    /// 流式预览引擎加载结果（不影响最终离线识别）。
    PreviewEngine {
        ok: bool,
        msg: String,
    },
    PreviewPartial {
        seq: u64,
        text: String,
        tokens: Vec<String>,
        ts: Vec<f32>,
    },
    PreviewFinished {
        seq: u64,
        text: String,
    },
    PreviewError {
        seq: u64,
        msg: String,
    },
    PreviewFinal {
        seq: u64,
        text: String,
        hot: Vec<(usize, usize)>,
        weak: Vec<(usize, usize)>,
    },
    PreviewStartSend(u64),
    PreviewDelivered {
        seq: u64,
        ok: bool,
        msg: String,
        ms: u64,
    },
    PreviewSendDone {
        anim: String,
    },
    PreviewReady,
    PreviewHide(u64),
    GetPreviewModel,
    PreviewDownload(Option<usize>, bool),
    PreviewDownloadProgress {
        pct: f64,
        done: u64,
        total: u64,
        msg: String,
    },
    PreviewDownloadDone {
        ok: bool,
        msg: String,
    },
    SayallRebuild {
        gen: u64,
    },
    DrainPending,
    GpuRetry,
    /// 手动/自动检查更新（manual=true 绕过节流与跳过版本）
    UpdateCheck {
        manual: bool,
    },
    UpdateCheckDone(update::Outcome),
    /// 应用内下载更新包
    DownloadUpdate,
    CancelUpdateDownload,
    InstallUpdate,
    SkipUpdate {
        version: String,
    },
    /// 从工作线程推更新界面状态（JSON）
    UpdateUi(serde_json::Value),
    UpdateDownloadDone {
        ok: bool,
        cancelled: bool,
        msg: String,
        path: Option<String>,
    },
}

/// 命令分发的去向：`Exit` 交回事件循环执行 `el.exit()`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AppFlow {
    Continue,
    Exit,
}

impl App {
    pub(crate) fn eval(&self, js: &str) {
        if let Some(w) = &self.webview {
            let _ = w.evaluate_script(js);
        }
    }
    /// 记录并推送更新界面状态。
    pub(crate) fn set_update_ui(&mut self, value: serde_json::Value) {
        self.update_ui = value.clone();
        self.eval(&format!(
            "window.__updateState&&window.__updateState({value})"
        ));
    }
    pub(crate) fn preview_mode(&self) -> bool {
        self.shared.cfg.lock().unwrap().settings.desktop_preview
    }
    pub(crate) fn push_cfg(&self) {
        let mut c = self.shared.cfg.lock().unwrap().clone();
        for h in &mut c.hotwords {
            h.py = correct::hotword_py(&h.word);
        }
        let pf = serde_json::to_string(&self.shared.preflight).unwrap();
        let release = option_env!("VOICELET_RELEASE_TAG").unwrap_or(env!("CARGO_PKG_VERSION"));
        let channel = option_env!("VOICELET_CHANNEL").unwrap_or("stable");
        let repo = option_env!("VOICELET_REPO").unwrap_or("ZPaqsdh/Voicelet");
        let installed = self.shared.preflight.installed;
        // 预检先到，首启欢迎页打开时就能读到；配置随后触发路由/渲染。
        self.eval(&format!(
            "window.__preflight && __preflight({}); window.__realConfig && __realConfig({}); window.__appVersion && __appVersion({}, {}, {}, {}, {})",
            pf,
            serde_json::to_string(&c).unwrap(),
            serde_json::to_string(env!("CARGO_PKG_VERSION")).unwrap(),
            serde_json::to_string(release).unwrap(),
            serde_json::to_string(channel).unwrap(),
            installed,
            serde_json::to_string(repo).unwrap()
        ));
        let hidden = !self
            .window
            .as_ref()
            .and_then(|w| w.is_visible())
            .unwrap_or(false);
        self.eval(if hidden {
            "document.documentElement.classList.add('win-paused')"
        } else {
            "document.documentElement.classList.remove('win-paused')"
        });
        self.push_gpu_status();
        self.eval(&format!(
            "window.__updateState&&window.__updateState({})",
            self.update_ui
        ));
    }
    /// 把 GPU 管线当前状态推给界面（计算设备行 / 标题栏胶囊 / 关于页）。
    pub(crate) fn push_gpu_status(&self) {
        let st = self.shared.gpu.status();
        let (compute, engine, preload) = {
            let g = self.shared.cfg.lock().unwrap();
            (
                g.settings.compute.clone(),
                g.settings.engine.clone(),
                g.settings.preload_models,
            )
        };
        let payload = serde_json::json!({
            "compute": compute,
            "engine": engine,
            "preload": preload,
            "state": st.state.as_str(),
            "adapter": st.adapter,
            "reason": st.reason,
        });
        self.eval(&format!(
            "window.__gpuStatus&&window.__gpuStatus({payload})"
        ));
    }
    pub(crate) fn push_preview_model(&self) {
        let dir = self.shared.cfg.lock().unwrap().model_dir(&self.shared.root);
        let found = live_asr::find_preview_model(&dir);
        let sources: Vec<String> = download::sources("preview")
            .into_iter()
            .map(|s| s.label)
            .collect();
        let current = found
            .as_ref()
            .map(|p| live_asr::is_current_preview_model(p))
            .unwrap_or(false);
        let payload = serde_json::json!({
            "ready": found.is_some(),
            "current": current,
            "needsUpdate": found.is_some() && !current,
            "dir": found.as_ref().map(|p| p.display().to_string()).unwrap_or_default(),
            "modelDir": dir.display().to_string(),
            "bytes": download::PREVIEW_SPEC.bytes,
            "sources": sources,
            "engineOk": self.preview_engine_ok,
        });
        self.eval(&format!(
            "window.__previewModel&&window.__previewModel({payload})"
        ));
    }

    pub(crate) fn prewarm_preview(&mut self) {
        let cfg = self.shared.cfg.lock().unwrap().clone();
        if !cfg.settings.preload_models {
            let _ = append_log(
                &self.shared.root,
                &format!(
                    "[{}] [preview] 模型预启动已关闭：跳过启动预加载",
                    now_cn().0
                ),
            );
            return;
        }
        let model_dir = cfg.model_dir(&self.shared.root);
        let Some(model) = live_asr::find_preview_model(&model_dir) else {
            return;
        };
        if self.live.is_some() {
            return;
        }
        let _ = append_log(
            &self.shared.root,
            &format!(
                "[{}] [preview] engine prewarm model={} current={}",
                now_cn().0,
                model.display(),
                live_asr::is_current_preview_model(&model)
            ),
        );
        self.live = Some(live_asr::LivePreview::spawn(
            self.shared.program_root.clone(),
            model_dir,
            self.tx.clone(),
            self.final_slot.clone(),
        ));
    }

    pub(crate) fn start_update_check(&self, manual: bool) {
        if !manual {
            let g = self.shared.cfg.lock().unwrap();
            if !g.settings.auto_update || !g.onboarded {
                return;
            }
        }
        let root = self.shared.root.join("data");
        let tx = self.tx.clone();
        let current = option_env!("VOICELET_RELEASE_TAG")
            .unwrap_or(env!("CARGO_PKG_VERSION"))
            .to_string();
        let channel = option_env!("VOICELET_CHANNEL")
            .unwrap_or("stable")
            .to_string();
        let repo = option_env!("VOICELET_REPO")
            .unwrap_or("ZPaqsdh/Voicelet")
            .to_string();
        let url_override = std::env::var("VOICELET_UPDATE_URL").ok();
        if manual {
            let checking = serde_json::json!({"state":"checking"});
            let _ = self.tx.send(Cmd::UpdateUi(checking));
        }
        std::thread::spawn(move || {
            let outcome = update::check_with(
                &root,
                &current,
                &channel,
                &repo,
                url_override.as_deref(),
                manual,
                manual,
            );
            let _ = tx.send(Cmd::UpdateCheckDone(outcome));
        });
    }

    pub(crate) fn push_model(&self) {
        let (dir, mdir, engine) = {
            let g = self.shared.cfg.lock().unwrap();
            (
                g.model_dir(&self.shared.root),
                g.settings.mdir.clone(),
                g.settings.engine.clone(),
            )
        };
        let engines = ["sensevoice", "qwen", "firered"];
        let checks: Vec<(&str, asr::ModelCheck, bool)> = engines
            .iter()
            .map(|e| {
                let c = asr::check(e, &dir);
                let ok = c.has_model && c.has_tokens;
                (*e, c, ok)
            })
            .collect();
        {
            // 配置文件里的 downloaded 只作缓存；每次推送都按磁盘实际状态纠正，避免“假已下载”。
            let mut g = self.shared.cfg.lock().unwrap();
            let mut changed = false;
            for (e, _, ok) in &checks {
                changed |= g.downloaded.set(e, *ok);
            }
            if changed {
                if let Err(e) = g.save(&self.shared.root) {
                    log_cfg_error(&self.shared.root, "保存模型状态", &e);
                }
            }
        }
        let ready = checks
            .iter()
            .map(|(e, _, ok)| ((*e).to_string(), serde_json::Value::Bool(*ok)))
            .collect::<serde_json::Map<String, serde_json::Value>>();
        let dirs = checks
            .iter()
            .map(|(e, c, _)| ((*e).to_string(), serde_json::Value::String(c.dir.clone())))
            .collect::<serde_json::Map<String, serde_json::Value>>();
        let source_labels = engines
            .iter()
            .map(|e| {
                let labels = download::sources(e)
                    .into_iter()
                    .map(|s| serde_json::Value::String(s.label))
                    .collect::<Vec<_>>();
                ((*e).to_string(), serde_json::Value::Array(labels))
            })
            .collect::<serde_json::Map<String, serde_json::Value>>();
        let sense_ok = checks
            .iter()
            .find(|(e, _, _)| *e == "sensevoice")
            .map(|(_, _, ok)| *ok)
            .unwrap_or(false);
        let exe = std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let v = serde_json::json!({
            "dir": dir.display().to_string(),
            "actual": checks.iter().find(|(e,_,_)| *e==engine).map(|(_,c,_)| c.dir.clone()).unwrap_or_default(),
            "mdir": mdir,
            "engine": engine,
            "ready": ready,
            "dirs": dirs,
            "sources": source_labels,
            "exe": exe,
            "root": self.shared.program_root.display().to_string(),
            "models": dir.display().to_string(),
            "config": self.shared.root.join("config.json").display().to_string(),
            "logs": self.shared.root.join("data").join("logs").join(brand::LOG_FILE).display().to_string(),
            "ok": sense_ok,
        });
        self.eval(&format!("window.__realModel && __realModel({v})"));
    }

    pub(crate) fn set_orb(&mut self, st: &str) {
        let seq = ORB_SEQ.fetch_add(1, AO::SeqCst) + 1;
        if let Some(o) = &mut self.orb {
            o.state(st);
        }
        if st == "err" {
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(1800));
                let _ = tx.send(Cmd::OrbIdle(seq));
            });
        }
    }

    pub(crate) fn push_mem(&self) {
        let (mb, n) = mem_mb();
        self.eval(&format!(
            "window.__memMB={mb};window.__realMem && __realMem({mb},{n})"
        ));
    }
    pub(crate) fn overlay_mode(&self) -> config::DesktopMode {
        if let Some(m) = self.overlay_test {
            return m;
        }
        self.shared.cfg.lock().unwrap().settings.desktop_mode()
    }

    pub(crate) fn hide_bar(&mut self) {
        if let Some(b) = &mut self.bar {
            b.hide();
        }
    }

    pub(crate) fn hide_stream(&mut self) {
        if let Some(s) = &mut self.stream {
            s.hide();
        }
    }

    /// 所有语音条显示都走这里：预览/无浮层模式下绝不弹 bar。
    pub(crate) fn show_bar(&mut self, st: &str, msg: &str) {
        match self.overlay_mode() {
            config::DesktopMode::Bar => {
                self.hide_stream();
                if let Some(b) = &mut self.bar {
                    b.show(st, msg);
                }
            }
            config::DesktopMode::Preview => {
                self.hide_bar();
                match st {
                    "rec" => self.show_preview_arm(msg),
                    "busy" => {
                        // 用户口径：预览框不出现“正在识别/正在校对/正在处理”等字样。
                        self.show_preview_finalizing("");
                    }
                    "err"
                        if !self
                            .shared
                            .rec_active
                            .load(std::sync::atomic::Ordering::SeqCst) =>
                    {
                        self.show_preview_error(msg);
                    }
                    _ => {}
                }
            }
            config::DesktopMode::None => {
                self.hide_bar();
                self.hide_stream();
            }
        }
    }

    pub(crate) fn hide_disallowed_overlays(&mut self) {
        let mode = self.overlay_mode();
        if mode != config::DesktopMode::Bar {
            self.hide_bar();
        }
        if mode != config::DesktopMode::Preview {
            self.hide_stream();
        }
    }

    pub(crate) fn sync_eco(&self) {
        let hidden = !self
            .window
            .as_ref()
            .and_then(|w| w.is_visible())
            .unwrap_or(false);
        let rec = self.shared.rec_active.load(AO::SeqCst);
        let busy = self.shared.rec_busy.load(AO::SeqCst);
        let on = hidden && !rec && !busy;
        let applied = set_eco_qos(on);
        let _ = append_log(
            &self.shared.root,
            &format!(
                "[{}] [eco] hidden={} rec={} busy={} qos={} ok={}",
                now_cn().0,
                hidden,
                rec,
                busy,
                on,
                applied
            ),
        );
    }

    pub(crate) fn pack_result(&self, value: serde_json::Value) {
        let js = serde_json::to_string(&value).unwrap();
        self.eval(&format!("window.__packResult&&window.__packResult({js});"));
    }

    pub(crate) fn pack_import(&mut self, text: &str, force: bool) -> serde_json::Value {
        if text.len() > 2_000_000 {
            return serde_json::json!({"ok":false,"msg":"词包文件过大"});
        }
        let parsed = match lexicon::parse_pack(text, "user") {
            Ok(p) => p,
            Err(e) => return serde_json::json!({"ok":false,"msg":e}),
        };
        let id = parsed.meta.id.clone();
        if id.starts_with("base-") {
            return serde_json::json!({"ok":false,"msg":"内置包 id 保留，不能覆盖"});
        }
        let existing = self
            .shared
            .cfg
            .lock()
            .unwrap()
            .packs
            .iter()
            .find(|p| p.id == id)
            .cloned();
        if let Some(e) = &existing {
            if e.source == "builtin" {
                return serde_json::json!({"ok":false,"msg":"内置包不能覆盖"});
            }
            if !force {
                return serde_json::json!({
                    "ok":false,"code":"exists","id":id,
                    "name":e.name,"msg":"词包已存在；确认后可覆盖"
                });
            }
        }
        {
            let packs = self.shared.packs.lock().unwrap();
            let mut enabled: usize = packs
                .iter()
                .filter(|p| p.meta.enabled && p.error.is_none())
                .map(|p| p.entries.len())
                .sum();
            if let Some(e) = &existing {
                if let Some(old) = packs.iter().find(|p| p.meta.id == e.id) {
                    enabled = enabled.saturating_sub(old.entries.len());
                }
            }
            if enabled + parsed.entries.len() > lexicon::EFFECTIVE_MAX {
                return serde_json::json!({
                    "ok":false,
                    "msg":format!("启用词条会超过 {} 条上限，请先停用其他词包", lexicon::EFFECTIVE_MAX)
                });
            }
        }
        let dir = self.shared.root.join("packs");
        if let Err(e) = std::fs::create_dir_all(&dir) {
            return serde_json::json!({"ok":false,"msg":format!("创建词包目录失败：{e}")});
        }
        let file = format!("{id}.vpack");
        let path = dir.join(&file);
        let tmp = dir.join(format!(".{id}.tmp"));
        if let Err(e) = std::fs::write(&tmp, text.as_bytes()) {
            return serde_json::json!({"ok":false,"msg":format!("写入词包失败：{e}")});
        }
        if path.exists() {
            let _ = std::fs::remove_file(&path);
        }
        if let Err(e) = std::fs::rename(&tmp, &path) {
            let _ = std::fs::remove_file(&tmp);
            return serde_json::json!({"ok":false,"msg":format!("保存词包失败：{e}")});
        }
        let pack = config::PackMeta {
            id: id.clone(),
            name: parsed.meta.name.clone(),
            version: parsed.meta.version.clone(),
            license: parsed.meta.license.clone(),
            description: parsed.meta.description.clone(),
            source: "user".into(),
            enabled: existing.as_ref().map(|p| p.enabled).unwrap_or(true),
            file,
            count: parsed.entries.len(),
            mode: "replace".into(),
            hits: existing.as_ref().map(|p| p.hits).unwrap_or(0),
        };
        let save_res = {
            let mut cfg = self.shared.cfg.lock().unwrap();
            if let Some(slot) = cfg.packs.iter_mut().find(|p| p.id == id) {
                *slot = pack.clone();
            } else {
                cfg.packs.push(pack.clone());
            }
            cfg.save(&self.shared.root)
        };
        if let Err(e) = save_res {
            log_cfg_error(&self.shared.root, "保存词包登记", &e);
            return serde_json::json!({"ok":false,"msg":format!("保存配置失败：{e}")});
        }
        self.shared.reload_packs();
        self.push_cfg();
        let _ = append_log(
            &self.shared.root,
            &format!(
                "[{}] [packs] import id={} name={} count={} update={}",
                now_cn().0,
                id,
                parsed.meta.name,
                parsed.entries.len(),
                existing.is_some()
            ),
        );
        serde_json::json!({
            "ok":true,"id":id,"name":parsed.meta.name,
            "count":parsed.entries.len(),"updated":existing.is_some()
        })
    }

    pub(crate) fn pack_set_enabled(&mut self, id: &str, enabled: bool) -> serde_json::Value {
        if enabled {
            let packs = self.shared.packs.lock().unwrap();
            let Some(target) = packs.iter().find(|p| p.meta.id == id) else {
                return serde_json::json!({"ok":false,"msg":"词包不存在"});
            };
            let total: usize = packs
                .iter()
                .filter(|p| p.meta.id != id && p.meta.enabled && p.error.is_none())
                .map(|p| p.entries.len())
                .sum();
            if total + target.entries.len() > lexicon::EFFECTIVE_MAX {
                return serde_json::json!({
                    "ok":false,
                    "msg":format!("启用后超过 {} 条上限，请先停用其他词包", lexicon::EFFECTIVE_MAX)
                });
            }
        }
        let save_res = {
            let mut cfg = self.shared.cfg.lock().unwrap();
            let Some(p) = cfg.packs.iter_mut().find(|p| p.id == id) else {
                return serde_json::json!({"ok":false,"msg":"词包不存在"});
            };
            p.enabled = enabled;
            cfg.save(&self.shared.root)
        };
        if let Err(e) = save_res {
            return serde_json::json!({"ok":false,"msg":format!("保存失败：{e}")});
        }
        self.shared.reload_packs();
        self.push_cfg();
        serde_json::json!({"ok":true,"id":id,"enabled":enabled})
    }

    pub(crate) fn pack_delete(&mut self, id: &str) -> serde_json::Value {
        let meta = {
            let cfg = self.shared.cfg.lock().unwrap();
            let Some(p) = cfg.packs.iter().find(|p| p.id == id) else {
                return serde_json::json!({"ok":false,"msg":"词包不存在"});
            };
            if p.source == "builtin" {
                return serde_json::json!({"ok":false,"msg":"内置包只能停用，不能删除"});
            }
            p.clone()
        };
        let save_res = {
            let mut cfg = self.shared.cfg.lock().unwrap();
            cfg.packs.retain(|p| p.id != id);
            cfg.save(&self.shared.root)
        };
        if let Err(e) = save_res {
            return serde_json::json!({"ok":false,"msg":format!("保存失败：{e}")});
        }
        let path = lexicon::pack_path(&self.shared.program_root, &self.shared.root, &meta);
        let _ = std::fs::remove_file(&path);
        self.shared.reload_packs();
        self.push_cfg();
        serde_json::json!({"ok":true,"id":id})
    }

    pub(crate) fn pack_entries(&self, id: &str) {
        let meta = self
            .shared
            .cfg
            .lock()
            .unwrap()
            .packs
            .iter()
            .find(|p| p.id == id)
            .cloned();
        let Some(meta) = meta else {
            self.eval("window.__packEntries&&window.__packEntries(null,'词包不存在');");
            return;
        };
        let path = lexicon::pack_path(&self.shared.program_root, &self.shared.root, &meta);
        match lexicon::load_pack(&path, &meta.source) {
            Ok(p) => {
                let mut m = p.meta.clone();
                m.hits = meta.hits;
                let payload = serde_json::json!({
                    "meta": m,
                    "entries": p.entries,
                });
                self.eval(&format!(
                    "window.__packEntries&&window.__packEntries({},null);",
                    payload
                ));
            }
            Err(e) => {
                let msg = serde_json::to_string(&e).unwrap();
                self.eval(&format!(
                    "window.__packEntries&&window.__packEntries(null,{msg});"
                ));
            }
        }
    }
    /// 本地词库“试词”：用当前启用包 + 手动热词的同一套纠错跑一遍，立即回显。
    pub(crate) fn text_try(&mut self, text: &str) {
        let hotwords = self.shared.effective_hotwords();
        let fuzzy = self.shared.cfg.lock().unwrap().settings.fuzzy;
        let (out, changes) = correct::apply(text, &hotwords, fuzzy);
        let rows: Vec<serde_json::Value> = changes
            .iter()
            .map(|c| {
                serde_json::json!({
                    "from": c.from, "to": c.to, "layer": c.layer, "src": c.src
                })
            })
            .collect();
        let payload = serde_json::json!({
            "input": text, "output": out, "fix": changes.len(), "changes": rows
        });
        self.eval(&format!(
            "window.__tryResult&&window.__tryResult({});",
            payload
        ));
    }
}

impl App {
    /// 处理一条命令；`Exit` 由调用方在拿到 `el` 后结束事件循环。
    /// 与 winit 事件循环解耦，便于无窗口表征测试直接驱动。
    pub(crate) fn dispatch(&mut self, cmd: Cmd) -> AppFlow {
        match cmd {
            Cmd::ToggleRec => {
                use std::sync::atomic::Ordering;
                if self.shared.rec_busy.load(Ordering::SeqCst) && !self.preview_mode() {
                    self.eval("__realToast('正在识别，请稍等')");
                    return AppFlow::Continue;
                }
                if self.shared.rec_active.load(Ordering::SeqCst) {
                    self.release_stop_at = None;
                    let _ = self.dispatch(Cmd::StopRec);
                } else {
                    let _ = self.dispatch(Cmd::StartRec);
                }
            }
            Cmd::ReleaseRec => {
                use std::sync::atomic::Ordering;
                let rec_active = self.shared.rec_active.load(Ordering::SeqCst);
                let from_hotkey = REC_FROM_HOTKEY.load(Ordering::SeqCst);
                if should_schedule_release_stop(rec_active, from_hotkey) {
                    let grace_ms = release_confirm_ms(SAYALL_MODE.load(Ordering::SeqCst));
                    let due =
                        std::time::Instant::now() + std::time::Duration::from_millis(grace_ms);
                    self.release_stop_at = Some(due);
                    self.release_voice_seen = false;
                    let _ = append_log(
                        &self.shared.root,
                        &format!(
                            "[{}] [hotkey] 松开确认 {}ms（SayAll续听={}，期间再按下则继续录音）",
                            now_cn().0,
                            grace_ms,
                            SAYALL_MODE.load(Ordering::SeqCst)
                        ),
                    );
                } else if !rec_active {
                    // 已经不在录音（例如取消后真正的 UP 才到）：清热键去重状态。
                    HK_DOWN.store(false, Ordering::SeqCst);
                    REC_FROM_HOTKEY.store(false, Ordering::SeqCst);
                    HK_RELEASE_TICKS.store(0, Ordering::SeqCst);
                    REC_TICKS.store(0, Ordering::SeqCst);
                }
            }
            Cmd::UtteranceError {
                seq,
                msg,
                from_queue,
                silent,
            } => {
                let kind = if silent { "ignored (silent)" } else { "error" };
                let _ = append_log(
                    &self.shared.root,
                    &format!("[{}] [utterance] {kind}: {msg}", now_cn().0),
                );
                let active = self.shared.rec_active.load(AO::SeqCst);
                if !should_surface_utterance_error(seq, self.preview_seq, active) {
                    let _ = append_log(
                        &self.shared.root,
                        &format!(
                            "[{}] [utterance] {kind} suppressed (stale seq={} current={} active={}): {msg}",
                            now_cn().0,
                            seq,
                            self.preview_seq,
                            active
                        ),
                    );
                    return AppFlow::Continue;
                }
                if silent {
                    // 极短误触/无声/空结果：只记日志并回 idle，不弹红字、不出预览错误。
                    self.preview_seq = self.preview_seq.wrapping_add(1);
                    self.eval("__realState('idle')");
                    if let Some(s) = &mut self.stream {
                        s.cancel();
                    }
                    self.hide_bar();
                    self.set_orb("idle");
                    self.last_preview.clear();
                    self.sync_eco();
                    return AppFlow::Continue;
                }
                let js = serde_json::to_string(&msg).unwrap();
                if from_queue {
                    self.eval(&format!("__realToast({js},'err')"));
                    if self.overlay_mode() == config::DesktopMode::Preview {
                        let _ = append_log(
                            &self.shared.root,
                            &format!("[{}] [preview] error seq={} {}", now_cn().0, seq, msg),
                        );
                        self.show_preview_error(&msg);
                    }
                } else {
                    self.eval(&format!("__realState('idle',{js});__realToast({js},'err')"));
                    let _ = self.dispatch(Cmd::Bar {
                        st: "err".into(),
                        msg,
                    });
                }
            }
            Cmd::Eval(js) => self.eval(&js),
            Cmd::ReregisterHotkey => self.handle_reregister_hotkey(),
            Cmd::GetConfig => self.push_cfg(),
            Cmd::PackImport { text, force } => {
                let value = self.pack_import(&text, force);
                self.pack_result(value);
            }
            Cmd::PackSetEnabled { id, enabled } => {
                let value = self.pack_set_enabled(&id, enabled);
                self.pack_result(value);
            }
            Cmd::PackDelete { id } => {
                let value = self.pack_delete(&id);
                self.pack_result(value);
            }
            Cmd::PackEntries { id } => self.pack_entries(&id),
            Cmd::TextTry { text } => self.text_try(&text),
            Cmd::GetModel => {
                self.push_model();
                self.push_preview_model();
            }
            Cmd::GetAutostart => {
                let on = autostart::is_enabled();
                self.eval(&format!(
                    "window.__autostart && __autostart({}, '')",
                    if on { "true" } else { "false" }
                ));
            }
            Cmd::SetAutostart(on) => {
                let exe = std::env::current_exe().ok();
                let res = exe
                    .as_deref()
                    .ok_or_else(|| anyhow::anyhow!("无法获取程序路径"))
                    .and_then(|p| autostart::set_enabled(on, p));
                match res {
                    Ok(()) => {
                        let msg = if on {
                            "已开启开机自启动（静默到托盘）"
                        } else {
                            "已关闭开机自启动"
                        };
                        let _ = append_log(
                            &self.shared.root,
                            &format!("[{}] [autostart] {msg}", now_cn().0),
                        );
                        let js = format!(
                            "window.__autostart && __autostart({}, ''); window.__realToast && __realToast({}, 'ok')",
                            if on { "true" } else { "false" },
                            serde_json::to_string(msg).unwrap_or_else(|_| "\"已完成\"".into())
                        );
                        self.eval(&js);
                    }
                    Err(e) => {
                        let msg = format!("开机自启动设置失败：{e}");
                        let _ = append_log(
                            &self.shared.root,
                            &format!("[{}] [autostart] {msg}", now_cn().0),
                        );
                        let js = format!(
                            "window.__autostart && __autostart({}, {}); window.__realToast && __realToast({}, 'err')",
                            if on { "false" } else { "true" },
                            serde_json::to_string(&msg).unwrap_or_else(|_| "\"设置失败\"".into()),
                            serde_json::to_string(&msg).unwrap_or_else(|_| "\"设置失败\"".into())
                        );
                        self.eval(&js);
                    }
                }
            }
            Cmd::OrbClick(stop) => self.handle_orb_click(stop),
            Cmd::OrbMenu => self.handle_orb_menu(),
            Cmd::OrbIdle(seq) => self.handle_orb_idle(seq),
            Cmd::RecBusyDone => {
                self.shared.rec_busy.store(false, AO::SeqCst);
                if !self.shared.rec_active.load(AO::SeqCst) {
                    self.eval("__realState('idle')");
                    self.set_orb("idle");
                    self.try_drain_pending_pastes();
                    self.sync_eco();
                }
            }
            Cmd::CancelRec { rec_id } => {
                use std::sync::atomic::Ordering;
                let current = HK_REC_ID.load(Ordering::SeqCst);
                if rec_id != current {
                    // 定时器/钩子发来的旧代取消命令，不能误杀已经开始的下一段录音。
                    let _ = append_log(
                        &self.shared.root,
                        &format!(
                            "[{}] trigger CancelRec 忽略（过期 rec_id={} current={}）",
                            now_cn().0,
                            rec_id,
                            current
                        ),
                    );
                    return AppFlow::Continue;
                }
                self.release_stop_at = None;
                HK_DOWN.store(false, Ordering::SeqCst);
                HK_OTHER_KEY.store(false, Ordering::SeqCst);
                REC_FROM_HOTKEY.store(false, Ordering::SeqCst);
                HK_RELEASE_TICKS.store(0, Ordering::SeqCst);
                REC_TICKS.store(0, Ordering::SeqCst);
                let was_active = self.shared.rec_active.load(Ordering::SeqCst);
                if was_active {
                    // 复用静默放弃的完整清理：停录制/停流式(live.stop)/停离线/复位预览窗与浮条。
                    self.abandon_recording();
                    let _ = append_log(
                        &self.shared.root,
                        &format!(
                            "[{}] trigger CancelRec (modifier-only + other key) active=true→已收尾（live/long 已停）",
                            now_cn().0
                        ),
                    );
                } else {
                    // 状态已经不在录音，也照样留痕：否则“按了没反应”永远查不到。
                    let _ = append_log(
                        &self.shared.root,
                        &format!(
                            "[{}] trigger CancelRec (modifier-only + other key) active=false→忽略（录音已结束或未开始）",
                            now_cn().0
                        ),
                    );
                }
            }
            Cmd::BarHide(seq) => {
                if let Some(b) = &mut self.bar {
                    b.hide_if_seq(seq);
                }
            }
            Cmd::OrbDragStart => self.handle_orb_drag_start(),
            Cmd::OrbMove(dx, dy) => self.handle_orb_move(dx, dy),
            Cmd::OrbMoveEnd => self.handle_orb_move_end(),
            Cmd::OrbHide => self.handle_orb_hide(),

            Cmd::WinDragStart => self.handle_win_drag_start(),
            Cmd::WinMove(x, y) => self.handle_win_move(x, y),
            Cmd::WinDragEnd => self.handle_win_drag_end(),
            Cmd::WinMin => self.handle_win_min(),
            Cmd::WinMax => self.handle_win_max(),
            Cmd::WinClose => self.handle_win_close(),
            Cmd::Mem => self.push_mem(),
            Cmd::ListDevices => {
                let devs = audio::list_input_devices();
                self.eval(&format!(
                    "window.__realDevices && __realDevices({})",
                    serde_json::to_string(&devs).unwrap()
                ));
            }
            Cmd::ShowWindow => self.show_window(),
            Cmd::HideWindow => self.hide_window(),
            Cmd::Exit => return AppFlow::Exit,
            Cmd::MicTest => {
                self.eval("window.__micState && __micState('checking')");
                let dev = self.shared.cfg.lock().unwrap().settings.dev.clone();
                let (same, recording) = {
                    let g = self.shared.rec.lock().unwrap();
                    match g.as_ref() {
                        Some(r) => (r.pref == dev, r.is_recording()),
                        None => (false, false),
                    }
                };
                let res = if same && recording {
                    Ok(())
                } else {
                    if !recording {
                        // 非录音状态：清掉旧流，按所选设备严格打开一次。
                        *self.shared.rec.lock().unwrap() = None;
                    }
                    audio::Recorder::probe(&dev)
                };
                match res {
                    Ok(()) => {
                        let _ = append_log(
                            &self.shared.root,
                            &format!("[{}] [mic] 设备检测成功：{dev}", now_cn().0),
                        );
                        self.eval("window.__micState && __micState('ok')");
                    }
                    Err(e) => {
                        let _ = append_log(
                            &self.shared.root,
                            &format!("[{}] [mic] 设备检测失败：{dev}（{e}）", now_cn().0),
                        );
                        self.eval("window.__micState && __micState('err')");
                    }
                }
            }
            Cmd::MicProbe(dev_arg) => {
                let dev = if dev_arg.is_empty() {
                    self.shared.cfg.lock().unwrap().settings.dev.clone()
                } else {
                    dev_arg
                };
                let active = self.shared.rec_active.load(AO::SeqCst);
                let busy = self.shared.rec_busy.load(AO::SeqCst);
                if active || busy {
                    self.eval("window.__micProbe && window.__micProbe({ok:false,peak:0,err:'正在录音/识别，请结束当前任务后再检测'})");
                } else {
                    self.eval("window.__micProbeState && window.__micProbeState('checking')");
                    let tx = self.tx.clone();
                    std::thread::spawn(move || {
                        let js = match audio::Recorder::measure_peak(&dev, 1400) {
                            Ok(peak) => format!(
                                "window.__micProbe && window.__micProbe({{ok:{},peak:{:.4},err:''}})",
                                peak > 0.02,
                                peak
                            ),
                            Err(e) => format!(
                                "window.__micProbe && window.__micProbe({{ok:false,peak:0,err:{}}})",
                                serde_json::to_string(&format!("{e}")).unwrap()
                            ),
                        };
                        let _ = tx.send(Cmd::Eval(js));
                    });
                }
            }
            Cmd::BrowseDir => {
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    if let Some(p) = pick_folder() {
                        let _ = tx.send(Cmd::Eval(format!(
                            "window.__realDir && __realDir({})",
                            serde_json::to_string(&p).unwrap()
                        )));
                    }
                });
            }
            Cmd::PickModelDir => {
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    if let Some(p) = pick_folder() {
                        let chk = download::validate_dir(std::path::Path::new(&p));
                        let _ = tx.send(Cmd::Eval(format!(
                            "window.__modelDirCheck && __modelDirCheck({})",
                            serde_json::to_string(&chk).unwrap()
                        )));
                    }
                });
            }
            Cmd::ValidateModelDir(path) => {
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    let chk = download::validate_dir(std::path::Path::new(&path));
                    let _ = tx.send(Cmd::Eval(format!(
                        "window.__modelDirCheck && __modelDirCheck({})",
                        serde_json::to_string(&chk).unwrap()
                    )));
                });
            }
            Cmd::SayallRebuild { gen } => {
                use std::sync::atomic::Ordering;
                if gen != 0
                    && gen == SAYALL_GEN.load(Ordering::SeqCst)
                    && SAYALL_MODE.load(Ordering::SeqCst)
                    && !self.shared.rec_active.load(Ordering::SeqCst)
                    && !self.shared.rec_busy.load(Ordering::SeqCst)
                {
                    let _ = append_log(
                        &self.shared.root,
                        &format!("[{}] [sayall] 重建录音器（音频流无帧）", now_cn().0),
                    );
                    *self.shared.rec.lock().unwrap() = None;
                    prewarm_recorder(&self.shared);
                }
            }
            Cmd::StartRec => self.start_rec(),
            Cmd::StopRec => self.stop_rec(),
            Cmd::PreviewEngine { ok, msg } => self.handle_preview_engine(ok, msg),
            Cmd::PreviewPartial {
                seq,
                text,
                tokens,
                ts,
            } => self.handle_preview_partial(seq, text, tokens, ts),
            Cmd::PreviewFinished { seq, text } => self.handle_preview_finished(seq, text),
            Cmd::PreviewError { seq, msg } => self.handle_preview_error(seq, msg),
            Cmd::PreviewFinal {
                seq,
                text,
                hot,
                weak,
            } => self.handle_preview_final(seq, text, hot, weak),
            Cmd::PreviewStartSend(seq) => self.handle_preview_start_send(seq),
            Cmd::PreviewDelivered { seq, ok, msg, ms } => {
                self.handle_preview_delivered(seq, ok, msg, ms)
            }
            Cmd::DrainPending => {
                self.try_drain_pending_pastes();
            }
            Cmd::PreviewSendDone { anim } => self.handle_preview_send_done(anim),
            Cmd::PreviewReady => self.handle_preview_ready(),
            Cmd::PreviewHide(seq) => self.handle_preview_hide(seq),
            Cmd::Bar { st, msg } => {
                let active = self.shared.rec_active.load(AO::SeqCst);
                self.show_bar(&st, &msg);
                match st.as_str() {
                    "ok" => {
                        if !active {
                            self.set_orb("idle");
                        }
                    }
                    "err" => {
                        if !active {
                            self.set_orb("err");
                        }
                    }
                    "rec" => self.set_orb("rec"),
                    "busy" => self.set_orb("busy"),
                    _ => {}
                }
            }
            Cmd::SaveConfig(body) => {
                let parsed = serde_json::from_str::<serde_json::Value>(&body)
                    .map_err(|e| e.to_string())
                    .and_then(|v| {
                        v.get("config")
                            .cloned()
                            .ok_or_else(|| "缺少 config 字段".to_string())
                    })
                    .and_then(|c| {
                        let obj = c.as_object().ok_or_else(|| "config 不是对象".to_string())?;
                        for key in [
                            "onboarded",
                            "settings",
                            "hotwords",
                            "history",
                            "candidates",
                            "downloaded",
                        ] {
                            if !obj.contains_key(key) {
                                return Err(format!("config 缺少字段 {key}"));
                            }
                        }
                        serde_json::from_value::<config::Config>(c).map_err(|e| e.to_string())
                    });
                match parsed {
                    Ok(mut nc) => {
                        // 包是独立对象，只走 pack* 命令；整包设置保存不能覆盖/清空包登记。
                        nc.packs = self.shared.cfg.lock().unwrap().packs.clone();
                        if let Some(reason) = config::hotkey_block_reason(&nc.settings.hotkey) {
                            let _ = append_log(
                                &self.shared.root,
                                &format!("[{}] [hotkey] rejected: {reason}", now_cn().0),
                            );
                            self.eval(&format!(
                                "window.__realToast && __realToast({},'err')",
                                serde_json::to_string(reason).unwrap()
                            ));
                            return AppFlow::Continue;
                        }
                        let overlay_fixed = nc.normalize();
                        // 前端只产生候选；后端在保存时直接收进词库，不再等用户点“采纳”。
                        let learn_on = nc.settings.learn;
                        let had_candidates = learn_on && !nc.candidates.is_empty();
                        let adopted = nc.auto_adopt_candidates();
                        let overlay_state = (
                            nc.settings.desktop_bar,
                            nc.settings.desktop_preview,
                            nc.settings.out.clone(),
                        );
                        let (hk_changed, save_res, orb_on, old) = {
                            let mut g = self.shared.cfg.lock().unwrap();
                            let old = g.clone();
                            // 模式也会改变钩子行为（按下即停 vs 再按一次才停），
                            // 不能只比较热键字符串，否则设置里切换模式要重启才生效。
                            let hk_changed = hotkey_binding_changed(
                                &g.settings.mode,
                                &g.settings.hotkey,
                                &nc.settings.mode,
                                &nc.settings.hotkey,
                            ) || g.settings.sayall_mode != nc.settings.sayall_mode;
                            *g = nc;
                            (hk_changed, g.save(&self.shared.root), g.settings.orb, old)
                        };
                        if let Err(e) = save_res {
                            *self.shared.cfg.lock().unwrap() = old;
                            log_cfg_error(&self.shared.root, "保存配置", &e);
                            self.eval(
                                "window.__realToast && __realToast('设置保存失败，已恢复上次配置，请重试','err')",
                            );
                            return AppFlow::Continue;
                        }
                        if hk_changed {
                            let _ = self.tx.send(Cmd::ReregisterHotkey);
                        }
                        let old_preload = old.settings.preload_models;
                        let (new_preload, idle) = {
                            let g = self.shared.cfg.lock().unwrap();
                            (
                                g.settings.preload_models,
                                !self.shared.rec_active.load(AO::SeqCst)
                                    && !self.shared.rec_busy.load(AO::SeqCst),
                            )
                        };
                        {
                            let (new_engine, new_model_dir, new_dev, new_compute) = {
                                let g = self.shared.cfg.lock().unwrap();
                                (
                                    g.settings.engine.clone(),
                                    g.model_dir(&self.shared.root),
                                    g.settings.dev.clone(),
                                    g.settings.compute.clone(),
                                )
                            };
                            if new_preload {
                                self.shared.offline.preload(
                                    &new_engine,
                                    &self.shared.program_root,
                                    &new_model_dir,
                                    OFFLINE_FINAL_THREADS,
                                );
                                compute::sync_preload(&self.shared, &new_engine, &new_model_dir);
                            } else if new_compute == "cpu" && old.settings.compute != "cpu" {
                                // 计算设备切成仅 CPU：立刻释放 GPU 显存（离线 CPU 模型不受影响）
                                self.shared.gpu.unload();
                            }
                            if new_dev != old.settings.dev
                                && !self.shared.rec_active.load(AO::SeqCst)
                            {
                                *self.shared.rec.lock().unwrap() = None;
                                prewarm_recorder(&self.shared);
                            }
                        }
                        if new_preload && !old_preload {
                            // 刚打开模型预启动：立刻后台预热流式 + 离线模型。
                            self.prewarm_preview();
                            let _ = append_log(
                                &self.shared.root,
                                &format!("[{}] [preload] 模型预启动已开启：后台预加载", now_cn().0),
                            );
                        } else if !new_preload && old_preload {
                            if idle {
                                // 关闭预启动且空闲：释放已加载模型，后续首次说话再按需加载。
                                self.live = None;
                                self.preview_engine_ok = None;
                                self.shared.offline.unload();
                                self.shared.gpu.unload();
                                let _ = append_log(
                                    &self.shared.root,
                                    &format!(
                                        "[{}] [preload] 模型预启动已关闭：已释放模型",
                                        now_cn().0
                                    ),
                                );
                            } else {
                                let _ = append_log(
                                    &self.shared.root,
                                    &format!(
                                        "[{}] [preload] 模型预启动已关闭：当前忙碌，下次启动生效",
                                        now_cn().0
                                    ),
                                );
                            }
                        }
                        if let Some(o) = &self.orb {
                            o.set_visible(orb_on);
                        }
                        self.hide_disallowed_overlays();
                        let reduce_motion = self.shared.cfg.lock().unwrap().settings.reduce_motion;
                        if let Some(s) = &mut self.stream {
                            s.set_reduce_motion(reduce_motion);
                        }
                        if overlay_fixed {
                            let (bar_on, preview_on, out) = overlay_state;
                            let js = format!(
                                "window.__realOverlay&&window.__realOverlay({})",
                                serde_json::json!({
                                    "desktop_bar": bar_on,
                                    "desktop_preview": preview_on,
                                    "out": out,
                                })
                            );
                            self.eval(&js);
                        }
                        let (new_sayall, new_dev) = {
                            let g = self.shared.cfg.lock().unwrap();
                            (g.settings.sayall_mode, g.settings.dev.clone())
                        };
                        if new_sayall != old.settings.sayall_mode || new_dev != old.settings.dev {
                            sayall::reconcile(&self.shared, &self.tx, "配置变更");
                        }
                        self.push_model();
                        self.push_preview_model();
                        if had_candidates {
                            // 无论是否新增（重复候选也会清掉），都要把清空候选后的配置回推前端。
                            self.push_cfg();
                            if !adopted.is_empty() {
                                let pairs: Vec<String> = adopted
                                    .iter()
                                    .map(|(wrong, right)| format!("{wrong}→{right}"))
                                    .collect();
                                let _ = append_log(
                                    &self.shared.root,
                                    &format!(
                                        "[{}] [learn] 自动采纳：{}",
                                        now_cn().0,
                                        pairs.join("，")
                                    ),
                                );
                                let msg = format!("已自动记住：{}", pairs.join("，"));
                                self.eval(&format!(
                                    "window.__realToast&&window.__realToast({},'ok')",
                                    serde_json::to_string(&msg).unwrap()
                                ));
                            }
                        }
                    }
                    Err(e) => {
                        log_cfg_error_text(&self.shared.root, "解析前端配置", &e);
                        self.eval(
                            "window.__realToast && __realToast('设置保存失败：格式异常','err')",
                        );
                    }
                }
            }
            Cmd::Log(msg) => {
                let line = format!("[{}] {}", now_cn().0, msg);
                // 只追加到日志文件；config.json 里的 logs 仅内存态，避免每次 UI 日志整写整份配置
                let mut g = self.shared.cfg.lock().unwrap();
                g.logs.push(line.clone());
                if g.logs.len() > 200 {
                    g.logs.remove(0);
                }
                drop(g);
                let _ = append_log(&self.shared.root, &line);
            }
            Cmd::Reset => {
                let old_packs = self.shared.cfg.lock().unwrap().packs.clone();
                let mut g = self.shared.cfg.lock().unwrap();
                *g = config::Config::default();
                g.packs = old_packs;
                g.ensure_builtin_packs();
                if let Err(e) = g.save(&self.shared.root) {
                    log_cfg_error(&self.shared.root, "重置配置", &e);
                }
                drop(g);
                self.shared.reload_packs();
                let c = self.shared.cfg.lock().unwrap().clone();
                self.hide_bar();
                self.hide_stream();
                if let Some(s) = &mut self.stream {
                    s.set_reduce_motion(false);
                }
                self.eval(&format!(
                    "__realConfig({})",
                    serde_json::to_string(&c).unwrap()
                ));
                sayall::reconcile(&self.shared, &self.tx, "重置配置");
                self.push_model();
                self.push_preview_model();
                self.eval("__realToast('已恢复初始数据（词包保留）')");
            }
            Cmd::Output(text) => {
                let cfg = self.shared.cfg.lock().unwrap().clone();
                let tx = self.tx.clone();
                let tx_typing = self.shared.tx_typing.clone();
                let root = self.shared.root.clone();
                std::thread::spawn(move || {
                    let text = if cfg.settings.en_cap {
                        correct::capitalize_english_words_for(&text, &cfg.hotwords)
                    } else {
                        text
                    };
                    let _ = tx_typing.send(format!(
                        "window.__streamStart&&window.__streamStart({})",
                        serde_json::to_string(&text).unwrap_or_else(|_| "\"\"".into())
                    ));
                    let _ = tx.send(Cmd::StreamStart(text.clone()));
                    let res = deliver_ime_primary(&text, 0, &root, cfg.settings.fallback);
                    let ok = res.is_ok();
                    let _ = tx_typing.send(format!(
                        "window.__streamEnd&&window.__streamEnd({});window.__typing&&window.__typing(0,0)",
                        if ok { "true" } else { "false" }
                    ));
                    let _ = tx.send(Cmd::StreamEnd { ok });
                    if let Err(e) = res {
                        let msg = format!("重新上屏失败：{e}");
                        log_cfg_error_text(&root, "重新上屏", &msg);
                        let js = format!(
                            "window.__realToast && __realToast({}, 'err')",
                            serde_json::to_string(&msg).unwrap_or_else(|_| "\"输出失败\"".into())
                        );
                        let _ = tx.send(Cmd::Eval(js));
                    }
                });
            }
            Cmd::StreamStart(text) => {
                self.show_preview_text(&text);
            }
            Cmd::StreamProgress { done, total } => {
                if self.overlay_mode() == config::DesktopMode::Preview {
                    if let Some(s) = &self.stream {
                        s.progress(done, total);
                    }
                }
            }
            Cmd::StreamEnd { ok } => {
                self.finish_preview(ok);
            }
            Cmd::Copy(text) => {
                std::thread::spawn(move || {
                    if let Ok(mut cb) = arboard::Clipboard::new() {
                        let _ = cb.set_text(text);
                    }
                });
            }
            Cmd::OpenUrl(url) => {
                if url.starts_with("https://github.com/") {
                    let _ = std::process::Command::new("cmd")
                        .creation_flags(CREATE_NO_WINDOW)
                        .args(["/C", "start", "", &url])
                        .spawn();
                }
            }
            Cmd::UpdateCheck { manual } => self.start_update_check(manual),
            Cmd::UpdateUi(value) => self.set_update_ui(value),
            Cmd::UpdateCheckDone(outcome) => {
                let ui = match outcome {
                    update::Outcome::Update(u) => {
                        let downloadable = !u.sha256.is_empty() && u.bytes > 0 && !u.url.is_empty();
                        let _ = append_log(
                            &self.shared.root,
                            &format!(
                                "[{}] [update] available {} ({} bytes, downloadable={})",
                                now_cn().0,
                                u.version,
                                u.bytes,
                                downloadable
                            ),
                        );
                        let js = serde_json::json!({
                            "state": "available",
                            "version": u.version,
                            "notes": u.notes,
                            "url": u.url,
                            "bytes": u.bytes,
                            "sha256": u.sha256,
                            "channel": u.channel,
                            "assetName": u.asset_name,
                            "assetKind": u.asset_kind,
                            "downloadable": downloadable,
                        });
                        self.pending_update = Some(u);
                        self.update_ready = None;
                        js
                    }
                    update::Outcome::Skipped(v) => {
                        let _ = append_log(
                            &self.shared.root,
                            &format!("[{}] [update] skipped version {}", now_cn().0, v),
                        );
                        self.pending_update = None;
                        self.update_ready = None;
                        serde_json::json!({"state": "skipped", "version": v})
                    }
                    update::Outcome::Current => {
                        let _ = append_log(
                            &self.shared.root,
                            &format!("[{}] [update] current", now_cn().0),
                        );
                        self.pending_update = None;
                        self.update_ready = None;
                        serde_json::json!({"state": "current"})
                    }
                    update::Outcome::Throttled => serde_json::json!({"state": "throttled"}),
                    update::Outcome::Failed => {
                        let _ = append_log(
                            &self.shared.root,
                            &format!("[{}] [update] check failed", now_cn().0),
                        );
                        serde_json::json!({
                            "state": "failed",
                            "message": "检查更新失败，请检查网络后重试"
                        })
                    }
                };
                self.set_update_ui(ui);
            }
            Cmd::DownloadUpdate => {
                let Some(u) = self.pending_update.clone() else {
                    self.set_update_ui(serde_json::json!({
                        "state": "error",
                        "message": "没有可下载的更新",
                        "retryable": false
                    }));
                    return AppFlow::Continue;
                };
                if u.sha256.is_empty() || u.bytes == 0 || u.url.is_empty() {
                    self.set_update_ui(serde_json::json!({
                        "state": "error",
                        "message": "该更新缺少校验信息（大小/SHA-256），已拒绝下载",
                        "retryable": false
                    }));
                    return AppFlow::Continue;
                }
                if update::is_downloading() {
                    return AppFlow::Continue;
                }
                self.set_update_ui(serde_json::json!({
                    "state": "downloading",
                    "version": u.version,
                    "notes": u.notes,
                    "channel": u.channel,
                    "assetName": u.asset_name,
                    "bytes": u.bytes,
                    "sha256": u.sha256,
                    "done": 0,
                    "total": u.bytes,
                    "pct": 0.0
                }));
                let tx = self.tx.clone();
                let root = self.shared.root.join("data");
                let u2 = u.clone();
                std::thread::spawn(move || {
                    let res = update::download_update(&root, &u2, |done, total| {
                        let pct = if total > 0 {
                            (done as f64 / total as f64 * 100.0).min(100.0)
                        } else {
                            0.0
                        };
                        let _ = tx.send(Cmd::UpdateUi(serde_json::json!({
                            "state": "downloading",
                            "version": u2.version,
                            "notes": u2.notes,
                            "channel": u2.channel,
                            "assetName": u2.asset_name,
                            "bytes": u2.bytes,
                            "sha256": u2.sha256,
                            "done": done,
                            "total": total,
                            "pct": pct
                        })));
                    });
                    match res {
                        Ok(path) => {
                            let _ = tx.send(Cmd::UpdateDownloadDone {
                                ok: true,
                                cancelled: false,
                                msg: "下载完成，校验通过".into(),
                                path: Some(path.display().to_string()),
                            });
                        }
                        Err(e) if e == "CANCELLED" => {
                            let _ = tx.send(Cmd::UpdateDownloadDone {
                                ok: false,
                                cancelled: true,
                                msg: "已取消下载".into(),
                                path: None,
                            });
                        }
                        Err(e) => {
                            let _ = tx.send(Cmd::UpdateDownloadDone {
                                ok: false,
                                cancelled: false,
                                msg: e,
                                path: None,
                            });
                        }
                    }
                });
            }
            Cmd::CancelUpdateDownload => update::cancel_download(),
            Cmd::UpdateDownloadDone {
                ok,
                cancelled,
                msg,
                path,
            } => {
                if ok {
                    self.update_ready = path.as_ref().map(PathBuf::from);
                    if let Some(u) = self.pending_update.clone() {
                        let _ = append_log(
                            &self.shared.root,
                            &format!(
                                "[{}] [update] downloaded & verified {} -> {}",
                                now_cn().0,
                                u.version,
                                path.clone().unwrap_or_default()
                            ),
                        );
                        self.set_update_ui(serde_json::json!({
                            "state": "ready",
                            "version": u.version,
                            "notes": u.notes,
                            "channel": u.channel,
                            "assetName": u.asset_name,
                            "bytes": u.bytes,
                            "sha256": u.sha256,
                            "path": path,
                            "message": "下载完成，已校验"
                        }));
                    } else {
                        self.set_update_ui(serde_json::json!({"state": "ready", "path": path}));
                    }
                } else if cancelled {
                    let _ = append_log(
                        &self.shared.root,
                        &format!("[{}] [update] download cancelled", now_cn().0),
                    );
                    if let Some(u) = self.pending_update.clone() {
                        self.set_update_ui(serde_json::json!({
                            "state": "available",
                            "version": u.version,
                            "notes": u.notes,
                            "url": u.url,
                            "bytes": u.bytes,
                            "sha256": u.sha256,
                            "channel": u.channel,
                            "assetName": u.asset_name,
                            "assetKind": u.asset_kind,
                            "downloadable": true,
                            "message": "已取消下载"
                        }));
                    } else {
                        self.set_update_ui(serde_json::json!({"state": "idle"}));
                    }
                } else {
                    let _ = append_log(
                        &self.shared.root,
                        &format!("[{}] [update] download failed: {msg}", now_cn().0),
                    );
                    if let Some(u) = self.pending_update.clone() {
                        self.set_update_ui(serde_json::json!({
                            "state": "error",
                            "version": u.version,
                            "notes": u.notes,
                            "message": msg,
                            "retryable": true
                        }));
                    } else {
                        self.set_update_ui(serde_json::json!({
                            "state": "error",
                            "message": msg,
                            "retryable": true
                        }));
                    }
                }
            }
            Cmd::InstallUpdate => {
                let Some(path) = self.update_ready.clone() else {
                    self.set_update_ui(serde_json::json!({
                        "state": "error",
                        "message": "还没有校验通过的更新包",
                        "retryable": true
                    }));
                    return AppFlow::Continue;
                };
                match update::schedule_installer_after_exit(&path) {
                    Ok(()) => {
                        let version = self
                            .pending_update
                            .as_ref()
                            .map(|u| u.version.clone())
                            .unwrap_or_default();
                        let _ = append_log(
                            &self.shared.root,
                            &format!(
                                "[{}] [update] installer scheduled after exit {}",
                                now_cn().0,
                                path.display()
                            ),
                        );
                        self.set_update_ui(serde_json::json!({
                            "state": "installing",
                            "version": version,
                            "message": "正在退出 Voicelet，随后启动安装程序…"
                        }));
                        // 先退出程序（安装器约 1 秒后由系统启动），避免安装器提示“Voicelet 正在运行”。
                        return AppFlow::Exit;
                    }
                    Err(e) => {
                        self.set_update_ui(serde_json::json!({
                            "state": "error",
                            "message": e,
                            "retryable": true
                        }));
                    }
                }
            }
            Cmd::SkipUpdate { version } => {
                update::skip_version(&self.shared.root.join("data"), &version);
                let _ = append_log(
                    &self.shared.root,
                    &format!("[{}] [update] skip version {}", now_cn().0, version),
                );
                self.pending_update = None;
                self.update_ready = None;
                self.set_update_ui(serde_json::json!({
                    "state": "skipped",
                    "version": version
                }));
            }
            Cmd::ExportHistory => {
                let g = self.shared.cfg.lock().unwrap().clone();
                let root = self.shared.root.clone();
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    let content = g
                        .history
                        .iter()
                        .map(|h| serde_json::to_string(h).unwrap())
                        .collect::<Vec<_>>()
                        .join("\n");
                    let p = root.join("data").join("history.jsonl");
                    let _ = std::fs::create_dir_all(root.join("data"));
                    let _ = std::fs::write(&p, content);
                    let _ = tx.send(Cmd::Eval(format!(
                        "__realToast('已导出 {} 条到 data/history.jsonl')",
                        g.history.len()
                    )));
                });
            }
            Cmd::GetPreviewModel => {
                self.push_preview_model();
            }
            Cmd::GpuRetry => {
                let (compute, engine, mdir) = {
                    let g = self.shared.cfg.lock().unwrap();
                    (
                        g.settings.compute.clone(),
                        g.settings.engine.clone(),
                        g.model_dir(&self.shared.root),
                    )
                };
                if compute::gpu_allowed(&compute, &engine) {
                    let _ = append_log(
                        &self.shared.root,
                        &format!("[{}] [gpu] manual retry engine={engine}", now_cn().0),
                    );
                    compute::preload_engine(&self.shared, &engine, &mdir);
                }
            }
            Cmd::PreviewDownload(source_start, restart) => {
                if DOWNLOAD_ACTIVE.swap(true, AO::SeqCst) {
                    self.eval("__realToast('模型正在下载，请勿重复点击')");
                    return AppFlow::Continue;
                }
                DOWNLOAD_CANCEL.store(false, AO::SeqCst);
                let root = self.shared.root.clone();
                let dir = self.shared.cfg.lock().unwrap().model_dir(&root);
                if let Some(found) = live_asr::find_preview_model(&dir) {
                    DOWNLOAD_ACTIVE.store(false, AO::SeqCst);
                    let _ = self.tx.send(Cmd::PreviewDownloadDone {
                        ok: true,
                        msg: format!("预览模型已下载：{}", found.display()),
                    });
                    return AppFlow::Continue;
                }
                if restart {
                    let _ = std::fs::remove_dir_all(dir.join(".download-preview"));
                }
                self.eval("window.__previewDownloadStart && __previewDownloadStart()");
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    let mut last_done = 0u64;
                    let mut last_msg = String::new();
                    let mut last_at = std::time::Instant::now() - std::time::Duration::from_secs(1);
                    let mut cb = |done: u64, total: u64, msg: &str| {
                        let pct = if total > 0 {
                            let raw = done.min(total) as f64 * 100.0 / total as f64;
                            (raw * 100.0).round() / 100.0
                        } else {
                            0.0
                        };
                        let now = std::time::Instant::now();
                        let msg_changed = msg != last_msg;
                        let progressed = done != last_done
                            && now.duration_since(last_at) >= std::time::Duration::from_millis(250);
                        if msg_changed || progressed || done >= total {
                            last_done = done;
                            last_msg = msg.into();
                            last_at = now;
                            let _ = tx.send(Cmd::PreviewDownloadProgress {
                                pct,
                                done,
                                total,
                                msg: last_msg.clone(),
                            });
                        }
                    };
                    let tx_log = tx.clone();
                    let mut lg = |m: &str| {
                        let _ = tx_log.send(Cmd::Log(format!("[预览下载] {m}")));
                    };
                    match install_model_with_resume(
                        "preview",
                        &dir,
                        source_start,
                        &DOWNLOAD_CANCEL,
                        &mut cb,
                        &mut lg,
                    ) {
                        Ok(found) => {
                            let _ = tx.send(Cmd::PreviewDownloadDone {
                                ok: true,
                                msg: format!("预览模型已安装：{}", found.display()),
                            });
                        }
                        Err(msg) => {
                            lg(&format!("下载失败：{msg}"));
                            let _ = tx.send(Cmd::PreviewDownloadDone { ok: false, msg });
                        }
                    }
                });
            }
            Cmd::PreviewDownloadProgress {
                pct,
                done,
                total,
                msg,
            } => {
                self.eval(&format!(
                    "window.__previewDownloadProgress&&window.__previewDownloadProgress({pct},{done},{total},{})",
                    serde_json::to_string(&msg).unwrap_or_else(|_| "\"\"".into())
                ));
            }
            Cmd::PreviewDownloadDone { ok, msg } => {
                DOWNLOAD_ACTIVE.store(false, AO::SeqCst);
                let _ = append_log(
                    &self.shared.root,
                    &format!("[{}] [预览下载] ok={} {}", now_cn().0, ok, msg),
                );
                let root = self.shared.root.clone();
                {
                    let mut g = self.shared.cfg.lock().unwrap();
                    let dir = g.model_dir(&root);
                    let ready = live_asr::find_preview_model(&dir).is_some();
                    g.downloaded.set("preview", ok && ready);
                    if let Err(e) = g.save(&root) {
                        log_cfg_error(&root, "保存预览模型下载状态", &e);
                    }
                }
                self.eval(&format!(
                    "window.__previewDownloadDone&&window.__previewDownloadDone({}, {})",
                    ok,
                    serde_json::to_string(&msg).unwrap_or_else(|_| "\"\"".into())
                ));
                self.push_preview_model();
            }
            Cmd::Download(engine, source_start, restart) => {
                let spec = match download::spec(&engine) {
                    Some(s) => s,
                    None => {
                        self.eval("__realToast('未知模型引擎','err')");
                        return AppFlow::Continue;
                    }
                };
                if DOWNLOAD_ACTIVE.swap(true, AO::SeqCst) {
                    self.eval("__realToast('模型正在下载，请勿重复点击')");
                    return AppFlow::Continue;
                }
                DOWNLOAD_CANCEL.store(false, AO::SeqCst);
                let root = self.shared.root.clone();
                let model_dir = self.shared.cfg.lock().unwrap().model_dir(&root);
                let c = asr::check(&engine, &model_dir);
                if c.has_model && c.has_tokens {
                    DOWNLOAD_ACTIVE.store(false, AO::SeqCst);
                    // 必须回一条 Done，前端才能清掉“下载中”状态（UI 可能因外部文件变化而状态过期）。
                    let _ = self.tx.send(Cmd::DownloadDone {
                        engine,
                        ok: true,
                        msg: format!("{} 已下载", spec.name),
                    });
                } else {
                    let tx = self.tx.clone();
                    let dir = model_dir.clone();
                    let eng = engine.clone();
                    let name = spec.name.to_string();
                    self.eval(&format!(
                        "window.__downloadStart && __downloadStart({})",
                        serde_json::to_string(&engine).unwrap()
                    ));
                    std::thread::spawn(move || {
                        // 百分比保留两位小数：大模型前 1% 有近 9MB，整数百分比会让
                        // 用户在前几十秒一直看到 0%，误以为下载卡死。
                        let mut last_pct = -1.0f64;
                        let mut last_done = 0u64;
                        let mut last_msg = String::new();
                        let mut last_sent =
                            std::time::Instant::now() - std::time::Duration::from_secs(1);
                        let mut cb = |done: u64, total: u64, msg: &str| {
                            let pct = if total > 0 {
                                let raw = done.min(total) as f64 * 100.0 / total as f64;
                                (raw * 100.0).round() / 100.0
                            } else {
                                0.0
                            };
                            let now = std::time::Instant::now();
                            let msg_changed = msg != last_msg;
                            let progressed = done != last_done;
                            let finished = total > 0 && done >= total;
                            let due = now.duration_since(last_sent)
                                >= std::time::Duration::from_millis(250);
                            // 关键：不能只在整数百分比变化时发事件，否则同一百分比内
                            // 字节数/速度全部冻结，UI 看起来“有码率但不动”。
                            if msg_changed || (progressed && due) || finished || last_pct < 0.0 {
                                last_pct = pct;
                                last_done = done;
                                last_msg = msg.to_string();
                                last_sent = now;
                                let _ = tx.send(Cmd::DownloadProgress {
                                    engine: eng.clone(),
                                    pct,
                                    done,
                                    total,
                                    msg: msg.into(),
                                });
                            }
                        };
                        let tx_log = tx.clone();
                        let mut lg = |m: &str| {
                            let _ = tx_log.send(Cmd::Log(format!("[下载] {m}")));
                        };
                        if restart {
                            let stage = dir.join(format!(".download-{eng}"));
                            match std::fs::remove_dir_all(&stage) {
                                Ok(_) => {
                                    lg(&format!("用户选择从头下载，已清除断点 {}", stage.display()))
                                }
                                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                                Err(e) => lg(&format!("清除断点失败：{e}")),
                            }
                        }
                        let sources = download::ordered_sources(&eng, source_start);
                        let part_path = dir
                            .join(format!(".download-{eng}"))
                            .join("model.tar.bz2.part");
                        let mut result: Option<anyhow::Result<std::path::PathBuf>> = None;
                        let mut last_err: Option<anyhow::Error> = None;
                        let mut saw_no_range = false;
                        'sources: for (i, src) in sources.iter().enumerate() {
                            if i > 0 {
                                let _ = tx.send(Cmd::Log(format!(
                                    "[下载] 自动切换下载源：{}",
                                    src.label
                                )));
                                let done_now =
                                    std::fs::metadata(&part_path).map(|m| m.len()).unwrap_or(0);
                                cb(done_now, src.total, &format!("切换下载源：{}…", src.label));
                            }
                            // 同一源允许连续续传：GitHub 经常下载几十 MB 后断开，
                            // 只要本次有新增字节就继续从断点重试；没有新增才换源。
                            // 卡死/不支持 Range 不原地重试，避免白等。
                            let mut attempt = 0u32;
                            loop {
                                if DOWNLOAD_CANCEL.load(AO::SeqCst) {
                                    break 'sources;
                                }
                                let before =
                                    std::fs::metadata(&part_path).map(|m| m.len()).unwrap_or(0);
                                if attempt > 0 {
                                    std::thread::sleep(std::time::Duration::from_millis(600));
                                }
                                attempt += 1;
                                match download::install(
                                    &eng,
                                    &dir,
                                    src,
                                    &mut cb,
                                    &mut lg,
                                    &DOWNLOAD_CANCEL,
                                ) {
                                    Ok(p) => {
                                        result = Some(Ok(p));
                                        break 'sources;
                                    }
                                    Err(e) => {
                                        let text = e.to_string();
                                        let no_range = text.contains(download::NO_RANGE_PREFIX);
                                        let stalled = text.contains(download::STALL_PREFIX);
                                        if no_range {
                                            saw_no_range = true;
                                        }
                                        last_err = Some(e);
                                        if DOWNLOAD_CANCEL.load(AO::SeqCst) {
                                            break 'sources;
                                        }
                                        if no_range || stalled {
                                            break;
                                        }
                                        let after = std::fs::metadata(&part_path)
                                            .map(|m| m.len())
                                            .unwrap_or(0);
                                        let gained = after.saturating_sub(before);
                                        // 有新增就继续同源续传，最多 64 次；无新增直接换源。
                                        // GitHub 常见每几十 MB 断一次，只要还在增长就值得继续。
                                        if gained > 0 && attempt < 64 {
                                            lg(&format!(
                                                "下载源 {} 中断，本次新增 {} KB，继续从断点重试（第 {} 次）",
                                                src.label,
                                                gained / 1024,
                                                attempt + 1
                                            ));
                                            continue;
                                        }
                                        lg(&format!(
                                            "下载源 {} 未收到有效数据，切换下一个源",
                                            src.label
                                        ));
                                        break;
                                    }
                                }
                            }
                        }
                        let (ok, msg) = match result {
                            Some(Ok(p)) => (true, format!("{name} 已下载：{}", p.display())),
                            _ => {
                                let raw = last_err
                                    .map(|e| e.to_string())
                                    .unwrap_or_else(|| "没有可用下载源".into());
                                let raw = raw
                                    .replace(download::NO_RANGE_PREFIX, "")
                                    .replace(download::STALL_PREFIX, "");
                                let raw = if saw_no_range {
                                    format!("{}（可稍后重试，或选择从头下载）", raw)
                                } else {
                                    raw
                                };
                                (false, raw)
                            }
                        };
                        DOWNLOAD_ACTIVE.store(false, AO::SeqCst);
                        let _ = tx.send(Cmd::DownloadDone {
                            engine: eng,
                            ok,
                            msg,
                        });
                    });
                }
            }
            Cmd::DownloadProgress {
                engine,
                pct,
                done,
                total,
                msg,
            } => {
                self.eval(&format!(
                    "window.__downloadProgress && __downloadProgress({}, {}, {}, {}, {})",
                    serde_json::to_string(&engine).unwrap(),
                    pct,
                    done,
                    total,
                    serde_json::to_string(&msg).unwrap()
                ));
            }
            Cmd::CancelDownload => {
                if DOWNLOAD_ACTIVE.load(AO::SeqCst) {
                    DOWNLOAD_CANCEL.store(true, AO::SeqCst);
                    self.eval("window.__downloadCancelPending && __downloadCancelPending(); window.__previewDownloadCancelPending && __previewDownloadCancelPending();");
                }
            }
            Cmd::DownloadDone { engine, ok, msg } => {
                if let Some(_spec) = download::spec(&engine) {
                    let mut g = self.shared.cfg.lock().unwrap();
                    let dir = g.model_dir(&self.shared.root);
                    let c = asr::check(&engine, &dir);
                    g.downloaded.set(&engine, ok && c.has_model && c.has_tokens);
                    if let Err(e) = g.save(&self.shared.root) {
                        log_cfg_error(&self.shared.root, "保存模型下载状态", &e);
                    }
                }
                self.eval(&format!(
                    "window.__downloadDone && __downloadDone({}, {}, {})",
                    serde_json::to_string(&engine).unwrap(),
                    ok,
                    serde_json::to_string(&msg).unwrap()
                ));
                {
                    let (engine_now, model_dir_now, preload) = {
                        let g = self.shared.cfg.lock().unwrap();
                        (
                            g.settings.engine.clone(),
                            g.model_dir(&self.shared.root),
                            g.settings.preload_models,
                        )
                    };
                    if preload {
                        self.shared.offline.preload(
                            &engine_now,
                            &self.shared.program_root,
                            &model_dir_now,
                            OFFLINE_FINAL_THREADS,
                        );
                        compute::sync_preload(&self.shared, &engine_now, &model_dir_now);
                    }
                }
                self.push_model();
                self.push_preview_model();
                self.push_cfg();
            }
        }
        AppFlow::Continue
    }
}

pub(crate) static DOWNLOAD_ACTIVE: AtomicBool = AtomicBool::new(false);
pub(crate) static DOWNLOAD_CANCEL: AtomicBool = AtomicBool::new(false);
pub(crate) static ORB_SEQ: AtomicU32 = AtomicU32::new(0);

/// 通用模型下载重试：同源断点续传、换源、取消与错误前缀清理。
/// 预览下载和 `--download-model` 自测共用，避免再次出现“每个源只试一次”。
pub(crate) fn install_model_with_resume(
    engine: &str,
    model_dir: &std::path::Path,
    source_start: Option<usize>,
    cancel: &std::sync::atomic::AtomicBool,
    progress: &mut dyn FnMut(u64, u64, &str),
    log: &mut dyn FnMut(&str),
) -> Result<PathBuf, String> {
    use std::sync::atomic::Ordering;
    let sources = download::ordered_sources(engine, source_start);
    if sources.is_empty() {
        return Err("没有可用下载源".into());
    }
    let part = model_dir
        .join(format!(".download-{engine}"))
        .join("model.tar.bz2.part");
    let mut saw_no_range = false;
    let mut last_err: Option<String> = None;
    for (i, src) in sources.iter().enumerate() {
        if cancel.load(Ordering::SeqCst) {
            return Err("用户取消".into());
        }
        if i > 0 {
            log(&format!("自动切换下载源：{}", src.label));
            let done = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
            progress(
                done.min(src.total),
                src.total,
                &format!("切换下载源：{}…", src.label),
            );
        }
        let mut attempt = 0u32;
        loop {
            if cancel.load(Ordering::SeqCst) {
                return Err("用户取消".into());
            }
            let before = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
            if attempt > 0 {
                std::thread::sleep(std::time::Duration::from_millis(600));
            }
            attempt += 1;
            match download::install(engine, model_dir, src, progress, log, cancel) {
                Ok(p) => return Ok(p),
                Err(e) => {
                    let text = e.to_string();
                    let no_range = text.contains(download::NO_RANGE_PREFIX);
                    let stalled = text.contains(download::STALL_PREFIX);
                    if no_range {
                        saw_no_range = true;
                    }
                    last_err = Some(text);
                    if cancel.load(Ordering::SeqCst) {
                        return Err("用户取消".into());
                    }
                    if no_range || stalled {
                        break;
                    }
                    let after = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
                    let gained = after.saturating_sub(before);
                    if gained > 0 && attempt < 64 {
                        log(&format!(
                            "下载源 {} 中断，本次新增 {} KB，继续从断点重试（第 {} 次）",
                            src.label,
                            gained / 1024,
                            attempt + 1
                        ));
                        continue;
                    }
                    log(&format!(
                        "下载源 {} 未收到有效数据，切换下一个源",
                        src.label
                    ));
                    break;
                }
            }
        }
    }
    let raw = last_err
        .unwrap_or_else(|| "没有可用下载源".into())
        .replace(download::NO_RANGE_PREFIX, "")
        .replace(download::STALL_PREFIX, "");
    if saw_no_range {
        Err(format!("{raw}（可稍后重试，或选择从头下载）"))
    } else {
        Err(raw)
    }
}

pub(crate) struct Shared {
    pub(crate) root: PathBuf,
    pub(crate) program_root: PathBuf,
    pub(crate) preflight: preflight::Report,
    pub(crate) cfg: Mutex<config::Config>,
    pub(crate) packs: Mutex<Vec<lexicon::LoadedPack>>,
    pub(crate) rec: Mutex<Option<audio::Recorder>>,
    pub(crate) rec_active: std::sync::atomic::AtomicBool,
    pub(crate) rec_busy: std::sync::atomic::AtomicBool,
    pub(crate) offline: offline_worker::Client,
    /// 自研 GPU 管线（独立线程 voicelet-gpu；仅 Qwen3-ASR 使用，失败自动回 CPU）
    pub(crate) gpu: compute::GpuPipeline,
    /// 从工作线程往 UI 线程推 JS 的通道（打字进度等）
    pub(crate) tx_typing: Sender<String>,
    /// 工作线程推 Cmd 的通道（桌面流式浮层等）
    pub(crate) tx_cmd: Sender<Cmd>,
    /// SayAll 监听：当前代次的音频帧发送端（录音器重建/预热后挂上）
    pub(crate) sayall_tx: Mutex<Option<(u64, std::sync::mpsc::SyncSender<audio::MonitorFrame>)>>,
    /// SayAll 监听线程停止开关（按代次）
    pub(crate) sayall_stop: Mutex<Option<(u64, Arc<AtomicBool>)>>,
    /// SayAll 预录环：最近 1 秒 CABLE Output 单声道音频
    pub(crate) sayall_ring: Mutex<sayall::SayallRing>,
}

pub(crate) struct App {
    pub(crate) shared: Arc<Shared>,
    pub(crate) tx: Sender<Cmd>,
    pub(crate) asr_tx: Sender<QueuedUtterance>,
    pub(crate) asr_pending: Arc<AtomicUsize>,
    pub(crate) pending_pastes: VecDeque<PendingPaste>,
    pub(crate) pending_paste_seqs: HashSet<u64>,
    pub(crate) window: Option<Window>,
    pub(crate) webview: Option<wry::WebView>,
    pub(crate) bar: Option<bar::Bar>,
    pub(crate) orb: Option<orb::Orb>,
    pub(crate) stream: Option<stream::StreamOverlay>,
    pub(crate) bar_id: Option<WindowId>,
    pub(crate) bar_test: bool,
    pub(crate) bar_flow_test: bool,
    pub(crate) bar_flow_step: u8,
    pub(crate) bar_flow_at: Option<std::time::Instant>,
    pub(crate) bar_wav_test: Option<PathBuf>,
    pub(crate) overlay_test: Option<config::DesktopMode>,
    pub(crate) type_test: bool,
    pub(crate) start_hidden: bool,
    pub(crate) start_page: Option<String>,
    pub(crate) bar_test_until: Option<std::time::Instant>,
    /// 持有托盘句柄；drop 会移除托盘图标
    #[allow(dead_code)]
    pub(crate) tray: Option<tray_icon::TrayIcon>,
    pub(crate) tray_rec_item: Option<MenuItem>,
    /// 托盘左键单击待执行时刻（260ms 去抖，等待是否变双击）
    pub(crate) tray_toggle_at: Option<std::time::Instant>,
    /// 双击触发后的忽略窗口（避免第二次抬起再排队成一次切换）
    pub(crate) tray_dbl_until: Option<std::time::Instant>,
    /// 本次录音是否观测到物理键处于按下（松开补偿按次评估，不再一次误判永久禁用）
    pub(crate) rec_phys_seen: bool,
    /// 本次录音是否已记录过“松开补偿不可用”
    pub(crate) rec_watch_off_logged: bool,
    /// 松开确认截止时刻（热键已抬起，等待是否为抖动/续按）
    pub(crate) release_stop_at: Option<std::time::Instant>,
    /// 本次松开确认窗口内是否观测到说话声（假 UP 判据）
    pub(crate) release_voice_seen: bool,
    pub(crate) mem_next: Option<std::time::Instant>,
    /// GPU 状态版本号（变化时把 GPU 状态推给 UI 并写 [gpu] 日志）
    pub(crate) gpu_seen: u64,
    /// 电平推送限频（30Hz）；事件循环可能被 WebView 消息唤醒得很频繁，
    /// 不能按 tick 次数无脑 evaluate_script，否则会形成"eval→消息→再 eval"风暴。
    pub(crate) level_next: Option<std::time::Instant>,
    pub(crate) orb_drag_base: Option<(i32, i32)>,
    /// 实时预览 worker；模型就绪时常驻，识别与展示解耦。
    pub(crate) live: Option<live_asr::LivePreview>,
    /// 流式终稿槽：录音段 seq + text/tokens/ts；离线 worker 优先取它，取不到才走离线识别。
    pub(crate) final_slot: Arc<std::sync::Mutex<Option<live_asr::StreamFinal>>>,
    pub(crate) preview_seq: u64,
    pub(crate) last_preview: String,
    pub(crate) preview_armed_at: Option<std::time::Instant>,
    pub(crate) preview_engine_ok: Option<bool>,
    pub(crate) preview_final_text: String,
    pub(crate) preview_send_started: bool,
    pub(crate) preview_pasted: bool,
    pub(crate) preview_target: isize,
    pub(crate) preview_anim: String,
    pub(crate) preview_paste_result: Option<(bool, String)>,
    pub(crate) preview_anim_done: bool,
    pub(crate) preview_delivered: Option<(bool, String)>,
    /// 本次松手时刻，用于记录“松手→上屏”真实耗时（流式快路径证据）。
    pub(crate) stop_at: Option<std::time::Instant>,
    pub(crate) preview_demo: bool,
    /// 本次录音开始时的热词+启用包快照；预览和定稿共用，避免中途开关包漂移。
    pub(crate) session_hotwords: Vec<config::Hotword>,
    pub(crate) rec_seq: u64,
    pub(crate) long: Option<long_asr::LongSession>,
    /// 当前待更新的版本（检查结果）
    pub(crate) pending_update: Option<update::Update>,
    /// 已下载并通过校验的更新包路径
    pub(crate) update_ready: Option<PathBuf>,
    /// 最近一次推给界面的更新状态
    pub(crate) update_ui: serde_json::Value,
}

impl Shared {
    pub(crate) fn effective_hotwords(&self) -> Vec<config::Hotword> {
        let manual = self.cfg.lock().unwrap().hotwords.clone();
        let packs = self.packs.lock().unwrap();
        lexicon::merge_hotwords(&manual, &packs)
    }

    /// 重读配置里登记的包；缺文件/坏包只记录，不影响启动。
    pub(crate) fn reload_packs(&self) {
        let metas = self.cfg.lock().unwrap().packs.clone();
        let loaded = lexicon::load_configured(&self.program_root, &self.root, &metas);
        for p in &loaded {
            if let Some(e) = &p.error {
                let _ = append_log(
                    &self.root,
                    &format!("[{}] [packs] {} 不可用：{}", now_cn().0, p.meta.name, e),
                );
            } else {
                let _ = append_log(
                    &self.root,
                    &format!(
                        "[{}] [packs] loaded id={} count={} enabled={}",
                        now_cn().0,
                        p.meta.id,
                        p.meta.count,
                        p.meta.enabled
                    ),
                );
            }
        }
        {
            let mut cfg = self.cfg.lock().unwrap();
            for cp in &mut cfg.packs {
                if let Some(lp) = loaded.iter().find(|p| p.meta.id == cp.id) {
                    cp.count = lp.meta.count;
                    if !lp.meta.name.is_empty() {
                        cp.name = lp.meta.name.clone();
                    }
                    if !lp.meta.version.is_empty() {
                        cp.version = lp.meta.version.clone();
                    }
                    cp.enabled = lp.meta.enabled;
                } else {
                    cp.count = 0;
                }
            }
        }
        *self.packs.lock().unwrap() = loaded;
    }
}
