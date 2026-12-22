//! 真实模型下载：官方 GitHub release（curl 下载 + 原生 bz2/tar 解压 + 必需文件校验）。
use anyhow::{anyhow, Context};
use serde::Serialize;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// 断点续传失败（源返回 200/不支持 Range）的标记；外层据此保留 .part、跳过该源。
pub const NO_RANGE_PREFIX: &str = "__NORANGE__:";
/// 卡死标记；外层不会再对同一源立刻重试，直接换源。
pub const STALL_PREFIX: &str = "__STALL__:";

/// curl 连续无增长超过该秒数就判定为卡死，杀掉并换源。
const STALL_SECS: u64 = 40;
/// 低于该速度持续 30 秒由 curl 主动退出（28），避免无限挂起。
const CURL_SPEED_LIMIT: &str = "1024";
const CURL_SPEED_TIME: &str = "30";

pub struct ModelSpec {
    pub engine: &'static str,
    pub name: &'static str,
    /// 是否有自研 GPU 引擎（当前只有 Qwen3-ASR 0.6B；其余始终 CPU）
    pub gpu: bool,
    pub url: &'static str,
    pub archive: &'static str,
    pub bytes: u64,
    pub sha256: &'static str,
    /// 相对模型目录必须存在的文件；全部存在才算可用。
    pub required: &'static [&'static str],
    /// 模型目录名里的唯一标记；SenseVoice / FireRed 的文件名相同，必须靠目录名区分。
    pub marker: &'static str,
    /// 长音频分块目标时长；0 = 不分块（流式预览）。
    pub segment_target_ms: u32,
    /// 单块硬上限；超过后必须切块。
    pub segment_max_ms: u32,
}

pub const SENSEVOICE_SPEC: ModelSpec = ModelSpec {
    engine: "sensevoice",
    name: "SenseVoice-Small",
    gpu: false,
    url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2025-09-09.tar.bz2",
    archive: "sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2025-09-09.tar.bz2",
    bytes: 165_783_878,
    sha256: "7305f7905bfcf77fa0b39388a313f3da35c68d971661a65475b56fb2162c8e63",
    required: &["model.int8.onnx", "tokens.txt"],
    marker: "sense-voice",
    segment_target_ms: 40_000,
    segment_max_ms: 48_000,
};

pub const QWEN_SPEC: ModelSpec = ModelSpec {
    engine: "qwen",
    name: "Qwen3-ASR-0.6B",
    gpu: true,
    url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-qwen3-asr-0.6B-int8-2026-03-25.tar.bz2",
    archive: "sherpa-onnx-qwen3-asr-0.6B-int8-2026-03-25.tar.bz2",
    bytes: 878_702_423,
    sha256: "393f8a14e2f5fb96746aaab342997a40641001fbd5bf9592a080a8329178ee96",
    required: &[
        "conv_frontend.onnx",
        "encoder.int8.onnx",
        "decoder.int8.onnx",
        "tokenizer/tokenizer_config.json",
        "tokenizer/vocab.json",
        "tokenizer/merges.txt",
    ],
    marker: "qwen3-asr",
    segment_target_ms: 15_000,
    segment_max_ms: 20_000,
};

/// FireRedASR2 CTC int8：比 AED 版快、体积小，官方 sherpa-onnx release 直接可用。
/// 实时预览专用的中英双语流式模型；不进入主引擎选择器。
pub const PREVIEW_SPEC: ModelSpec = ModelSpec {
    engine: "preview",
    name: "流式预览模型（中英 · 低延迟）",
    gpu: false,
    url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-x-asr-160ms-streaming-zipformer-transducer-zh-en-int8-2026-06-05.tar.bz2",
    archive: "sherpa-onnx-x-asr-160ms-streaming-zipformer-transducer-zh-en-int8-2026-06-05.tar.bz2",
    bytes: 134_370_008,
    sha256: "bdf2c0f2474d34bf479871b0f298c74a6f6bf15f24a492dc5401aa3041811915",
    required: &[
        "encoder.int8.onnx",
        "decoder.onnx",
        "joiner.int8.onnx",
        "tokens.txt",
    ],
    marker: "x-asr-160ms-streaming-zipformer-transducer-zh-en-int8",
    segment_target_ms: 0,
    segment_max_ms: 0,
};

