#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// 历史派发/UI/测试代码的风格 lint 保留原样；正确性 lint 仍全部启用，-D warnings 必须零。
#![allow(
    clippy::field_reassign_with_default,
    clippy::ptr_arg,
    clippy::type_complexity,
    clippy::too_many_arguments,
    clippy::if_same_then_else,
    clippy::while_let_loop,
    clippy::manual_checked_ops,
    clippy::assertions_on_constants,
    clippy::needless_range_loop
)]
mod asr;
mod audio;
mod autostart;
mod bar;
mod brand;
mod caret;
mod compute;
mod config;
mod correct;
mod download;
mod hotkey;
mod ime_delivery;
mod lexicon;
mod live_asr;
mod long_asr;
mod offline_worker;
mod orb;
mod output;
mod preflight;
mod preview_diff;
mod recording;
mod sayall;
mod sayall_monitor;
mod stream;
mod textnorm;
mod update;
mod vad;

pub(crate) use hotkey::*;

pub(crate) use recording::{
    asr_queue_worker, auto_frame_level, auto_should_start, auto_should_stop, auto_stream_is_alive,
    prewarm_recorder, process_utterance, should_surface_utterance_error, QueuedUtterance,
    AUTO_FRAME_STALL_MS, AUTO_ONSET_FRAMES, AUTO_SPEECH_LEVEL,
};

use std::collections::{HashSet, VecDeque};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicUsize, Ordering as AO};
use std::sync::mpsc::{self, Sender};
use std::sync::OnceLock;
use std::sync::{Arc, Mutex};
use tray_icon::menu::{Menu, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};
use wry::http::Request;
use wry::WebViewBuilder;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// 自动听的全局起录冷却（电平兜底与 SayAll 事件监测共用，防止两路同时发 StartRec）。
pub(crate) const AUTO_START_COOLDOWN_MS: u64 = 1500;
#[derive(Clone, Debug, PartialEq)]
enum Cmd {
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
    UpdateAvailable {
        version: String,
        url: String,
    },
    UpdateStatus(String),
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
}

/// 命令分发的去向：`Exit` 交回事件循环执行 `el.exit()`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AppFlow {
    Continue,
    Exit,
}

/// 托盘菜单 ID → 应用命令；`hist` 需要调用方先显示主窗，未知 ID 忽略。
fn tray_menu_cmd(id: &str, recording: bool) -> Option<Cmd> {
    match id {
        "open" => Some(Cmd::ShowWindow),
        "rec" => Some(if recording {
            Cmd::StopRec
        } else {
            Cmd::StartRec
        }),
        "hist" => Some(Cmd::Eval("window.__mv && __mv.goPage('p-hist')".into())),
        "exit" => Some(Cmd::Exit),
        _ => None,
    }
}

/// 托盘左键切换主窗：可见且未最小化 → 收进托盘；隐藏或最小化 → 显示并前置。
fn window_toggle_should_hide(visible: bool, minimized: bool) -> bool {
    visible && !minimized
}

struct Shared {
    root: PathBuf,
    program_root: PathBuf,
    preflight: preflight::Report,
    cfg: Mutex<config::Config>,
    packs: Mutex<Vec<lexicon::LoadedPack>>,
    rec: Mutex<Option<audio::Recorder>>,
    rec_active: std::sync::atomic::AtomicBool,
    rec_busy: std::sync::atomic::AtomicBool,
    offline: offline_worker::Client,
    /// 自研 GPU 管线（独立线程 voicelet-gpu；仅 Qwen3-ASR 使用，失败自动回 CPU）
    gpu: compute::GpuPipeline,
    /// 从工作线程往 UI 线程推 JS 的通道（打字进度等）
    tx_typing: Sender<String>,
    /// 工作线程推 Cmd 的通道（桌面流式浮层等）
    tx_cmd: Sender<Cmd>,
    /// SayAll 监听：当前代次的音频帧发送端（录音器重建/预热后挂上）
    sayall_tx: Mutex<Option<(u64, std::sync::mpsc::SyncSender<audio::MonitorFrame>)>>,
    /// SayAll 监听线程停止开关（按代次）
    sayall_stop: Mutex<Option<(u64, Arc<AtomicBool>)>>,
    /// SayAll 预录环：最近 1 秒 CABLE Output 单声道音频
    sayall_ring: Mutex<sayall::SayallRing>,
}

struct PendingPaste {
    text: String,
    seq: u64,
}

struct App {
    shared: Arc<Shared>,
    tx: Sender<Cmd>,
    asr_tx: Sender<QueuedUtterance>,
    asr_pending: Arc<AtomicUsize>,
    pending_pastes: VecDeque<PendingPaste>,
    pending_paste_seqs: HashSet<u64>,
    window: Option<Window>,
    webview: Option<wry::WebView>,
    bar: Option<bar::Bar>,
    orb: Option<orb::Orb>,
    stream: Option<stream::StreamOverlay>,
    bar_id: Option<WindowId>,
    bar_test: bool,
    bar_flow_test: bool,
    bar_flow_step: u8,
    bar_flow_at: Option<std::time::Instant>,
    bar_wav_test: Option<PathBuf>,
    overlay_test: Option<config::DesktopMode>,
    type_test: bool,
    start_hidden: bool,
    start_page: Option<String>,
    bar_test_until: Option<std::time::Instant>,
    /// 持有托盘句柄；drop 会移除托盘图标
    #[allow(dead_code)]
    tray: Option<tray_icon::TrayIcon>,
    tray_rec_item: Option<MenuItem>,
    /// 托盘左键单击待执行时刻（260ms 去抖，等待是否变双击）
    tray_toggle_at: Option<std::time::Instant>,
    /// 双击触发后的忽略窗口（避免第二次抬起再排队成一次切换）
    tray_dbl_until: Option<std::time::Instant>,
    /// 本次录音是否观测到物理键处于按下（松开补偿按次评估，不再一次误判永久禁用）
    rec_phys_seen: bool,
    /// 本次录音是否已记录过“松开补偿不可用”
    rec_watch_off_logged: bool,
    /// 松开确认截止时刻（热键已抬起，等待是否为抖动/续按）
    release_stop_at: Option<std::time::Instant>,
    /// 本次松开确认窗口内是否观测到说话声（假 UP 判据）
    release_voice_seen: bool,
    mem_next: Option<std::time::Instant>,
    /// GPU 状态版本号（变化时把 GPU 状态推给 UI 并写 [gpu] 日志）
    gpu_seen: u64,
    /// 电平推送限频（30Hz）；事件循环可能被 WebView 消息唤醒得很频繁，
    /// 不能按 tick 次数无脑 evaluate_script，否则会形成"eval→消息→再 eval"风暴。
    level_next: Option<std::time::Instant>,
    orb_drag_base: Option<(i32, i32)>,
    /// 实时预览 worker；模型就绪时常驻，识别与展示解耦。
    live: Option<live_asr::LivePreview>,
    /// 流式终稿槽：录音段 seq + text/tokens/ts；离线 worker 优先取它，取不到才走离线识别。
    final_slot: Arc<std::sync::Mutex<Option<live_asr::StreamFinal>>>,
    preview_seq: u64,
    last_preview: String,
    preview_armed_at: Option<std::time::Instant>,
    preview_engine_ok: Option<bool>,
    preview_final_text: String,
    preview_send_started: bool,
    preview_pasted: bool,
    preview_target: isize,
    preview_anim: String,
    preview_paste_result: Option<(bool, String)>,
    preview_anim_done: bool,
    preview_delivered: Option<(bool, String)>,
    /// 本次松手时刻，用于记录“松手→上屏”真实耗时（流式快路径证据）。
    stop_at: Option<std::time::Instant>,
    preview_demo: bool,
    /// 本次录音开始时的热词+启用包快照；预览和定稿共用，避免中途开关包漂移。
    session_hotwords: Vec<config::Hotword>,
    rec_seq: u64,
    long: Option<long_asr::LongSession>,
}

impl Shared {
    fn effective_hotwords(&self) -> Vec<config::Hotword> {
        let manual = self.cfg.lock().unwrap().hotwords.clone();
        let packs = self.packs.lock().unwrap();
        lexicon::merge_hotwords(&manual, &packs)
    }

