use crate::config::Hotword;
use pinyin::ToPinyinMulti;
use std::borrow::Cow;
use std::collections::HashMap;
use std::rc::Rc;

pub struct Change {
    pub from: String,
    pub to: String,
    pub layer: String,
    /// 来源：手动 / 自动学习 / 导入 / 词包:名@版 —— 用于日志和命中统计
    pub src: String,
}

// 近音声母/韵母表：只收常见混淆，避免把任何同韵的字都纠掉。
const INITIAL_GROUPS: &[&[&str]] = &[
    &["zh", "z"],
    &["ch", "c"],
    &["sh", "s"],
    &["n", "l"],
    &["f", "h"],
    &["r", "l"],
];
const FINAL_GROUPS: &[&[&str]] = &[
    &["an", "ang"],
    &["en", "eng"],
    &["in", "ing"],
    &["ian", "iang"],
    &["uan", "uang"],
    &["un", "uen"],
    &["v", "u"],
    &["o", "uo"],
];

const INITIALS: &[&str] = &[
    "zh", "ch", "sh", "b", "p", "m", "f", "d", "t", "n", "l", "g", "k", "h", "j", "q", "x", "r",
    "z", "c", "s", "y", "w",
];

#[derive(Default)]
struct PinyinCache {
    map: HashMap<char, Rc<Vec<String>>>,
}

impl PinyinCache {
    fn get(&mut self, c: char) -> Rc<Vec<String>> {
        if let Some(v) = self.map.get(&c) {
            return v.clone();
        }
        let v = Rc::new(pinyin_options(c));
        self.map.insert(c, v.clone());
        v
    }
}

struct PreparedHotword<'a> {
    word: &'a str,
    src: &'a str,
    chars: Vec<char>,
    py: Vec<Vec<String>>,
}

fn prepare_hotwords(hotwords: &[Hotword]) -> Vec<PreparedHotword<'_>> {
    hotwords
        .iter()
        .filter_map(|h| {
            let chars: Vec<char> = h.word.chars().collect();
            if !h.fuzzy || chars.len() < 2 || !chars.iter().all(|c| is_han(*c)) {
                return None;
            }
            let py = chars.iter().map(|c| pinyin_options(*c)).collect();
            Some(PreparedHotword {
                word: &h.word,
                src: &h.src,
                chars,
                py,
            })
        })
        .collect()
}

pub fn apply(text: &str, hotwords: &[Hotword], fuzzy: bool) -> (String, Vec<Change>) {
    let mut t = text.to_string();
    let mut changes = vec![];
    for h in hotwords {
        if h.wrong.is_empty() {
            continue;
        }
        if h.ci && h.wrong.is_ascii() {
            let (next, hits) = replace_ci(&t, &h.wrong, &h.word);
            if !hits.is_empty() {
                t = next.into_owned();
                for from in hits {
                    changes.push(Change {
                        from,
                        to: h.word.clone(),
                        layer: "词库".into(),
                        src: h.src.clone(),
                    });
                }
            }
        } else {
            let (next, hits) = replace_exact(&t, &h.wrong, &h.word);
            if hits > 0 {
                t = next.into_owned();
                changes.push(Change {
                    from: h.wrong.clone(),
                    to: h.word.clone(),
                    layer: "词库".into(),
                    src: h.src.clone(),
                });
            }
        }
    }
    if fuzzy {
        let prepared = prepare_hotwords(hotwords);
        let mut pinyin_cache = PinyinCache::default();
        let mut chars: Vec<char> = t.chars().collect();
        for h in prepared {
            let n = h.chars.len();
            if n > chars.len() {
                continue;
            }
            let mut out: Option<String> = None;
            let mut i = 0usize;
            while i < chars.len() {
                if i + n <= chars.len() {
                    let window = &chars[i..i + n];
                    if window.iter().all(|c| is_han(*c))
                        && window != h.chars.as_slice()
                        && window_matches(window, &h.chars, &h.py, &mut pinyin_cache)
                    {
                        if out.is_none() {
                            let mut s = String::with_capacity(t.len() + 8);
                            s.extend(&chars[..i]);
                            out = Some(s);
                        }
                        out.as_mut().unwrap().push_str(h.word);
                        changes.push(Change {
                            from: window.iter().collect(),
                            to: h.word.to_string(),
                            layer: "拼音".into(),
                            src: h.src.to_string(),
                        });
                        i += n;
                        continue;
                    }
                }
                if let Some(o) = out.as_mut() {
                    o.push(chars[i]);
                }
                i += 1;
            }
            if let Some(next) = out {
                t = next;
                chars = t.chars().collect();
            }
        }
    }
    (t, changes)
}