pub const FIRERED_SPEC: ModelSpec = ModelSpec {
    engine: "firered",
    name: "FireRedASR2-CTC",
    gpu: false,
    url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-fire-red-asr2-ctc-zh_en-int8-2026-02-25.tar.bz2",
    archive: "sherpa-onnx-fire-red-asr2-ctc-zh_en-int8-2026-02-25.tar.bz2",
    bytes: 520_516_278,
    sha256: "1da8b737ecc5e29f36759a4460c754863e7c919a4ba325aea187331fbfc83274",
    required: &["model.int8.onnx", "tokens.txt"],
    marker: "fire-red-asr",
    segment_target_ms: 40_000,
    segment_max_ms: 48_000,
};

pub fn spec(engine: &str) -> Option<&'static ModelSpec> {
    match engine {
        "sensevoice" => Some(&SENSEVOICE_SPEC),
        "qwen" => Some(&QWEN_SPEC),
        "firered" => Some(&FIRERED_SPEC),
        "preview" => Some(&PREVIEW_SPEC),
        _ => None,
    }
}

/// 该引擎是否有可用的自研 GPU 管线；GPU 路由与界面都从这一处能力位读。
pub fn supports_gpu(engine: &str) -> bool {
    spec(engine).map(|s| s.gpu).unwrap_or(false)
}

#[derive(Debug, Serialize, Clone)]
pub struct DirCheck {
    pub ok: bool,
    pub engine: String,
    pub dir: String,
    pub missing: Vec<String>,
    pub ambiguous: Vec<String>,
}

/// 用户手动选目录：不要求目录名必须含官方 marker，但 SenseVoice/FireRed
/// 的文件名完全相同；没有 marker 时明确返回 ambiguous，不猜。
pub fn validate_dir(root: &Path) -> DirCheck {
    let mut qwen: Vec<PathBuf> = Vec::new();
    let mut sense: Vec<PathBuf> = Vec::new();
    let mut fire: Vec<PathBuf> = Vec::new();
    let mut unknown_sf: Vec<PathBuf> = Vec::new();

    for dir in walk_dirs(root, 2) {
        let name = dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let has = |spec: &ModelSpec| spec.required.iter().all(|r| dir.join(r).is_file());
        if has(&QWEN_SPEC) {
            qwen.push(dir.clone());
            continue;
        }
        if has(&SENSEVOICE_SPEC) {
            if name.contains(SENSEVOICE_SPEC.marker) {
                sense.push(dir.clone());
            } else if name.contains(FIRERED_SPEC.marker) {
                fire.push(dir.clone());
            } else {
                unknown_sf.push(dir.clone());
            }
        }
    }

    let mut engines = Vec::new();
    if !qwen.is_empty() {
        engines.push("qwen");
    }
    if !sense.is_empty() {
        engines.push("sensevoice");
    }
    if !fire.is_empty() {
        engines.push("firered");
    }
    if !unknown_sf.is_empty() && engines.is_empty() {
        return DirCheck {
            ok: false,
            engine: String::new(),
            dir: unknown_sf[0].display().to_string(),
            missing: Vec::new(),
            ambiguous: vec!["sensevoice".into(), "firered".into()],
        };
    }
    if engines.len() == 1 {
        let engine = engines[0];
        let dir = match engine {
            "qwen" => qwen[0].clone(),
            "sensevoice" => sense[0].clone(),
            _ => fire[0].clone(),
        };
        return DirCheck {
            ok: true,
            engine: engine.into(),
            dir: dir.display().to_string(),
            missing: Vec::new(),
            ambiguous: Vec::new(),
        };
    }
    if engines.len() > 1 {
        return DirCheck {
            ok: false,
            engine: String::new(),
            dir: root.display().to_string(),
            missing: Vec::new(),
            ambiguous: engines.iter().map(|s| (*s).to_string()).collect(),
        };
    }

    let missing = SENSEVOICE_SPEC
        .required
        .iter()
        .filter(|r| {
            !root.join(r).is_file() && !walk_dirs(root, 2).iter().any(|d| d.join(r).is_file())
        })
        .map(|s| (*s).to_string())
        .collect();
    DirCheck {
        ok: false,
        engine: String::new(),
        dir: root.display().to_string(),
        missing,
        ambiguous: Vec::new(),
    }
}

