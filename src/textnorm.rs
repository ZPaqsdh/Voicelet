//! 本地文字后处理：按停顿/语义自动标点与断句、汉语数字转阿拉伯、空格/大小写整理。
//! 不依赖外部模型；所有步骤都是纯函数，便于自检与回归。

use crate::config::Hotword;
use crate::correct::{self, Change};

pub struct Opts {
    pub auto_punc: bool,
    pub arabic_num: bool,
    pub en_cap: bool,
    pub fuzzy: bool,
}

/// 完整后处理：raw ASR 文本 + tokens/timestamps + 设置。
/// 自动标点必须先于其它改写，保证 token 与文本对齐；之后才是口令/数字/大小写。
pub fn normalize(
    raw: &str,
    tokens: &[String],
    starts: &[f32],
    opts: &Opts,
    hotwords: &[Hotword],
) -> (String, Vec<Change>) {
    let mut text = raw.to_string();
    if opts.auto_punc {
        text = auto_punctuate(&text, tokens, starts);
        text = semantic_punct(&text);
    }
    text = collapse(&text);
    let (mut text, changes) = correct::apply(&text, hotwords, opts.fuzzy);
    if opts.arabic_num {
        text = arabic_numbers(&text);
    }
    text = normalize_spacing(&text);
    if opts.en_cap {
        text = correct::capitalize_english_words(&text);
    }
    if opts.auto_punc {
        text = ensure_final_punct(&text);
    }
    text = collapse(&text);
    (text, changes)
}

fn is_han(c: char) -> bool {
    matches!(c, '\u{4e00}'..='\u{9fff}')
}

fn is_cjk_punct(c: char) -> bool {
    matches!(
        c,
        '，' | '。'
            | '！'
            | '？'
            | '、'
            | '；'
            | '：'
            | '…'
            | '—'
            | '~'
            | '～'
            | '“'
            | '”'
            | '‘'
            | '’'
            | '（'
            | '）'
            | '【'
            | '】'
            | '《'
            | '》'
    )
}

fn is_ascii_punct(c: char) -> bool {
    matches!(
        c,
        ',' | '.' | '!' | '?' | ';' | ':' | '"' | '\'' | '(' | ')' | '[' | ']'
    )
}

fn is_punct(c: char) -> bool {
    is_cjk_punct(c) || is_ascii_punct(c)
}

fn is_sentence_end(c: char) -> bool {
    matches!(c, '。' | '！' | '？' | '.' | '!' | '?')
}

fn is_cn_digit(c: char) -> Option<u32> {
    Some(match c {
        '零' | '〇' => 0,
        '一' | '幺' => 1,
        '二' | '两' => 2,
        '三' => 3,
        '四' => 4,
        '五' => 5,
        '六' => 6,
        '七' => 7,
        '八' => 8,
        '九' => 9,
        _ => return None,
    })
}

fn is_cn_unit(c: char) -> bool {
    matches!(c, '十' | '百' | '千' | '万' | '亿')
}

fn is_cn_num(c: char) -> bool {
    is_cn_digit(c).is_some() || is_cn_unit(c) || c == '点' || c == '负'
}

fn is_num_like(c: char) -> bool {
    is_cn_num(c) || c.is_ascii_digit()
}

fn is_unit_after_number(c: char) -> bool {
    matches!(
        c,
        '点' | '分'
            | '秒'
            | '时'
            | '刻'
            | '年'
            | '月'
            | '日'
            | '号'
            | '个'
            | '只'
            | '条'
            | '张'
            | '次'
            | '天'
            | '岁'
            | '元'
            | '块'
            | '位'
            | '名'
            | '件'
            | '台'
            | '套'
            | '本'
            | '页'
            | '楼'
            | '层'
            | '斤'
            | '两'
            | '米'
            | '度'
            | '公'
            | '克'
            | '升'
            | '瓦'
            | '安'
            | '伏'
            | '欧'
            | '赫'
            | '帕'
            | '焦'
            | '卡'
            | '牛'
            | '平'
            | '立'
            | '英'
            | '摄'
            | '华'
            | '厘'
            | '毫'
            | '微'
            | '%'
    )
}

/// 单字“十/百/千/万/亿”只有在明确的数字语境里才转阿拉伯数字。
/// “千问、百度、千米、千克、十字、百姓、万能”里的单位字不是数字，必须原样保留。
fn fixed_unit_prefix(chars: &[char], start: usize, end: usize) -> bool {
    if end != start + 1 {
        return false;
    }
    let first = chars[start];
    let rest: String = chars[end..].iter().take(3).collect();
    match first {
        '千' => [
            "米", "克", "瓦", "卡", "赫", "焦", "牛", "伏", "欧", "帕", "字节", "乏",
        ]
        .iter()
        .any(|u| rest.starts_with(u)),
        '百' => rest.starts_with("帕"),
        _ => false,
    }
}

fn standalone_unit_allowed(chars: &[char], start: usize, end: usize) -> bool {
    if end != start + 1 || !is_cn_unit(chars[start]) {
        return true;
    }
    if start > 0 && chars[start - 1] == '第' {
        return true;
    }
    if fixed_unit_prefix(chars, start, end) {
        return false;
    }
    matches!(
        chars.get(end),
        Some(
            '年' | '月'
                | '日'
                | '天'
                | '岁'
                | '点'
                | '时'
                | '分'
                | '秒'
                | '个'
                | '次'
                | '元'
                | '块'
                | '人'
                | '位'
                | '名'
                | '件'
                | '台'
                | '套'
                | '本'
                | '页'
                | '楼'
                | '层'
                | '斤'
                | '周'
                | '期'
                | '两'
                | '公'
                | '米'
                | '克'
                | '升'
                | '瓦'
                | '安'
                | '伏'
                | '欧'
                | '赫'
                | '帕'
                | '焦'
                | '卡'
                | '牛'
                | '平'
                | '立'
                | '英'
                | '摄'
                | '华'
                | '厘'
                | '毫'
                | '微'
        )
    )
}