/// 常用缩写白名单：全大写时保留；其它全大写词转 Title Case。
const ACRONYMS: &[&str] = &[
    "AI", "API", "ASR", "CEO", "CLI", "CPU", "CSS", "CTO", "DLL", "DNS", "EXE", "GPU", "GUI",
    "HTML", "HTTP", "HTTPS", "ID", "IDE", "IP", "IT", "JPG", "JS", "JSON", "LLM", "MCP", "OCR",
    "OK", "OS", "PC", "PDF", "PNG", "PPT", "SDK", "SQL", "TTS", "TXT", "UI", "URI", "URL", "USB",
    "UX", "VPN", "WAV", "XML",
];

/// 小写输入时也能安全还原的缩写；去掉 IT/OK/ID/IP/PC/OS/CEO/CTO 这类普通词。
const LOWER_SAFE_ACRONYMS: &[&str] = &[
    "AI", "API", "ASR", "CLI", "CPU", "CSS", "DLL", "DNS", "EXE", "GPU", "GUI", "HTML", "HTTP",
    "HTTPS", "JPG", "JS", "JSON", "LLM", "MCP", "OCR", "PDF", "PNG", "PPT", "SDK", "SQL", "TTS",
    "TXT", "UI", "URI", "URL", "USB", "UX", "VPN", "WAV", "XML",
];

/// 内置专名规范写法（不依赖用户是否还保留热词）；与热词里的英文专名合并后统一做大小写还原。
const BUILTIN_CANONICAL: &[&str] = &[
    "DeepSeek Harness",
    "DeepSeek",
    "GitHub",
    "ChatGPT",
    "OpenAI",
    "Voicelet",
    "SayAll",
    "iPhone",
    "iPad",
    "macOS",
    "iOS",
    "YouTube",
    "WeChat",
];

fn lower_acronym(word: &str) -> Option<String> {
    let key = word.to_ascii_uppercase();
    let base = key.strip_suffix("'S").unwrap_or(&key);
    if !LOWER_SAFE_ACRONYMS.contains(&base) {
        return None;
    }
    let mut out = base.to_string();
    if key.len() > base.len() {
        out.push_str("'s");
    }
    Some(out)
}

/// 从用户词库/纠错词里取规范大小写写法（如 GitHub / Skill / Agent / DeepSeek Harness）。
/// 只收同时含大小写且为 ASCII 的词/短语；纯全大写缩写仍走 ACRONYMS 白名单。
pub fn canonical_names(hotwords: &[Hotword]) -> Vec<String> {
    let mut names: Vec<String> = BUILTIN_CANONICAL.iter().map(|s| s.to_string()).collect();
    for h in hotwords {
        let w = h.word.trim();
        if w.is_empty() || !w.is_ascii() {
            continue;
        }
        let has_upper = w.chars().any(|c| c.is_ascii_uppercase());
        let has_lower = w.chars().any(|c| c.is_ascii_lowercase());
        if has_upper
            && has_lower
            && w.chars()
                .all(|c| c.is_ascii_alphabetic() || c == ' ' || c == '-')
            && !names.iter().any(|n| n.eq_ignore_ascii_case(w))
        {
            names.push(w.to_string());
        }
    }
    // 长短句优先，避免短词先截断“DeepSeek Harness”。
    names.sort_by_key(|n| std::cmp::Reverse(n.len()));
    names
}