fn walk_dirs(root: &Path, depth: usize) -> Vec<PathBuf> {
    let mut out = vec![root.to_path_buf()];
    let mut frontier = vec![root.to_path_buf()];
    for _ in 0..depth {
        let mut next = Vec::new();
        for dir in frontier {
            if let Ok(rd) = std::fs::read_dir(&dir) {
                for e in rd.flatten() {
                    let p = e.path();
                    if p.is_dir() {
                        out.push(p.clone());
                        next.push(p);
                    }
                }
            }
        }
        frontier = next;
    }
    out
}

/// 在 root / 其下子目录里找满足该引擎必需文件的模型目录。
pub fn find_model(engine: &str, root: &Path) -> Option<PathBuf> {
    let spec = spec(engine)?;
    find_spec_dir(root, spec)
}

fn find_spec_dir(root: &Path, spec: &ModelSpec) -> Option<PathBuf> {
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let name = dir.file_name().and_then(|s| s.to_str()).unwrap_or("");
        if name.contains(spec.marker) && spec.required.iter().all(|r| dir.join(r).exists()) {
            return Some(dir);
        }
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                }
            }
        }
    }
    None
}

#[derive(Clone)]
pub struct Source {
    pub label: String,
    pub url: String,
    pub verify: bool,
    pub total: u64,
}

/// 官方 + 已验证可用的 GitHub 代理镜像。自动按顺序回退；UI 可手动选起始源。
pub fn sources(engine: &str) -> Vec<Source> {
    spec(engine).map(sources_for).unwrap_or_default()
}

fn sources_for(spec: &ModelSpec) -> Vec<Source> {
    let up = spec.engine.to_ascii_uppercase();
    if let Ok(url) = std::env::var(format!("MINIVOCO_{up}_URL")) {
        let total = std::env::var(format!("MINIVOCO_{up}_BYTES"))
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(spec.bytes);
        return vec![Source {
            label: "本地夹具".into(),
            url,
            verify: false,
            total,
        }];
    }
    let mut out = vec![Source {
        label: "GitHub 官方".into(),
        url: spec.url.into(),
        verify: true,
        total: spec.bytes,
    }];
    for (label, prefix) in [
        ("镜像 gh-proxy.com", "https://gh-proxy.com/"),
        ("镜像 ghproxy.net", "https://ghproxy.net/"),
    ] {
        out.push(Source {
            label: label.into(),
            url: format!("{prefix}{}", spec.url),
            verify: true,
            total: spec.bytes,
        });
    }
    out
}

pub fn ordered_sources(engine: &str, start: Option<usize>) -> Vec<Source> {
    spec(engine)
        .map(|s| ordered_for(s, start))
        .unwrap_or_default()
}

fn ordered_for(spec: &ModelSpec, start: Option<usize>) -> Vec<Source> {
    let list = sources_for(spec);
    let Some(start) = start else { return list };
    if list.is_empty() || start >= list.len() {
        return list;
    }
    let mut out = Vec::with_capacity(list.len());
    out.extend(list[start..].iter().cloned());
    out.extend(list[..start].iter().cloned());
    out
}