fn is_function_word(c: char) -> bool {
    matches!(
        c,
        '的' | '了'
            | '着'
            | '过'
            | '吗'
            | '呢'
            | '吧'
            | '啊'
            | '是'
            | '在'
            | '和'
            | '与'
            | '或'
            | '而'
            | '但'
            | '至'
            | '到'
            | '从'
            | '向'
            | '对'
            | '把'
            | '被'
    )
}

// ---------------------------------------------------------------------------
// 自动标点
// ---------------------------------------------------------------------------

pub fn auto_punctuate(text: &str, tokens: &[String], starts: &[f32]) -> String {
    if tokens.len() < 2 || starts.len() != tokens.len() {
        return text_fallback(text);
    }
    let joined: String = tokens.concat();
    if joined != text {
        return text_fallback(text);
    }
    let mut gaps: Vec<f32> = Vec::with_capacity(tokens.len().saturating_sub(1));
    for i in 1..starts.len() {
        gaps.push((starts[i] - starts[i - 1]).max(0.0));
    }
    gaps.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median = gaps.get(gaps.len() / 2).copied().unwrap_or(0.0);
    let comma_thr = 0.50f32.max(1.6 * median);
    let period_thr = 1.10f32.max(3.0 * median);

    let mut out = String::new();
    let mut since_break = 0usize;
    for i in 0..tokens.len() {
        let tok = &tokens[i];
        out.push_str(tok);
        since_break += tok.chars().count();

        if i + 1 >= tokens.len() {
            continue;
        }
        let next_tok = &tokens[i + 1];
        let cur = tok.trim_end();
        let nxt = next_tok.trim_start();
        if cur.is_empty() || nxt.is_empty() {
            continue;
        }
        let cur_last = cur.chars().last().unwrap();
        let next_first = nxt.chars().next().unwrap();
        let boundary = cur_last.is_whitespace()
            || nxt.starts_with(' ')
            || is_han(cur_last)
            || is_han(next_first);
        if !boundary {
            continue;
        }
        if is_punct(cur_last) || is_punct(next_first) {
            continue;
        }
        // 百分之X 是新分句：即使前一个是“点”，也不要把“五点”和“百分之”粘成一个数
        let next_join: String = tokens[i + 1..].iter().take(3).map(|s| s.as_str()).collect();
        let percent_boundary = next_join.starts_with("百分之");
        if !percent_boundary && is_num_like(cur_last) && is_num_like(next_first) {
            continue;
        }
        if is_unit_after_number(next_first) && is_num_like(cur_last) {
            continue;
        }
        if is_function_word(cur_last) || is_function_word(next_first) {
            continue;
        }
        let g = (starts[i + 1] - starts[i]).max(0.0);
        let kind = if g >= period_thr {
            2
        } else if g >= comma_thr {
            1
        } else {
            0
        };
        if kind == 0 {
            continue;
        }
        let min_chars = if kind == 1 { 3 } else { 4 };
        if since_break < min_chars {
            continue;
        }
        out = out.trim_end_matches(' ').to_string();
        if kind == 2 {
            out.push(if text.chars().any(is_han) { '。' } else { '.' });
        } else {
            out.push(if text.chars().any(is_han) { '，' } else { ',' });
        }
        since_break = 0;
    }
    out
}

/// 语义标点（不依赖语音口令）：问候语、句首连接词、句中连词。
/// 例：你好世界 -> 你好，世界；但是我不想去 -> 但是，我不想去。
pub fn semantic_punct(text: &str) -> String {
    let mut out = text.to_string();
    let greetings = [
        "亲爱的",
        "大家好",
        "各位好",
        "早上好",
        "上午好",
        "下午好",
        "晚上好",
        "你好",
        "您好",
    ];
    for g in greetings {
        if out.starts_with(g) {
            let rest = &out[g.len()..];
            let rest_body = rest.trim_end_matches(|c: char| is_punct(c) || c.is_whitespace());
            if rest_body.chars().count() >= 2
                && !rest.starts_with(|c: char| is_punct(c) || c.is_whitespace())
            {
                out.insert_str(g.len(), "，");
            }
            break;
        }
    }
    // “开放时间早上…” / “会议时间下午…”：时间标签后接时段时加冒号
    if let Some(pos) = out.find("时间") {
        if pos <= 6 && !out[..pos].contains(|c: char| is_punct(c) || c == '\n') {
            let after = &out[pos + "时间".len()..];
            if after.starts_with("早上")
                || after.starts_with("上午")
                || after.starts_with("中午")
                || after.starts_with("下午")
                || after.starts_with("晚上")
                || after.starts_with("今天")
                || after.starts_with("明天")
                || after.starts_with("昨天")
            {
                out.insert_str(pos + "时间".len(), "：");
            }
        }
    }
    let labels = [
        "开放时间",
        "营业时间",
        "时间",
        "地点",
        "电话",
        "日期",
        "地址",
        "姓名",
        "账号",
        "密码",
        "邮箱",
    ];
    for lb in labels {
        if out.starts_with(lb) {
            let rest = &out[lb.len()..];
            if let Some(first) = rest.chars().next() {
                if first != '：'
                    && (is_cn_digit(first).is_some()
                        || first.is_ascii_digit()
                        || matches!(first, '上' | '下' | '早' | '晚' | '星' | '周'))
                {
                    out.insert_str(lb.len(), "：");
                }
            }
            break;
        }
    }
    let lead_markers = [
        "首先", "其次", "最后", "总之", "另外", "此外", "当然", "其实", "不过", "但是", "所以",
        "然后",
    ];
    for d in lead_markers {
        if out.starts_with(d) {
            let rest = &out[d.len()..];
            let rest_body = rest.trim_end_matches(|c: char| is_punct(c) || c.is_whitespace());
            if rest_body.chars().count() >= 2
                && !rest.starts_with(|c: char| is_punct(c) || c.is_whitespace())
            {
                out.insert_str(d.len(), "，");
            }
            break;
        }
    }
    let conjunctions = [
        "但是", "不过", "所以", "然后", "因为", "如果", "虽然", "而且", "另外", "此外", "同时",
        "当然", "其实", "首先", "其次", "最后", "总之",
    ];
    for c in conjunctions {
        let mut search = 0usize;
        while let Some(rel) = out[search..].find(c) {
            let abs = search + rel;
            let mut advanced = false;
            if abs > 0 {
                let prev = out[..abs].chars().last().unwrap();
                let prefix = out[..abs].chars().count();
                if prefix >= 4 && !is_punct(prev) && !prev.is_whitespace() {
                    out.insert_str(abs, "，");
                    // “，”是 3 字节；旧代码 +1 会落到 UTF-8 字符中间，下一轮切片直接 panic。
                    search = abs + c.len() + "，".len();
                    advanced = true;
                }
            }
            if !advanced {
                search = abs + c.len();
            }
        }
    }
    out
}