/// 把已识别文本中的指定专名/短语按词库里的规范大小写还原（不区分输入大小写）。
pub fn capitalize_english_words_for(text: &str, hotwords: &[Hotword]) -> String {
    let names = canonical_names(hotwords);
    capitalize_english_words_with(text, &names)
}

#[cfg(test)]
pub fn capitalize_english_words(text: &str) -> String {
    capitalize_english_words_with(text, &[])
}

/// 英文句首大小写：只有句首、换行后、句末标点后的第一个词大写；
/// 缩写白名单始终大写；混合大小写专名（GitHub/iPhone）保持；
/// `canonical` 里的词库专名不区分输入大小写统一还原为规范写法。
/// 跳过 URL/邮箱/代码/路径/数字/下划线/连字符。
pub fn capitalize_english_words_with(text: &str, canonical: &[String]) -> String {
    let chars: Vec<char> = text.chars().collect();
    let canonical_chars: Vec<(Vec<char>, &str)> = canonical
        .iter()
        .filter(|n| !n.is_empty())
        .map(|n| (n.chars().collect::<Vec<char>>(), n.as_str()))
        .collect();
    let mut out = String::with_capacity(text.len() + 4);
    let mut sentence_start = true;
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_alphabetic() {
            let start = i;
            let mut matched_canonical = false;
            for (name_chars, canonical_word) in &canonical_chars {
                let end = start + name_chars.len();
                if end > chars.len() {
                    continue;
                }
                let before_ok = start == 0
                    || !(chars[start - 1].is_ascii_alphanumeric() || chars[start - 1] == '_');
                let after_ok = end == chars.len()
                    || !(chars[end].is_ascii_alphanumeric() || chars[end] == '_');
                if !before_ok || !after_ok {
                    continue;
                }
                let same = chars[start..end].iter().zip(name_chars).all(|(a, b)| {
                    if a.is_ascii_alphabetic() {
                        a.eq_ignore_ascii_case(b)
                    } else {
                        a == b
                    }
                });
                if same && !cap_context_skip(&chars, start, end) {
                    out.push_str(canonical_word);
                    sentence_start = false;
                    i = end;
                    matched_canonical = true;
                    break;
                }
            }
            if matched_canonical {
                continue;
            }
            let mut j = i;
            while j < chars.len() {
                let ch = chars[j];
                if ch.is_ascii_alphabetic() {
                    j += 1;
                } else if ch == '\'' || ch == '’' {
                    j += 1;
                } else {
                    break;
                }
            }
            let end = j;
            let skipped = cap_context_skip(&chars, start, end);
            let word: String = chars[start..end].iter().collect();
            let letters: Vec<char> = word.chars().filter(|c| c.is_ascii_alphabetic()).collect();
            let all_upper = !letters.is_empty() && letters.iter().all(|c| c.is_ascii_uppercase());
            let all_lower = !letters.is_empty() && letters.iter().all(|c| c.is_ascii_lowercase());
            if skipped || letters.is_empty() {
                for ch in &chars[start..end] {
                    out.push(*ch);
                }
                i = end;
                continue;
            }
            if let Some(pronoun) = pronoun_case(&word) {
                out.push_str(&pronoun);
                sentence_start = false;
                i = end;
                continue;
            }
            if all_upper {
                let key = word.to_ascii_uppercase();
                let base = key.strip_suffix("'S").unwrap_or(&key);
                if ACRONYMS.contains(&key.as_str()) {
                    for ch in &chars[start..end] {
                        out.push(*ch);
                    }
                } else if ACRONYMS.contains(&base) && key.ends_with("'S") {
                    // API'S -> API's
                    let base_len = base.len();
                    for (k, ch) in word.chars().enumerate() {
                        if k < base_len {
                            out.push(ch.to_ascii_uppercase());
                        } else {
                            out.push(ch.to_ascii_lowercase());
                        }
                    }
                } else {
                    // HELLO -> Hello（句首） / hello（句中）
                    let mut first_letter = true;
                    for ch in &chars[start..end] {
                        if ch.is_ascii_alphabetic() {
                            if sentence_start && first_letter {
                                out.push(ch.to_ascii_uppercase());
                            } else {
                                out.push(ch.to_ascii_lowercase());
                            }
                            first_letter = false;
                        } else {
                            out.push(*ch);
                        }
                    }
                }
            } else if all_lower {
                if let Some(acronym) = lower_acronym(&word) {
                    out.push_str(&acronym);
                } else if sentence_start {
                    out.push(chars[start].to_ascii_uppercase());
                    for ch in &chars[start + 1..end] {
                        out.push(*ch);
                    }
                } else {
                    for ch in &chars[start..end] {
                        out.push(*ch);
                    }
                }
            } else {
                // 已混合大小写（GitHub/iPhone）保持
                for ch in &chars[start..end] {
                    out.push(*ch);
                }
            }
            sentence_start = false;
            i = end;
        } else {
            out.push(c);
            let ascii_end = matches!(c, '.' | '!' | '?')
                && chars
                    .get(i + 1)
                    .map(|n| n.is_whitespace() || matches!(n, '"' | '”' | '）' | ')' | ']'))
                    .unwrap_or(true);
            if ascii_end || matches!(c, '。' | '！' | '？' | '\n') {
                sentence_start = true;
            }
            i += 1;
        }
    }
    out
}