    /// 重读配置里登记的包；缺文件/坏包只记录，不影响启动。
    fn reload_packs(&self) {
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

impl App {
    fn eval(&self, js: &str) {
        if let Some(w) = &self.webview {
            let _ = w.evaluate_script(js);
        }
    }
    fn preview_mode(&self) -> bool {
        self.shared.cfg.lock().unwrap().settings.desktop_preview
    }
    fn push_cfg(&self) {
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
    }
    /// 把 GPU 管线当前状态推给界面（计算设备行 / 标题栏胶囊 / 关于页）。
    fn push_gpu_status(&self) {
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
    fn push_preview_model(&self) {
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

    fn prewarm_preview(&mut self) {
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

    fn start_update_check(&self) {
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
        std::thread::spawn(move || {
            match update::check(&root, &current, &channel, &repo, url_override.as_deref()) {
                update::Outcome::Update(u) => {
                    let _ = tx.send(Cmd::UpdateAvailable {
                        version: u.version,
                        url: u.url,
                    });
                }
                other => {
                    let _ = tx.send(Cmd::UpdateStatus(other.as_str().to_string()));
                }
            }
        });
    }

    fn push_model(&self) {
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

    fn set_orb(&mut self, st: &str) {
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

    /// 建窗后如果前台被自家窗口抢走：普通启动还原到主窗，自启动/自检还原到建窗前窗口。
    fn restore_startup_focus(&self, prev: isize) {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::System::Threading::GetCurrentProcessId;
        use windows::Win32::UI::WindowsAndMessaging::{
            GetForegroundWindow, GetWindowThreadProcessId, IsWindow, SetForegroundWindow,
        };
        unsafe {
            let cur = GetForegroundWindow();
            let mut pid = 0u32;
            GetWindowThreadProcessId(cur, Some(&mut pid as *mut u32));
            if pid != GetCurrentProcessId() {
                return; // 前台已属于别的应用/用户，别抢
            }
            if !self.bar_test && !self.start_hidden {
                let main = MAIN_HWND.load(AO::SeqCst);
                if main != 0 && cur.0 as isize != main {
                    let _ = SetForegroundWindow(HWND(main as *mut core::ffi::c_void));
                }
                return;
            }
            if prev != 0 && prev != cur.0 as isize {
                let h = HWND(prev as *mut core::ffi::c_void);
                if IsWindow(Some(h)).as_bool() {
                    let _ = SetForegroundWindow(h);
                }
            }
        }
    }

    fn push_mem(&self) {
        let (mb, n) = mem_mb();
        self.eval(&format!(
            "window.__memMB={mb};window.__realMem && __realMem({mb},{n})"
        ));
    }
    fn overlay_mode(&self) -> config::DesktopMode {
        if let Some(m) = self.overlay_test {
            return m;
        }
        self.shared.cfg.lock().unwrap().settings.desktop_mode()
    }

    fn hide_bar(&mut self) {
        if let Some(b) = &mut self.bar {
            b.hide();
        }
    }

    fn hide_stream(&mut self) {
        if let Some(s) = &mut self.stream {
            s.hide();
        }
    }

    /// 所有语音条显示都走这里：预览/无浮层模式下绝不弹 bar。
    fn show_bar(&mut self, st: &str, msg: &str) {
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

    fn show_preview_arm(&mut self, msg: &str) {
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

    fn show_preview_finalizing(&mut self, msg: &str) {
        if let Some(s) = &mut self.stream {
            s.finalizing(msg);
        }
    }

    fn show_preview_text(&mut self, text: &str) {
        if self.overlay_mode() != config::DesktopMode::Preview {
            self.hide_stream();
            return;
        }
        self.hide_bar();
        if let Some(s) = &mut self.stream {
            s.show_text(text);
        }
    }

    fn show_preview_error(&mut self, msg: &str) {
        if self.overlay_mode() != config::DesktopMode::Preview {
            return;
        }
        self.hide_bar();
        if let Some(s) = &mut self.stream {
            s.show_error(msg);
        }
    }

    fn finish_preview(&mut self, ok: bool) {
        if self.overlay_mode() != config::DesktopMode::Preview {
            return;
        }
        if let Some(s) = &mut self.stream {
            s.finish(ok);
        }
    }

    fn start_preview_demo(&mut self) {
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

    fn start_preview_delivery(&mut self, seq: u64, delay_ms: u64) {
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
    fn try_finish_preview_ui(&mut self) {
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

    fn queue_pending_paste(&mut self, seq: u64, text: String) {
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

    fn schedule_drain(&self) {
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

    fn try_drain_pending_pastes(&mut self) {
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

    fn hide_disallowed_overlays(&mut self) {
        let mode = self.overlay_mode();
        if mode != config::DesktopMode::Bar {
            self.hide_bar();
        }
        if mode != config::DesktopMode::Preview {
            self.hide_stream();
        }
    }

    fn sync_eco(&self) {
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

    fn show_window(&self) {
        if let Some(w) = &self.window {
            w.set_visible(true);
            w.set_minimized(false);
            if let Some(wv) = &self.webview {
                let _ = wv.set_visible(true);
            }
            self.eval("document.documentElement.classList.remove('win-paused')");
            restyle_window(w);
            w.focus_window();
        }
        self.sync_eco();
    }

    fn hide_window(&self) {
        self.eval("document.documentElement.classList.add('win-paused')");
        if let Some(w) = &self.window {
            w.set_visible(false);
        }
        if let Some(wv) = &self.webview {
            let _ = wv.set_visible(false);
        }
        self.sync_eco();
    }

    /// 托盘左键切换主窗：显示且未最小化 → 收进托盘；隐藏或最小化 → 显示并前置。
    fn toggle_window(&self) -> bool {
        let visible = self
            .window
            .as_ref()
            .and_then(|w| w.is_visible())
            .unwrap_or(false);
        let minimized = self
            .window
            .as_ref()
            .and_then(|w| w.is_minimized())
            .unwrap_or(false);
        if window_toggle_should_hide(visible, minimized) {
            self.hide_window();
        } else {
            self.show_window();
        }
        self.window
            .as_ref()
            .and_then(|w| w.is_visible())
            .unwrap_or(false)
    }

    fn pack_result(&self, value: serde_json::Value) {
        let js = serde_json::to_string(&value).unwrap();
        self.eval(&format!("window.__packResult&&window.__packResult({js});"));
    }

    fn pack_import(&mut self, text: &str, force: bool) -> serde_json::Value {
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

    fn pack_set_enabled(&mut self, id: &str, enabled: bool) -> serde_json::Value {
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

    fn pack_delete(&mut self, id: &str) -> serde_json::Value {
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

    fn pack_entries(&self, id: &str) {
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
    fn text_try(&mut self, text: &str) {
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
    fn dispatch(&mut self, cmd: Cmd) -> AppFlow {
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
            Cmd::ReregisterHotkey => {
                let (hotkey, mode, sayall) = {
                    let g = self.shared.cfg.lock().unwrap();
                    (
                        g.settings.hotkey.clone(),
                        g.settings.mode.clone(),
                        g.settings.sayall_mode,
                    )
                };
                apply_hotkey_mode(&hotkey, &mode, sayall);
                let hk = config::hotkey_string(&hotkey);
                let _ = append_log(
                    &self.shared.root,
                    &format!("[{}] 热键注册 {hk} mode={mode} sayall={sayall}", now_cn().0),
                );
            }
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
            Cmd::OrbClick(stop) => {
                // 球的点击带“点击瞬间球处于什么状态”：停止点击延迟到识别结束/空闲时才到，
                // 也只能 Stop，不会反过来又开一段。
                use std::sync::atomic::Ordering;
                if self.shared.rec_busy.load(Ordering::SeqCst) && !self.preview_mode() {
                    self.eval("__realToast('正在识别，请稍等')");
                    return AppFlow::Continue;
                }
                if stop {
                    let _ = self.dispatch(Cmd::StopRec);
                } else {
                    let _ = self.dispatch(Cmd::StartRec);
                }
            }
            Cmd::OrbMenu => orb_menu(&self.tx),
            Cmd::OrbIdle(seq) => {
                if ORB_SEQ.load(AO::SeqCst) == seq
                    && !self.shared.rec_active.load(AO::SeqCst)
                    && !self.shared.rec_busy.load(AO::SeqCst)
                {
                    if let Some(o) = &mut self.orb {
                        o.state("idle");
                    }
                }
            }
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
            Cmd::OrbDragStart => {
                self.orb_drag_base = self.orb.as_ref().map(|o| o.pos());
            }
            Cmd::OrbMove(dx, dy) => {
                if let (Some(o), Some((bx, by))) = (&self.orb, self.orb_drag_base) {
                    o.move_to(bx, by, dx, dy);
                }
            }
            Cmd::OrbMoveEnd => {
                self.orb_drag_base = None;
            }
            Cmd::OrbHide => {
                if let Some(o) = &self.orb {
                    o.set_visible(false);
                }
                let mut g = self.shared.cfg.lock().unwrap();
                g.settings.orb = false;
                if let Err(e) = g.save(&self.shared.root) {
                    log_cfg_error(&self.shared.root, "保存悬浮球状态", &e);
                }
                drop(g);
                self.eval("try{S.settings.orb=false;var o=document.getElementById('sw-orb');if(o)o.checked=false;}catch(e){}__realToast('悬浮状态球已隐藏，可在设置里重新打开')");
            }

            Cmd::WinDragStart => drag_begin(),
            Cmd::WinMove(x, y) => drag_move(x, y),
            Cmd::WinDragEnd => {
                *DRAG.lock().unwrap() = None;
            }
            Cmd::WinMin => {
                if let Some(w) = &self.window {
                    w.set_minimized(true);
                }
            }
            Cmd::WinMax => {
                if let Some(w) = &self.window {
                    let maxed = !w.is_maximized();
                    w.set_maximized(maxed);
                    restyle_window(w);
                    self.eval(&format!(
                        "try{{window.__setWinMaxed&&__setWinMaxed({})}}catch(e){{}}",
                        maxed
                    ));
                }
            }
            Cmd::WinClose => {
                self.hide_window();
            }
            Cmd::Mem => self.push_mem(),
            Cmd::ListDevices => {
                let devs = audio::list_input_devices();
                self.eval(&format!(
                    "window.__realDevices && __realDevices({})",
                    serde_json::to_string(&devs).unwrap()
                ));
            }
            Cmd::ShowWindow => self.show_window(),
            Cmd::HideWindow => {
                self.hide_window();
            }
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
            Cmd::PreviewEngine { ok, msg } => {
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
            Cmd::PreviewPartial {
                seq,
                text,
                tokens,
                ts,
            } => {
                if seq != self.preview_seq {
                    return AppFlow::Continue;
                }
                let (hw, auto_punc, fuzzy) = {
                    let c = self.shared.cfg.lock().unwrap();
                    (
                        self.session_hotwords.clone(),
                        c.settings.auto_punc,
                        c.settings.fuzzy,
                    )
                };
                let (text, changes) = textnorm::format_preview_live_with_changes(
                    &text, &tokens, &ts, &hw, auto_punc, fuzzy,
                );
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
            Cmd::PreviewFinished { seq, text } => {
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
            Cmd::PreviewError { seq, msg } => {
                if seq == self.preview_seq {
                    let _ = append_log(
                        &self.shared.root,
                        &format!("[{}] [preview] error seq={} {}", now_cn().0, seq, msg),
                    );
                    self.show_preview_error(&msg);
                }
            }
            Cmd::PreviewFinal {
                seq,
                text,
                hot,
                weak,
            } => {
                if seq != self.preview_seq {
                    self.queue_pending_paste(seq, text);
                    self.try_drain_pending_pastes();
                    return AppFlow::Continue;
                }
                self.preview_final_text = text.clone();
                if let Some(s) = &mut self.stream {
                    s.show_final(&text, &hot, &weak);
                } else {
                    self.show_preview_error("预览窗不可用");
                    return AppFlow::Continue;
                }
                // 流式终稿已在手，直接进发送/粘贴，不再等 450ms 动画。
                let tx = self.tx.clone();
                let _ = tx.send(Cmd::PreviewStartSend(seq));
            }
            Cmd::PreviewStartSend(seq) => {
                if seq != self.preview_seq {
                    let text = self.preview_final_text.clone();
                    self.queue_pending_paste(seq, text);
                    self.preview_final_text.clear();
                    self.try_drain_pending_pastes();
                    return AppFlow::Continue;
                }
                if self.preview_send_started {
                    return AppFlow::Continue;
                }
                if self.preview_final_text.is_empty() {
                    self.show_preview_error("预览定稿为空");
                    return AppFlow::Continue;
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
            Cmd::PreviewDelivered { seq, ok, msg, ms } => {
                if seq != self.preview_seq {
                    return AppFlow::Continue;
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
            Cmd::DrainPending => {
                self.try_drain_pending_pastes();
            }
            Cmd::PreviewSendDone { anim } => {
                let _ = append_log(
                    &self.shared.root,
                    &format!("[{}] [preview] anim done {}", now_cn().0, anim),
                );
                self.preview_anim_done = true;
                self.try_finish_preview_ui();
            }
            Cmd::PreviewReady => {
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
            Cmd::PreviewHide(seq) => {
                if let Some(s) = &mut self.stream {
                    s.hide_if_seq(seq);
                }
            }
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
            Cmd::UpdateAvailable { version, url } => {
                let _ = append_log(
                    &self.shared.root,
                    &format!("[{}] [update] available {}", now_cn().0, version),
                );
                self.eval(&format!(
                    "window.__updateAvailable&&window.__updateAvailable({})",
                    serde_json::json!({"version": version, "url": url})
                ));
            }
            Cmd::UpdateStatus(status) => {
                let _ = append_log(
                    &self.shared.root,
                    &format!("[{}] [update] {}", now_cn().0, status),
                );
                self.eval(&format!(
                    "window.__updateStatus&&window.__updateStatus({})",
                    serde_json::to_string(&status).unwrap()
                ));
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

impl ApplicationHandler<Cmd> for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_some() || self.bar.is_some() {
            return;
        }
        // 模型预启动：先起引擎加载线程，与建窗并行，避免开机后十几秒才就绪。
        self.prewarm_preview();
        if self.shared.cfg.lock().unwrap().settings.preload_models {
            let _ = append_log(
                &self.shared.root,
                &format!(
                    "[{}] [preload] 启动预加载：预览引擎与离线模型并行加载",
                    now_cn().0
                ),
            );
        }
        // 记录建窗前的真实前台：winit 建第一个窗口时可能把它设成前台，
        // 即使 with_active(false) + WS_EX_NOACTIVATE。悬浮条/流式窗绝不能抢焦点。
        let prev_fg =
            unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow().0 as isize };
        // --bar-test 只建语音条，不弹主窗，避免测试时抢占桌面
        if !self.bar_test {
            self.build_main(el);
        }
        self.build_bar(el);
        self.build_orb(el);
        self.build_stream(el);
        self.restore_startup_focus(prev_fg);
        if let Some(pg) = self.start_page.clone() {
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(1200));
                let _ = tx.send(Cmd::Eval(format!("try{{var n=document.querySelector('.navitem[data-page=\"{pg}\"]');if(n)n.click();}}catch(e){{}}")));
            });
        }
        self.push_cfg();
        self.push_model();
        self.push_preview_model();
        self.push_mem();
        if !self.bar_test && self.overlay_test.is_none() && !self.preview_demo {
            self.start_update_check();
        }
        if self.preview_demo {
            self.start_preview_demo();
        }
    }

    fn user_event(&mut self, el: &ActiveEventLoop, cmd: Cmd) {
        if self.dispatch(cmd) == AppFlow::Exit {
            el.exit();
        }
    }

    fn window_event(&mut self, _el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        // 事件必须按窗口路由：主窗、语音条、悬浮球是三个独立 winit 窗口。
        // 之前只挡了语音条，悬浮球建窗时的 Resized(72×72) 落到主窗处理器，
        // 把主 WebView set_bounds 成球大小 → 整个界面只剩左上角一条（BUG-035）。
        let is_main = self.window.as_ref().map(|w| w.id()) == Some(_id);
        if !is_main {
            if Some(_id) == self.bar_id && matches!(&event, WindowEvent::CloseRequested) {
                if let Some(b) = &mut self.bar {
                    b.hide();
                }
            }
            return;
        }
        match event {
            WindowEvent::CloseRequested => {
                self.hide_window();
            }
            WindowEvent::Resized(size) => {
                // 最小化时 Windows 会报 0×0，别把 WebView 缩没
                if size.width == 0 || size.height == 0 {
                    return;
                }
                if let (Some(w), Some(wv)) = (&self.window, &self.webview) {
                    let s = size.to_logical::<u32>(w.scale_factor());
                    let _ = wv.set_bounds(wry::Rect {
                        position: wry::dpi::LogicalPosition::new(0, 0).into(),
                        size: wry::dpi::LogicalSize::new(s.width, s.height).into(),
                    });
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        // 松开确认到期：热键已抬起且窗口内没有新按下 → 正式停录进入文字处理。
        if let Some(t) = self.release_stop_at {
            // 窗口期里边听边记：只要这 1 秒窗口里听到过说话声，到期就不算真松手。
            let level = self
                .shared
                .rec
                .lock()
                .unwrap()
                .as_ref()
                .map(|r| r.level())
                .unwrap_or(0.0);
            if release_window_still_speaking(level) {
                self.release_voice_seen = true;
            }
            if std::time::Instant::now() >= t {
                let active = self
                    .shared
                    .rec_active
                    .load(std::sync::atomic::Ordering::SeqCst);
                match release_confirm_outcome(active, self.release_voice_seen) {
                    // 到点前还听得到说话声：多半是钩子收到一次假 UP（手其实还按着）。
                    // 假 UP 已经把 HK_DOWN 清成 false；这里恢复它，等真正的 UP 再来。
                    ReleaseConfirmOutcome::RearmFakeUp => {
                        HK_DOWN.store(true, std::sync::atomic::Ordering::SeqCst);
                        self.release_voice_seen = false;
                        let grace_ms = release_confirm_ms(
                            SAYALL_MODE.load(std::sync::atomic::Ordering::SeqCst),
                        );
                        self.release_stop_at = Some(
                            std::time::Instant::now() + std::time::Duration::from_millis(grace_ms),
                        );
                        let _ = append_log(
                            &self.shared.root,
                            &format!(
                                "[{}] [hotkey] 松开确认到期但窗口内听到说话声 → 判假 UP，继续录音（再等 {}ms）",
                                now_cn().0,
                                grace_ms
                            ),
                        );
                    }
                    ReleaseConfirmOutcome::Stop => {
                        self.release_stop_at = None;
                        self.release_voice_seen = false;
                        let grace_ms = release_confirm_ms(
                            SAYALL_MODE.load(std::sync::atomic::Ordering::SeqCst),
                        );
                        let _ = append_log(
                            &self.shared.root,
                            &format!(
                                "[{}] [hotkey] 松开确认到期（{}ms）→ StopRec",
                                now_cn().0,
                                grace_ms
                            ),
                        );
                        self.user_event(el, Cmd::StopRec);
                    }
                    ReleaseConfirmOutcome::Clear => {
                        self.release_stop_at = None;
                        self.release_voice_seen = false;
                    }
                }
            }
        }
        let rec_live = self
            .shared
            .rec_active
            .load(std::sync::atomic::Ordering::SeqCst);
        // 钩子可能丢抬起事件（焦点/系统摘钩/瞬时卡顿）。物理键状态仅作兜底：
        // 每次录音重新评估能不能读到按下状态，不再因为一次读不到就永久关闭补偿。
        {
            use std::sync::atomic::Ordering;
            let due = HK_OTHER_CANCEL_MS.load(Ordering::SeqCst);
            if due != 0 && hk_now_ms() >= due {
                HK_OTHER_CANCEL_MS.store(0, Ordering::SeqCst);
                if HK_OTHER_KEY.load(Ordering::SeqCst) {
                    if let Some(tx) = HK_TX.get() {
                        let _ = tx.send(Cmd::CancelRec {
                            rec_id: HK_OTHER_REC_ID.load(Ordering::SeqCst),
                        });
                    }
                }
            }
            if rec_live {
                let ticks = REC_TICKS.fetch_add(1, Ordering::SeqCst) + 1;
                let from_hotkey = REC_FROM_HOTKEY.load(Ordering::SeqCst);
                let vk = HK_VK.load(Ordering::Relaxed) as u16;
                let physically_down =
                    hotkey_physically_down(vk, HK_MODIFIER_ONLY.load(Ordering::Relaxed));
                if from_hotkey && HK_HOLD.load(Ordering::Relaxed) && self.release_stop_at.is_none()
                {
                    if physically_down {
                        self.rec_phys_seen = true;
                    }
                    if ticks >= 25 {
                        if self.rec_phys_seen {
                            if physically_down {
                                HK_RELEASE_TICKS.store(0, Ordering::SeqCst);
                            } else {
                                let n = HK_RELEASE_TICKS.fetch_add(1, Ordering::SeqCst) + 1;
                                if n >= 15 {
                                    HK_RELEASE_TICKS.store(0, Ordering::SeqCst);
                                    REC_FROM_HOTKEY.store(false, Ordering::SeqCst);
                                    HK_DOWN.store(false, Ordering::SeqCst);
                                    let _ = append_log(
                                        &self.shared.root,
                                        &format!(
                                            "[{}] [hotkey] 抬起事件丢失（物理键已松开约 {}ms），补发 StopRec",
                                            now_cn().0,
                                            15 * 33
                                        ),
                                    );
                                    self.user_event(el, Cmd::StopRec);
                                }
                            }
                        } else if !self.rec_watch_off_logged {
                            self.rec_watch_off_logged = true;
                            let _ = append_log(
                                &self.shared.root,
                                &format!(
                                    "[{}] [hotkey] 松开补偿本次不可用：GetAsyncKeyState 读不到按下状态（{}），仍靠钩子 UP 与再次按下停止",
                                    now_cn().0,
                                    hotkey_phys_diag(vk)
                                ),
                            );
                        }
                    }
                }
            } else {
                REC_TICKS.store(0, Ordering::SeqCst);
                HK_RELEASE_TICKS.store(0, Ordering::SeqCst);
                self.rec_phys_seen = false;
                self.rec_watch_off_logged = false;
            }
        }
        let tick_ms = if rec_live { 33 } else { 50 };
        el.set_control_flow(ControlFlow::WaitUntil(
            std::time::Instant::now() + std::time::Duration::from_millis(tick_ms),
        ));
        // 托盘菜单
        while let Ok(ev) = tray_icon::menu::MenuEvent::receiver().try_recv() {
            let id = ev.id().0.clone();
            let recording = if id == "rec" {
                self.shared
                    .rec
                    .lock()
                    .unwrap()
                    .as_ref()
                    .map(|r| r.is_recording())
                    .unwrap_or(false)
            } else {
                false
            };
            let Some(c) = tray_menu_cmd(&id, recording) else {
                continue;
            };
            if id == "hist" {
                self.show_window();
            }
            self.user_event(el, c);
        }
        // 托盘左键：单击切换主窗显示/隐藏；快速双击合并为一次切换；右键由 tray-icon 弹菜单。
        while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
            let now = std::time::Instant::now();
            match ev {
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } => {
                    if self.tray_dbl_until.map(|t| now < t).unwrap_or(false) {
                        continue;
                    }
                    self.tray_toggle_at = Some(now + std::time::Duration::from_millis(260));
                }
                TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                } => {
                    self.tray_toggle_at = None;
                    if self.tray_dbl_until.map(|t| now < t).unwrap_or(false) {
                        continue;
                    }
                    self.tray_dbl_until = Some(now + std::time::Duration::from_millis(450));
                    let before = self
                        .window
                        .as_ref()
                        .and_then(|w| w.is_visible())
                        .unwrap_or(false);
                    let after = self.toggle_window();
                    let _ = append_log(
                        &self.shared.root,
                        &format!(
                            "[{}] [tray] 双击 → {}（visible {} → {}）",
                            now_cn().0,
                            if after {
                                "显示主窗"
                            } else {
                                "隐藏主窗"
                            },
                            before,
                            after
                        ),
                    );
                }
                _ => {}
            }
        }
        if let Some(t) = self.tray_toggle_at {
            if std::time::Instant::now() >= t {
                self.tray_toggle_at = None;
                let before = self
                    .window
                    .as_ref()
                    .and_then(|w| w.is_visible())
                    .unwrap_or(false);
                let after = self.toggle_window();
                let _ = append_log(
                    &self.shared.root,
                    &format!(
                        "[{}] [tray] 单击 → {}（visible {} → {}）",
                        now_cn().0,
                        if after {
                            "显示主窗"
                        } else {
                            "隐藏主窗"
                        },
                        before,
                        after
                    ),
                );
            }
        }
        // 电平推送（仅录音中）：主界面 + 桌面语音条都吃这一份真实电平
        let (rec_on, lv) = {
            let g = self.shared.rec.lock().unwrap();
            match g.as_ref() {
                Some(r) => (r.is_recording(), r.level()),
                None => (false, 0.0),
            }
        };
        if !rec_on {
            self.level_next = None;
        }
        let level_due = self
            .level_next
            .map(|t| std::time::Instant::now() >= t)
            .unwrap_or(true);
        if rec_on && level_due {
            // 最多 30Hz 推送：事件循环可能因为 WebView 消息高速唤醒，
            // 按 tick 无节制 eval 会反过来制造消息风暴，拖慢波形与热键。
            self.level_next =
                Some(std::time::Instant::now() + std::time::Duration::from_millis(33));
            // 只给真正可见的 WebView 发 level；隐藏的 orb/主窗 evaluate_script
            // 会在录音时拖住主线程，导致热键松开/波形更新延迟。
            let bar_on = self.bar.as_ref().map(|b| b.visible()).unwrap_or(false);
            let main_on = self
                .window
                .as_ref()
                .and_then(|w| w.is_visible())
                .unwrap_or(false);
            // 语音条可见时不再同时驱动主窗点阵，少一次 evaluate_script 阻塞
            if main_on && !bar_on {
                self.eval(&format!("window.__realLevel && __realLevel({lv:.3})"));
            }
            if let Some(b) = &self.bar {
                if bar_on {
                    b.level(lv);
                }
            }
            if self.overlay_mode() == config::DesktopMode::Preview {
                if let Some(s) = &self.stream {
                    if s.visible() {
                        s.level(lv);
                    }
                }
            }
            if let Some(o) = &mut self.orb {
                if o.visible() {
                    o.level(lv);
                }
            }
        }
        // GPU 管线状态变化：推界面 + 写 [gpu] 日志（UI 线程每 tick 轮询版本号）
        {
            let v = self.shared.gpu.version();
            if v != self.gpu_seen {
                self.gpu_seen = v;
                self.push_gpu_status();
                let st = self.shared.gpu.status();
                let (compute, engine) = {
                    let g = self.shared.cfg.lock().unwrap();
                    (g.settings.compute.clone(), g.settings.engine.clone())
                };
                let _ = append_log(
                    &self.shared.root,
                    &format!(
                        "[{}] [gpu] state={} compute={} engine={} adapter={} reason={}",
                        now_cn().0,
                        st.state.as_str(),
                        compute,
                        engine,
                        st.adapter,
                        st.reason
                    ),
                );
            }
        }
        // 内存每 2 秒刷新一次（含 WebView2 子进程）
        if self.window.is_some()
            && self
                .mem_next
                .map(|t| std::time::Instant::now() >= t)
                .unwrap_or(true)
        {
            self.mem_next = Some(std::time::Instant::now() + std::time::Duration::from_secs(2));
            self.push_mem();
        }
        // 点阵球动画
        if let Some(o) = &mut self.orb {
            o.tick();
        }
        // 语音条到时自动收起
        if let Some(b) = &mut self.bar {
            b.tick();
        }
        // --bar-flow-test：按真实节奏推进 rec → busy → ok → err → hide
        if self.bar_flow_test {
            if let Some(t) = self.bar_flow_at {
                if std::time::Instant::now() >= t {
                    let (st, msg, next_ms): (&str, String, u64) = match self.bar_flow_step {
                        0 => ("rec", "语音条流程自检".to_string(), 1600),
                        1 => ("busy", String::new(), 2000),
                        2 => ("ok", String::new(), 1500),
                        3 => ("err", "没听清 · 再说一遍".to_string(), 3200),
                        _ => ("hide", String::new(), 0),
                    };
                    self.bar_flow_step = self.bar_flow_step.saturating_add(1);
                    if st == "hide" {
                        self.hide_bar();
                        self.hide_stream();
                    } else {
                        self.show_bar(st, &msg);
                    }
                    self.bar_flow_at = if next_ms > 0 {
                        Some(std::time::Instant::now() + std::time::Duration::from_millis(next_ms))
                    } else {
                        None
                    };
                }
            }
        }
        // --bar-test：到时退出（仅自检用）
        if let Some(t) = self.bar_test_until {
            if std::time::Instant::now() >= t {
                el.exit();
            }
        }
    }
}

impl App {
    fn build_main(&mut self, el: &ActiveEventLoop) {
        let attrs = Window::default_attributes()
            .with_title(brand::TITLE_MAIN)
            .with_inner_size(winit::dpi::LogicalSize::new(1180.0, 820.0))
            .with_transparent(true)
            .with_decorations(false)
            // 先隐藏建窗：剥完样式位再首次显示，DWM 才不会缓存系统标题栏残影
            .with_visible(false);
        let window = el.create_window(attrs).unwrap();
        {
            use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(h) = window.window_handle() {
                if let RawWindowHandle::Win32(w) = h.as_raw() {
                    let hwnd = w.hwnd.get();
                    MAIN_HWND.store(hwnd, AO::SeqCst);
                    let h = windows::Win32::Foundation::HWND(hwnd as *mut core::ffi::c_void);
                    strip_dwm_frame(h);
                    strip_window_styles(h);
                    install_frameless_guard(h, false);
                    set_window_icon(h);
                }
            }
        }
        let program_root = self.shared.program_root.clone();
        let html = std::fs::read_to_string(program_root.join("ui").join("index.html"))
            .unwrap_or_else(|_| "<html><body>UI missing</body></html>".to_string());
        let tx = self.tx.clone();
        // 显式铺满：wry 的 build_as_child 不会自动跟随父窗尺寸（只有非 child 才装父窗子类），
        // 不写 bounds 会停在默认 200×200。Resized 事件负责后续同步。
        let isz = window.inner_size().to_logical::<f64>(window.scale_factor());
        let webview = WebViewBuilder::new()
            .with_transparent(true)
            .with_bounds(wry::Rect {
                position: wry::dpi::LogicalPosition::new(0.0, 0.0).into(),
                size: wry::dpi::LogicalSize::new(isz.width, isz.height).into(),
            })
            .with_html(html)
            .with_ipc_handler(move |req: Request<String>| {
                let body = req.body().clone();
                let v: serde_json::Value = match serde_json::from_str(&body) {
                    Ok(v) => v,
                    Err(_) => return,
                };
                let cmd = v.get("cmd").and_then(|c| c.as_str()).unwrap_or("");
                let g = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
                let c = match cmd {
                    "startRec" => Cmd::StartRec,
                    "stopRec" => Cmd::StopRec,
                    "getConfig" => Cmd::GetConfig,
                    "saveConfig" => Cmd::SaveConfig(body),
                    "packImport" => {
                        let text = v
                            .get("text")
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string();
                        let force = v.get("force").and_then(|x| x.as_bool()).unwrap_or(false);
                        Cmd::PackImport { text, force }
                    }
                    "packSetEnabled" => Cmd::PackSetEnabled {
                        id: v
                            .get("id")
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string(),
                        enabled: v.get("enabled").and_then(|x| x.as_bool()).unwrap_or(false),
                    },
                    "packDelete" => Cmd::PackDelete {
                        id: v
                            .get("id")
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string(),
                    },
                    "packEntries" => Cmd::PackEntries {
                        id: v
                            .get("id")
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string(),
                    },
                    "textTry" => Cmd::TextTry { text: g("text") },
                    "log" => Cmd::Log(g("msg")),
                    "reset" => Cmd::Reset,
                    "listDevices" => Cmd::ListDevices,
                    "mem" => Cmd::Mem,
                    "micTest" => Cmd::MicTest,
                    "micProbe" => Cmd::MicProbe(g("dev")),
                    "browseDir" => Cmd::BrowseDir,
                    "pickModelDir" => Cmd::PickModelDir,
                    "validateModelDir" => Cmd::ValidateModelDir(g("path")),
                    "showWindow" => Cmd::ShowWindow,
                    "hideWindow" => Cmd::HideWindow,
                    "output" => Cmd::Output(g("text")),
                    "copy" => Cmd::Copy(g("text")),
                    "openUrl" => Cmd::OpenUrl(g("url")),
                    "exportHistory" => Cmd::ExportHistory,
                    "download" => Cmd::Download(
                        g("engine"),
                        v.get("source").and_then(|x| x.as_u64()).map(|x| x as usize),
                        v.get("restart").and_then(|x| x.as_bool()).unwrap_or(false),
                    ),
                    "cancelDownload" => Cmd::CancelDownload,
                    "getPreviewModel" => Cmd::GetPreviewModel,
                    "gpuRetry" => Cmd::GpuRetry,
                    "previewDownload" => Cmd::PreviewDownload(
                        v.get("source").and_then(|x| x.as_u64()).map(|x| x as usize),
                        v.get("restart").and_then(|x| x.as_bool()).unwrap_or(false),
                    ),
                    "getModel" => Cmd::GetModel,
                    "getAutostart" => Cmd::GetAutostart,
                    "setAutostart" => Cmd::SetAutostart(
                        v.get("enabled").and_then(|x| x.as_bool()).unwrap_or(false),
                    ),
                    "winDragStart" => Cmd::WinDragStart,
                    "winMove" => Cmd::WinMove(
                        v.get("x").and_then(|x| x.as_i64()).unwrap_or(0) as i32,
                        v.get("y").and_then(|y| y.as_i64()).unwrap_or(0) as i32,
                    ),
                    "winDragEnd" => Cmd::WinDragEnd,
                    "winMin" => Cmd::WinMin,
                    "winMax" => Cmd::WinMax,
                    "winClose" => Cmd::WinClose,
                    _ => return,
                };
                let _ = tx.send(c);
            })
            .build_as_child(&window)
            .unwrap();
        self.window = Some(window);
        self.webview = Some(webview);
        if self.start_hidden {
            if let Some(wv) = &self.webview {
                let _ = wv.set_visible(false);
            }
        }
        // 首次显示后立刻做一次 raw hide/show：winit 的 show 仍会合成一条
        // 系统标题栏长条（实测），这一下把 DWM 的首帧丢掉。窗口只闪一帧。
        if let Some(w) = &self.window {
            restyle_window(w);
            if !self.start_hidden {
                w.set_visible(true);
                restyle_window(w);
                use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
                if let Ok(h) = w.window_handle() {
                    if let RawWindowHandle::Win32(raw) = h.as_raw() {
                        use windows::Win32::UI::WindowsAndMessaging::{
                            ShowWindow, SW_HIDE, SW_SHOWNOACTIVATE,
                        };
                        let hwnd = windows::Win32::Foundation::HWND(
                            raw.hwnd.get() as *mut core::ffi::c_void
                        );
                        unsafe {
                            let _ = ShowWindow(hwnd, SW_HIDE);
                            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                        }
                        restyle_window(w);
                    }
                }
            }
        }
        if self.type_test {
            // 打字自检只落在自家「识别历史」的搜索框里，绝不往任意前台窗口打字
            self.eval("try{var n=document.querySelector('.navitem[data-page=\"p-hist\"]');if(n)n.click();setTimeout(function(){var s=document.getElementById('hsearch');if(s){s.focus();s.value='';}},350);}catch(e){}");
            let sh = self.shared.clone();
            std::thread::spawn(move || {
                use windows::Win32::UI::WindowsAndMessaging::{
                    GetForegroundWindow, SetForegroundWindow,
                };
                let want = MAIN_HWND.load(AO::SeqCst);
                let mut focused = false;
                for _ in 0..40 {
                    std::thread::sleep(std::time::Duration::from_millis(200));
                    if want != 0 && unsafe { GetForegroundWindow().0 as isize } == want {
                        focused = true;
                        break;
                    }
                    if want != 0 {
                        unsafe {
                            let _ = SetForegroundWindow(windows::Win32::Foundation::HWND(
                                want as *mut core::ffi::c_void,
                            ));
                        }
                    }
                }
                if !focused {
                    let _ = append_log(
                        &sh.root,
                        &format!("[{}] 打字自检跳过：窗口不在前台", now_cn().0),
                    );
                    let _ = sh
                        .tx_typing
                        .send("window.__typing && __typing(0,0)".to_string());
                    return;
                }
                let text =
                    "这是模拟打字的真实效果，逗号会停一下。句号停得更久！可以看得出是逐字进去的。";
                let _ = sh.tx_typing.send(format!(
                    "window.__streamStart&&window.__streamStart({})",
                    serde_json::to_string(text).unwrap_or_else(|_| "\"\"".into())
                ));
                let _ = sh.tx_cmd.send(Cmd::StreamStart(text.to_string()));
                let _ = sh
                    .tx_typing
                    .send("window.__typing && __typing(0,1)".to_string());
                let stream_tx = sh.tx_cmd.clone();
                let profile = output::SpeedProfile {
                    per_char_ms: 30,
                    sentence_pause_ms: 240,
                    clause_pause_ms: 90,
                };
                let ok = output::type_text_animated(text, &profile, |d, t| {
                    let js = format!(
                        "window.__typing&&window.__typing({d},{t});window.__streamProgress&&window.__streamProgress({d},{t})"
                    );
                    let _ = sh.tx_typing.send(js);
                    let _ = stream_tx.send(Cmd::StreamProgress { done: d, total: t });
                });
                let ok = ok.is_ok();
                let _ = sh.tx_typing.send(format!(
                    "window.__streamEnd&&window.__streamEnd({});window.__typing&&window.__typing(0,0)",
                    if ok { "true" } else { "false" }
                ));
                let _ = sh.tx_cmd.send(Cmd::StreamEnd { ok });
                let _ = append_log(
                    &sh.root,
                    &format!(
                        "[{}] 打字自检 {} 字，结果 {}",
                        now_cn().0,
                        text.chars().count(),
                        ok
                    ),
                );
            });
        }
    }

    fn build_stream(&mut self, el: &ActiveEventLoop) {
        match stream::StreamOverlay::new(el, self.tx.clone(), &self.shared.program_root) {
            Ok(s) => self.stream = Some(s),
            Err(e) => {
                let _ = append_log(
                    &self.shared.root,
                    &format!("[{}] 流式浮层创建失败: {e}", now_cn().0),
                );
            }
        }
    }

    fn build_orb(&mut self, _el: &ActiveEventLoop) {
        match orb::Orb::new(_el, self.tx.clone()) {
            Ok(o) => {
                // 窗口先隐藏建好，这里按配置决定是否首次显示
                let orb_on = self.shared.cfg.lock().unwrap().settings.orb;
                o.set_visible(orb_on);
                self.orb = Some(o);
            }
            Err(e) => {
                let _ = append_log(
                    &self.shared.root,
                    &format!("[{}] 点阵球创建失败: {e}", now_cn().0),
                );
            }
        }
    }

    fn build_bar(&mut self, el: &ActiveEventLoop) {
        // 桌面悬浮语音条：独立置顶窗口，录音时出现在任务栏上方居中
        match bar::Bar::new(el, self.tx.clone()) {
            Ok(b) => {
                self.bar_id = Some(b.window_id());
                self.bar = Some(b);
            }
            Err(e) => {
                let _ = append_log(
                    &self.shared.root,
                    &format!("[{}] 悬浮语音条创建失败: {e}", now_cn().0),
                );
            }
        }
        if let Some(wav) = self.bar_wav_test.clone() {
            // 真实链路自检：WAV → ASR → 实际投递 → 勾，不弹主窗、不取声
            let delay: u64 = std::env::var("MINIVOCO_BAR_TEST_DELAY_MS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(1500);
            let secs: u64 = std::env::var("MINIVOCO_BAR_TEST_SECS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(30);
            let sh = self.shared.clone();
            let tx = self.tx.clone();
            let root = self.shared.root.clone();
            let wav_display = wav.display().to_string();
            let _ = append_log(
                &self.shared.root,
                &format!(
                    "[{}] 语音条 WAV 自检 {} delay={delay}ms {secs}s",
                    now_cn().0,
                    wav_display
                ),
            );
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(delay));
                let _ = tx.send(Cmd::Bar {
                    st: "busy".into(),
                    msg: String::new(),
                });
                std::thread::sleep(std::time::Duration::from_millis(250));
                let hotwords = sh.effective_hotwords();
                let res = read_wav_mono(&wav).and_then(|(samples, rate)| {
                    process_utterance(
                        &sh,
                        &samples,
                        rate,
                        0,
                        "",
                        &hotwords,
                        None,
                        None,
                        &std::sync::atomic::AtomicBool::new(false),
                        false,
                    )
                });
                match res {
                    Ok((_, n, ms)) => {
                        let _ = append_log(
                            &root,
                            &format!("[{}] [bar-wav-test] 完成 输出{n}字 识别{ms}ms", now_cn().0),
                        );
                    }
                    Err(e) => {
                        let msg = e.to_string();
                        let _ = append_log(
                            &root,
                            &format!("[{}] [bar-wav-test] 失败 {msg}", now_cn().0),
                        );
                        let _ = tx.send(Cmd::Bar {
                            st: "err".into(),
                            msg,
                        });
                    }
                }
            });
            self.bar_test_until = Some(
                std::time::Instant::now()
                    + std::time::Duration::from_millis(delay)
                    + std::time::Duration::from_secs(secs),
            );
        } else if self.bar_flow_test {
            // 状态流转自检：rec → busy → ok → err → hide，不取声、不弹主窗
            let delay: u64 = std::env::var("MINIVOCO_BAR_TEST_DELAY_MS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(1500);
            let secs: u64 = std::env::var("MINIVOCO_BAR_TEST_SECS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(10);
            self.bar_flow_step = 0;
            self.bar_flow_at =
                Some(std::time::Instant::now() + std::time::Duration::from_millis(delay));
            self.bar_test_until = Some(
                std::time::Instant::now()
                    + std::time::Duration::from_millis(delay)
                    + std::time::Duration::from_secs(secs),
            );
            let _ = append_log(
                &self.shared.root,
                &format!(
                    "[{}] 语音条流程自检启动 delay={delay}ms {secs}s",
                    now_cn().0
                ),
            );
        } else if self.bar_test {
            let test_state =
                std::env::var("MINIVOCO_BAR_TEST_STATE").unwrap_or_else(|_| "rec".to_string());
            let test_state = match test_state.as_str() {
                "rec" | "busy" | "ok" | "err" => test_state,
                _ => "rec".to_string(),
            };
            let test_msg = std::env::var("MINIVOCO_BAR_TEST_MSG").unwrap_or_else(|_| {
                if test_state == "err" {
                    "没听清 · 再说一遍".to_string()
                } else {
                    "语音条自检".to_string()
                }
            });
            // 只有 rec 自检需要取声；busy/ok/err 只做视觉/点击穿透检查。
            // MINIVOCO_BAR_TEST_MIC=0 可在不碰音频设备的情况下单独验 rec 视觉。
            let want_mic = std::env::var("MINIVOCO_BAR_TEST_MIC")
                .map(|v| v != "0")
                .unwrap_or(true);
            if test_state == "rec" && want_mic {
                let mut g = self.shared.rec.lock().unwrap();
                match audio::Recorder::new("") {
                    Ok(r) => {
                        r.start();
                        *g = Some(r);
                    }
                    Err(e) => {
                        let _ = append_log(
                            &self.shared.root,
                            &format!("[{}] 语音条自检取声失败: {e}", now_cn().0),
                        );
                    }
                }
            }
            let delay: u64 = std::env::var("MINIVOCO_BAR_TEST_DELAY_MS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(1500);
            let secs: u64 = std::env::var("MINIVOCO_BAR_TEST_SECS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(6);
            let tx = self.tx.clone();
            let st = test_state.clone();
            let msg = test_msg.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(delay));
                let _ = tx.send(Cmd::Bar { st, msg });
            });
            let _ = append_log(
                &self.shared.root,
                &format!(
                    "[{}] 语音条自检启动 state={} msg={} delay={delay}ms {secs}s",
                    now_cn().0,
                    test_state,
                    test_msg
                ),
            );
            self.bar_test_until = Some(
                std::time::Instant::now()
                    + std::time::Duration::from_millis(delay)
                    + std::time::Duration::from_secs(secs),
            );
        }
    }
}

/// 显示后再剥一次：winit 在 show 窗口时会把 WS_OVERLAPPEDWINDOW / EX 样式重新套回来（实测），
/// 只做建窗时的一次剥离不够（再次显示/最大化都会复位）。
fn restyle_window(window: &Window) {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    if let Ok(h) = window.window_handle() {
        if let RawWindowHandle::Win32(w) = h.as_raw() {
            let hwnd = windows::Win32::Foundation::HWND(w.hwnd.get() as *mut core::ffi::c_void);
            strip_dwm_frame(hwnd);
            strip_window_styles(hwnd);
        }
    }
}

const FRAMELESS_SUBCLASS_ID: usize = 0x4D56_0001;

/// 在窗口过程层守住"无框"：winit 每次 show/minimize/maximize/DPI 变化都会重新
/// SetWindowLong 套回 WS_OVERLAPPEDWINDOW；事后剥会留下标题栏残影。这里在
/// WM_STYLECHANGING 阶段直接改掉 styleNew，样式根本不会被真正套上（根治 BUG-037）。
unsafe extern "system" fn frameless_subclass_proc(
    hwnd: windows::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
    _uidsubclass: usize,
    dwrefdata: usize,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::Shell::DefSubclassProc;
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GWL_STYLE, STYLESTRUCT, WM_NCACTIVATE, WM_NCPAINT, WM_STYLECHANGING,
        WS_CAPTION, WS_EX_CLIENTEDGE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_WINDOWEDGE,
        WS_MAXIMIZEBOX, WS_SYSMENU, WS_THICKFRAME,
    };
    // 非客户区一律不画：系统标题栏长条就是从 WM_NCPAINT / 主题 NC 绘制来的。
    // 这是无边框窗口的经典做法，和样式位剥离叠加后，任何 show/最小化/还原都不会再出长条。
    const WM_NCUAHDRAWCAPTION: u32 = 0x00AE;
    const WM_NCUAHDRAWFRAME: u32 = 0x00AF;
    if msg == WM_NCPAINT || msg == WM_NCUAHDRAWCAPTION || msg == WM_NCUAHDRAWFRAME {
        return windows::Win32::Foundation::LRESULT(0);
    }
    if msg == WM_NCACTIVATE {
        // 通知系统非客户区"已更新"，不要重画
        return windows::Win32::Foundation::LRESULT(1);
    }
    if msg == WM_STYLECHANGING {
        let ss = unsafe { &mut *(lparam.0 as *mut STYLESTRUCT) };
        let index = wparam.0 as i32;
        if index == GWL_STYLE.0 {
            // 保留 WS_MINIMIZEBOX：任务栏按钮单击最小化/恢复正常工作依赖它；
            // 它只影响系统菜单能力，不会画标题栏（CAPTION/THICKFRAME/NC 绘制仍剥掉）。
            ss.styleNew &= !(WS_CAPTION.0 | WS_THICKFRAME.0 | WS_SYSMENU.0 | WS_MAXIMIZEBOX.0);
        } else if index == GWL_EXSTYLE.0 {
            ss.styleNew &= !(WS_EX_WINDOWEDGE.0 | WS_EX_CLIENTEDGE.0);
            if dwrefdata == 1 {
                ss.styleNew |= WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0;
            }
        }
    }
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

pub(crate) fn install_frameless_guard(hwnd: windows::Win32::Foundation::HWND, is_orb: bool) {
    use windows::Win32::UI::Shell::SetWindowSubclass;
    unsafe {
        let _ = SetWindowSubclass(
            hwnd,
            Some(frameless_subclass_proc),
            FRAMELESS_SUBCLASS_ID,
            if is_orb { 1 } else { 0 },
        );
    }
}

/// 彻底去掉 WS_CAPTION / WS_THICKFRAME / WS_SYSMENU 等框架位（含 EX 的 3D 凸起边）。
/// DWM 描边只是表象；这些样式位在，系统仍会按"有边框窗口"处理，
/// 在透明窗口上就会补画标题栏残影/白底方框。
pub(crate) fn strip_window_styles(hwnd: windows::Win32::Foundation::HWND) {
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, GWL_STYLE,
        SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, WS_CAPTION,
        WS_EX_CLIENTEDGE, WS_EX_WINDOWEDGE, WS_MAXIMIZEBOX, WS_SYSMENU, WS_THICKFRAME,
    };
    unsafe {
        let st = GetWindowLongPtrW(hwnd, GWL_STYLE);
        // WS_MINIMIZEBOX 保留（任务栏按钮点击最小化/恢复要用），其余框架位照剥。
        let strip = (WS_CAPTION.0 | WS_THICKFRAME.0 | WS_SYSMENU.0 | WS_MAXIMIZEBOX.0) as isize;
        SetWindowLongPtrW(hwnd, GWL_STYLE, st & !strip);
        // 扩展样式里的 3D 凸起边/客户区凹边也会画方框（悬浮球实测带 WS_EX_WINDOWEDGE）
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let strip_ex = (WS_EX_WINDOWEDGE.0 | WS_EX_CLIENTEDGE.0) as isize;
        let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex & !strip_ex);
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

// ============ 去掉 Win11 DWM 边框 ============
// Win11 会给每个窗口画 1px 描边 + 系统圆角阴影，和自绘圆角叠在一起就出现"外框"。
// 这里把非客户区渲染关掉、边框颜色设透明、圆角交给 CSS。
pub(crate) fn strip_dwm_frame(hwnd: windows::Win32::Foundation::HWND) {
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_NCRENDERING_POLICY,
        DWMWA_WINDOW_CORNER_PREFERENCE, DWM_WINDOW_CORNER_PREFERENCE,
    };
    const DWMWA_COLOR_NONE: u32 = 0xFFFF_FFFE;
    unsafe {
        // 不要把 NCRENDERING 关掉：关掉会让 WS_CAPTION 重新露出来（系统标题栏回来）。
        // 只把边框颜色设成"无" + 关掉系统圆角，边框/阴影由 CSS 负责。
        let none = DWMWA_COLOR_NONE;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &none as *const _ as *const core::ffi::c_void,
            std::mem::size_of_val(&none) as u32,
        );
        // 圆角由 CSS 画，系统不要再加一层
        let pref = DWM_WINDOW_CORNER_PREFERENCE(1); // DONOTROUND
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &pref as *const _ as *const core::ffi::c_void,
            std::mem::size_of_val(&pref) as u32,
        );
        // DWM 的非客户区渲染会在最小化/还原后往客户端顶部补画一条系统标题栏
        // （实测 "Voicelet" 长条）。样式位已由 frameless guard 永久剥离，
        // 这里关掉 NC 渲染不会像 BUG-033 那样把标题栏带回来（BUG-037）。
        // 注意：官方值 2 = DWMNCRP_DISABLED；windows crate 的 DWMNCRP_* 常量与此相反，别用。
        let policy: u32 = 2;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_NCRENDERING_POLICY,
            &policy as *const _ as *const core::ffi::c_void,
            std::mem::size_of_val(&policy) as u32,
        );
    }
}

// ============ 无边框窗口拖拽（非模态，避免卡死） ============
// winit 的 drag_window 会发 WM_NCLBUTTONDOWN 进入系统模态移动循环，
// 消息泵被占住，WebView2 收不到消息 → 系统判定"未响应"。
// 这里改成 JS 跟踪鼠标 + 主线程按增量 SetWindowPos。
static DRAG: Mutex<Option<DragState>> = Mutex::new(None);

struct DragState {
    hwnd: isize,
    start_win: (i32, i32),
}

fn drag_begin() {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, IsZoomed, ShowWindow, SW_RESTORE};
    let hwnd = MAIN_HWND.load(AO::SeqCst);
    if hwnd == 0 {
        return;
    }
    let h = windows::Win32::Foundation::HWND(hwnd as *mut core::ffi::c_void);
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
        // 最大化时拖动标题栏：先还原，再按拖动位移移动（与系统窗口行为一致）。
        if IsZoomed(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
    }
    let (mut l, mut t) = (0i32, 0i32);
    unsafe {
        let mut r = windows::Win32::Foundation::RECT::default();
        if windows::Win32::UI::WindowsAndMessaging::GetWindowRect(h, &mut r).is_ok() {
            l = r.left;
            t = r.top;
        }
    }
    let _ = p; // 起始光标位置由前端按 screenX/Y 差值给出，这里只需窗口起点
    *DRAG.lock().unwrap() = Some(DragState {
        hwnd,
        start_win: (l, t),
    });
}

fn drag_move(dx: i32, dy: i32) {
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
    };
    let g = DRAG.lock().unwrap();
    let Some(st) = g.as_ref() else { return };
    let x = st.start_win.0 + dx;
    let y = st.start_win.1 + dy;
    unsafe {
        let _ = SetWindowPos(
            windows::Win32::Foundation::HWND(st.hwnd as *mut core::ffi::c_void),
            None,
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

static DOWNLOAD_ACTIVE: AtomicBool = AtomicBool::new(false);
static DOWNLOAD_CANCEL: AtomicBool = AtomicBool::new(false);
static ORB_SEQ: AtomicU32 = AtomicU32::new(0);
static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);

static SINGLETON_HANDLE: std::sync::OnceLock<isize> = std::sync::OnceLock::new();
static LEGACY_SINGLETON_HANDLE: std::sync::OnceLock<isize> = std::sync::OnceLock::new();

/// 0 = 无已有实例；1 = 新实例；2 = 旧版 MiniVoco 实例。
static EXISTING_KIND: AtomicU32 = AtomicU32::new(0);

fn acquire_named_mutex(name: &str, slot: &OnceLock<isize>) -> Option<bool> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::CreateMutexW;
    let wide = to_wide(name);
    match unsafe { CreateMutexW(None, false, PCWSTR(wide.as_ptr())) } {
        Ok(h) => {
            if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
                let _ = unsafe { CloseHandle(h) };
                Some(false)
            } else {
                let _ = slot.set(h.0 as isize);
                Some(true)
            }
        }
        Err(_) => None,
    }
}

/// 生产：同一 Windows 登录会话只允许一个 Voicelet GUI，没有任何测试豁免。
/// 升级窗口期同时持有旧版互斥量，保证新版运行时旧版无法再起第二个托盘/钩子。
fn acquire_singleton() -> bool {
    if acquire_named_mutex(brand::MUTEX_NEW, &SINGLETON_HANDLE) == Some(false) {
        EXISTING_KIND.store(1, AO::SeqCst);
        return false;
    }
    if acquire_named_mutex(brand::MUTEX_LEGACY, &LEGACY_SINGLETON_HANDLE) == Some(false) {
        EXISTING_KIND.store(2, AO::SeqCst);
        return false;
    }
    true
}

fn existing_kind() -> u32 {
    EXISTING_KIND.load(AO::SeqCst)
}

fn find_window_by_title(title: &str) -> Option<windows::Win32::Foundation::HWND> {
    use windows::core::PCWSTR;
    use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
    let wide = to_wide(title);
    unsafe { FindWindowW(None, PCWSTR(wide.as_ptr())).ok() }
}

fn find_main_window() -> Option<windows::Win32::Foundation::HWND> {
    find_window_by_title(brand::TITLE_MAIN).or_else(|| find_window_by_title(brand::LEGACY_TITLE))
}

fn activate_existing() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, IsIconic, SetForegroundWindow, ShowWindowAsync, ASFW_ANY,
        SW_RESTORE, SW_SHOW,
    };
    for _ in 0..30 {
        for title in [brand::TITLE_MAIN, brand::LEGACY_TITLE] {
            if let Some(h) = find_window_by_title(title) {
                if !h.is_invalid() {
                    unsafe {
                        let _ = ShowWindowAsync(
                            h,
                            if IsIconic(h).as_bool() {
                                SW_RESTORE
                            } else {
                                SW_SHOW
                            },
                        );
                        let _ = AllowSetForegroundWindow(ASFW_ANY);
                        let _ = SetForegroundWindow(h);
                    }
                    return true;
                }
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    false
}

/// 通用模型下载重试：同源断点续传、换源、取消与错误前缀清理。
/// 预览下载和 `--download-model` 自测共用，避免再次出现“每个源只试一次”。
fn install_model_with_resume(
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

/// 旧版本产生的用户录音/拒稿留样文件名（新版本不再产生任何录音文件）。
fn is_legacy_audio_artifact(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n == "last.wav"
        || n == "pipeline.wav"
        || (n.starts_with("rejected-") && (n.ends_with(".wav") || n.ends_with(".json")))
        || ((n.starts_with("seg-") || n.starts_with("long-")) && n.ends_with(".wav"))
}

/// 删除旧版遗留在 data 目录里的用户音频/拒稿副本；只动固定命名的自家产物。
fn purge_legacy_audio_in_dir(dir: &std::path::Path) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let path = e.path();
        if path.is_file() && is_legacy_audio_artifact(&e.file_name().to_string_lossy()) {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// 启动时清理旧版遗留录音（数据根 + 程序根数据目录 + 旧临时文件）。
fn purge_legacy_audio_artifacts(root: &std::path::Path, program_root: &std::path::Path) {
    purge_legacy_audio_in_dir(&root.join("data"));
    if program_root != root {
        purge_legacy_audio_in_dir(&program_root.join("data"));
    }
    let Ok(rd) = std::fs::read_dir(std::env::temp_dir()) else {
        return;
    };
    for e in rd.flatten() {
        let path = e.path();
        if !path.is_file() {
            continue;
        }
        let n = e.file_name().to_string_lossy().to_ascii_lowercase();
        if (n.starts_with("minivoco-textnorm-") || n.starts_with("voicelet-long-"))
            && n.ends_with(".wav")
        {
            let _ = std::fs::remove_file(&path);
        }
    }
}

fn main() -> anyhow::Result<()> {
    let exe_root = std::env::current_exe()?
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    let args: Vec<String> = std::env::args().collect();
    let paths_res = preflight::resolve_paths(&exe_root);

    if args.iter().any(|a| a == "--preflight-json") {
        let fallback = voicelet_shared::paths::Paths::portable(&exe_root);
        let report = match &paths_res {
            Ok(paths) => preflight::run(paths, &exe_root),
            Err(_) => preflight::run(&fallback, &exe_root),
        };
        println!(
            "{}",
            serde_json::to_string_pretty(&report).unwrap_or_else(|_| "{}".into())
        );
        std::process::exit(if report.ok { 0 } else { 2 });
    }

    let paths = match paths_res {
        Ok(p) => p,
        Err(e) => {
            let fallback = voicelet_shared::paths::Paths::portable(&exe_root);
            let report = preflight::run(&fallback, &exe_root);
            preflight::show_fatal(&report);
            eprintln!("{e}");
            return Ok(());
        }
    };

    let report = preflight::run(&paths, &exe_root);
    if !report.ok {
        preflight::show_fatal(&report);
        return Ok(());
    }
    let program_root = paths.program_root.clone();
    let root = paths.data_root.clone();
    let ime_root = root.clone();
    if let Ok(true) = voicelet_shared::paths::migrate_from_program_root(&paths) {
        let _ = append_log(
            &root,
            &format!("[{}] [paths] 已从程序根迁移旧配置/历史到数据根", now_cn().0),
        );
    }
    purge_legacy_audio_artifacts(&root, &program_root);
    // WebView2 的缓存必须落在可写的数据根，不能默认生成在 exe 旁边。
    // 用 WebView2 官方环境变量统一指定；主窗/语音条/悬浮球/预览共用这一份。
    let udf = root.join("data").join("cache").join("webview2");
    let _ = std::fs::create_dir_all(&udf);
    std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", &udf);
    migrate_legacy_log(&root);
    if let Some(wav) = args
        .iter()
        .find_map(|a| a.strip_prefix("--live-asr-test=").map(PathBuf::from))
    {
        // 只读 spike：不建窗/托盘/钩子，不写配置/历史。
        let cfg = config::Config::load(&root);
        let model_dir = cfg.model_dir(&root);
        let chunk_ms = args
            .iter()
            .find_map(|a| a.strip_prefix("--live-chunk-ms="))
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(100);
        let out = live_asr::spike(&wav, &program_root, &model_dir, chunk_ms)?;
        let line = out.to_string();
        if let Some(p) = args
            .iter()
            .find_map(|a| a.strip_prefix("--live-asr-out=").map(PathBuf::from))
        {
            let _ = std::fs::write(p, &line);
        }
        println!("LIVE_ASR_TEST {line}");
        return Ok(());
    }
    let bar_flow_test = args.iter().any(|a| a == "--bar-flow-test");
    let bar_wav_test = args
        .iter()
        .find_map(|a| a.strip_prefix("--bar-wav-test=").map(PathBuf::from));
    let overlay_test_arg = args
        .iter()
        .find_map(|a| a.strip_prefix("--overlay-test="))
        .and_then(|v| match v {
            "bar" => Some(config::DesktopMode::Bar),
            "preview" => Some(config::DesktopMode::Preview),
            "none" => Some(config::DesktopMode::None),
            _ => None,
        });
    let bar_test =
        args.iter().any(|a| a == "--bar-test") || bar_flow_test || bar_wav_test.is_some();
    // 自检默认保留语音条；显式 --overlay-test 优先。
    let overlay_test = overlay_test_arg.or({
        if bar_test {
            Some(config::DesktopMode::Bar)
        } else {
            None
        }
    });
    let type_test = args.iter().any(|a| a == "--type-test");
    let preview_demo = args.iter().any(|a| a == "--preview-demo");
    let preview_demo_anim = args
        .iter()
        .find_map(|a| a.strip_prefix("--preview-anim="))
        .unwrap_or("float")
        .to_string();
    // 需要真实热键的普通窗口测试（如 bar-live-rec）用 --no-tray：只跳托盘，保留钩子。
    let no_tray = args.iter().any(|a| a == "--no-tray");
    // 纯测试入口不建托盘、不装全局钩子：避免脚本强杀后 Explorer 留下 ghost tray。
    let test_mode = bar_test || type_test || preview_demo || overlay_test.is_some();
    let autostart_launch = args.iter().any(|a| a == "--autostart");
    let start_page = args
        .iter()
        .find_map(|a| a.strip_prefix("--page=").map(|v| v.to_string()));
    if let Some(dir) = args
        .iter()
        .find_map(|a| a.strip_prefix("--download-model="))
    {
        // 自测/修复入口：真实下载指定引擎到指定目录并校验；不启动 UI。
        let download_engine = args
            .iter()
            .find_map(|a| a.strip_prefix("--download-engine="))
            .unwrap_or("sensevoice")
            .to_string();
        let model_dir = PathBuf::from(dir);
        let logp = root.join("data").join("download-test.log");
        let _ = std::fs::create_dir_all(root.join("data"));
        let mut logf = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&logp)
            .ok();
        if let Some(f) = logf.as_mut() {
            use std::io::Write;
            let _ = writeln!(
                f,
                "[{}] download start -> {}",
                now_cn().0,
                model_dir.display()
            );
        }
        let mut last = 101u32;
        let mut cb = |done: u64, total: u64, msg: &str| {
            let pct = if total > 0 {
                ((done.min(total) * 100) / total) as u32
            } else {
                0
            };
            if pct != last {
                last = pct;
                if let Some(f) = logf.as_mut() {
                    use std::io::Write;
                    let _ = writeln!(f, "[{}] {} {}% {}/{}", now_cn().0, msg, pct, done, total);
                }
            }
        };
        let mut logf2 = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&logp)
            .ok();
        let mut lg = |m: &str| {
            if let Some(f) = logf2.as_mut() {
                use std::io::Write;
                let _ = writeln!(f, "[{}] {}", now_cn().0, m);
            }
        };
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let res = install_model_with_resume(
            &download_engine,
            &model_dir,
            None,
            &cancel,
            &mut cb,
            &mut lg,
        );
        if let Some(f) = logf.as_mut() {
            use std::io::Write;
            let _ = writeln!(
                f,
                "[{}] download result: {:?}",
                now_cn().0,
                res.as_ref()
                    .map(|p| p.display().to_string())
                    .map_err(|e| e.to_string())
            );
        }
        res.map_err(|e| anyhow::anyhow!(e))?;
        return Ok(());
    }
    if args.iter().any(|a| a == "--selftest-perf") {
        let text = "这种任务你自己把关我只看成品验收标准以大厂为主按照规则进行你按照规则进行但是创作者留有发挥空间但也有一定的限制今天天气不错我们出去玩吧";
        let bases = [
            "千问", "前文", "上班", "时间", "克里", "长大", "苹果", "香蕉", "语音", "输入", "识别",
            "测试", "项目", "规则", "标准", "创作", "设计", "模型", "数据", "系统",
        ];
        let suffix: Vec<char> = "甲乙丙丁戊己庚辛壬癸子丑寅卯辰巳午未申酉戌亥天地玄黄宇宙洪荒"
            .chars()
            .collect();
        for count in [100usize, 500, 2000] {
            let hotwords: Vec<config::Hotword> = (0..count)
                .map(|i| {
                    let base = bases[i % bases.len()];
                    let a = suffix[(i / bases.len()) % suffix.len()];
                    let b = suffix[(i / bases.len() / suffix.len()) % suffix.len()];
                    config::Hotword {
                        word: format!("{base}{a}{b}"),
                        wrong: String::new(),
                        py: String::new(),
                        src: "perf".into(),
                        ci: false,
                        fuzzy: true,
                    }
                })
                .collect();
            let rounds = if count <= 100 {
                20
            } else if count <= 500 {
                10
            } else {
                5
            };
            let mut ms = Vec::with_capacity(rounds);
            for _ in 0..rounds {
                let t = std::time::Instant::now();
                let _ = correct::apply(text, &hotwords, true);
                ms.push(t.elapsed().as_secs_f64() * 1000.0);
            }
            ms.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let p50 = ms[ms.len() / 2];
            let p95 = ms[ms.len().saturating_sub(1) * 95 / 100];
            println!(
                "PERF hotwords={} rounds={} p50_ms={:.3} p95_ms={:.3}",
                count, rounds, p50, p95
            );
        }
        return Ok(());
    }
    if args.iter().any(|a| a == "--selftest-hotword") {
        // 端到端证明：真实 ASR 输出 + 热词（含正确词同音模糊）后处理。
        let model_dir = root.join("models");
        let asr = asr::Asr::locate(&program_root, &model_dir, "sensevoice")?;
        let wav = model_dir
            .join("sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2025-09-09")
            .join("test_wavs")
            .join("zh.wav");
        let (samples, rate) = read_wav_mono(&wav)?;
        let rec = asr.recognize_samples(&asr::resample_to_16k(&samples, rate))?;
        let (raw, ms) = (rec.text, rec.ms);
        let hw = vec![config::Hotword {
            word: "上班时间".into(),
            wrong: "放时间".into(),
            py: String::new(),
            src: "自测".into(),
            ci: false,
            fuzzy: true,
        }];
        let (text, changes) = correct::apply(&raw, &hw, true);
        let logp = root.join("data").join("hotword-selftest.log");
        let _ = std::fs::create_dir_all(root.join("data"));
        let mut out = String::new();
        out.push_str(&format!(
            "raw={raw}
corrected={text}
changes={}
ms={ms}
",
            changes.len()
        ));
        for c in &changes {
            out.push_str(&format!(
                "[{}:{}]{}=>{}
",
                c.layer, c.src, c.from, c.to
            ));
        }
        let _ = std::fs::write(&logp, out);
        println!(
            "HOTWORD raw={raw}
HOTWORD corrected={text} changes={} ms={ms}",
            changes.len()
        );
        return Ok(());
    }
    if args.iter().any(|a| a == "--selftest") {
        let model_dir = root.join("models");
        let asr = asr::Asr::locate(&program_root, &model_dir, "sensevoice")?;
        let wav = model_dir
            .join("sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2025-09-09")
            .join("test_wavs")
            .join("zh.wav");
        let (samples, rate) = read_wav_mono(&wav)?;
        let rec = asr.recognize_samples(&asr::resample_to_16k(&samples, rate))?;
        let (raw, ms) = (rec.text, rec.ms);
        let cfg = config::Config::load(&root);
        let (text, changes) = correct::apply(&raw, &cfg.hotwords, cfg.settings.fuzzy);
        println!("SELFTEST raw={raw}");
        println!(
            "SELFTEST corrected={text} changes={} ms={ms}",
            changes.len()
        );
        println!("SELFTEST devices={:?}", audio::list_input_devices());
        return Ok(());
    }
    if args.iter().any(|a| a == "--selftest-pipeline") {
        let model_dir = root.join("models");
        let wav = model_dir
            .join("sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2025-09-09")
            .join("test_wavs")
            .join("zh.wav");
        let bytes = std::fs::read(&wav)?;
        let pcm: Vec<f32> = bytes[44..]
            .chunks(2)
            .map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0)
            .collect();
        let mut at48 = Vec::with_capacity(pcm.len() * 3);
        for i in 0..pcm.len() * 3 {
            let p = i as f64 / 3.0;
            let i0 = p.floor() as usize;
            let i1 = (i0 + 1).min(pcm.len() - 1);
            let f = (p - i0 as f64) as f32;
            at48.push(pcm[i0] * (1.0 - f) + pcm[i1] * f);
        }
        let back = asr::resample_to_16k(&at48, 48000);
        let asr = asr::Asr::locate(&program_root, &model_dir, "sensevoice")?;
        let rec = asr.recognize_samples(&back)?;
        let (raw, ms) = (rec.text, rec.ms);
        let cfg = config::Config::load(&root);
        let (text, ch) = correct::apply(&raw, &cfg.hotwords, cfg.settings.fuzzy);
        println!(
            "PIPELINE samples48={} back16={} raw={raw} corrected={text} changes={} ms={ms}",
            at48.len(),
            back.len(),
            ch.len()
        );
        return Ok(());
    }
    let gate_out = args.iter().find_map(|a| a.strip_prefix("--gate-out="));
    if args.iter().any(|a| a == "--gate-selftest") {
        let (ok, report) = vad::selftest();
        let text = format!(
            "{report}GATE_SELFTEST {}
",
            if ok { "PASS" } else { "FAIL" }
        );
        if let Some(p) = gate_out {
            let _ = std::fs::write(p, &text);
        }
        print!("{text}");
        if !ok {
            std::process::exit(1);
        }
        return Ok(());
    }
    if let Some(path) = args.iter().find_map(|a| a.strip_prefix("--gate-test=")) {
        let (samples, rate) = read_wav_mono(std::path::Path::new(path))?;
        let s16 = asr::resample_to_16k(&samples, rate);
        let g = vad::analyze(&s16, 16000);
        let line = format!(
            "GATE {}
",
            serde_json::json!({
                "wav": path,
                "rate": rate,
                "samples16": s16.len(),
                "peak": g.peak,
                "floor": g.floor,
                "threshold": g.threshold,
                "active_ms": g.active_ms,
                "voiced_ms": g.voiced_ms,
                "trim_start": g.trim_start,
                "trim_end": g.trim_end,
                "max_corr": g.max_corr,
                "accepted": g.accepted
            })
        );
        if let Some(p) = gate_out {
            let _ = std::fs::write(p, &line);
        }
        print!("{line}");
        return Ok(());
    }
    let textnorm_out = args.iter().find_map(|a| a.strip_prefix("--textnorm-out="));
    if args.iter().any(|a| a == "--textnorm-selftest") {
        let (ok, report) = textnorm::selftest_report();
        if let Some(p) = textnorm_out {
            let _ = std::fs::write(p, &report);
        }
        print!("{report}");
        if !ok {
            std::process::exit(1);
        }
        return Ok(());
    }
    if let Some(path) = args.iter().find_map(|a| a.strip_prefix("--textnorm-test=")) {
        let (samples, rate) = read_wav_mono(std::path::Path::new(path))?;
        let s16 = asr::resample_to_16k(&samples, rate);
        let g = vad::analyze(&s16, 16000);
        let cfg = std::fs::read_to_string(root.join("config.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<config::Config>(&t).ok())
            .map(|mut c| {
                c.normalize();
                c
            })
            .unwrap_or_default();
        let mut out = serde_json::json!({
            "wav": path,
            "gate": {
                "accepted": g.accepted,
                "voiced_ms": g.voiced_ms,
                "active_ms": g.active_ms,
                "peak": g.peak,
                "floor": g.floor
            },
        });
        if !g.accepted {
            out["rejected"] = serde_json::Value::Bool(true);
        } else {
            let trimmed = g.trim(&s16);
            let model_dir = cfg.model_dir(&root);
            let asr = asr::Asr::locate(&program_root, &model_dir, &cfg.settings.engine)?;
            let rec = asr.recognize_samples(trimmed)?;
            let opts = textnorm::Opts {
                auto_punc: cfg.settings.auto_punc,
                arabic_num: cfg.settings.arabic_num,
                en_cap: cfg.settings.en_cap,
                fuzzy: cfg.settings.fuzzy,
            };
            let (final_text, changes) =
                textnorm::normalize(&rec.text, &rec.tokens, &rec.ts, &opts, &cfg.hotwords);
            out["raw"] = serde_json::Value::String(rec.text);
            out["final"] = serde_json::Value::String(final_text);
            out["ms"] = serde_json::json!(rec.ms);
            out["tokens"] = serde_json::json!(rec.tokens);
            out["timestamps"] = serde_json::json!(rec.ts);
            out["changes"] = serde_json::json!(changes
                .iter()
                .map(|c| serde_json::json!({
                    "from": c.from,
                    "to": c.to,
                    "layer": c.layer,
                    "src": c.src
                }))
                .collect::<Vec<_>>());
        }
        let line = format!(
            "{}
",
            out
        );
        if let Some(p) = textnorm_out {
            let _ = std::fs::write(p, &line);
        }
        print!("{line}");
        return Ok(());
    }
    if let Some(path) = args
        .iter()
        .find_map(|a| a.strip_prefix("--selftest-offline-inproc="))
    {
        let cfg = config::Config::load(&root);
        let (samples, rate) = read_wav_mono(std::path::Path::new(path))?;
        let s16 = asr::resample_to_16k(&samples, rate);
        let engine = args
            .iter()
            .find_map(|a| a.strip_prefix("--engine="))
            .unwrap_or(&cfg.settings.engine)
            .to_string();
        let model_dir = cfg.model_dir(&root);
        let client = offline_worker::Client::spawn(
            &engine,
            &program_root,
            &root,
            &model_dir,
            OFFLINE_FINAL_THREADS,
        );
        let mut times = Vec::new();
        let mut last_text = String::new();
        for i in 0..2u64 {
            let t0 = std::time::Instant::now();
            let rx = client
                .start_recognize(
                    900 + i,
                    s16.clone(),
                    16000,
                    &engine,
                    &program_root,
                    &model_dir,
                    OFFLINE_FINAL_THREADS,
                )
                .ok_or_else(|| anyhow::anyhow!("offline client closed"))?;
            match rx.recv_timeout(std::time::Duration::from_secs(60)) {
                Ok(offline_worker::Reply::Ok {
                    text, elapsed_ms, ..
                }) => {
                    times.push((t0.elapsed().as_millis() as u64, elapsed_ms));
                    last_text = text.text;
                }
                Ok(offline_worker::Reply::Err { msg, .. }) => {
                    anyhow::bail!("offline inproc error: {msg}")
                }
                Err(e) => anyhow::bail!("offline inproc timeout: {e}"),
            }
        }
        let opts = textnorm::Opts {
            auto_punc: cfg.settings.auto_punc,
            arabic_num: cfg.settings.arabic_num,
            en_cap: cfg.settings.en_cap,
            fuzzy: cfg.settings.fuzzy,
        };
        let (final_text, norm_changes) =
            textnorm::normalize(&last_text, &[], &[], &opts, &cfg.hotwords);
        let out = serde_json::json!({
            "engine": engine,
            "audio_sec": s16.len() as f64 / 16000.0,
            "first_wait_ms": times.first().map(|x| x.0),
            "first_engine_ms": times.first().map(|x| x.1),
            "warm_wait_ms": times.get(1).map(|x| x.0),
            "warm_engine_ms": times.get(1).map(|x| x.1),
            "text": last_text,
            "final": final_text,
            "fix": norm_changes.len(),
            "changes": norm_changes.iter().map(|c| format!("[{}:{}]{} => {}", c.layer, c.src, c.from, c.to)).collect::<Vec<_>>(),
        });
        println!("{}", out);
        return Ok(());
    }
    if let Some(path) = args.iter().find_map(|a| a.strip_prefix("--selftest-gpu=")) {
        let cfg = config::Config::load(&root);
        let (samples, rate) = read_wav_mono(std::path::Path::new(path))?;
        let s16 = asr::resample_to_16k(&samples, rate);
        let engine = args
            .iter()
            .find_map(|a| a.strip_prefix("--engine="))
            .unwrap_or(&cfg.settings.engine)
            .to_string();
        let loop_n: u64 = args
            .iter()
            .find_map(|a| a.strip_prefix("--gpu-loop="))
            .and_then(|s| s.parse().ok())
            .unwrap_or(3)
            .max(1);
        let models_root = cfg.model_dir(&root);
        let model_dir = crate::download::find_model(&engine, &models_root)
            .unwrap_or_else(|| models_root.clone());
        let gpu = compute::GpuPipeline::spawn();
        let t0 = std::time::Instant::now();
        gpu.preload(&engine, &model_dir);
        let mut st;
        let mut ready_ms = None;
        loop {
            st = gpu.status();
            if st.state == compute::GpuState::Ready {
                ready_ms = Some(t0.elapsed().as_millis() as u64);
                break;
            }
            if matches!(
                st.state,
                compute::GpuState::Disabled
                    | compute::GpuState::Degraded
                    | compute::GpuState::Unavailable
            ) || t0.elapsed() > std::time::Duration::from_secs(40)
            {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let mut results = Vec::new();
        let mut texts: std::collections::BTreeMap<String, u64> = std::collections::BTreeMap::new();
        let mut times: Vec<u64> = Vec::new();
        let mut errors = 0u64;
        if st.state == compute::GpuState::Ready {
            for i in 0..loop_n {
                let t = std::time::Instant::now();
                let res: Result<(), String> =
                    match gpu.start_recognize(900 + i, &engine, s16.clone(), 16000) {
                        Some(rx) => match rx.recv_timeout(std::time::Duration::from_secs(30)) {
                            Ok(voicelet_gpu::service::GpuReply::Result {
                                text,
                                tokens,
                                ms,
                                ..
                            }) => {
                                *texts.entry(text.clone()).or_insert(0) += 1;
                                times.push(t.elapsed().as_millis() as u64);
                                if results.len() < 3 {
                                    results.push(serde_json::json!({
                                        "i": i,
                                        "wait_ms": t.elapsed().as_millis() as u64,
                                        "ms": ms,
                                        "text": text,
                                        "tokens": tokens,
                                    }));
                                }
                                Ok(())
                            }
                            Ok(voicelet_gpu::service::GpuReply::Error { msg, .. }) => Err(msg),
                            Ok(other) => Err(format!("unexpected {other:?}")),
                            Err(e) => Err(format!("timeout {e}")),
                        },
                        None => Err("gpu worker gone".to_string()),
                    };
                if let Err(e) = res {
                    errors += 1;
                    if results.len() < 3 {
                        results.push(serde_json::json!({ "i": i, "error": e }));
                    }
                }
            }
        }
        let mut sorted = times.clone();
        sorted.sort_unstable();
        let pct = |p: usize| -> Option<u64> {
            if sorted.is_empty() {
                return None;
            }
            Some(sorted[((sorted.len() - 1) * p) / 100])
        };
        let out = serde_json::json!({
            "engine": engine,
            "state": st.state.as_str(),
            "adapter": st.adapter,
            "reason": st.reason,
            "ready_ms": ready_ms,
            "audio_sec": s16.len() as f64 / 16000.0,
            "loops": loop_n,
            "ok": times.len(),
            "errors": errors,
            "text_counts": texts,
            "ms_min": sorted.first(),
            "ms_p50": pct(50),
            "ms_p90": pct(90),
            "ms_max": sorted.last(),
            "results": results,
        });
        println!("{}", out);
        gpu.shutdown();
        return Ok(());
    }
    let long_out = args.iter().find_map(|a| a.strip_prefix("--long-asr-out="));
    if let Some(path) = args
        .iter()
        .find_map(|a| a.strip_prefix("--long-session-test="))
    {
        let (samples, rate) = read_wav_mono(std::path::Path::new(path))?;
        let s16 = asr::resample_to_16k(&samples, rate);
        let cfg = std::fs::read_to_string(root.join("config.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<config::Config>(&t).ok())
            .map(|mut c| {
                c.normalize();
                c
            })
            .unwrap_or_default();
        let engine = args
            .iter()
            .find_map(|a| a.strip_prefix("--long-engine="))
            .unwrap_or(&cfg.settings.engine)
            .to_string();
        let model_dir = cfg.model_dir(&root);
        let started = std::time::Instant::now();
        let session = long_asr::start(
            root.clone(),
            program_root.clone(),
            model_dir,
            engine.clone(),
            1,
            16000,
        );
        for chunk in s16.chunks(16000) {
            if session
                .audio_tx
                .send(audio::AudioChunk {
                    seq: 1,
                    samples: chunk.to_vec(),
                })
                .is_err()
            {
                break;
            }
        }
        let _ = session.stop_tx.send(());
        let mut parts = Vec::new();
        let mut done = false;
        let mut error = String::new();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
        while std::time::Instant::now() < deadline {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            match session.result_rx.recv_timeout(left) {
                Ok(long_asr::LongMsg::Part(p)) => parts.push(p),
                Ok(long_asr::LongMsg::Done) => {
                    done = true;
                    break;
                }
                Ok(long_asr::LongMsg::Error(e)) => {
                    error = e;
                    break;
                }
                Err(_) => break,
            }
        }
        let rec = asr::stitch(&parts);
        let out = serde_json::json!({
            "wav": path,
            "engine": engine,
            "audio_sec": s16.len() as f64 / 16000.0,
            "parts": parts.len(),
            "done": done,
            "error": error,
            "text": rec.text,
            "chars": rec.text.chars().filter(|c| !c.is_whitespace()).count(),
            "degenerate": asr::degenerate(&rec.text),
            "elapsed_ms": started.elapsed().as_millis() as u64,
        });
        let line = format!(
            "{}
",
            out
        );
        if let Some(p) = long_out {
            let _ = std::fs::write(p, &line);
        }
        print!("{line}");
        return Ok(());
    }
    if let Some(path) = args.iter().find_map(|a| a.strip_prefix("--long-asr-test=")) {
        let (samples, rate) = read_wav_mono(std::path::Path::new(path))?;
        let s16 = asr::resample_to_16k(&samples, rate);
        let audio_ms = s16.len() as u64 * 1000 / 16000;
        let cfg = std::fs::read_to_string(root.join("config.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<config::Config>(&t).ok())
            .map(|mut c| {
                c.normalize();
                c
            })
            .unwrap_or_default();
        let engine = args
            .iter()
            .find_map(|a| a.strip_prefix("--long-engine="))
            .unwrap_or(&cfg.settings.engine)
            .to_string();
        let model_dir = cfg.model_dir(&root);
        let asr = asr::Asr::locate(&program_root, &model_dir, &engine)?;
        let caps = asr::caps(&engine);
        let started = std::time::Instant::now();
        let rec = if caps.max_ms > 0 && audio_ms > caps.max_ms as u64 {
            asr.recognize_segmented_samples(&s16, caps)?
        } else {
            asr.recognize_samples(&s16)?
        };
        let opts = textnorm::Opts {
            auto_punc: cfg.settings.auto_punc,
            arabic_num: cfg.settings.arabic_num,
            en_cap: cfg.settings.en_cap,
            fuzzy: cfg.settings.fuzzy,
        };
        let (final_text, _changes) =
            textnorm::normalize(&rec.text, &rec.tokens, &rec.ts, &opts, &cfg.hotwords);
        let out = serde_json::json!({
            "wav": path,
            "engine": engine,
            "audio_sec": audio_ms as f64 / 1000.0,
            "caps": {"target_ms": caps.target_ms, "max_ms": caps.max_ms},
            "raw": rec.text,
            "final": final_text,
            "ms": rec.ms,
            "elapsed_ms": started.elapsed().as_millis() as u64,
            "degenerate": asr::degenerate(&rec.text),
        });
        let line = format!(
            "{}
",
            out
        );
        if let Some(p) = long_out {
            let _ = std::fs::write(p, &line);
        }
        print!("{line}");
        return Ok(());
    }
    if !acquire_singleton() {
        // 开机自启动撞上已运行实例时静默退出，不能把用户主窗拉到前台抢焦点。
        let activated = if autostart_launch {
            false
        } else {
            activate_existing()
        };
        let who = if existing_kind() == 2 {
            "旧版 MiniVoco"
        } else {
            brand::DISPLAY_NAME
        };
        let _ = append_log(
            &root,
            &format!(
                "[{}] [single] 已有{}实例（全局单例）{}，{}后退出，未创建窗口/钩子",
                now_cn().0,
                who,
                if autostart_launch {
                    "（autostart）"
                } else {
                    ""
                },
                if activated {
                    "激活主窗"
                } else {
                    "静默退出"
                }
            ),
        );
        return Ok(());
    }
    // 第二道闸：旧版本/被复制出来的 exe 可能不持有这个互斥量，但只要已有
    // 一个 Voicelet 主窗，就仍然只激活它并退出，绝不创建第二个窗口/钩子。
    if find_main_window().is_some() {
        let activated = activate_existing();
        let _ = append_log(
            &root,
            &format!(
                "[{}] [single] 检测到已有 Voicelet 主窗（旧实例/副本），全局单例收口，{}后退出",
                now_cn().0,
                if activated {
                    "激活主窗"
                } else {
                    "未找到主窗"
                }
            ),
        );
        return Ok(());
    }
    let _ = append_log(
        &root,
        &format!(
            "[{}] [single] 全局单例已获取 pid={}",
            now_cn().0,
            std::process::id()
        ),
    );
    // 只在真实生产启动（exe 同级有 runtime、非测试/--no-tray）迁移旧自启动值。
    if !test_mode && !no_tray && program_root.join("runtime").exists() {
        match autostart::migrate_legacy(&exe_root, &root.join("data")) {
            Ok(Some(msg)) => {
                let _ = append_log(&root, &format!("[{}] [autostart] {msg}", now_cn().0));
            }
            Ok(None) => {}
            Err(e) => {
                let _ = append_log(
                    &root,
                    &format!("[{}] [autostart] 迁移失败：{e}", now_cn().0),
                );
            }
        }
    }
    let (cfg, load_report) = config::Config::load_with_report(&root);
    if let Some(e) = &load_report.primary_error {
        let _ = append_log(
            &root,
            &format!(
                "[{}] [config] 主配置损坏：{}",
                now_cn().0,
                e.chars().take(300).collect::<String>()
            ),
        );
    }
    if load_report.recovered_from_backup {
        let _ = append_log(
            &root,
            &format!(
                "[{}] [config] 已从 config.json.bak 恢复并补回主配置",
                now_cn().0
            ),
        );
    }
    if load_report.normalized {
        let _ = append_log(
            &root,
            &format!(
                "[{}] [overlay] 配置已纠正（preview 优先 / 预览仅剪贴板 / 两个浮层互斥）",
                now_cn().0
            ),
        );
        if let Err(e) = cfg.save(&root) {
            log_cfg_error(&root, "保存纠正后的配置", &e);
        }
    }
    let cfg_hk = cfg.settings.hotkey.clone();
    let cfg_mode = cfg.settings.mode.clone();
    let cfg_sayall = cfg.settings.sayall_mode;
    let (tx, rx) = mpsc::channel::<Cmd>();
    let (tx_typing, rx_typing) = mpsc::channel::<String>();
    let tx_cmd = tx.clone();
    let initial_packs = lexicon::load_configured(&program_root, &root, &cfg.packs);
    let initial_hotwords = lexicon::merge_hotwords(&cfg.hotwords, &initial_packs);
    let offline_engine = cfg.settings.engine.clone();
    let offline_model_dir = cfg.model_dir(&root);
    let offline_client = offline_worker::Client::spawn(
        &offline_engine,
        &program_root,
        &root,
        &offline_model_dir,
        OFFLINE_FINAL_THREADS,
    );
    let shared = Arc::new(Shared {
        root,
        program_root,
        preflight: report,
        cfg: Mutex::new(cfg),
        packs: Mutex::new(initial_packs),
        rec: Mutex::new(None),
        rec_active: std::sync::atomic::AtomicBool::new(false),
        rec_busy: std::sync::atomic::AtomicBool::new(false),
        offline: offline_client,
        gpu: compute::GpuPipeline::spawn(),
        tx_typing,
        tx_cmd,
        sayall_tx: Mutex::new(None),
        sayall_stop: Mutex::new(None),
        sayall_ring: Mutex::new(sayall::SayallRing::new()),
    });
    shared.reload_packs();
    sayall::reconcile(&shared, &tx, "启动");
    prewarm_recorder(&shared);
    // 模型预启动：离线模型与预览引擎同时起加载（不再等预览引擎就绪后才串行加载）。
    if shared.cfg.lock().unwrap().settings.preload_models {
        let (eng, mdir) = {
            let c = shared.cfg.lock().unwrap();
            (c.settings.engine.clone(), c.model_dir(&shared.root))
        };
        shared
            .offline
            .preload(&eng, &shared.program_root, &mdir, OFFLINE_FINAL_THREADS);
        compute::sync_preload(&shared, &eng, &mdir);
    }

    let event_loop: EventLoop<Cmd> = EventLoop::with_user_event().build()?;
    let proxy = event_loop.create_proxy();
    std::thread::spawn(move || {
        while let Ok(c) = rx.recv() {
            let _ = proxy.send_event(c);
        }
    });
    let proxy2 = event_loop.create_proxy();
    std::thread::spawn(move || {
        while let Ok(js) = rx_typing.recv() {
            let _ = proxy2.send_event(Cmd::Eval(js));
        }
    });

    if test_mode {
        let _ = append_log(
            &shared.root,
            &format!(
                "[{}] [test] test_mode=true，跳过托盘与全局键盘钩子/热键",
                now_cn().0
            ),
        );
    } else {
        start_hook_logger(shared.root.clone());
        install_hotkey_hook(tx.clone());
        apply_hotkey_mode(&cfg_hk, &cfg_mode, cfg_sayall);
        sayall_monitor::spawn(shared.clone(), tx.clone());
        let hk_dbg = config::hotkey_string(&cfg_hk);
        let _ = append_log(
            &shared.root,
            &format!("[{}] 键盘钩子已装载，热键 {hk_dbg}", now_cn().0),
        );
    }

    // 真实 OS 托盘：测试模式/--no-tray 不创建，避免强杀留下 ghost tray
    let tray_enabled = !test_mode && !no_tray;
    if !tray_enabled && !test_mode {
        let _ = append_log(
            &shared.root,
            &format!(
                "[{}] [test] --no-tray，跳过托盘（保留全局钩子）",
                now_cn().0
            ),
        );
    }
    let (tray, rec_item) = if tray_enabled {
        build_tray()
    } else {
        (None, None)
    };

    let (asr_tx, asr_rx) = mpsc::channel::<QueuedUtterance>();
    let asr_pending = Arc::new(AtomicUsize::new(0));
    {
        let sh = shared.clone();
        let tx = tx.clone();
        let pending = asr_pending.clone();
        std::thread::spawn(move || asr_queue_worker(asr_rx, sh, tx, pending));
    }
    let mut app = App {
        shared,
        tx,
        asr_tx,
        asr_pending,
        pending_pastes: VecDeque::new(),
        pending_paste_seqs: HashSet::new(),
        window: None,
        webview: None,
        bar: None,
        orb: None,
        stream: None,
        bar_id: None,
        bar_test,
        bar_flow_test,
        bar_flow_step: 0,
        bar_flow_at: None,
        bar_wav_test,
        overlay_test,
        type_test,
        start_hidden: autostart_launch,
        start_page,
        bar_test_until: None,
        tray,
        tray_rec_item: rec_item,
        tray_toggle_at: None,
        tray_dbl_until: None,
        rec_phys_seen: false,
        rec_watch_off_logged: false,
        release_stop_at: None,
        release_voice_seen: false,
        mem_next: None,
        gpu_seen: 0,
        level_next: None,
        orb_drag_base: None,
        live: None,
        final_slot: Arc::new(std::sync::Mutex::new(None)),
        preview_seq: 0,
        last_preview: String::new(),
        preview_armed_at: None,
        preview_engine_ok: None,
        preview_final_text: String::new(),
        preview_send_started: false,
        preview_pasted: false,
        preview_target: 0,
        preview_anim: preview_demo_anim,
        preview_paste_result: None,
        preview_anim_done: false,
        preview_delivered: None,
        stop_at: None,
        preview_demo,
        session_hotwords: initial_hotwords,
        rec_seq: 0,
        long: None,
    };
    ime_delivery::start_server(&ime_root);
    event_loop.run_app(&mut app)?;
    Ok(())
}

/// 从 exe 资源 ID 1 设置窗口大/小图标；任务栏、Alt-Tab、窗口左上角都用同一套。
fn set_window_icon(hwnd: windows::Win32::Foundation::HWND) {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{HINSTANCE, LPARAM, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        LoadImageW, SendMessageW, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTCOLOR, WM_SETICON,
    };
    unsafe {
        let Ok(module) = GetModuleHandleW(None) else {
            return;
        };
        let hinst = HINSTANCE(module.0);
        let name = PCWSTR(std::ptr::dangling::<u16>());
        if let Ok(h) = LoadImageW(Some(hinst), name, IMAGE_ICON, 32, 32, LR_DEFAULTCOLOR) {
            let _ = SendMessageW(
                hwnd,
                WM_SETICON,
                Some(WPARAM(ICON_BIG as usize)),
                Some(LPARAM(h.0 as isize)),
            );
        }
        if let Ok(h) = LoadImageW(Some(hinst), name, IMAGE_ICON, 16, 16, LR_DEFAULTCOLOR) {
            let _ = SendMessageW(
                hwnd,
                WM_SETICON,
                Some(WPARAM(ICON_SMALL as usize)),
                Some(LPARAM(h.0 as isize)),
            );
        }
    }
}

fn build_tray() -> (Option<tray_icon::TrayIcon>, Option<MenuItem>) {
    let menu = Menu::new();
    let open = MenuItem::with_id("open", "打开主窗口", true, None);
    let rec = MenuItem::with_id("rec", "开始录音", true, None);
    let hist = MenuItem::with_id("hist", "识别历史", true, None);
    let exit = MenuItem::with_id("exit", format!("退出 {}", brand::DISPLAY_NAME), true, None);
    let _ = menu.append_items(&[&open, &rec, &hist, &PredefinedMenuItem::separator(), &exit]);
    let icon = match tray_icon::Icon::from_resource(1, Some((32, 32))) {
        Ok(i) => i,
        Err(_) => return (None, None),
    };
    let tray = match TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip(brand::TOOLTIP)
        .with_icon(icon)
        .build()
    {
        Ok(t) => t,
        Err(_) => return (None, None),
    };
    (Some(tray), Some(rec))
}

/// 悬浮球右键菜单（原生弹出菜单）
fn orb_menu(tx: &Sender<Cmd>) {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, SetForegroundWindow,
        TrackPopupMenu, MF_SEPARATOR, MF_STRING, TPM_RETURNCMD, TPM_RIGHTBUTTON,
    };
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let items = [
            to_wide("打开主界面"),
            to_wide("开始 / 停止录音"),
            to_wide("隐藏悬浮球"),
            to_wide(&format!("退出 {}", brand::DISPLAY_NAME)),
        ];
        let _ = AppendMenuW(menu, MF_STRING, 1, PCWSTR(items[0].as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, 2, PCWSTR(items[1].as_ptr()));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, 3, PCWSTR(items[2].as_ptr()));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, 4, PCWSTR(items[3].as_ptr()));

        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        // 先让窗口到前台，菜单点击后才会正常收起
        let owner =
            windows::Win32::Foundation::HWND(MAIN_HWND.load(AO::SeqCst) as *mut core::ffi::c_void);
        let _ = SetForegroundWindow(owner);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            p.x,
            p.y,
            Some(0),
            owner,
            None,
        );
        let _ = DestroyMenu(menu);
        match cmd.0 {
            1 => {
                let _ = tx.send(Cmd::ShowWindow);
            }
            2 => {
                let _ = tx.send(Cmd::ToggleRec);
            }
            3 => {
                let _ = tx.send(Cmd::OrbHide);
            }
            4 => {
                let _ = tx.send(Cmd::Exit);
            }
            _ => {}
        }
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 进程工作集（MB）
fn proc_mem_mb(pid: u32) -> u64 {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ,
    };
    unsafe {
        let Ok(h) = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ,
            false,
            pid,
        ) else {
            return 0;
        };
        let mut c = PROCESS_MEMORY_COUNTERS::default();
        c.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        let ok = GetProcessMemoryInfo(h, &mut c, c.cb).is_ok();
        let _ = CloseHandle(h);
        if ok {
            (c.WorkingSetSize / 1024 / 1024) as u64
        } else {
            0
        }
    }
}

/// 自己 + 所有子进程（WebView2 的 msedgewebview2.exe 是子进程，占大头）合计内存
fn mem_mb() -> (u64, u32) {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    let me = std::process::id();
    let mut all: Vec<(u32, u32)> = Vec::new(); // (pid, ppid)
    unsafe {
        if let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
            let mut e = PROCESSENTRY32W::default();
            e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            if Process32FirstW(snap, &mut e).is_ok() {
                loop {
                    all.push((e.th32ProcessID, e.th32ParentProcessID));
                    if Process32NextW(snap, &mut e).is_err() {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snap);
        }
    }
    // 广度优先收集子孙进程
    let mut tree = vec![me];
    let mut i = 0;
    while i < tree.len() {
        let parent = tree[i];
        for (pid, ppid) in &all {
            if *ppid == parent && !tree.contains(pid) {
                tree.push(*pid);
            }
        }
        i += 1;
    }
    let total: u64 = tree.iter().map(|p| proc_mem_mb(*p)).sum();
    (total, tree.len() as u32)
}

/// 首次改名启动时把旧日志复制到新日志；旧文件保留，回滚不丢历史。
fn migrate_legacy_log(root: &PathBuf) {
    let dir = root.join("data").join("logs");
    let new = dir.join(brand::LOG_FILE);
    let old = dir.join(brand::LEGACY_LOG_FILE);
    if new.exists() || !old.exists() {
        return;
    }
    if std::fs::copy(&old, &new).is_ok() {
        let _ = append_log(
            root,
            &format!(
                "[{}] [rebrand] migrated log from {}",
                now_cn().0,
                brand::LEGACY_LOG_FILE
            ),
        );
    }
}

pub(crate) const OFFLINE_FINAL_THREADS: i32 = 8;
/// 非预览上屏：TSF 输入法提交为主；失败且开启失败回退时才走剪贴板粘贴，不再逐字模拟打字。
fn deliver_ime_primary(
    text: &str,
    target: isize,
    root: &PathBuf,
    fallback: bool,
) -> anyhow::Result<()> {
    if crate::ime_delivery::try_ime_deliver(text, target, root) {
        return Ok(());
    }
    if !fallback {
        anyhow::bail!("输入法式上屏不可用，且未开启失败回退");
    }
    output::paste_text(text)
}

/// 预览定稿真实上屏：TSF 输入法提交为主，失败才走既有兼容回退（不模拟逐字打字）。
fn deliver_preview_text(
    text: &str,
    target: isize,
    root: &PathBuf,
    fallback: bool,
) -> (bool, String) {
    let fg = caret::foreground_hwnd();
    let _ = append_log(
        root,
        &format!(
            "[{}] [preview] paste {}字 target={} fg={} {} {}",
            now_cn().0,
            text.chars().count(),
            caret::hwnd_info(target),
            caret::hwnd_info(fg),
            caret::focus_info(target),
            caret::modifier_state()
        ),
    );
    if target != 0 && fg != target {
        let _ = output::copy_text(text);
        return (false, "已复制 · 前台已切换".into());
    }
    let res = if crate::ime_delivery::try_ime_deliver(text, target, root) {
        Ok(())
    } else if !fallback {
        return (false, "输入法式上屏不可用（已关闭失败回退）".into());
    } else {
        let focus = caret::focus_hwnd(target).unwrap_or(0);
        if focus != 0 {
            output::paste_to_control(text, focus)
        } else {
            output::paste_text(text)
        }
    };
    match res {
        Ok(()) => (true, "已发送".into()),
        Err(e) => (false, format!("粘贴失败：{e}")),
    }
}

fn append_log(root: &PathBuf, line: &str) -> std::io::Result<()> {
    use std::io::Write;
    let dir = root.join("data").join("logs");
    std::fs::create_dir_all(&dir)?;
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(brand::LOG_FILE))?;
    writeln!(f, "{line}")
}

fn log_cfg_error(root: &PathBuf, tag: &str, e: &anyhow::Error) {
    let _ = append_log(root, &format!("[{}] [config] {}失败：{e}", now_cn().0, tag));
}

fn log_cfg_error_text(root: &PathBuf, tag: &str, e: &str) {
    let _ = append_log(root, &format!("[{}] [config] {}失败：{e}", now_cn().0, tag));
}

fn pick_folder() -> Option<String> {
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::{
        SHBrowseForFolderW, SHGetPathFromIDListW, BIF_NEWDIALOGSTYLE, BROWSEINFOW,
    };
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let mut title: Vec<u16> = "选择模型目录\0".encode_utf16().collect();
        let mut bi = BROWSEINFOW::default();
        bi.lpszTitle = windows::core::PCWSTR(title.as_mut_ptr());
        bi.ulFlags = BIF_NEWDIALOGSTYLE;
        let pidl = SHBrowseForFolderW(&bi);
        if pidl.is_null() {
            return None;
        }
        let mut buf = [0u16; 260];
        let ok = SHGetPathFromIDListW(pidl, &mut buf);
        windows::Win32::System::Com::CoTaskMemFree(Some(pidl as *const _));
        if ok.as_bool() {
            Some(
                String::from_utf16_lossy(&buf)
                    .trim_end_matches('\0')
                    .to_string(),
            )
        } else {
            None
        }
    }
}

/// 自检用：读取 PCM WAV（16/32-bit int 或 32-bit float），混合为单声道。
/// 只服务 `--bar-wav-test`，不做重采样；process_utterance 内部统一转 16k。
fn read_wav_mono(path: &std::path::Path) -> anyhow::Result<(Vec<f32>, u32)> {
    use anyhow::{bail, Context};
    let b = std::fs::read(path).with_context(|| format!("读取 WAV 失败: {}", path.display()))?;
    if b.len() < 44 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        bail!("不是 RIFF/WAVE 文件");
    }
    let mut pos = 12usize;
    let mut fmt: Option<(u16, u16, u32, u16)> = None;
    while pos + 8 <= b.len() {
        let id = &b[pos..pos + 4];
        let size = u32::from_le_bytes([b[pos + 4], b[pos + 5], b[pos + 6], b[pos + 7]]) as usize;
        let body = pos + 8;
        let end = body.saturating_add(size).min(b.len());
        if id == b"fmt " && size >= 16 && body + 16 <= b.len() {
            let tag = u16::from_le_bytes([b[body], b[body + 1]]);
            let ch = u16::from_le_bytes([b[body + 2], b[body + 3]]);
            let rate = u32::from_le_bytes([b[body + 4], b[body + 5], b[body + 6], b[body + 7]]);
            let bits = u16::from_le_bytes([b[body + 14], b[body + 15]]);
            fmt = Some((tag, ch, rate, bits));
        } else if id == b"data" {
            let (tag, ch, rate, bits) = fmt.ok_or_else(|| anyhow::anyhow!("WAV 缺少 fmt 块"))?;
            let ch = ch.max(1) as usize;
            let mut out = Vec::with_capacity((end - body) / 2);
            let frame = match (tag, bits) {
                (1, 16) => 2 * ch,
                (1, 32) => 4 * ch,
                (3, 32) => 4 * ch,
                _ => bail!("暂不支持 WAV 编码 tag={tag} bits={bits}"),
            };
            let mut i = body;
            while i + frame <= end {
                let mut acc = 0f32;
                for c in 0..ch {
                    let o = i + c * (frame / ch);
                    let v = match (tag, bits) {
                        (1, 16) => i16::from_le_bytes([b[o], b[o + 1]]) as f32 / 32768.0,
                        (1, 32) => {
                            i32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) as f32
                                / 2_147_483_648.0
                        }
                        (3, 32) => f32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]),
                        _ => 0.0,
                    };
                    acc += v;
                }
                out.push(acc / ch as f32);
                i += frame;
            }
            if out.is_empty() {
                bail!("WAV 没有采样");
            }
            return Ok((out, rate));
        }
        pos = end + (size & 1);
    }
    bail!("WAV 缺少 data 块")
}

fn set_eco_qos(on: bool) -> bool {
    use windows::Win32::System::Threading::{
        GetCurrentProcess, ProcessPowerThrottling, SetProcessInformation,
        PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        PROCESS_POWER_THROTTLING_STATE,
    };
    let state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        StateMask: if on {
            PROCESS_POWER_THROTTLING_EXECUTION_SPEED
        } else {
            0
        },
    };
    unsafe {
        SetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            &state as *const _ as *const core::ffi::c_void,
            std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        )
        .is_ok()
    }
}

pub(crate) fn now_cn() -> (String, String) {
    // 用系统本地时间，避免 UI 本地日期与后端硬编码 UTC+8 在非东八区错位。
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    (
        format!("{:02}:{:02}:{:02}", t.wHour, t.wMinute, t.wSecond),
        format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn purge_legacy_audio_removes_only_old_recordings() {
        let dir = std::env::temp_dir().join(format!("voicelet-purge-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for f in [
            "last.wav",
            "pipeline.wav",
            "rejected-7.wav",
            "rejected-7.json",
            "seg-1-0.wav",
            "long-1-0.wav",
        ] {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        for f in ["history.jsonl", "config.json.bak", "notes.txt"] {
            std::fs::write(dir.join(f), b"keep").unwrap();
        }
        purge_legacy_audio_in_dir(&dir);
        for f in [
            "last.wav",
            "pipeline.wav",
            "rejected-7.wav",
            "rejected-7.json",
            "seg-1-0.wav",
            "long-1-0.wav",
        ] {
            assert!(!dir.join(f).exists(), "{f} should be removed");
        }
        for f in ["history.jsonl", "config.json.bak", "notes.txt"] {
            assert!(dir.join(f).exists(), "{f} should stay");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// S1.1 App 级黑盒表征测试：在无窗口、无音频、无 WebView 的进程内构造真实 App，
/// 直接驱动命令分发与事件循环判定，钉住拆分 main.rs 前的行为。
/// 只作重构安全网（开发辅助），不替代 §十四 的录屏实测验收。
#[cfg(test)]
mod app_characterization {
    use super::*;
    use std::sync::mpsc::Receiver;

    static APP_CHAR_LOCK: Mutex<()> = Mutex::new(());

    struct Harness {
        app: App,
        rx: Receiver<Cmd>,
        root: PathBuf,
        _lock: std::sync::MutexGuard<'static, ()>,
    }

    impl Drop for Harness {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    impl Harness {
        fn new(tag: &str) -> Self {
            Self::with_settings(tag, |_| {})
        }

        fn with_settings(tag: &str, tweak: impl FnOnce(&mut config::Settings)) -> Self {
            let lock = APP_CHAR_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            // 进程级全局量：每个夹具开始时复位，测试之间互不污染。
            AUTO_MODE.store(false, AO::SeqCst);
            SAYALL_MODE.store(false, AO::SeqCst);
            HK_VK.store(0, AO::SeqCst);
            HK_MODS.store(0, AO::SeqCst);
            HK_HOLD.store(true, AO::SeqCst);
            HK_DOWN.store(false, AO::SeqCst);
            HK_MODIFIER_ONLY.store(true, AO::SeqCst);
            HK_OTHER_KEY.store(false, AO::SeqCst);
            HK_STARTED.store(false, AO::SeqCst);
            REC_FROM_HOTKEY.store(false, AO::SeqCst);
            HK_RELEASE_TICKS.store(0, AO::SeqCst);
            REC_TICKS.store(0, AO::SeqCst);
            HK_OTHER_CANCEL_MS.store(0, AO::SeqCst);
            HK_REC_ID.store(0, AO::SeqCst);
            HK_OTHER_REC_ID.store(0, AO::SeqCst);
            HK_OTHER_OUTSIDE_LOGGED.store(false, AO::SeqCst);
            AUTO_LAST_START_MS.store(0, AO::SeqCst);
            ORB_SEQ.store(0, AO::SeqCst);
            DOWNLOAD_ACTIVE.store(false, AO::SeqCst);
            DOWNLOAD_CANCEL.store(false, AO::SeqCst);

            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let root = std::env::temp_dir().join(format!(
                "voicelet-app-char-{}-{}-{}",
                std::process::id(),
                tag,
                nanos
            ));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join("data")).unwrap();

            let mut cfg = config::Config::default();
            cfg.onboarded = true;
            cfg.settings.desktop_bar = false;
            cfg.settings.desktop_preview = false;
            cfg.settings.preload_models = false;
            cfg.settings.compute = "cpu".into();
            cfg.settings.mode = "hold".into();
            cfg.settings.sayall_mode = false;
            cfg.settings.dev = String::new();
            tweak(&mut cfg.settings);
            cfg.ensure_builtin_packs();

            let (tx, rx) = mpsc::channel::<Cmd>();
            let (tx_typing, _rx_typing) = mpsc::channel::<String>();
            let offline =
                offline_worker::Client::spawn("sensevoice", &root, &root, &root.join("models"), 1);
            let shared = Arc::new(Shared {
                root: root.clone(),
                program_root: root.clone(),
                preflight: preflight::Report {
                    ok: true,
                    root: root.display().to_string(),
                    data_root: root.display().to_string(),
                    model_root: root.join("models").display().to_string(),
                    installed: false,
                    exe_root: root.display().to_string(),
                    os: "test".into(),
                    webview2: None,
                    free_gb: 0.0,
                    devices: Vec::new(),
                    sayall: false,
                    checks: Vec::new(),
                },
                cfg: Mutex::new(cfg),
                packs: Mutex::new(Vec::new()),
                rec: Mutex::new(None),
                rec_active: AtomicBool::new(false),
                rec_busy: AtomicBool::new(false),
                offline,
                gpu: compute::GpuPipeline::spawn(),
                tx_typing,
                tx_cmd: tx.clone(),
                sayall_tx: Mutex::new(None),
                sayall_stop: Mutex::new(None),
                sayall_ring: Mutex::new(sayall::SayallRing::new()),
            });
            let (asr_tx, asr_rx) = mpsc::channel::<QueuedUtterance>();
            // 夹具不消费识别队列；保留接收端避免 send 意外失败改变分支。
            std::mem::forget(asr_rx);
            let app = App {
                shared,
                tx,
                asr_tx,
                asr_pending: Arc::new(AtomicUsize::new(0)),
                pending_pastes: VecDeque::new(),
                pending_paste_seqs: HashSet::new(),
                window: None,
                webview: None,
                bar: None,
                orb: None,
                stream: None,
                bar_id: None,
                bar_test: false,
                bar_flow_test: false,
                bar_flow_step: 0,
                bar_flow_at: None,
                bar_wav_test: None,
                overlay_test: None,
                type_test: false,
                start_hidden: false,
                start_page: None,
                bar_test_until: None,
                tray: None,
                tray_rec_item: None,
                tray_toggle_at: None,
                tray_dbl_until: None,
                rec_phys_seen: false,
                rec_watch_off_logged: false,
                release_stop_at: None,
                release_voice_seen: false,
                mem_next: None,
                gpu_seen: 0,
                level_next: None,
                orb_drag_base: None,
                live: None,
                final_slot: Arc::new(std::sync::Mutex::new(None)),
                preview_seq: 0,
                last_preview: String::new(),
                preview_armed_at: None,
                preview_engine_ok: None,
                preview_final_text: String::new(),
                preview_send_started: false,
                preview_pasted: false,
                preview_target: 0,
                preview_anim: "float".into(),
                preview_paste_result: None,
                preview_anim_done: false,
                preview_delivered: None,
                stop_at: None,
                preview_demo: false,
                session_hotwords: Vec::new(),
                rec_seq: 0,
                long: None,
            };
            Self {
                app,
                rx,
                root,
                _lock: lock,
            }
        }

        fn dispatch(&mut self, cmd: Cmd) -> AppFlow {
            self.app.dispatch(cmd)
        }

        fn log_text(&self) -> String {
            std::fs::read_to_string(self.root.join("data").join("logs").join(brand::LOG_FILE))
                .unwrap_or_default()
        }

        fn drain_rx(&mut self) -> Vec<Cmd> {
            let mut out = Vec::new();
            while let Ok(c) = self.rx.try_recv() {
                out.push(c);
            }
            out
        }
    }

    fn saved_config(root: &std::path::Path) -> config::Config {
        serde_json::from_str(&std::fs::read_to_string(root.join("config.json")).unwrap()).unwrap()
    }

    #[test]
    fn app_dispatch_exit_requests_loop_exit() {
        let mut h = Harness::new("exit");
        assert_eq!(h.dispatch(Cmd::Exit), AppFlow::Exit);
        assert_eq!(h.dispatch(Cmd::Log("hello".into())), AppFlow::Continue);
        assert_eq!(h.dispatch(Cmd::GetConfig), AppFlow::Continue);
        assert_eq!(h.dispatch(Cmd::Mem), AppFlow::Continue);
    }

    #[test]
    fn app_headless_initial_state_command_roundtrip() {
        let mut h = Harness::new("init");
        assert!(h.app.window.is_none() && h.app.webview.is_none() && h.app.tray.is_none());
        assert!(!h.app.shared.rec_active.load(AO::SeqCst));
        assert!(!h.app.shared.rec_busy.load(AO::SeqCst));
        assert_eq!(h.app.preview_seq, 0);
        assert_eq!(h.dispatch(Cmd::GetConfig), AppFlow::Continue);
        assert_eq!(h.dispatch(Cmd::GetModel), AppFlow::Continue);
        assert_eq!(h.dispatch(Cmd::GetPreviewModel), AppFlow::Continue);
        assert_eq!(h.dispatch(Cmd::ReregisterHotkey), AppFlow::Continue);
        assert!(h.log_text().contains("热键注册"));
    }

    #[test]
    fn app_dispatch_log_and_save_config_roundtrip() {
        let mut h = Harness::new("savecfg");
        h.dispatch(Cmd::Log("char-log-line".into()));
        assert!(h.log_text().contains("char-log-line"));
        assert!(h
            .app
            .shared
            .cfg
            .lock()
            .unwrap()
            .logs
            .iter()
            .any(|l| l.contains("char-log-line")));

        let mut c = h.app.shared.cfg.lock().unwrap().clone();
        c.settings.theme = "dark".into();
        c.settings.fuzzy = false;
        let body = serde_json::json!({"cmd": "saveConfig", "config": c}).to_string();
        assert_eq!(h.dispatch(Cmd::SaveConfig(body)), AppFlow::Continue);
        let saved = saved_config(&h.root);
        assert_eq!(saved.settings.theme, "dark");
        assert!(!saved.settings.fuzzy);
        assert!(
            !h.drain_rx()
                .iter()
                .any(|c| matches!(c, Cmd::ReregisterHotkey)),
            "热键/模式未变不应重装"
        );

        // 模式变化会发出热键重装命令（命令往返）。
        let mut c2 = h.app.shared.cfg.lock().unwrap().clone();
        c2.settings.mode = "toggle".into();
        let body2 = serde_json::json!({"cmd": "saveConfig", "config": c2}).to_string();
        h.dispatch(Cmd::SaveConfig(body2));
        assert!(h
            .drain_rx()
            .iter()
            .any(|c| matches!(c, Cmd::ReregisterHotkey)));
        assert_eq!(saved_config(&h.root).settings.mode, "toggle");

        // 无效 body：不改配置，记解析错误日志。
        h.dispatch(Cmd::SaveConfig("{}".into()));
        assert_eq!(saved_config(&h.root).settings.mode, "toggle");
        assert!(h.log_text().contains("解析前端配置"));
    }

    #[test]
    fn app_toggle_rec_stops_active_short_recording_as_silent() {
        let mut h = Harness::new("toggle-stop");
        h.app.shared.rec_active.store(true, AO::SeqCst);
        let seq_before = h.app.preview_seq;
        assert_eq!(h.dispatch(Cmd::ToggleRec), AppFlow::Continue);
        assert!(!h.app.shared.rec_active.load(AO::SeqCst));
        assert!(!h.app.shared.rec_busy.load(AO::SeqCst));
        assert_eq!(h.app.preview_seq, seq_before.wrapping_add(1));
        let log = h.log_text();
        assert!(log.contains("trigger StopRec"));
        assert!(log.contains("too-short-recording samples=0"));
        assert!(log.contains("[eco]"));
    }

    #[test]
    fn app_toggle_rec_busy_is_rejected_without_start() {
        let mut h = Harness::new("toggle-busy");
        h.app.shared.rec_busy.store(true, AO::SeqCst);
        assert_eq!(h.dispatch(Cmd::ToggleRec), AppFlow::Continue);
        assert!(h.app.shared.rec_busy.load(AO::SeqCst));
        assert!(!h.app.shared.rec_active.load(AO::SeqCst));
        assert!(!h.log_text().contains("trigger StartRec"));
    }

    #[test]
    fn app_start_rec_missing_model_is_rejected() {
        let mut h = Harness::new("nomodel");
        assert_eq!(h.dispatch(Cmd::StartRec), AppFlow::Continue);
        assert!(!h.app.shared.rec_active.load(AO::SeqCst));
        assert!(h.log_text().contains("StartRec rejected"));
        assert!(!h.log_text().contains("[rec] seq="));
    }

    #[test]
    fn app_start_rec_inside_release_window_continues_same_session() {
        let mut h = Harness::new("rearm");
        h.app.shared.rec_active.store(true, AO::SeqCst);
        h.app.release_stop_at =
            Some(std::time::Instant::now() + std::time::Duration::from_millis(800));
        h.app.release_voice_seen = true;
        HK_STARTED.store(true, AO::SeqCst);
        HK_HOLD.store(true, AO::SeqCst);

        assert_eq!(h.dispatch(Cmd::StartRec), AppFlow::Continue);
        assert!(REC_FROM_HOTKEY.load(AO::SeqCst));
        assert!(h.app.release_stop_at.is_none());
        assert!(!h.app.release_voice_seen);
        assert!(h.app.shared.rec_active.load(AO::SeqCst));
        assert!(h
            .log_text()
            .contains("松开确认期内再次按下 → 取消停止，继续录音"));
        assert!(!h.log_text().contains("trigger StartRec"));
    }

    #[test]
    fn app_release_rec_schedules_confirm_window_for_hotkey_and_sayall() {
        let mut h = Harness::new("release");
        h.app.shared.rec_active.store(true, AO::SeqCst);
        REC_FROM_HOTKEY.store(true, AO::SeqCst);
        HK_DOWN.store(true, AO::SeqCst);
        SAYALL_MODE.store(false, AO::SeqCst);
        let t0 = std::time::Instant::now();
        h.dispatch(Cmd::ReleaseRec);
        let due = h
            .app
            .release_stop_at
            .expect("hotkey release should schedule confirm");
        let ms = due.duration_since(t0).as_millis();
        assert!((900..=1100).contains(&ms), "ms={ms}");
        assert!(h.log_text().contains("松开确认 1000ms（SayAll续听=false"));

        // SayAll：宽限 8000ms
        h.app.release_stop_at = None;
        SAYALL_MODE.store(true, AO::SeqCst);
        let t1 = std::time::Instant::now();
        h.dispatch(Cmd::ReleaseRec);
        let due = h
            .app
            .release_stop_at
            .expect("sayall release should schedule confirm");
        let ms = due.duration_since(t1).as_millis();
        assert!((7900..=8100).contains(&ms), "ms={ms}");
        assert!(h.log_text().contains("SayAll续听=true"));

        // 不在录音：不排期并清掉热键去重状态
        h.app.release_stop_at = None;
        h.app.shared.rec_active.store(false, AO::SeqCst);
        HK_DOWN.store(true, AO::SeqCst);
        REC_FROM_HOTKEY.store(true, AO::SeqCst);
        h.dispatch(Cmd::ReleaseRec);
        assert!(h.app.release_stop_at.is_none());
        assert!(!HK_DOWN.load(AO::SeqCst));
        assert!(!REC_FROM_HOTKEY.load(AO::SeqCst));
    }

    #[test]
    fn app_hotkey_mode_and_auto_start_cooldown() {
        let mut h = Harness::new("hk");
        let hk = config::HotkeyCfg::default();
        apply_hotkey_mode(&hk, "hold", false);
        assert!(!AUTO_MODE.load(AO::SeqCst));
        assert!(HK_HOLD.load(AO::SeqCst));
        assert!(HK_MODIFIER_ONLY.load(AO::SeqCst));
        assert_eq!(HK_VK.load(AO::SeqCst) as u16, config::hotkey_vk(&hk).0);

        apply_hotkey_mode(&hk, "toggle", false);
        assert!(!HK_HOLD.load(AO::SeqCst));

        apply_hotkey_mode(&hk, "hold", true);
        assert!(AUTO_MODE.load(AO::SeqCst));
        assert_eq!(HK_VK.load(AO::SeqCst), 0);
        assert!(!HK_HOLD.load(AO::SeqCst));

        AUTO_MODE.store(false, AO::SeqCst);
        SAYALL_MODE.store(false, AO::SeqCst);
        // 先初始化 hk 时钟并让它走过 0ms，否则首次请求的 last=0 会被当成“从未请求过”。
        let _ = hk_now_ms();
        std::thread::sleep(std::time::Duration::from_millis(20));
        AUTO_LAST_START_MS.store(0, AO::SeqCst);
        assert!(auto_request_start(&h.app.tx));
        assert_eq!(h.drain_rx(), vec![Cmd::StartRec]);
        assert!(!auto_request_start(&h.app.tx), "冷却内第二次应被拒绝");
        assert!(h.drain_rx().is_empty());
    }

    #[test]
    fn app_tray_menu_and_window_toggle_mapping() {
        assert_eq!(tray_menu_cmd("open", false), Some(Cmd::ShowWindow));
        assert_eq!(tray_menu_cmd("rec", false), Some(Cmd::StartRec));
        assert_eq!(tray_menu_cmd("rec", true), Some(Cmd::StopRec));
        assert_eq!(
            tray_menu_cmd("hist", false),
            Some(Cmd::Eval("window.__mv && __mv.goPage('p-hist')".into()))
        );
        assert_eq!(tray_menu_cmd("exit", false), Some(Cmd::Exit));
        assert_eq!(tray_menu_cmd("unknown", false), None);

        assert!(window_toggle_should_hide(true, false));
        assert!(!window_toggle_should_hide(false, false));
        assert!(!window_toggle_should_hide(true, true));
        assert!(!window_toggle_should_hide(false, true));

        // 无窗口时主窗显示/隐藏命令仍完成节能同步并返回继续（不结束事件循环）。
        let mut h = Harness::new("win");
        assert_eq!(h.dispatch(Cmd::ShowWindow), AppFlow::Continue);
        assert_eq!(h.dispatch(Cmd::HideWindow), AppFlow::Continue);
        assert_eq!(h.dispatch(Cmd::WinClose), AppFlow::Continue);
        assert!(h.log_text().contains("[eco]"));
    }

    #[test]
    fn app_release_confirm_outcome_table() {
        assert_eq!(
            release_confirm_outcome(false, false),
            ReleaseConfirmOutcome::Clear
        );
        assert_eq!(
            release_confirm_outcome(false, true),
            ReleaseConfirmOutcome::Clear
        );
        assert_eq!(
            release_confirm_outcome(true, false),
            ReleaseConfirmOutcome::Stop
        );
        assert_eq!(
            release_confirm_outcome(true, true),
            ReleaseConfirmOutcome::RearmFakeUp
        );
    }

    #[test]
    fn app_preview_partial_and_finished_characterization() {
        let mut h = Harness::with_settings("preview", |s| {
            s.desktop_preview = true;
            s.desktop_bar = false;
            s.out = "clip".into();
        });
        h.app.preview_seq = 5;

        // 旧 seq 的 partial 被丢弃
        h.dispatch(Cmd::PreviewPartial {
            seq: 4,
            text: "旧句".into(),
            tokens: vec![],
            ts: vec![],
        });
        assert!(h.app.last_preview.is_empty());

        // 当前 seq 的 partial 被接受并记 first partial
        h.dispatch(Cmd::PreviewPartial {
            seq: 5,
            text: "你好世界".into(),
            tokens: vec!["你好".into(), "世界".into()],
            ts: vec![0.0, 0.5],
        });
        assert!(!h.app.last_preview.is_empty());
        assert!(h.log_text().contains("[preview] first partial seq=5"));

        h.dispatch(Cmd::PreviewFinished {
            seq: 5,
            text: "你好世界。".into(),
        });
        assert_eq!(h.app.last_preview, "你好世界。");
        let log = h.log_text();
        assert!(log.contains("[preview] finished seq=5"));
        assert!(log.contains("partial=hit"));
        assert!(log.contains("[preview] draft seq=5"));

        h.dispatch(Cmd::PreviewError {
            seq: 5,
            msg: "识别失败".into(),
        });
        assert!(h.log_text().contains("[preview] error seq=5 识别失败"));
    }

    #[test]
    fn app_preview_delivery_success_and_failure_branches() {
        let mut h = Harness::with_settings("preview-send", |s| {
            s.desktop_preview = true;
            s.desktop_bar = false;
            s.out = "clip".into();
        });

        // 成功分支：delivered 先到，send 动画完成后才落 ui done
        h.app.preview_seq = 9;
        h.app.preview_send_started = true;
        h.app.preview_anim_done = false;
        h.app.preview_final_text = "定稿".into();
        h.dispatch(Cmd::PreviewDelivered {
            seq: 9,
            ok: true,
            msg: "已上屏".into(),
            ms: 123,
        });
        assert_eq!(
            h.app.preview_paste_result,
            Some((true, "已上屏".to_string()))
        );
        assert!(h.app.preview_delivered.is_some());
        let log = h.log_text();
        assert!(log.contains("[preview] delivered seq=9 ok=true ms=123 已上屏"));
        assert!(!log.contains("[preview] ui done seq=9"));

        h.dispatch(Cmd::PreviewSendDone {
            anim: "float".into(),
        });
        let log = h.log_text();
        assert!(log.contains("[preview] anim done float"));
        assert!(log.contains("[preview] ui done seq=9 ok=true 已上屏"));
        assert!(h.app.preview_delivered.is_none());
        assert!(!h.app.preview_anim_done);

        // 失败分支：动画已完成，delivered 失败直接落 ui done
        h.app.preview_seq = 10;
        h.app.preview_send_started = true;
        h.app.preview_anim_done = true;
        h.app.preview_delivered = None;
        h.dispatch(Cmd::PreviewDelivered {
            seq: 10,
            ok: false,
            msg: "上屏失败".into(),
            ms: 5,
        });
        let log = h.log_text();
        assert!(log.contains("[preview] delivered seq=10 ok=false ms=5 上屏失败"));
        assert!(log.contains("[preview] ui done seq=10 ok=false 上屏失败"));
        assert_eq!(
            h.app.preview_paste_result,
            Some((false, "上屏失败".to_string()))
        );

        // 过期 seq 的 delivered 被忽略
        h.app.preview_delivered = None;
        h.dispatch(Cmd::PreviewDelivered {
            seq: 999,
            ok: true,
            msg: "旧句".into(),
            ms: 1,
        });
        assert!(h.app.preview_delivered.is_none());
        assert!(!h.log_text().contains("delivered seq=999"));
    }

    #[test]
    fn app_cancel_rec_stale_and_active_characterization() {
        let mut h = Harness::new("cancel");
        HK_REC_ID.store(7, AO::SeqCst);
        h.app.shared.rec_active.store(true, AO::SeqCst);
        h.dispatch(Cmd::CancelRec { rec_id: 6 });
        let log = h.log_text();
        assert!(log.contains("CancelRec 忽略（过期 rec_id=6 current=7）"));
        assert!(
            h.app.shared.rec_active.load(AO::SeqCst),
            "过期取消不能杀当前录音"
        );

        h.dispatch(Cmd::CancelRec { rec_id: 7 });
        let log = h.log_text();
        assert!(!h.app.shared.rec_active.load(AO::SeqCst));
        assert!(log.contains("active=true→已收尾"));
        assert!(h.app.release_stop_at.is_none());

        h.dispatch(Cmd::CancelRec { rec_id: 7 });
        assert!(h
            .log_text()
            .contains("active=false→忽略（录音已结束或未开始）"));
    }

    #[test]
    fn app_utterance_error_stale_and_silent_characterization() {
        let mut h = Harness::new("utterr");
        h.app.preview_seq = 5;

        h.dispatch(Cmd::UtteranceError {
            seq: 4,
            msg: "旧错误".into(),
            from_queue: false,
            silent: false,
        });
        let log = h.log_text();
        assert!(log.contains("suppressed (stale seq=4 current=5 active=false)"));
        assert_eq!(h.app.preview_seq, 5);

        h.dispatch(Cmd::UtteranceError {
            seq: 5,
            msg: "空结果".into(),
            from_queue: false,
            silent: true,
        });
        assert_eq!(h.app.preview_seq, 6);
        assert!(h.log_text().contains("ignored (silent): 空结果"));

        h.dispatch(Cmd::UtteranceError {
            seq: 6,
            msg: "没听清".into(),
            from_queue: false,
            silent: false,
        });
        assert!(h.log_text().contains("error: 没听清"));
    }

    #[test]
    fn app_rec_busy_done_returns_idle_and_syncs_eco() {
        let mut h = Harness::new("busydone");
        h.app.shared.rec_busy.store(true, AO::SeqCst);
        h.dispatch(Cmd::RecBusyDone);
        assert!(!h.app.shared.rec_busy.load(AO::SeqCst));
        let log = h.log_text();
        assert!(log.contains("busy=false"));
        assert!(log.contains("[eco]"));
    }
}