fn text_fallback(text: &str) -> String {
    let mut out = text.to_string();
    for conj in ["但是", "不过", "所以", "然后", "因为", "而且", "另外"] {
        if let Some(pos) = out.find(conj) {
            if pos > 0 {
                let prefix_chars = out[..pos].chars().count();
                let prev = out[..pos].chars().last().unwrap_or(' ');
                if prefix_chars >= 8 && !is_punct(prev) && !prev.is_whitespace() {
                    out.insert_str(pos, if out.chars().any(is_han) { "，" } else { ", " });
                }
            }
        }
    }
    out
}

pub fn ensure_final_punct(text: &str) -> String {
    let trimmed = text.trim_end_matches([' ', '\t']);
    if trimmed.is_empty() {
        return text.to_string();
    }
    if trimmed.ends_with('\n') {
        return text.to_string();
    }
    let last = trimmed.chars().last().unwrap();
    if is_sentence_end(last) || last == '…' {
        return text.to_string();
    }
    // 纯数字/电话/百分比不加句号
    if trimmed
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '.' | '%' | '-' | ' ' | '\n'))
    {
        return text.to_string();
    }
    let has_han = trimmed.chars().any(is_han);
    let q = question_like(trimmed);
    let mark = if has_han {
        if q {
            '？'
        } else {
            '。'
        }
    } else if q {
        '?'
    } else {
        '.'
    };
    format!("{trimmed}{mark}")
}

fn question_like(text: &str) -> bool {
    let body = text.trim_end_matches(|c: char| is_punct(c) || c.is_whitespace());
    if body.ends_with('吗') || body.ends_with('呢') || body.ends_with('嘛') || body.ends_with('么')
    {
        return true;
    }
    let starts = [
        "为什么",
        "怎么",
        "怎样",
        "哪",
        "谁",
        "多少",
        "是否",
        "有没有",
        "能不能",
        "可不可以",
        "是不是",
        "请问",
    ];
    if starts.iter().any(|s| body.starts_with(s)) {
        return true;
    }
    let lower = body.to_ascii_lowercase();
    for w in [
        "what", "why", "how", "who", "where", "when", "which", "do ", "does ", "did ", "can ",
        "is ", "are ",
    ] {
        if lower.starts_with(w) {
            return true;
        }
    }
    false
}

// ---------------------------------------------------------------------------
// 汉语数字 -> 阿拉伯数字
// ---------------------------------------------------------------------------

const PROTECTED: &[&str] = &[
    "一下",
    "一些",
    "一点",
    "一样",
    "一起",
    "一直",
    "一定",
    "一般",
    "一边",
    "一共",
    "一切",
    "一旦",
    "一路",
    "一生",
    "一味",
    "一番",
    "一阵",
    "一时",
    "一手",
    "一心",
    "一体",
    "一再",
    "一律",
    "一概",
    "一并",
    "一发",
    "一线",
    "一面",
    "一头",
    "一股",
    "一气",
    "十分",
    "万一",
    "千万",
    "两全其美",
    "三心二意",
    "一心一意",
    "五花八门",
    "五颜六色",
    "七上八下",
    "乱七八糟",
    "九牛一毛",
    "十全十美",
    "半斤八两",
    "不三不四",
    "四面八方",
    "接二连三",
    "三言两语",
    "千方百计",
    "千真万确",
    "万无一失",
    "二话不说",
    "一五一十",
    "三番五次",
    "三三两两",
    "四通八达",
    "四平八稳",
    "五湖四海",
    "六神无主",
    "七嘴八舌",
    "八面玲珑",
    "九死一生",
    "十拿九稳",
    "零七八碎",
];

