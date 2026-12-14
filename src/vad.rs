//! 轻量人声门禁：不引入外部 VAD 模型，用自适应噪声底 + 过零率 + 自相关浊音判断
//! “这段录音里到底有没有人在说话”。目标是阻止把底噪/键盘敲击/嗡声送给 ASR，
//! 不是做精确语音识别。
//!
//! 判据（30ms 帧 / 10ms hop，降到约 8k）：
//! - 噪声底 = 帧 RMS 的 15 分位；
//! - 阈值 = max(噪声底 * 1.8, 0.0025)；
//! - 浊音帧 = RMS > 阈值 && 过零率 < 0.22 && 60–400Hz 归一化自相关 > 0.45；
//! - 放行：voiced_ms >= 160ms；或短促但响度够的一句（voiced_ms >= 60 && peak >= 0.03 && active_ms >= 80）。

/// 门禁分析结果。trim 索引基于传入 `analyze` 的原始采样率。
#[derive(Debug, Clone)]
pub struct Gate {
    pub peak: f32,
    pub floor: f32,
    pub threshold: f32,
    pub active_ms: u32,
    pub voiced_ms: u32,
    pub trim_start: usize,
    pub trim_end: usize,
    pub max_corr: f32,
    pub accepted: bool,
}

impl Gate {
    /// 在原始采样上切出语音段（首尾各留约 200ms 余量）。
    pub fn trim<'a>(&self, samples: &'a [f32]) -> &'a [f32] {
        let start = self.trim_start.min(samples.len());
        let end = self.trim_end.min(samples.len()).max(start);
        &samples[start..end]
    }
}

/// 流式预览已经出了至少两个字，但离线 VAD 没判出浊音时，允许用整段音频再试一次。
/// 只救“预览确实听到、门禁过严”的情况，不救空音频/纯噪声。
pub fn preview_rescue(preview_text: &str, peak: f32) -> bool {
    peak >= 0.005
        && preview_text
            .trim()
            .chars()
            .filter(|c| !c.is_whitespace())
            .count()
            >= 2
}

/// 长音频切块点：`at` 是绝对采样索引；`forced=true` 表示没找到足够静音。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cut {
    pub at: usize,
    pub forced: bool,
}

/// 从 `from` 开始找下一块的切点：优先在 300ms 左右的非活跃（低 RMS）停留处切。
/// 只用于分块，不做识别；rate 可以是设备率，调用方负责重采样。
pub fn find_cut(
    samples: &[f32],
    rate: u32,
    from: usize,
    target_ms: u32,
    max_ms: u32,
    silence_ms: u32,
) -> Option<Cut> {
    if rate == 0 || from >= samples.len() || target_ms == 0 || max_ms <= target_ms {
        return None;
    }
    let win = ((rate as u64 * 30 / 1000).max(16)) as usize;
    let hop = ((rate as u64 * 10 / 1000).max(1)) as usize;
    let start_frame = from;
    let end = samples
        .len()
        .min(from + (rate as u64 * max_ms as u64 / 1000) as usize);
    if end.saturating_sub(start_frame) < (rate as u64 * target_ms as u64 / 1000) as usize {
        return None;
    }
    let mut rms = Vec::new();
    let mut s = start_frame;
    while s + win <= end {
        let seg = &samples[s..s + win];
        let v = (seg.iter().map(|x| x * x).sum::<f32>() / win as f32).sqrt();
        rms.push(v);
        s += hop;
    }
    if rms.is_empty() {
        return None;
    }
    let mut sorted = rms.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    // 切点找的是“相对停顿”，用 5 分位而不是门禁的 15 分位：
    // 长语音里静音可能不足 15%，15 分位会被浊音抬起来。
    let floor = sorted[((sorted.len() as f32 * 0.05) as usize).min(sorted.len() - 1)];
    let max_rms = *sorted.last().unwrap_or(&0.0);
    if max_rms <= 0.0 || floor > max_rms * 0.8 {
        return Some(Cut {
            at: end,
            forced: true,
        });
    }
    let threshold = (floor * 1.3).max(max_rms * 0.15).max(0.0025);
    let min_frames = ((silence_ms as usize) / 10).max(1);
    let target_frames = (target_ms as usize) / 10;
    let mut run_start = None;
    let mut run_len = 0usize;
    for (i, v) in rms.iter().enumerate() {
        let quiet = *v <= threshold;
        if quiet {
            if run_start.is_none() {
                run_start = Some(i);
                run_len = 0;
            }
            run_len += 1;
        } else {
            if i >= target_frames && run_len >= min_frames {
                let at = start_frame + (run_start.unwrap() + run_len / 2) * hop;
                return Some(Cut { at, forced: false });
            }
            run_start = None;
            run_len = 0;
        }
    }
    if let Some(rs) = run_start {
        if rms.len() >= target_frames && run_len >= min_frames {
            let at = start_frame + (rs + run_len / 2) * hop;
            return Some(Cut { at, forced: false });
        }
    }
    Some(Cut {
        at: end,
        forced: true,
    })
}