fn sha256_file(path: &Path) -> anyhow::Result<String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(format!("{:x}", h.finalize()))
}

/// bzip2 文件头固定为 "BZh"。代理返回 HTML 错误页时头部不是 BZh，必须丢弃，
/// 否则续传会把错误页拼进模型包，最后只得到一个看似下载完的坏包。
fn has_bz2_magic(path: &Path) -> bool {
    use std::io::Read;
    let Ok(mut f) = std::fs::File::open(path) else {
        return false;
    };
    let mut b = [0u8; 3];
    f.read_exact(&mut b).is_ok() && &b == b"BZh"
}

struct JobGuard(windows::Win32::Foundation::HANDLE);
impl JobGuard {
    fn attach(child: &std::process::Child) -> Option<Self> {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::System::JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
            SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        };
        unsafe {
            let job = CreateJobObjectW(None, windows::core::PCWSTR::null()).ok()?;
            let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            if SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const core::ffi::c_void,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
            .is_err()
            {
                let _ = windows::Win32::Foundation::CloseHandle(job);
                return None;
            }
            let process = windows::Win32::Foundation::HANDLE(child.as_raw_handle() as _);
            if AssignProcessToJobObject(job, process).is_err() {
                let _ = windows::Win32::Foundation::CloseHandle(job);
                return None;
            }
            Some(Self(job))
        }
    }
}
impl Drop for JobGuard {
    fn drop(&mut self) {
        let _ = unsafe { windows::Win32::Foundation::CloseHandle(self.0) };
    }
}

pub fn install(
    engine: &str,
    model_dir: &Path,
    source: &Source,
    progress: &mut dyn FnMut(u64, u64, &str),
    log: &mut dyn FnMut(&str),
    cancel: &std::sync::atomic::AtomicBool,
) -> anyhow::Result<PathBuf> {
    let spec = spec(engine).ok_or_else(|| anyhow!("未知引擎：{engine}"))?;
    install_spec(spec, model_dir, source, progress, log, cancel)
}