pub fn arabic_numbers(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if !is_num_start(c) {
            out.push(c);
            i += 1;
            continue;
        }
        // “百分之X”先把前缀原样输出，下一轮数字转换时再替换成 X%
        if chars[i..].starts_with(&['百', '分', '之'])
            && i + 3 < chars.len()
            && (is_cn_digit(chars[i + 3]).is_some() || is_cn_unit(chars[i + 3]))
        {
            out.push_str("百分之");
            i += 3;
            continue;
        }
        let start = i;
        let mut j = i;
        if chars[j] == '负' {
            j += 1;
        }
        while j < chars.len() && is_cn_num(chars[j]) {
            // “五两/十两”里的“两”是重量单位，不是数字 2；
            // “两百/两千/两万”里的“两”继续当数字。
            if chars[j] == '两' && j > start {
                let next = chars.get(j + 1).copied();
                if !matches!(next, Some('十' | '百' | '千' | '万' | '亿')) {
                    break;
                }
            }
            j += 1;
        }
        if j == start || (j == start + 1 && chars[start] == '负') {
            out.push(c);
            i += 1;
            continue;
        }
        let end = j;
        if is_protected(&chars, start, end) {
            out.extend(&chars[start..end]);
            i = end;
            continue;
        }
        // “千问/百度/千米/千克/十字/百姓/万能”这类词里的单位字不是数字；
        // 只有“第十”“十年”“百分之百”这类明确的数字语境才继续转换。
        if !standalone_unit_allowed(&chars, start, end) && !out.ends_with("百分之") {
            out.extend(&chars[start..end]);
            i = end;
            continue;
        }
        let mut percent = false;
        if out.ends_with("百分之") {
            out.truncate(out.len() - "百分之".len());
            percent = true;
        }
        let mut negative = false;
        let mut num_start = start;
        if chars[num_start] == '负' {
            negative = true;
            num_start += 1;
        }
        if num_start >= end {
            out.extend(&chars[start..end]);
            i = end;
            continue;
        }
        if let Some(p) = (num_start..end).find(|&k| chars[k] == '点') {
            if is_time_point(&chars, p, end) {
                let prefix = convert_no_point(&chars[num_start..p]);
                if let Some(n) = prefix {
                    if negative {
                        out.push('-');
                    }
                    out.push_str(&n);
                    if percent {
                        out.push('%');
                    }
                    i = p;
                    continue;
                }
            } else {
                let intpart = convert_no_point(&chars[num_start..p]);
                let frac: Vec<char> = chars[p + 1..end].to_vec();
                if let Some(intn) = intpart {
                    if !frac.is_empty() && frac.iter().all(|c| is_cn_digit(*c).is_some()) {
                        if negative {
                            out.push('-');
                        }
                        out.push_str(&intn);
                        out.push('.');
                        for f in frac {
                            out.push(char::from_digit(is_cn_digit(f).unwrap(), 10).unwrap());
                        }
                        if percent {
                            out.push('%');
                        }
                        i = end;
                        continue;
                    }
                }
            }
            out.extend(&chars[start..end]);
            i = end;
            continue;
        }
        if end - num_start == 1 && is_cn_digit(chars[num_start]).is_some() {
            if single_digit_allowed(&chars, num_start, end) {
                if negative {
                    out.push('-');
                }
                out.push(char::from_digit(is_cn_digit(chars[num_start]).unwrap(), 10).unwrap());
                if percent {
                    out.push('%');
                }
            } else {
                out.extend(&chars[start..end]);
            }
            i = end;
            continue;
        }
        if let Some(n) = convert_no_point(&chars[num_start..end]) {
            if negative {
                out.push('-');
            }
            out.push_str(&n);
            if percent {
                out.push('%');
            }
        } else {
            out.extend(&chars[start..end]);
        }
        i = end;
    }
    out
}

fn is_num_start(c: char) -> bool {
    is_cn_digit(c).is_some() || matches!(c, '十' | '百' | '千' | '万' | '亿' | '负')
}

fn is_time_point(chars: &[char], p: usize, end: usize) -> bool {
    if p + 1 >= end {
        return true;
    }
    if is_cn_digit(chars[p + 1]).is_none() && chars[p + 1] != '十' {
        return true;
    }
    if end < chars.len() && matches!(chars[end], '分' | '秒' | '时' | '刻' | '钟' | '半' | '整')
    {
        return true;
    }
    chars[p + 1..end]
        .iter()
        .any(|c| matches!(c, '十' | '百' | '千'))
}

fn is_protected(chars: &[char], start: usize, end: usize) -> bool {
    if start > 0 {
        let prev = chars[start - 1];
        if prev == '期' || prev == '周' || prev == '初' {
            return true;
        }
    }
    for phrase in PROTECTED {
        let pc: Vec<char> = phrase.chars().collect();
        if pc.is_empty() || pc.len() > chars.len() {
            continue;
        }
        for s in 0..=chars.len().saturating_sub(pc.len()) {
            if chars[s..s + pc.len()] != pc[..] {
                continue;
            }
            let e = s + pc.len();
            if e <= start || s >= end {
                continue;
            }
            if *phrase == "一点" {
                if let Some(n) = chars.get(e) {
                    if is_cn_digit(*n).is_some()
                        || matches!(
                            *n,
                            '十' | '百' | '千' | '万' | '亿' | '钟' | '半' | '整' | '分'
                        )
                    {
                        continue;
                    }
                }
                if start > 0 && chars[start - 1] == '点' {
                    continue;
                }
            }
            if *phrase == "十分" {
                if start > 0 && chars[start - 1] == '点' {
                    continue;
                }
                if chars
                    .get(e)
                    .map(|c| matches!(c, '钟' | '秒' | '分'))
                    .unwrap_or(false)
                {
                    continue;
                }
            }
            if *phrase == "千万" && start > 0 && is_cn_digit(chars[start - 1]).is_some() {
                continue;
            }
            return true;
        }
    }
    false
}

fn single_digit_allowed(chars: &[char], start: usize, end: usize) -> bool {
    // “两”保留为中文词（两个/两次/两点），不写成 2；两百/两千等仍然按数字转换。
    if chars[start] == '两' {
        return false;
    }
    if start > 0 && chars[start - 1] == '第' {
        return true;
    }
    if let Some(next) = chars.get(end) {
        if is_cn_digit(*next).is_some() || is_cn_unit(*next) {
            return true;
        }
        if is_unit_after_number(*next) {
            return true;
        }
        if *next == '多' || *next == '几' {
            return false;
        }
    } else {
        return true;
    }
    let prev = if start > 0 { chars[start - 1] } else { ' ' };
    prev.is_whitespace() || is_punct(prev) || prev == '点'
}