/// 分析一段 16k（或任意采样率）单声道音频。
pub fn analyze(samples: &[f32], rate: u32) -> Gate {
    let peak = samples.iter().fold(0f32, |m, v| m.max(v.abs()));
    if samples.len() < 80 || rate == 0 {
        return Gate {
            peak,
            floor: 0.0,
            threshold: 0.0,
            active_ms: 0,
            voiced_ms: 0,
            trim_start: 0,
            trim_end: samples.len(),
            max_corr: 0.0,
            accepted: false,
        };
    }

    // 降到约 8k：16k 按 2 点平均，其它按整数步长；只用于门禁，不用于识别。
    let step = ((rate as usize) / 8000).max(1);
    let sr = (rate as usize / step).max(4000);
    let mut y = Vec::with_capacity(samples.len() / step);
    let mut i = 0usize;
    while i + step <= samples.len() {
        let mut acc = 0f32;
        for j in 0..step {
            acc += samples[i + j];
        }
        y.push(acc / step as f32);
        i += step;
    }

    let win = (sr * 30 / 1000).max(16);
    let hop = (sr * 10 / 1000).max(1);
    let lag_min = (sr / 400).max(2);
    let lag_max = (sr / 60).min(win.saturating_sub(2));
    if y.len() < win || lag_max <= lag_min {
        return Gate {
            peak,
            floor: 0.0,
            threshold: 0.0,
            active_ms: 0,
            voiced_ms: 0,
            trim_start: 0,
            trim_end: samples.len(),
            max_corr: 0.0,
            accepted: false,
        };
    }

    struct Frame {
        rms: f32,
        zcr: f32,
        corr: f32,
    }
    let mut frames: Vec<Frame> = Vec::with_capacity(y.len() / hop + 1);
    let mut s = 0usize;
    while s + win <= y.len() {
        let seg = &y[s..s + win];
        let rms = (seg.iter().map(|v| v * v).sum::<f32>() / win as f32).sqrt();
        let mut crossings = 0usize;
        for k in 1..win {
            if (seg[k - 1] >= 0.0) != (seg[k] >= 0.0) {
                crossings += 1;
            }
        }
        let zcr = crossings as f32 / (win - 1) as f32;
        let mut corr = 0f32;
        // 只在可能有能量的帧上做自相关，省掉大段静音的 O(n*lags*win)。
        if rms > 0.0015 {
            for lag in lag_min..=lag_max {
                let n = win - lag;
                let mut xy = 0f32;
                let mut xx = 0f32;
                let mut yy = 0f32;
                for k in 0..n {
                    let a = seg[k];
                    let b = seg[k + lag];
                    xy += a * b;
                    xx += a * a;
                    yy += b * b;
                }
                let den = (xx * yy).sqrt();
                if den > 1e-12 {
                    let r = xy / den;
                    if r > corr {
                        corr = r;
                    }
                }
            }
        }
        frames.push(Frame { rms, zcr, corr });
        s += hop;
    }
    if frames.is_empty() {
        return Gate {
            peak,
            floor: 0.0,
            threshold: 0.0,
            active_ms: 0,
            voiced_ms: 0,
            trim_start: 0,
            trim_end: samples.len(),
            max_corr: 0.0,
            accepted: false,
        };
    }

    let mut sorted: Vec<f32> = frames.iter().map(|f| f.rms).collect();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let qi = ((sorted.len() as f32 * 0.15) as usize).min(sorted.len() - 1);
    let floor = sorted[qi];
    // 自适应阈值：稳态噪声/嗡声的噪声底≈自身 RMS，阈值会被抬到自身之上；
    // 语音有起伏，底噪低，阈值不会把语音主峰压掉。
    let threshold = (floor * 1.8).max(0.0025);

    let mut active = 0usize;
    let mut voiced = 0usize;
    let mut first_voiced: Option<usize> = None;
    let mut last_voiced = 0usize;
    let mut max_corr = 0f32;
    for (idx, f) in frames.iter().enumerate() {
        if f.corr > max_corr {
            max_corr = f.corr;
        }
        if f.rms > threshold {
            active += 1;
            if f.zcr < 0.22 && f.corr > 0.45 {
                voiced += 1;
                if first_voiced.is_none() {
                    first_voiced = Some(idx);
                }
                last_voiced = idx;
            }
        }
    }
    let voiced_ms = (voiced * hop * 1000 / sr) as u32;
    let active_ms = (active * hop * 1000 / sr) as u32;

    let pad = sr * 200 / 1000;
    let (trim_start, trim_end) = if let Some(first) = first_voiced {
        let start_y = (first * hop).saturating_sub(pad);
        let end_y = (last_voiced * hop + win + pad).min(y.len());
        (
            (start_y * step).min(samples.len()),
            (end_y * step).min(samples.len()),
        )
    } else {
        (0, samples.len())
    };

    Gate {
        peak,
        floor,
        threshold,
        active_ms,
        voiced_ms,
        trim_start,
        trim_end: trim_end.max(trim_start),
        max_corr,
        // 短促但有声的一句（如“好”“对”）常只有 60–150ms 浊音，只看 voiced_ms 会误拒；
        // 补一条“响度够 + 有活动 + 有点浊音”的旁路；白噪/敲击/嗡声峰值或浊音不够仍被拒。
        accepted: voiced_ms >= 160 || (voiced_ms >= 60 && peak >= 0.03 && active_ms >= 80),
    }
}