fn install_spec(
    spec: &ModelSpec,
    model_dir: &Path,
    source: &Source,
    progress: &mut dyn FnMut(u64, u64, &str),
    log: &mut dyn FnMut(&str),
    cancel: &std::sync::atomic::AtomicBool,
) -> anyhow::Result<PathBuf> {
    if let Some(dir) = find_spec_dir(model_dir, spec) {
        return Ok(dir);
    }
    let url = source.url.clone();
    let total_bytes = source.total;
    let source_label = source.label.clone();
    std::fs::create_dir_all(model_dir)
        .with_context(|| format!("创建模型目录失败：{}", model_dir.display()))?;
    let stage = model_dir.join(format!(".download-{}", spec.engine));
    std::fs::create_dir_all(&stage)?;
    let archive = stage.join(spec.archive);
    let part = stage.join("model.tar.bz2.part");
    let errlog = stage.join("curl.err");

    let mut archive_ready = None;
    if archive.exists() && archive.metadata().map(|m| m.len()).unwrap_or(0) >= 1_000_000 {
        if source.verify {
            let got = sha256_file(&archive)?;
            if got == spec.sha256 {
                archive_ready = Some(archive.clone());
                log(&format!(
                    "found verified archive {}, skip download",
                    archive.display()
                ));
            } else {
                log(&format!(
                    "found invalid archive {}; remove",
                    archive.display()
                ));
                let _ = std::fs::remove_file(&archive);
            }
        } else {
            archive_ready = Some(archive.clone());
            log(&format!(
                "found archive {}, skip download",
                archive.display()
            ));
        }
    }
    if archive_ready.is_none() {
        let mut resume = part.metadata().map(|m| m.len()).unwrap_or(0);
        if resume > 0 && resume < 3 {
            let _ = std::fs::remove_file(&part);
            resume = 0;
        } else if resume >= 3 && !has_bz2_magic(&part) {
            log(&format!(
                "partial {} is not bzip2 ({} bytes); discard",
                part.display(),
                resume
            ));
            let _ = std::fs::remove_file(&part);
            resume = 0;
        }
        if total_bytes > 0 && resume == total_bytes && has_bz2_magic(&part) {
            log(&format!(
                "part already complete at {resume} bytes, skip curl"
            ));
            std::fs::rename(&part, &archive)?;
            archive_ready = Some(archive.clone());
        } else {
            if total_bytes > 0 && resume > total_bytes {
                log(&format!(
                    "partial is larger than expected ({resume} > {total_bytes}); discard"
                ));
                let _ = std::fs::remove_file(&part);
                resume = 0;
            }
            if resume > 0 {
                log(&format!(
                    "resume {} from {} bytes source={}",
                    spec.name, resume, source_label
                ));
            } else {
                log(&format!(
                    "start {} source={} url={} total={}",
                    spec.name, source_label, url, total_bytes
                ));
            }
            let mut args = vec![
                "--location".to_string(),
                "--fail".to_string(),
                // 不使用 curl 自带 --retry：它在重试时会截断输出文件并从头写，
                // 断点会瞬间倒退；重试统一由上层带 --continue-at 续传。
                "--connect-timeout".to_string(),
                "12".to_string(),
                "--speed-limit".to_string(),
                CURL_SPEED_LIMIT.to_string(),
                "--speed-time".to_string(),
                CURL_SPEED_TIME.to_string(),
                // 内置源优先直连：失效的本地系统代理会让三源全部 curl 7。
                "--noproxy".to_string(),
                "*".to_string(),
                "--silent".to_string(),
                "--show-error".to_string(),
            ];
            if resume > 0 {
                args.push("--continue-at".into());
                args.push("-".into());
            }
            args.push("--output".into());
            args.push(part.display().to_string());
            args.push(url.clone());
            let start_msg = if resume > 0 {
                format!("继续下载模型…（{}）", source_label)
            } else {
                format!("连接下载源…（{}）", source_label)
            };
            progress(resume.min(total_bytes), total_bytes, &start_msg);
            let mut child = Command::new("curl.exe")
                .creation_flags(CREATE_NO_WINDOW)
                .args(&args)
                .stdout(Stdio::null())
                .stderr(Stdio::from(std::fs::File::create(&errlog)?))
                .spawn()
                .context("启动 curl.exe 失败（需要 Windows 10 自带 curl）")?;
            let job = JobGuard::attach(&child);
            log(&format!(
                "curl pid={} resume={} source={} job={} proxy=direct",
                child.id(),
                resume,
                source_label,
                job.is_some()
            ));
            let mut last_growth = std::time::Instant::now();
            let mut last_size = resume;
            let status = loop {
                if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(anyhow!("下载已取消；断点已保留 {}", part.display()));
                }
                let done = part.metadata().map(|m| m.len()).unwrap_or(0);
                if done > last_size {
                    last_size = done;
                    last_growth = std::time::Instant::now();
                } else if done < total_bytes
                    && last_growth.elapsed() >= std::time::Duration::from_secs(STALL_SECS)
                {
                    let _ = child.kill();
                    let _ = child.wait();
                    log(&format!(
                        "stalled at {} bytes for {}s; switch source",
                        done, STALL_SECS
                    ));
                    return Err(anyhow!(
                        "{}下载源 {} 超过 {} 秒没有进度，已切换；断点已保留 {}",
                        STALL_PREFIX,
                        source_label,
                        STALL_SECS,
                        part.display()
                    ));
                }
                let msg = if done == resume {
                    start_msg.clone()
                } else {
                    format!("下载 {}…（{}）", spec.name, source_label)
                };
                progress(done.min(total_bytes), total_bytes, &msg);
                if let Some(st) = child.try_wait()? {
                    break st;
                }
                std::thread::sleep(std::time::Duration::from_millis(400));
            };
            drop(job);
            if status.success() {
                // 继续走下面的完整性/魔数校验。
            } else {
                let code = status.code();
                let detail = std::fs::read_to_string(&errlog).unwrap_or_default();
                let detail = detail.trim().to_string();
                log(&format!(
                    "curl exit {:?} part={} source={} err={}",
                    code,
                    part.metadata().map(|m| m.len()).unwrap_or(0),
                    source_label,
                    detail
                ));
                if resume > 0 && (code == Some(33) || code == Some(36)) {
                    // 关键：不要删 .part。代理常见“冷缓存不支持 Range，热缓存才支持”，
                    // 删掉会把已下的几十 MB 全部浪费，还会在源之间反复从头下载。
                    log("source does not support resume; keep part and try next source");
                    return Err(anyhow!(
                        "{}下载源 {} 不支持断点续传；已保留断点 {}",
                        NO_RANGE_PREFIX,
                        source_label,
                        part.display()
                    ));
                }
                if code == Some(28) {
                    log("source too slow; keep part and switch source");
                    return Err(anyhow!(
                        "{}下载源 {} 速度过低（低于 1 KB/s 持续 30 秒），已停止；断点已保留 {}",
                        STALL_PREFIX,
                        source_label,
                        part.display()
                    ));
                }
                let code_text = code
                    .map(|c| c.to_string())
                    .unwrap_or_else(|| "未知".to_string());
                return Err(anyhow!(
                    "网络错误（curl {}），请检查网络/代理{}；保留断点 {}",
                    code_text,
                    if detail.is_empty() {
                        String::new()
                    } else {
                        format!("：{detail}")
                    },
                    part.display()
                ));
            }
            let size = part.metadata().map(|m| m.len()).unwrap_or(0);
            if size < 1_000_000 {
                let _ = std::fs::remove_file(&part);
                return Err(anyhow!("下载文件过小（{} 字节），已丢弃", size));
            }
            if !has_bz2_magic(&part) {
                let _ = std::fs::remove_file(&part);
                return Err(anyhow!(
                    "下载源 {} 返回的不是模型压缩包（bzip2 头校验失败），已丢弃并尝试下一个源",
                    source_label
                ));
            }
            if total_bytes > 0 && size != total_bytes {
                return Err(anyhow!(
                    "下载不完整（{} / {} 字节），保留断点 {}，可重试继续",
                    size,
                    total_bytes,
                    part.display()
                ));
            }
            std::fs::rename(&part, &archive)?;
            archive_ready = Some(archive.clone());
            log(&format!("download complete {} bytes", size));
        }
    }

    let archive = archive_ready.unwrap_or(archive);
    let size = archive.metadata().map(|m| m.len()).unwrap_or(0);
    if source.verify {
        let got = sha256_file(&archive)?;
        if got != spec.sha256 {
            let _ = std::fs::remove_file(&archive);
            return Err(anyhow!(
                "下载源 {} 校验失败（sha256 {}），已丢弃，尝试下一个源",
                source_label,
                &got[..12.min(got.len())]
            ));
        }
        log(&format!("sha256 ok {}", source_label));
    }
    progress(size, total_bytes.max(size), "解压模型…");
    log(&format!("extract {}", archive.display()));
    if let Err(e) = extract_bz2(&archive, &stage) {
        log(&format!("extract failed: {e}; remove archive for retry"));
        let _ = std::fs::remove_file(&archive);
        return Err(anyhow!("解压失败：{e}"));
    }

    let found = find_spec_dir(&stage, spec).ok_or_else(|| {
        let _ = std::fs::remove_file(&archive);
        anyhow!("完成解压但缺少必需文件：{}", spec.required.join("、"))
    })?;
    let name = found
        .file_name()
        .ok_or_else(|| anyhow!("模型目录名异常"))?
        .to_owned();
    let target = model_dir.join(name);
    if target.exists() {
        let bak = model_dir.join(format!(
            ".old-{}-{}",
            spec.engine,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0)
        ));
        std::fs::rename(&target, &bak).ok();
    }
    std::fs::rename(&found, &target)?;
    let _ = std::fs::remove_dir_all(&stage);
    if !spec.required.iter().all(|r| target.join(r).exists()) {
        return Err(anyhow!("安装后校验失败：{}", target.display()));
    }
    log(&format!("installed {} -> {}", spec.name, target.display()));
    progress(size, total_bytes.max(size), "模型校验通过");
    Ok(target)
}