/// I / I'm / I've / I'll / I'd 始终大写，不按句首位置决定。
fn pronoun_case(word: &str) -> Option<String> {
    let up = word.to_ascii_uppercase().replace('’', "'");
    match up.as_str() {
        "I" => Some("I".into()),
        "I'M" => Some("I'm".into()),
        "I'VE" => Some("I've".into()),
        "I'LL" => Some("I'll".into()),
        "I'D" => Some("I'd".into()),
        _ => None,
    }
}

fn cap_context_skip(chars: &[char], start: usize, end: usize) -> bool {
    const BLOCKERS: &[char] = &[
        '@', '_', '/', '\\', ':', '=', '?', '&', '%', '#', '+', '-', '~', '|', '<', '>', '[', ']',
        '{', '}', '(', ')',
    ];
    if start > 0 {
        let p = chars[start - 1];
        if BLOCKERS.contains(&p) || p.is_ascii_digit() {
            return true;
        }
        // example.com 的 com：前一个 `.` 再前一个是字母 -> 域名，跳过。
        if p == '.' && start >= 2 && chars[start - 2].is_ascii_alphanumeric() {
            return true;
        }
    }
    if let Some(n) = chars.get(end) {
        if BLOCKERS.contains(n) || n.is_ascii_digit() {
            return true;
        }
        // example.com 的 example：后一个 `.` 再后一个是字母/数字 -> 域名，跳过。
        if *n == '.' {
            if let Some(n2) = chars.get(end + 1) {
                if n2.is_ascii_alphanumeric() {
                    return true;
                }
            }
        }
    }
    false
}