/// 只由语气词组成（允许空白和标点）的文本，用于短叹气/噪声的窄兜底。
pub fn filler_only(text: &str) -> bool {
    const FILLERS: &[char] = &['嗯', '呃', '啊', '哦', '唔', '诶', '哎', '唉', '呀'];
    let mut any = false;
    for c in text.chars() {
        if c.is_whitespace() || is_punct(c) {
            continue;
        }
        any = true;
        if !FILLERS.contains(&c) {
            return false;
        }
    }
    any
}

fn is_punct(c: char) -> bool {
    matches!(
        c,
        '，' | '。'
            | '！'
            | '？'
            | '、'
            | '；'
            | '：'
            | '…'
            | '~'
            | '～'
            | '—'
            | '-'
            | ','
            | '.'
            | '!'
            | '?'
            | ';'
            | ':'
            | '"'
            | '\''
            | '“'
            | '”'
            | '‘'
            | '’'
            | '（'
            | '）'
            | '('
            | ')'
            | '【'
            | '】'
            | '['
            | ']'
    )
}

/// 只读自检：生成确定性静音/噪声/敲击/嗡声/浊音，返回 (全通过, 报告)。
/// GUI 子系统的 stdout 不一定可见，调用方可把报告写到 --gate-out 文件。
pub fn selftest() -> (bool, String) {
    use std::fmt::Write as _;
    let rate = 16000u32;
    let mut report = String::new();
    let cases: Vec<(&str, Vec<f32>, bool)> = vec![
        ("silence-1.2s", synth_silence(rate, 1.2), false),
        ("white-2s", synth_white(rate, 2.0, 0.02, 7), false),
        ("clicks-2s", synth_clicks(rate, 2.0, 11), false),
        ("hum100-2s", synth_hum(rate, 2.0, 0.02, 100.0), false),
        ("voiced220-1.5s", synth_voiced(rate, 1.5, 220.0), true),
    ];
    let mut ok = true;
    for (name, samples, expect) in cases {
        let g = analyze(&samples, rate);
        let pass = g.accepted == expect;
        ok &= pass;
        let _ = writeln!(
            report,
            "GATE_CASE {} accepted={} expected={} voiced_ms={} active_ms={} floor={:.4} max_corr={:.2}",
            name, g.accepted, expect, g.voiced_ms, g.active_ms, g.floor, g.max_corr
        );
    }
    let filler_cases = [
        ("嗯", true),
        ("嗯。", true),
        ("嗯嗯", true),
        ("呃…", true),
        ("嗯，好的", false),
        ("你好", false),
        ("", false),
    ];
    for (text, expect) in filler_cases {
        let pass = filler_only(text) == expect;
        ok &= pass;
        let _ = writeln!(
            report,
            "GATE_FILLER {:?} filler={} expected={}",
            text,
            filler_only(text),
            expect
        );
    }
    (ok, report)
}

fn synth_silence(rate: u32, secs: f32) -> Vec<f32> {
    vec![0.0; (rate as f32 * secs) as usize]
}

fn synth_white(rate: u32, secs: f32, amp: f32, seed: u64) -> Vec<f32> {
    let mut s = seed;
    (0..(rate as f32 * secs) as usize)
        .map(|_| {
            s = s
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (((s >> 32) as f32 / 2147483648.0) - 1.0) * amp
        })
        .collect()
}

fn synth_clicks(rate: u32, secs: f32, seed: u64) -> Vec<f32> {
    let mut out = vec![0.0; (rate as f32 * secs) as usize];
    let mut s = seed;
    let step = (rate / 5) as usize;
    for start in (0..out.len()).step_by(step.max(1)) {
        for i in 0..(rate as usize * 15 / 1000).min(out.len() - start) {
            s = s
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let n = (((s >> 32) as f32 / 2147483648.0) - 1.0);
            out[start + i] = n * 0.4 * (-(i as f32) / (rate as f32 * 0.003)).exp();
        }
    }
    out
}