/// 用 Rust 原生 bz2+tar 解压，避免依赖用户是否装了 Git GNU tar / 7-Zip，
/// 也绕开 Windows 自带 bsdtar 解 bz2 会卡死的问题。
fn extract_bz2(archive: &Path, stage: &Path) -> anyhow::Result<()> {
    let f = std::fs::File::open(archive)
        .with_context(|| format!("打开压缩包失败：{}", archive.display()))?;
    let decoder = bzip2::read::BzDecoder::new(f);
    let mut ar = tar::Archive::new(decoder);
    ar.unpack(stage)
        .with_context(|| format!("解压到 {} 失败", stage.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn official_source_has_mirror_fallbacks() {
        let list = sources("qwen");
        assert!(list.len() >= 3);
        assert_eq!(list[0].label, "GitHub 官方");
        assert!(list.iter().any(|s| s.label.contains("gh-proxy")));
        assert!(list[0].verify);
        assert!(list[0].total > 0);
    }

    #[test]
    fn ordered_sources_starts_at_selected_then_falls_back() {
        let list = ordered_sources("sensevoice", Some(1));
        assert_eq!(list[0].label, "镜像 gh-proxy.com");
        assert_eq!(list.len(), sources("sensevoice").len());
    }

    fn tmp_root(tag: &str) -> PathBuf {
        let n = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("voicelet-{tag}-{}-{n}", std::process::id()))
    }

    #[test]
    fn validate_dir_detects_sensevoice_by_marker() {
        let root = tmp_root("sense");
        let dir = root.join("sherpa-onnx-sense-voice-test");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("model.int8.onnx"), b"x").unwrap();
        std::fs::write(dir.join("tokens.txt"), b"x").unwrap();
        let c = validate_dir(&root);
        assert!(c.ok, "{c:?}");
        assert_eq!(c.engine, "sensevoice");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn validate_dir_rejects_unknown_sense_fire_name() {
        let root = tmp_root("unknown");
        let dir = root.join("my-model");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("model.int8.onnx"), b"x").unwrap();
        std::fs::write(dir.join("tokens.txt"), b"x").unwrap();
        let c = validate_dir(&root);
        assert!(!c.ok);
        assert!(c.ambiguous.contains(&"sensevoice".to_string()));
        assert!(c.ambiguous.contains(&"firered".to_string()));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn validate_dir_detects_qwen_layout() {
        let root = tmp_root("qwen");
        let dir = root.join("qwen3-asr-test");
        std::fs::create_dir_all(dir.join("tokenizer")).unwrap();
        for f in [
            "conv_frontend.onnx",
            "encoder.int8.onnx",
            "decoder.int8.onnx",
        ] {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        for f in ["tokenizer_config.json", "vocab.json", "merges.txt"] {
            std::fs::write(dir.join("tokenizer").join(f), b"x").unwrap();
        }
        let c = validate_dir(&root);
        assert!(c.ok, "{c:?}");
        assert_eq!(c.engine, "qwen");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn validate_dir_reports_missing_files() {
        let root = tmp_root("empty");
        std::fs::create_dir_all(&root).unwrap();
        let c = validate_dir(&root);
        assert!(!c.ok);
        assert!(c.missing.iter().any(|m| m.contains("model.int8.onnx")));
        let _ = std::fs::remove_dir_all(&root);
    }
}