/// 纠错摘要，供日志与上屏结果展示（真实读取 from/to/layer）
pub fn summarize(changes: &[Change]) -> String {
    changes
        .iter()
        .map(|c| {
            let src = if c.src.is_empty() {
                "?"
            } else {
                c.src.as_str()
            };
            format!("[{}:{}]{}=>{}", c.layer, src, c.from, c.to)
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn is_han(c: char) -> bool {
    matches!(c, '\u{4e00}'..='\u{9fff}')
}

fn replace_exact<'a>(text: &'a str, wrong: &str, word: &str) -> (Cow<'a, str>, usize) {
    if wrong.is_empty() {
        return (Cow::Borrowed(text), 0);
    }
    // ASCII 热词（DSH / D S H / qwen 等）必须整词边界匹配，避免把 DSHX、xDSH 改坏。
    let ascii_bounded = wrong
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
        && wrong
            .chars()
            .last()
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
        && wrong.is_ascii();
    let mut out = String::with_capacity(text.len() + 8);
    let mut last = 0usize;
    let mut hits = 0usize;
    for (idx, _) in text.match_indices(wrong) {
        if ascii_bounded {
            let end = idx + wrong.len();
            let prev_word = idx > 0
                && (text.as_bytes()[idx - 1].is_ascii_alphanumeric()
                    || text.as_bytes()[idx - 1] == b'_');
            let next_word = end < text.len()
                && (text.as_bytes()[end].is_ascii_alphanumeric() || text.as_bytes()[end] == b'_');
            if prev_word || next_word {
                continue;
            }
        }
        out.push_str(&text[last..idx]);
        out.push_str(word);
        last = idx + wrong.len();
        hits += 1;
    }
    if hits == 0 {
        return (Cow::Borrowed(text), 0);
    }
    out.push_str(&text[last..]);
    (Cow::Owned(out), hits)
}

/// 大小写不敏感替换只用于纯 ASCII 热词，并要求整词边界，避免命中 said 里的 ai。
fn replace_ci<'a>(text: &'a str, wrong: &str, word: &str) -> (Cow<'a, str>, Vec<String>) {
    let lower = text.to_ascii_lowercase();
    let needle = wrong.to_ascii_lowercase();
    if needle.is_empty() {
        return (Cow::Borrowed(text), vec![]);
    }
    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut out = String::with_capacity(text.len() + 8);
    let mut last = 0usize;
    let mut hits = vec![];
    for (idx, _) in lower.match_indices(&needle) {
        let end = idx + wrong.len();
        if end > text.len() {
            break;
        }
        if idx > 0 && is_word(text.as_bytes()[idx - 1]) {
            continue;
        }
        if end < text.len() && is_word(text.as_bytes()[end]) {
            continue;
        }
        let matched = &text[idx..end];
        if matched == word {
            continue;
        }
        out.push_str(&text[last..idx]);
        out.push_str(word);
        hits.push(matched.to_string());
        last = end;
    }
    if hits.is_empty() {
        return (Cow::Borrowed(text), vec![]);
    }
    out.push_str(&text[last..]);
    (Cow::Owned(out), hits)
}

/// 热词拼音：空格分隔的首选读音，如“千问” => `qian wen`。
/// 只用于展示和拼音搜索；不参与 fuzzy 匹配的读音集合。
pub fn hotword_py(word: &str) -> String {
    let mut parts = Vec::new();
    for c in word.chars() {
        if !is_han(c) {
            continue;
        }
        if let Some(m) = c.to_pinyin_multi() {
            if let Some(p) = m.into_iter().next() {
                parts.push(normalize(p.plain()));
            }
        }
    }
    parts.join(" ")
}

fn pinyin_options(c: char) -> Vec<String> {
    c.to_pinyin_multi()
        .map(|m| {
            m.into_iter()
                .map(|p| normalize(p.plain()))
                .collect::<Vec<String>>()
        })
        .unwrap_or_default()
}

fn normalize(s: &str) -> String {
    // pinyin 0.10 的 plain 对 ü 输出 "lü"；统一成 v，和韵母表/split 保持一致。
    s.replace('ü', "v").replace("u:", "v")
}

fn split_syllable(s: &str) -> (&str, &str) {
    for init in INITIALS {
        if let Some(rest) = s.strip_prefix(init) {
            return (init, rest);
        }
    }
    ("", s)
}

fn in_group(groups: &[&[&str]], a: &str, b: &str) -> bool {
    a == b || groups.iter().any(|g| g.contains(&a) && g.contains(&b))
}

fn lev_le_one(a: &str, b: &str) -> bool {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.len().abs_diff(b.len()) > 1 {
        return false;
    }
    let (mut i, mut j, mut edits) = (0usize, 0usize, 0usize);
    while i < a.len() && j < b.len() {
        if a[i] == b[j] {
            i += 1;
            j += 1;
            continue;
        }
        edits += 1;
        if edits > 1 {
            return false;
        }
        if a.len() > b.len() {
            i += 1;
        } else if b.len() > a.len() {
            j += 1;
        } else {
            i += 1;
            j += 1;
        }
    }
    edits + (a.len() - i) + (b.len() - j) <= 1
}

fn syllable_cost(a: &str, b: &str) -> u8 {
    if a == b {
        return 0;
    }
    let (ia, fa) = split_syllable(a);
    let (ib, fb) = split_syllable(b);
    if in_group(INITIAL_GROUPS, ia, ib) && fa == fb {
        return 1;
    }
    if ia == ib && in_group(FINAL_GROUPS, fa, fb) {
        return 1;
    }
    if ia == ib && lev_le_one(fa, fb) {
        return 1;
    }
    if fa == fb && lev_le_one(ia, ib) {
        return 1;
    }
    if lev_le_one(a, b) && a.chars().count().min(b.chars().count()) >= 3 {
        return 1;
    }
    2
}

fn options_cost(pa: &[String], pb: &[String]) -> u8 {
    if pa.is_empty() || pb.is_empty() {
        return 2;
    }
    let mut best = 2;
    for x in pa {
        for y in pb {
            best = best.min(syllable_cost(x, y));
        }
    }
    best
}

fn window_matches(
    window: &[char],
    word: &[char],
    word_py: &[Vec<String>],
    cache: &mut PinyinCache,
) -> bool {
    if window.len() != word.len() || window.len() < 2 || word_py.len() != word.len() {
        return false;
    }
    let mut total = 0u8;
    for (i, a) in window.iter().enumerate() {
        let pa = cache.get(*a);
        let c = if *a == word[i] {
            0
        } else {
            options_cost(&pa, &word_py[i])
        };
        if c >= 2 {
            return false;
        }
        total = total.saturating_add(c);
    }
    let limit = if window.len() <= 3 { 1 } else { 2 };
    total <= limit
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hw(word: &str, wrong: &str) -> Hotword {
        Hotword {
            word: word.into(),
            wrong: wrong.into(),
            py: String::new(),
            src: "test".into(),
            ci: false,
            fuzzy: true,
        }
    }

    #[test]
    fn exact_wrong_is_replaced() {
        let (t, ch) = apply("前文很好", &[hw("千问", "前文")], false);
        assert_eq!(t, "千问很好");
        assert_eq!(ch.len(), 1);
    }

    #[test]
    fn exact_wrong_replaces_every_occurrence() {
        let (t, ch) = apply("前文好，前文妙", &[hw("千问", "前文")], false);
        assert_eq!(t, "千问好，千问妙");
        assert_eq!(ch.len(), 1);
    }

    fn hw_ci(word: &str, wrong: &str) -> Hotword {
        let mut h = hw(word, wrong);
        h.ci = true;
        h
    }

    #[test]
    fn hotword_py_has_full_and_initial_forms() {
        assert_eq!(hotword_py("千问"), "qian wen");
        assert_eq!(hotword_py("上班时间"), "shang ban shi jian");
        assert_eq!(hotword_py("GitHub"), "");
    }

    #[test]
    fn ci_hotword_replaces_case_variants() {
        let (t, ch) = apply("qwen QWEN Qwen", &[hw_ci("Qwen", "qwen")], false);
        assert_eq!(t, "Qwen Qwen Qwen");
        assert_eq!(ch.len(), 2);
    }

    #[test]
    fn ci_hotword_respects_word_boundaries() {
        let (t, ch) = apply(
            "said qwenx qwen and qwen's",
            &[hw_ci("Qwen", "qwen")],
            false,
        );
        assert_eq!(t, "said qwenx Qwen and Qwen's");
        assert_eq!(ch.len(), 2);
    }

    #[test]
    fn ci_off_keeps_case_variant() {
        let (t, ch) = apply("QWEN qwen", &[hw("Qwen", "qwen")], false);
        assert_eq!(t, "QWEN Qwen");
        assert_eq!(ch.len(), 1);
    }

    #[test]
    fn exact_ascii_hotword_respects_word_boundaries() {
        let hot = vec![hw("DeepSeek Harness", "DSH")];
        let (t, ch) = apply("用 DSH 和 dsh，不要改 DSHX、xDSH", &hot, false);
        assert_eq!(t, "用 DeepSeek Harness 和 dsh，不要改 DSHX、xDSH");
        assert_eq!(ch.len(), 1);
    }

    #[test]
    fn ci_does_not_rewrite_exact_form() {
        let (t, ch) = apply("Qwen", &[hw_ci("Qwen", "qwen")], false);
        assert_eq!(t, "Qwen");
        assert!(ch.is_empty());
    }

    #[test]
    fn correct_word_is_untouched() {
        let (t, ch) = apply("千问很好", &[hw("千问", "前文")], true);
        assert_eq!(t, "千问很好");
        assert!(ch.is_empty());
    }

    #[test]
    fn homophone_is_replaced_when_fuzzy_on() {
        let (t, ch) = apply("前文很好", &[hw("千问", "")], true);
        assert_eq!(t, "千问很好");
        assert_eq!(ch[0].layer, "拼音");
    }

    #[test]
    fn fuzzy_false_entry_is_exact_only() {
        let mut h = hw("千问", "前文");
        h.fuzzy = false;
        assert_eq!(apply("前文很好", &[h], true).0, "千问很好");
        let mut fuzzy_only = hw("千问", "");
        fuzzy_only.fuzzy = false;
        assert_eq!(apply("前文很好", &[fuzzy_only], true).0, "前文很好");
    }

    #[test]
    fn fuzzy_off_keeps_homophone() {
        let (t, ch) = apply("前文很好", &[hw("千问", "")], false);
        assert_eq!(t, "前文很好");
        assert!(ch.is_empty());
    }

    #[test]
    fn english_hotword_not_fuzzy_matched() {
        let (t, _) = apply("mini vovo", &[hw("MiniVoco", "")], true);
        assert_eq!(t, "mini vovo");
    }

    #[test]
    fn learned_candidate_chain_is_applied() {
        let (t, ch) = apply("放时间早上九点", &[hw("上班时间", "放时间")], true);
        assert_eq!(t, "上班时间早上九点");
        assert_eq!(ch[0].layer, "词库");
    }

    #[test]
    fn near_sound_final_is_replaced() {
        // 珀 po / 普 pu：声母相同，整音节距离 1
        let (t, ch) = apply("克里普很好", &[hw("克里珀", "")], true);
        assert_eq!(t, "克里珀很好");
        assert_eq!(ch[0].layer, "拼音");
    }

    #[test]
    fn heteronym_is_replaced() {
        // 长有 zhang/chang 两读，常 chang 应能命中
        let (t, _) = apply("常大以后", &[hw("长大", "")], true);
        assert_eq!(t, "长大以后");
    }

    #[test]
    fn unrelated_word_not_fuzzy_matched() {
        let (t, ch) = apply("今天天气不错", &[hw("苹果", "")], true);
        assert_eq!(t, "今天天气不错");
        assert!(ch.is_empty());
    }

    #[test]
    fn wrong_mapping_layer_wins_before_fuzzy() {
        let (t, ch) = apply("前文很好", &[hw("千问", "前文")], true);
        assert_eq!(t, "千问很好");
        assert_eq!(ch[0].layer, "词库");
    }

    #[test]
    fn english_sentence_case() {
        assert_eq!(capitalize_english_words("hello world"), "Hello world");
        assert_eq!(capitalize_english_words("hello. world"), "Hello. World");
        assert_eq!(capitalize_english_words("don't stop"), "Don't stop");
        assert_eq!(
            capitalize_english_words("你好 hello，world。hello."),
            "你好 Hello，world。Hello."
        );
        assert_eq!(capitalize_english_words("i am here"), "I am here");
        assert_eq!(
            capitalize_english_words("hello\nworld. next"),
            "Hello\nWorld. Next"
        );
    }

    #[test]
    fn english_lower_acronyms_canonicalize() {
        assert_eq!(capitalize_english_words("ppt"), "PPT");
        assert_eq!(capitalize_english_words("api html pdf"), "API HTML PDF");
        assert_eq!(capitalize_english_words("ppt's"), "PPT's");
        assert_eq!(capitalize_english_words("it ok"), "It ok");
        assert_eq!(capitalize_english_words("hello"), "Hello");
        assert_eq!(capitalize_english_words("GitHub iPhone"), "GitHub iPhone");
        assert_eq!(capitalize_english_words("i'm here"), "I'm here");
    }

    #[test]
    fn canonical_hotword_names_keep_case_for_github_skill_agent() {
        let names: Vec<String> = ["GitHub", "Skill", "Agent", "DeepSeek Harness"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(
            capitalize_english_words_with("GITHUB SKILL AGENT", &names),
            "GitHub Skill Agent"
        );
        assert_eq!(
            capitalize_english_words_with("用github和SKILL以及agent，DEEPSEEK HARNESS。", &names),
            "用GitHub和Skill以及Agent，DeepSeek Harness。"
        );
        // URL/域名上下文不误改
        assert_eq!(
            capitalize_english_words_with("github.com 和 GITHUB", &names),
            "github.com 和 GitHub"
        );
        // 词库边界：句中 skills 不匹配 Skill
        assert_eq!(
            capitalize_english_words_with("use skills", &names),
            "Use skills"
        );
        // 内置专名/技术缩写：热词为空时也保持规范大小写
        assert_eq!(
            capitalize_english_words_for("GITHUB VOICELET SAYALL MCP", &[]),
            "GitHub Voicelet SayAll MCP"
        );
    }

    #[test]
    fn english_sentence_case_skips_mixed_and_code() {
        assert_eq!(
            capitalize_english_words("GitHub iPhone API"),
            "GitHub iPhone API"
        );
        assert_eq!(capitalize_english_words("HELLO hello"), "Hello hello");
        assert_eq!(
            capitalize_english_words("visit https://example.com or mail a@b.com"),
            "Visit https://example.com or mail a@b.com"
        );
        assert_eq!(
            capitalize_english_words("foo_bar file.txt v1.2 1st"),
            "foo_bar file.txt v1.2 1st"
        );
        assert_eq!(capitalize_english_words("hello-world"), "hello-world");
    }

    #[test]
    fn english_all_caps_becomes_sentence_case() {
        assert_eq!(
            capitalize_english_words("HELLO MAER ARE YOU"),
            "Hello maer are you"
        );
        assert_eq!(capitalize_english_words("DON'T STOP"), "Don't stop");
        assert_eq!(capitalize_english_words("I AM"), "I am");
        assert_eq!(
            capitalize_english_words("USE THE API AND PDF"),
            "Use the API and PDF"
        );
        assert_eq!(capitalize_english_words("API'S CPU URL"), "API's CPU URL");
        assert_eq!(
            capitalize_english_words("THE TRIVBAL CHIEF"),
            "The trivbal chief"
        );
    }

    #[test]
    fn two_char_near_sound_is_conservative() {
        // 两个音节都不同则不应纠（避免大面积误伤）
        let (t, ch) = apply("香蕉很好", &[hw("苹果", "")], true);
        assert_eq!(t, "香蕉很好");
        assert!(ch.is_empty());
    }
}