fn convert_no_point(run: &[char]) -> Option<String> {
    if run.is_empty() {
        return None;
    }
    // 单字“两”是中文词，不转 2；时间路径（两点）也会走这里。
    if run.len() == 1 && run[0] == '两' {
        return None;
    }
    let has_big_unit = run.iter().any(|c| matches!(c, '百' | '千' | '万' | '亿'));
    let has_shi = run.iter().any(|&c| c == '十');
    if has_big_unit || has_shi {
        if let Some(v) = parse_place(run) {
            return Some(adjust_colloquial(run, v).to_string());
        }
        for cut in (2..run.len()).rev() {
            if let Some(v) = parse_place(&run[..cut]) {
                let rest = &run[cut..];
                if !rest.is_empty() && rest.iter().all(|c| is_cn_digit(*c).is_some() || *c == '十')
                {
                    if let Some(rs) = digit_sequence_smart(rest) {
                        return Some(format!("{}{}", adjust_colloquial(&run[..cut], v), rs));
                    }
                }
            }
        }
        if !has_big_unit {
            return digit_sequence_smart(run);
        }
        return None;
    }
    if run.len() == 1 {
        return Some(is_cn_digit(run[0])?.to_string());
    }
    digit_seq(run)
}

fn digit_seq(run: &[char]) -> Option<String> {
    let mut s = String::new();
    for &c in run {
        if let Some(d) = is_cn_digit(c) {
            s.push(char::from_digit(d, 10)?);
        } else if c == '十' {
            s.push_str("10");
        } else {
            return None;
        }
    }
    Some(s)
}

fn digit_sequence_smart(run: &[char]) -> Option<String> {
    let mut s = String::new();
    let mut i = 0usize;
    while i < run.len() {
        let c = run[i];
        if let Some(d) = is_cn_digit(c) {
            s.push(char::from_digit(d, 10)?);
            i += 1;
        } else if c == '十' {
            if i + 1 < run.len() {
                if let Some(d) = is_cn_digit(run[i + 1]) {
                    if d > 0 {
                        s.push('1');
                        s.push(char::from_digit(d, 10)?);
                        i += 2;
                        continue;
                    }
                }
            }
            s.push_str("10");
            i += 1;
        } else {
            return None;
        }
    }
    Some(s)
}

fn parse_place(run: &[char]) -> Option<u64> {
    if run.is_empty() {
        return None;
    }
    let mut pending = false;
    for &c in run {
        if c == '零' || c == '〇' {
            // 零是占位，不属于“裸数字”；一千零五 = 1005
            pending = false;
        } else if is_cn_digit(c).is_some() {
            if pending {
                return None;
            }
            pending = true;
        } else if is_cn_unit(c) {
            pending = false;
        } else {
            return None;
        }
    }
    let mut total: u64 = 0;
    let mut section: u64 = 0;
    let mut number: u64 = 0;
    for &c in run {
        if let Some(d) = is_cn_digit(c) {
            number = d as u64;
        } else if c == '零' {
            number = 0;
        } else if c == '十' || c == '百' || c == '千' {
            let unit = match c {
                '十' => 10,
                '百' => 100,
                _ => 1000,
            };
            if number == 0 {
                number = 1;
            }
            section = section.saturating_add(number.saturating_mul(unit));
            number = 0;
        } else if c == '万' {
            if number == 0 && section == 0 && total == 0 {
                number = 1;
            }
            section = section.saturating_add(number);
            total = total.saturating_add(section.saturating_mul(10_000));
            section = 0;
            number = 0;
        } else if c == '亿' {
            if number == 0 && section == 0 && total == 0 {
                number = 1;
            }
            section = section.saturating_add(number);
            total = total.saturating_add(section.saturating_mul(100_000_000));
            section = 0;
            number = 0;
        }
    }
    Some(total.saturating_add(section).saturating_add(number))
}

fn adjust_colloquial(run: &[char], v: u64) -> u64 {
    if run.len() < 2 {
        return v;
    }
    let last = run[run.len() - 1];
    let prev = run[run.len() - 2];
    if let Some(d) = is_cn_digit(last) {
        let factor = match prev {
            '百' => 10u64,
            '千' => 100u64,
            '万' => 1000u64,
            '亿' => 10_000_000u64,
            _ => 0,
        };
        if factor > 0 {
            return v.saturating_sub(d as u64).saturating_add(d as u64 * factor);
        }
    }
    v
}

// ---------------------------------------------------------------------------
// 空格、标点去重、末尾处理
// ---------------------------------------------------------------------------

/// 实时预览用的轻量整理：数字/空格/英文大小写 + 热词（精确 + 拼音模糊，开关与定稿一致）；不加标点。
/// 返回 (整理后文本, 热词替换 changes)，供预览把被纠错的字范围标成常亮。
pub fn format_preview_with_changes(
    raw: &str,
    hotwords: &[Hotword],
    fuzzy: bool,
) -> (String, Vec<Change>) {
    let t = arabic_numbers(raw);
    let t = normalize_spacing(&t);
    let (t, changes) = correct::apply(&t, hotwords, fuzzy);
    let t = correct::capitalize_english_words(&t);
    (collapse(&t), changes)
}

pub fn format_preview(raw: &str, hotwords: &[Hotword], fuzzy: bool) -> String {
    format_preview_with_changes(raw, hotwords, fuzzy).0
}

/// 实时 partial 的预览整理：按流式 token 停顿补逗号/顿号/句号，再做常规轻量整理。
/// 不调用 `ensure_final_punct`：说话中不强行补结尾句号，最终以离线定稿为准。
pub fn format_preview_live_with_changes(
    raw: &str,
    tokens: &[String],
    ts: &[f32],
    hotwords: &[Hotword],
    auto_punc: bool,
    fuzzy: bool,
) -> (String, Vec<Change>) {
    let mut text = raw.to_string();
    if auto_punc {
        text = auto_punctuate(&text, tokens, ts);
        text = semantic_punct(&text);
    }
    format_preview_with_changes(&text, hotwords, fuzzy)
}