fn synth_hum(rate: u32, secs: f32, amp: f32, freq: f32) -> Vec<f32> {
    (0..(rate as f32 * secs) as usize)
        .map(|i| amp * (2.0 * std::f32::consts::PI * freq * i as f32 / rate as f32).sin())
        .collect()
}

fn synth_voiced(rate: u32, secs: f32, freq: f32) -> Vec<f32> {
    let n = (rate as f32 * secs) as usize;
    let lead = (rate as f32 * 0.15) as usize;
    let tail = (rate as f32 * 0.15) as usize;
    let end = n.saturating_sub(tail);
    let mut out = vec![0.0; n];
    for i in lead..end {
        out[i] = 0.2 * (2.0 * std::f32::consts::PI * freq * i as f32 / rate as f32).sin();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_and_noise_are_rejected() {
        let rate = 16000;
        assert!(!analyze(&synth_silence(rate, 1.2), rate).accepted);
        assert!(!analyze(&synth_white(rate, 2.0, 0.02, 7), rate).accepted);
        assert!(!analyze(&synth_clicks(rate, 2.0, 11), rate).accepted);
        assert!(!analyze(&synth_hum(rate, 2.0, 0.02, 100.0), rate).accepted);
    }

    #[test]
    fn voiced_signal_is_accepted() {
        let rate = 16000;
        let g = analyze(&synth_voiced(rate, 1.5, 220.0), rate);
        assert!(
            g.accepted,
            "voiced_ms={} active_ms={}",
            g.voiced_ms, g.active_ms
        );
        assert!(g.voiced_ms >= 160);
    }

    #[test]
    fn trim_removes_leading_and_trailing_silence() {
        let rate = 16000;
        let mut s = synth_silence(rate, 0.4);
        s.extend(synth_voiced(rate, 0.8, 220.0));
        s.extend(synth_silence(rate, 0.4));
        let g = analyze(&s, rate);
        assert!(g.accepted);
        assert!(g.trim_start >= (rate as usize * 150 / 1000));
        assert!(g.trim_end <= (rate as usize * 1600 / 1000));
        let trimmed = g.trim(&s);
        assert!(trimmed.len() < s.len());
        assert!(trimmed.len() > rate as usize / 2);
    }

    #[test]
    fn filler_only_is_narrow() {
        assert!(filler_only("嗯"));
        assert!(filler_only("嗯。"));
        assert!(filler_only("嗯嗯"));
        assert!(filler_only("呃…"));
        assert!(!filler_only("嗯，好的"));
        assert!(!filler_only("你好"));
        assert!(!filler_only(""));
    }

    #[test]
    fn quiet_speech_with_light_noise_still_passes() {
        let rate = 16000;
        let base = synth_voiced(rate, 1.2, 220.0);
        let noise = synth_white(rate, 1.2, 0.004, 3);
        let mixed: Vec<f32> = base
            .iter()
            .zip(noise.iter())
            .map(|(a, b)| a * 0.35 + b)
            .collect();
        let g = analyze(&mixed, rate);
        assert!(g.accepted, "voiced_ms={}", g.voiced_ms);
    }

    #[test]
    fn preview_rescue_only_for_real_text_and_peak() {
        assert!(preview_rescue("你好", 0.02));
        assert!(preview_rescue("300", 0.02));
        assert!(!preview_rescue("", 0.02));
        assert!(!preview_rescue("嗯", 0.02));
        assert!(!preview_rescue("你好", 0.001));
    }

    #[test]
    fn find_cut_prefers_a_natural_pause() {
        let rate = 16000;
        let mut samples = synth_voiced(rate, 8.0, 220.0);
        samples.extend_from_slice(&vec![0.0; rate as usize / 2]);
        samples.extend_from_slice(&synth_voiced(rate, 4.0, 220.0));
        let cut = find_cut(&samples, rate, 0, 6000, 12000, 300).unwrap();
        assert!(!cut.forced);
        let at_ms = cut.at as u32 * 1000 / rate;
        assert!((8000..=8700).contains(&at_ms), "at_ms={at_ms}");
    }

    #[test]
    fn find_cut_forces_at_max_without_a_pause() {
        let rate = 16000;
        let samples = synth_voiced(rate, 10.0, 220.0);
        let cut = find_cut(&samples, rate, 0, 6000, 8000, 300).unwrap();
        assert!(cut.forced);
        assert_eq!(cut.at, rate as usize * 8);
    }

    #[test]
    fn find_cut_ignores_short_audio() {
        let rate = 16000;
        let samples = synth_voiced(rate, 2.0, 220.0);
        assert!(find_cut(&samples, rate, 0, 6000, 12000, 300).is_none());
    }
}