pub fn format_preview_live(
    raw: &str,
    tokens: &[String],
    ts: &[f32],
    hotwords: &[Hotword],
    auto_punc: bool,
    fuzzy: bool,
) -> String {
    format_preview_live_with_changes(raw, tokens, ts, hotwords, auto_punc, fuzzy).0
}

pub fn collapse(text: &str) -> String {
    let mut out = String::new();
    let mut prev: Option<char> = None;
    for c in text.chars() {
        if c == '\r' {
            continue;
        }
        if c == '\n' {
            while out.ends_with(' ') || out.ends_with('\t') {
                out.pop();
            }
            if out.is_empty() {
                continue;
            }
            if out.ends_with("\n\n") {
                continue;
            }
            out.push('\n');
            prev = Some('\n');
            continue;
        }
        if c == ' ' || c == '\t' {
            if out.is_empty() || out.ends_with(' ') || out.ends_with('\n') {
                continue;
            }
            if prev.map(is_punct).unwrap_or(false) {
                continue;
            }
            out.push(' ');
            prev = Some(' ');
            continue;
        }
        if is_punct(c) {
            while out.ends_with(' ') || out.ends_with('\t') {
                out.pop();
            }
            if let Some(last) = out.chars().last() {
                if last == c && (c == '…' || c == '—') {
                    out.push(c);
                    prev = Some(c);
                    continue;
                }
                if is_punct(last) {
                    if is_sentence_end(c) && !is_sentence_end(last) {
                        out.pop();
                        out.push(c);
                    }
                    prev = Some(c);
                    continue;
                }
            }
            if out.is_empty() {
                continue;
            }
            out.push(c);
            prev = Some(c);
            continue;
        }
        out.push(c);
        prev = Some(c);
    }
    out.trim_end_matches(' ').to_string()
}

pub fn normalize_spacing(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if c == ' ' || c == '\t' {
            if out.is_empty() || out.ends_with(' ') || out.ends_with('\n') {
                continue;
            }
            let next = chars.get(i + 1).copied().unwrap_or(' ');
            let prev = out.chars().last().unwrap_or(' ');
            if is_punct(prev) || is_punct(next) || next == '\n' {
                continue;
            }
            out.push(' ');
            continue;
        }
        if c == '\n' {
            while out.ends_with(' ') {
                out.pop();
            }
            if !out.ends_with('\n') {
                out.push('\n');
            }
            continue;
        }
        if is_punct(c) {
            while out.ends_with(' ') {
                out.pop();
            }
            out.push(c);
            continue;
        }
        if let Some(prev) = out.chars().last() {
            if (is_han(prev) && c.is_ascii_alphabetic())
                || (prev.is_ascii_alphabetic() && is_han(c))
            {
                if !out.ends_with(' ') {
                    out.push(' ');
                }
            }
        }
        out.push(c);
    }
    out
}

// ---------------------------------------------------------------------------
// 自检
// ---------------------------------------------------------------------------

pub fn selftest_report() -> (bool, String) {
    use std::fmt::Write as _;
    let mut ok = true;
    let mut report = String::new();
    let opts = Opts {
        auto_punc: false,
        arabic_num: true,
        en_cap: true,
        fuzzy: false,
    };
    let run = |s: &str| {
        let (t, _) = normalize(s, &[], &[], &opts, &[]);
        t
    };
    let opts_auto = Opts {
        auto_punc: true,
        arabic_num: true,
        en_cap: true,
        fuzzy: false,
    };
    let run_auto = |s: &str| {
        let (t, _) = normalize(s, &[], &[], &opts_auto, &[]);
        t
    };
    let cases = [
        ("digits", "一二三四五", "12345"),
        ("year", "一九九八", "1998"),
        ("count", "五六七八九十", "5678910"),
        ("mixed-seq", "十九五七三二一", "1957321"),
        ("place", "一百二十三", "123"),
        ("zero", "一千零五", "1005"),
        ("big", "三万五千", "35000"),
        ("date", "二零二六年十一月二十四日", "2026年11月24日"),
        ("time", "早上九点至下午五点", "早上9点至下午5点"),
        ("time-min", "三点五分", "3点5分"),
        ("percent", "百分之五十", "50%"),
        ("decimal", "三点五", "3.5"),
        ("money", "三块五", "3块5"),
        ("phone", "一三八零零一三八零零零", "13800138000"),
        ("idiom1", "三心二意", "三心二意"),
        ("idiom2", "一下", "一下"),
        ("idiom3", "十分", "十分"),
        ("idiom4", "万一", "万一"),
        ("liang-word", "两个", "两个"),
        ("liang-num", "两百三十", "230"),
        ("liang-unit", "五两", "5两"),
        ("unit-km", "百公里", "100公里"),
        ("unit-kg", "三公斤", "3公斤"),
        ("unit-km-word", "千米", "千米"),
        ("unit-kg-word", "千克", "千克"),
        ("caps", "HELLO MAER ARE YOU", "Hello maer are you"),
        ("acronym", "USE THE API AND PDF", "Use the API and PDF"),
        ("cjk-space", "你好HELLO", "你好 Hello"),
        ("no-strip-when-off", "你好，世界。", "你好，世界。"),
        ("no-add-when-off", "你好世界", "你好世界"),
    ];
    for (name, input, want) in cases {
        let got = run(input);
        let pass = got == want;
        ok &= pass;
        let _ = writeln!(
            report,
            "TEXTNORM_CASE {} pass={} got={:?} want={:?}",
            name, pass, got, want
        );
    }
    let auto_cases = [
        ("semantic-greeting", "你好世界", "你好，世界。"),
        ("semantic-question", "你好吗", "你好吗？"),
        ("semantic-conj", "但是我不想去", "但是，我不想去。"),
        (
            "no-voice-command",
            "你好逗号世界句号",
            "你好，逗号世界句号。",
        ),
        ("statement-final", "今天天气不错", "今天天气不错。"),
    ];
    for (name, input, want) in auto_cases {
        let got = run_auto(input);
        let pass = got == want;
        ok &= pass;
        let _ = writeln!(
            report,
            "TEXTNORM_CASE {} pass={} got={:?} want={:?}",
            name, pass, got, want
        );
    }
    let _ = writeln!(
        report,
        "TEXTNORM_SELFTEST {}",
        if ok { "PASS" } else { "FAIL" }
    );
    (ok, report)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> Opts {
        Opts {
            auto_punc: false,
            arabic_num: true,
            en_cap: true,
            fuzzy: false,
        }
    }

    fn run(s: &str) -> String {
        normalize(s, &[], &[], &opts(), &[]).0
    }

    fn run_auto(s: &str) -> String {
        let mut o = opts();
        o.auto_punc = true;
        normalize(s, &[], &[], &o, &[]).0
    }

    #[test]
    fn auto_punc_off_keeps_raw_punctuation_and_adds_nothing() {
        assert_eq!(run("你好，世界。"), "你好，世界。");
        assert_eq!(run("你好世界"), "你好世界");
    }

    #[test]
    fn semantic_punctuation_without_voice_commands() {
        assert_eq!(run_auto("你好世界"), "你好，世界。");
        assert_eq!(run_auto("你好"), "你好。");
        assert_eq!(run_auto("你好吗"), "你好吗？");
        assert_eq!(run_auto("但是我不想去"), "但是，我不想去。");
        assert_eq!(run_auto("今天天气不错"), "今天天气不错。");
        assert_eq!(run_auto("时间早上九点"), "时间：早上9点。");
        assert_eq!(run_auto("开放时间早上九点"), "开放时间：早上9点。");
        assert_eq!(run_auto("时间过得很快"), "时间过得很快。");
        // 说出的“逗号/句号”只是文字，不是语音口令
        assert_eq!(run_auto("你好逗号世界句号"), "你好，逗号世界句号。");
    }

    #[test]
    fn semantic_conjunction_insert_stays_on_utf8_boundary() {
        let out = semantic_punct("现在已经有了但是还是不够精确");
        assert!(out.contains("，但是"), "{out}");
    }

    #[test]
    fn live_preview_adds_commas_from_stream_timestamps_without_final_period() {
        let raw = "你好世界今天天气不错我们出去玩吧";
        let tokens: Vec<String> = raw.chars().map(|c| c.to_string()).collect();
        let starts = [
            0.0, 0.2, 1.2, 1.4, 2.4, 2.6, 3.6, 3.8, 4.8, 5.0, 6.0, 6.2, 7.2, 7.4, 8.4, 8.6,
        ];
        let out = format_preview_live(raw, &tokens, &starts, &[], true, false);
        assert!(out.contains("你好，世界"), "{out}");
        assert!(out.matches('，').count() >= 2, "{out}");
        assert!(!out.ends_with('。'), "{out}");
    }

    #[test]
    fn live_preview_with_real_stream_tokens_adds_commas() {
        let raw = "你好世界今天天气不错我们出去玩吧";
        let tokens: Vec<String> = raw.chars().map(|c| c.to_string()).collect();
        let starts = [
            0.32, 0.52, 0.80, 0.92, 1.80, 1.96, 2.24, 2.44, 2.64, 2.84, 3.44, 3.64, 3.92, 4.12,
            4.28, 4.68,
        ];
        let out = format_preview_live(raw, &tokens, &starts, &[], true, false);
        println!("LIVE_PREVIEW {out}");
        assert!(out.contains("你好，世界"), "{out}");
        assert!(out.matches('，').count() >= 2, "{out}");
        assert!(!out.ends_with('。'), "{out}");
    }

    #[test]
    fn live_preview_respects_auto_punc_off_and_bad_token_alignment() {
        let raw = "你好世界今天天气不错";
        let tokens: Vec<String> = raw.chars().map(|c| c.to_string()).collect();
        let starts: Vec<f32> = (0..tokens.len()).map(|i| i as f32 * 0.2).collect();
        let off = format_preview_live(raw, &tokens, &starts, &[], false, false);
        assert!(!off.contains('，') && !off.contains('。'), "{off}");
        let bad = format_preview_live(raw, &tokens[..1], &[0.0], &[], true, false);
        assert!(bad.contains("你好"), "{bad}");
    }

    #[test]
    fn live_preview_applies_pinyin_fuzzy_with_setting() {
        let hw = vec![Hotword {
            word: "病娇".into(),
            wrong: "并娇".into(),
            py: String::new(),
            src: "test".into(),
            ci: false,
            fuzzy: true,
        }];
        let on = format_preview_live("并交很好", &[], &[], &hw, false, true);
        assert_eq!(on, "病娇很好");
        let off = format_preview_live("并交很好", &[], &[], &hw, false, false);
        assert_eq!(off, "并交很好");
        let exact = format_preview_live("并娇很好", &[], &[], &hw, false, false);
        assert_eq!(exact, "病娇很好");
    }

    #[test]
    fn live_preview_with_changes_reports_hot_spans() {
        let hw = vec![Hotword {
            word: "千问".into(),
            wrong: "前文".into(),
            py: String::new(),
            src: "test".into(),
            ci: false,
            fuzzy: true,
        }];
        let (text, changes) =
            format_preview_live_with_changes("今天前文你好", &[], &[], &hw, false, false);
        assert!(text.contains("千问"), "{text}");
        let spans = crate::preview_diff::hot_spans_for(&text, &changes);
        assert_eq!(spans.len(), 1, "{spans:?}");
        let chars: Vec<char> = text.chars().collect();
        let hit: String = chars[spans[0].0..spans[0].1].iter().collect();
        assert_eq!(hit, "千问");
    }

    #[test]
    fn pause_percent_is_separated() {
        let tokens: Vec<String> = ["下", "午", "五", "点", "百", "分", "之", "五", "十"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let starts = [0.0, 0.2, 0.4, 0.6, 1.3, 1.5, 1.7, 1.9, 2.1];
        let mut o = opts();
        o.auto_punc = true;
        let (t, _) = normalize("下午五点百分之五十", &tokens, &starts, &o, &[]);
        assert_eq!(t, "下午5点，50%。");
    }

    #[test]
    fn natural_sentence_pauses_and_greeting() {
        let raw = "你好世界今天天气不错我们出去玩吧";
        let tokens: Vec<String> = raw.chars().map(|c| c.to_string()).collect();
        let starts = [
            0.12, 0.36, 0.54, 0.78, 1.38, 1.56, 1.86, 2.16, 2.34, 2.52, 3.18, 3.42, 3.60, 3.78,
            4.02, 4.26,
        ];
        let mut o = opts();
        o.auto_punc = true;
        let (t, _) = normalize(raw, &tokens, &starts, &o, &[]);
        assert_eq!(t, "你好，世界，今天天气不错，我们出去玩吧。");
    }

    #[test]
    fn long_pause_adds_period_not_newline() {
        let tokens: Vec<String> = ["第", "一", "行", "内", "容", "第", "二", "行", "内", "容"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let starts = [0.0, 0.2, 0.4, 0.6, 0.8, 2.6, 2.8, 3.0, 3.2, 3.4];
        let mut o = opts();
        o.auto_punc = true;
        let (t, _) = normalize("第一行内容第二行内容", &tokens, &starts, &o, &[]);
        assert!(!t.contains('\n'), "long pause must not insert newline: {t}");
        assert_eq!(t, "第1行内容。第2行内容。");
    }

    #[test]
    fn number_sequences() {
        assert_eq!(run("一二三四五"), "12345");
        assert_eq!(run("一九九八"), "1998");
        assert_eq!(run("五六七八九十"), "5678910");
        assert_eq!(run("十九五七三二一"), "1957321");
        assert_eq!(run("一三八零零一三八零零零"), "13800138000");
        assert_eq!(run("五六七八九十十一十二十三十四"), "567891011121314");
        assert_eq!(run_auto("一二三四五"), "12345");
        assert_eq!(run_auto("五六七八九十十一十二十三十四"), "567891011121314");
    }

    #[test]
    fn number_context() {
        assert_eq!(run("一百二十三"), "123");
        assert_eq!(run("一千零五"), "1005");
        assert_eq!(run("三万五千"), "35000");
        assert_eq!(run("二零二六年十一月二十四日"), "2026年11月24日");
        assert_eq!(run("早上九点至下午五点"), "早上9点至下午5点");
        assert_eq!(run("三点五分"), "3点5分");
        assert_eq!(run("百分之五十"), "50%");
        assert_eq!(run("三点五"), "3.5");
        assert_eq!(run("三块五"), "3块5");
        assert_eq!(run("百分之百"), "100%");
        assert_eq!(run("第十"), "第10");
        assert_eq!(run("十年"), "10年");
        assert_eq!(run("千问"), "千问");
        assert_eq!(run("百度"), "百度");
        assert_eq!(run("千米"), "千米");
        assert_eq!(run("千克"), "千克");
        assert_eq!(run("十字"), "十字");
        assert_eq!(run("百姓"), "百姓");
        assert_eq!(run("万能"), "万能");
        // “两”是词，不转成 2；两百/两千这类数量仍转数字
        assert_eq!(run("两个"), "两个");
        assert_eq!(run("两次"), "两次");
        assert_eq!(run("两点"), "两点");
        assert_eq!(run("两百三十"), "230");
        assert_eq!(run("两万"), "20000");
        // “两”作重量单位时，只转前面的数字
        assert_eq!(run("二两"), "2两");
        assert_eq!(run("五两"), "5两");
        assert_eq!(run("十两"), "10两");
        assert_eq!(run("一百两"), "100两");
        // 单位保留中文；只转数字
        assert_eq!(run("五公里"), "5公里");
        assert_eq!(run("三公斤"), "3公斤");
        assert_eq!(run("百公里"), "100公里");
        assert_eq!(run("千公里"), "1000公里");
        assert_eq!(run("万公里"), "10000公里");
        assert_eq!(run("百米"), "100米");
        assert_eq!(run("百克"), "100克");
        assert_eq!(run("两斤"), "两斤");
        assert_eq!(run("两块"), "两块");
        assert_eq!(run("三块五"), "3块5");
        // 固定单位词不拆成数字
        assert_eq!(run("千米"), "千米");
        assert_eq!(run("千克"), "千克");
        assert_eq!(run("千瓦"), "千瓦");
        assert_eq!(run("百度"), "百度");
    }

    #[test]
    fn protected_idioms() {
        for s in ["三心二意", "一下", "十分", "万一", "一路", "一生"] {
            assert_eq!(run(s), s);
        }
    }

    #[test]
    fn capitalization() {
        assert_eq!(run("HELLO MAER ARE YOU"), "Hello maer are you");
        assert_eq!(run("USE THE API AND PDF"), "Use the API and PDF");
        assert_eq!(run("DON'T STOP"), "Don't stop");
    }

    #[test]
    fn spacing_and_final() {
        assert_eq!(run("你好HELLO"), "你好 Hello");
        assert_eq!(run_auto("你好吗"), "你好吗？");
        assert_eq!(run_auto("今天天气不错"), "今天天气不错。");
    }
}
