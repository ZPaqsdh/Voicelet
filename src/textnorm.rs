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
        text = correct::capitalize_english_words_for(&text, hotwords);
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
            | '人'
            | '家'
            | '户'
            | '项'
            | '种'
            | '类'
            | '份'
            | '批'
            | '群'
            | '双'
            | '对'
            | '副'
            | '幅'
            | '首'
            | '篇'
            | '段'
            | '句'
            | '章'
            | '节'
            | '行'
            | '列'
            | '排'
            | '组'
            | '队'
            | '班'
            | '级'
            | '款'
            | '遍'
            | '回'
            | '趟'
            | '番'
            | '倍'
            | '站'
            | '路'
            | '吨'
            | '辆'
            | '架'
            | '艘'
            | '匹'
            | '头'
            | '口'
            | '尾'
            | '枝'
            | '朵'
            | '棵'
            | '株'
            | '颗'
            | '粒'
            | '滴'
            | '杯'
            | '碗'
            | '盘'
            | '瓶'
            | '罐'
            | '盒'
            | '箱'
            | '包'
            | '袋'
            | '桶'
            | '间'
            | '座'
            | '栋'
            | '幢'
            | '所'
            | '院'
            | '亩'
            | '顷'
            | '丈'
            | '尺'
            | '寸'
            | '里'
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
    let mut clause_start = 0usize;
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
        let percent_boundary = ["百分之", "千分之", "万分之"]
            .iter()
            .any(|p| next_join.starts_with(p));
        if !percent_boundary && is_num_like(cur_last) && is_num_like(next_first) {
            continue;
        }
        if is_unit_after_number(next_first) && is_num_like(cur_last) {
            continue;
        }
        let g = (starts[i + 1] - starts[i]).max(0.0);
        // 疑问语气词收尾且停顿达到句末级别：允许在这里断句并打问号。
        let question_end =
            matches!(cur_last, '吗' | '呢' | '嘛') && g >= period_thr && since_break >= 4;
        if !question_end && (is_function_word(cur_last) || is_function_word(next_first)) {
            continue;
        }
        let kind = if g >= period_thr || question_end {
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
            let q = clause_asks_question(&out[clause_start..]);
            out.push(if text.chars().any(is_han) {
                if q {
                    '？'
                } else {
                    '。'
                }
            } else if q {
                '?'
            } else {
                '.'
            });
        } else {
            out.push(if text.chars().any(is_han) { '，' } else { ',' });
        }
        clause_start = out.len();
        since_break = 0;
    }
    out
}

/// 分句在停顿处是否应当问号收尾：明确疑问语气词结尾，或分句本身是疑问句。
fn clause_asks_question(text: &str) -> bool {
    let body = text.trim_end_matches(|c: char| is_punct(c) || c.is_whitespace());
    if body.is_empty() {
        return false;
    }
    if body.ends_with('吗') || body.ends_with('呢') || body.ends_with('嘛') {
        return true;
    }
    question_like(body)
}

/// 词内/跨词巧合的连词不是分句点：之所以、所以然、原因、理所当然、名副其实、其实力、与此同时。
fn conjunction_is_part_of_word(text: &str, byte_pos: usize, conj: &str) -> bool {
    let before = &text[..byte_pos];
    let after = &text[byte_pos + conj.len()..];
    let prev = before.chars().next_back();
    let next = after.chars().next();
    matches!((conj, prev), ("所以", Some('之')) | ("因为", Some('原')))
        || (conj == "所以" && next == Some('然'))
        || (conj == "当然" && before.ends_with("理所"))
        || (conj == "其实" && (before.ends_with("名副") || next == Some('力')))
        || (conj == "同时" && before.ends_with("与此"))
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
                out.insert(g.len(), '，');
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
                out.insert(pos + "时间".len(), '：');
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
                    out.insert(lb.len(), '：');
                }
            }
            break;
        }
    }
    let lead_markers = [
        "换句话说",
        "也就是说",
        "总的来说",
        "与此同时",
        "另一方面",
        "首先",
        "其次",
        "最后",
        "总之",
        "另外",
        "此外",
        "当然",
        "其实",
        "不过",
        "但是",
        "所以",
        "然而",
        "因此",
        "于是",
        "然后",
    ];
    for d in lead_markers {
        if out.starts_with(d) {
            let rest = &out[d.len()..];
            let rest_body = rest.trim_end_matches(|c: char| is_punct(c) || c.is_whitespace());
            if rest_body.chars().count() >= 2
                && !rest.starts_with(|c: char| is_punct(c) || c.is_whitespace())
            {
                out.insert(d.len(), '，');
            }
            break;
        }
    }
    let conjunctions = [
        "换句话说",
        "也就是说",
        "总的来说",
        "总体而言",
        "与此同时",
        "在此之前",
        "在此之后",
        "另一方面",
        "但是",
        "不过",
        "所以",
        "然后",
        "因为",
        "如果",
        "虽然",
        "而且",
        "另外",
        "此外",
        "同时",
        "当然",
        "其实",
        "首先",
        "其次",
        "最后",
        "总之",
        "然而",
        "因此",
        "于是",
        "接下来",
    ];
    for c in conjunctions {
        let mut search = 0usize;
        while let Some(rel) = out[search..].find(c) {
            let abs = search + rel;
            let mut advanced = false;
            if abs > 0 {
                let prev = out[..abs].chars().last().unwrap();
                let prefix = out[..abs].chars().count();
                if prefix >= 4
                    && !is_punct(prev)
                    && !prev.is_whitespace()
                    && !conjunction_is_part_of_word(&out, abs, c)
                {
                    out.insert(abs, '，');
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
                if prefix_chars >= 8
                    && !is_punct(prev)
                    && !prev.is_whitespace()
                    && !conjunction_is_part_of_word(&out, pos, conj)
                {
                    out.insert_str(pos, if out.chars().any(is_han) { "，" } else { ", " });
                }
            }
        }
    }
    out
}

pub fn ensure_final_punct(text: &str) -> String {
    let mut trimmed = text.trim_end_matches([' ', '\t']);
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
    // 结尾只挂了逗号/顿号/冒号等（半句停顿被截尾）：去掉悬空标点再按句末规则收尾。
    trimmed = trimmed.trim_end_matches(['，', ',', '、', '；', ';', '：', ':']);
    if trimmed.is_empty() {
        return text.to_string();
    }
    if let Some(last) = trimmed.chars().last() {
        if is_sentence_end(last) || last == '…' {
            return trimmed.to_string();
        }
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
    if body.ends_with('吗') || body.ends_with('呢') || body.ends_with('嘛') {
        return true;
    }
    if body.ends_with('么') {
        let declarative = body.ends_with("这么")
            || body.ends_with("那么")
            || body.ends_with("多么")
            || body.ends_with("没什么")
            || body.ends_with("不算什么")
            || (body.ends_with("为什么")
                && ["不知道", "不明白", "不懂", "不清楚", "没说", "不想说"]
                    .iter()
                    .any(|k| body.contains(k)));
        return !declarative;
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
    // 参考并适配 WeTextProcessing（Apache-2.0）中文 ITN whitelist：
    // itn/chinese/data/default/whitelist.tsv（https://github.com/wenet-e2e/WeTextProcessing）
    // 并补充常见非数字词、地名、节日/规划名与带数词的食物/品牌词。
    "一个",
    "一会",
    "二维码",
    "慢一点",
    "统一",
    "星期一",
    "星期二",
    "星期三",
    "星期四",
    "星期五",
    "星期六",
    "星期日",
    "一年一度",
    "一点一滴",
    "阳春三月",
    "四分五裂",
    "七荤八素",
    "三纲五常",
    "三姑六婆",
    "四大皆空",
    "五体投地",
    "七窍生烟",
    "七擒七纵",
    "八仙过海",
    "十恶不赦",
    "一言九鼎",
    "一应俱全",
    "一窍不通",
    "一盘散沙",
    "让你三分",
    "一日三餐",
    "十万八千里",
    "四川",
    "三明",
    "九寨沟",
    "七里河",
    "九江",
    "六安",
    "十堰",
    "八公山",
    "七台河",
    "五常",
    "四平",
    "四子王旗",
    "三亚",
    "二连浩特",
    "零陵",
    "五台山",
    "六盘水",
    "八宿",
    "十二五",
    "十三五",
    "十四五",
    "十五五",
    "十六五",
    "十七五",
    "十八五",
    "十有八九",
    "十之八九",
    "三十而立",
    "三十六计",
    "三十六行",
    "三百六十行",
    "三六九等",
    "七老八十",
    "七零八落",
    "七零八碎",
    "七七八八",
    "略知一二",
    "零零星星",
    "二三其德",
    "二三其意",
    "年三十",
    "入木三分",
    "九三学社",
    "五四运动",
    "九九八十一",
    "三七二十一",
    // 常见非数字词（补充）
    "一会儿",
    "一致",
    "一同",
    "一向",
    "一贯",
    "一流",
    "一经",
    "一回事",
    "一码事",
    "一模一样",
    "一生一世",
    "一来一回",
    "一清二楚",
    "一干二净",
    "一穷二白",
    "一石二鸟",
    "一箭双雕",
    "一鸣惊人",
    "一帆风顺",
    "一劳永逸",
    "一视同仁",
    "一丝不苟",
    "一知半解",
    "一意孤行",
    "一成不变",
    "一塌糊涂",
    "一败涂地",
    "一尘不染",
    "一鼓作气",
    "一拍即合",
    "一目了然",
    "一举两得",
    "一言为定",
    "一诺千金",
    "二手",
    "二胡",
    "二锅头",
    "二话",
    "二心",
    "二流",
    "二把手",
    "二人转",
    "二郎腿",
    "三明治",
    "三角",
    "三角形",
    "三文鱼",
    "三餐",
    "三思",
    "三脚猫",
    "三鲜",
    "三好",
    "三伏",
    "三伏天",
    "三更半夜",
    "三教九流",
    "三亲六故",
    "四书五经",
    "四舍五入",
    "四脚朝天",
    "四不像",
    "四世同堂",
    "五花肉",
    "五花大绑",
    "五谷",
    "五谷丰登",
    "五谷杂粮",
    "五金",
    "五官",
    "五音不全",
    "五光十色",
    "五线谱",
    "五香",
    "五香粉",
    "五仁",
    "六亲不认",
    "六根清净",
    "六书",
    "六畜",
    "六朝",
    "七夕",
    "七巧板",
    "七情六欲",
    "七步成诗",
    "七绝",
    "七律",
    "七彩",
    "八宝粥",
    "八宝饭",
    "八哥",
    "八字",
    "八角",
    "八卦",
    "八股",
    "八路军",
    "八竿子打不着",
    "八九不离十",
    "八音盒",
    "九阳",
    "九泉",
    "九霄云外",
    "九宫格",
    "九宫",
    "九重天",
    "十足",
    "十字",
    "十字路口",
    "十字架",
    "十六进制",
    "十指",
    "十面埋伏",
    "十年寒窗",
    "十成",
    "百合",
    "百香果",
    "百事可乐",
    "百威",
    "百货",
    "百叶窗",
    "百态",
    "百灵",
    "百灵鸟",
    "百川",
    "百草",
    "百味",
    "百兽",
    "百戏",
    "百发百中",
    "百战百胜",
    "百思不得其解",
    "百尺竿头",
    "百里挑一",
    "百读不厌",
    "千古",
    "千金",
    "千里",
    "千里马",
    "千纸鹤",
    "千层饼",
    "千张",
    "千岛酱",
    "千禧",
    "千寻",
    "千秋",
    "千军万马",
    "千丝万缕",
    "千山万水",
    "千辛万苦",
    "千变万化",
    "千差万别",
    "千奇百怪",
    "千家万户",
    "万岁",
    "万年",
    "万里",
    "万圣节",
    "万花筒",
    "万用表",
    "万维网",
    "万象",
    "万古",
    "万家",
    "万州",
    "万分",
    "万千",
    "万万",
    "万劫不复",
    "万紫千红",
    "万众一心",
    "万水千山",
    "万不得已",
    "万古长青",
    "万家灯火",
    "万达",
    "零下",
    "零上",
    "零花钱",
    "零食",
    "零售",
    "零散",
    "零碎",
    "零工",
    "零用",
    "零星",
    "零头",
    "零基础",
    "零距离",
    "零风险",
    "零容忍",
    "一分之差",
    "一分一毫",
    "一分一秒",
    "一分耕耘",
    "一分为二",
    "一段时间",
    "一方面",
    "另一方面",
    "一系列",
    "一部分",
    "一次性",
    "一体化",
    "一揽子",
    "一大批",
    "一大堆",
    "一大半",
    "一大早",
    "一大片",
    "一窝蜂",
    "一溜烟",
    "一锅粥",
    "一团糟",
    "一盘棋",
    "一家人",
    "一家子",
    "一家亲",
    "一门心思",
    "一回头",
    "一转眼",
    "一眨眼",
    "两口子",
    "两口儿",
    "两回事",
    "两码事",
    "三只手",
    "三口之家",
    "四口之家",
    "零件",
    "零配件",
    "零卖",
    "零钱",
    "零用钱",
    "零活儿",
    "零嘴",
    "零打碎敲",
    "零敲碎打",
    "零存整取",
    "零和博弈",
    "一块儿",
    "一半",
    "一丁点",
    "一丁点儿",
    "再三",
    "一而再",
    "再而三",
    "一问三不知",
    "一波三折",
    "一日三秋",
    "一星半点",
    "一丝一毫",
    "一针一线",
    "一言一行",
    "一举一动",
    "一草一木",
    "一砖一瓦",
    "一板一眼",
    "一步一个脚印",
    "一朝一夕",
    "一颦一笑",
    "一唱一和",
    "一来一往",
    "一针见血",
    "一语道破",
    "一语中的",
    "三番两次",
    "三长两短",
    "两面三刀",
    "三顾茅庐",
    "三生有幸",
    "三足鼎立",
    "三令五申",
    "三从四德",
    "三头六臂",
    "三皇五帝",
    "三拳两脚",
    "四面楚歌",
    "四海为家",
    "五味杂陈",
    "六畜兴旺",
    "七手八脚",
    "七拼八凑",
    "八拜之交",
    "八面威风",
    "九牛二虎之力",
    "九泉之下",
    "十指连心",
    "百步穿杨",
    "百炼成钢",
    "百折不挠",
    "百感交集",
    "百口莫辩",
    "百废俱兴",
    "百思不解",
    "百般",
    "千钧一发",
    "千载难逢",
    "千篇一律",
    "千姿百态",
    "千秋万代",
    "万念俱灰",
    "万马奔腾",
    "万籁俱寂",
    "万象更新",
    "万事如意",
    "万事大吉",
    "万古流芳",
    "腊八",
    "腊八节",
    "腊八粥",
    "八一",
    "八一建军节",
    "一带一路",
    "一国两制",
    "两个一百年",
    "四个意识",
    "四个自信",
    "四个全面",
    "五位一体",
    "三个代表",
    "十八大",
    "十九大",
    "二十大",
    "三国",
    "三国演义",
    "三国杀",
    "三国志",
    "三体",
    "四大名著",
    "四大发明",
    "四大美女",
    "四大天王",
    "四大金刚",
    "五岳",
    "五经",
    "六艺",
    "八达岭",
    "八达岭长城",
    "九华山",
    "十三香",
    "一千零一夜",
    "七十二变",
    "一亩三分地",
    "一汽",
    "二汽",
    "一加",
    "一加一",
];

pub fn arabic_numbers(text: &str) -> String {
    // WeTextProcessing 中文 ITN whitelist 的 4 条复合词规范化（其余 78 条已由 PROTECTED/几规则覆盖）。
    let pre = text
        .replace("七乘二十四个小时", "7x24个小时")
        .replace("七乘二十四小时", "7x24小时")
        .replace("四S店", "4S店")
        .replace("四s店", "4s店");
    let mut chars: Vec<char> = pre.chars().collect();
    // “幺”仅在数字/点/幺相邻时当数字 1（幺二三零六、幺二七点零点零点幺）；幺妹/幺儿不动。
    for idx in 0..chars.len() {
        if chars[idx] == '幺' {
            let left = idx > 0 && is_yao_neighbor(chars[idx - 1]);
            let right = idx + 1 < chars.len() && is_yao_neighbor(chars[idx + 1]);
            if left || right {
                chars[idx] = '一';
            }
        }
    }
    let mut out = String::new();
    let mut i = 0usize;
    'outer: while i < chars.len() {
        let c = chars[i];
        if !is_num_start(c) {
            out.push(c);
            i += 1;
            continue;
        }
        // “百分之X / 千分之X / 万分之X”先把前缀原样输出，下一轮数字转换时再替换成 X% / X‰ / X‱。
        for p in [['百', '分', '之'], ['千', '分', '之'], ['万', '分', '之']] {
            if chars[i..].starts_with(&p)
                && i + 3 < chars.len()
                && (is_cn_digit(chars[i + 3]).is_some() || is_cn_unit(chars[i + 3]))
            {
                out.extend(p);
                i += 3;
                continue 'outer;
            }
        }
        let start = i;
        // “几十万分之一”：带“几”的约数分母后的“一”也保持汉字（规范：带几的约数用汉字）。
        if chars[start] == '一' && out.ends_with("分之") && out.contains('几') {
            out.push('一');
            i += 1;
            continue;
        }
        // “两个三个 / 一个两个 / 一天两天”：两个量词短语并列的概数。
        if let Some(len) = paired_measure_approx_len(&chars, start) {
            out.extend(&chars[start..start + len]);
            i = start + len;
            continue;
        }
        // “一两次 / 三两天 / 一两个月”里“两”会被下面的扫描当作量词断开，需先按概数保住。
        if chars[start] != '两'
            && is_cn_digit(chars[start]).is_some()
            && chars.get(start + 1) == Some(&'两')
            && chars
                .get(start + 2)
                .map(|c| is_unit_after_number(*c))
                .unwrap_or(false)
        {
            out.extend(&chars[start..start + 2]);
            i = start + 2;
            continue;
        }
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
        if let Some(dotted) = convert_dotted_digit_run(&chars[start..end]) {
            out.push_str(&dotted);
            i = end;
            continue;
        }
        if is_approximate_digit_pair(&chars, start, end) {
            out.extend(&chars[start..end]);
            i = end;
            continue;
        }
        if is_approximate_tens(&chars, start, end) {
            out.extend(&chars[start..end]);
            i = end;
            continue;
        }
        if is_approximate_place_tail(&chars[start..end]) {
            out.extend(&chars[start..end]);
            i = end;
            continue;
        }
        // 带“几”的约数按汉语规范用汉字：十几 / 几十 / 一百几十次 / 几十万分之一。
        let before_ji = start > 0 && chars[start - 1] == '几';
        let after_ji = chars.get(end) == Some(&'几');
        if before_ji || after_ji {
            out.extend(&chars[start..end]);
            i = end;
            continue;
        }
        if is_protected(&chars, start, end) {
            out.extend(&chars[start..end]);
            i = end;
            continue;
        }
        // “千问/百度/千米/千克/十字/百姓/万能”这类词里的单位字不是数字；
        // 只有“第十”“十年”“百分之百”这类明确的数字语境才继续转换。
        let after_ratio_prefix =
            out.ends_with("百分之") || out.ends_with("千分之") || out.ends_with("万分之");
        if !standalone_unit_allowed(&chars, start, end) && !after_ratio_prefix {
            out.extend(&chars[start..end]);
            i = end;
            continue;
        }
        let mut ratio_suffix: Option<&str> = None;
        for (prefix, suffix) in [("百分之", "%"), ("千分之", "‰"), ("万分之", "‱")] {
            if out.ends_with(prefix) {
                out.truncate(out.len() - prefix.len());
                ratio_suffix = Some(suffix);
                break;
            }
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
                    if let Some(s) = ratio_suffix {
                        out.push_str(s);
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
                        if let Some(s) = ratio_suffix {
                            out.push_str(s);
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
                if let Some(s) = ratio_suffix {
                    out.push_str(s);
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
            if let Some(s) = ratio_suffix {
                out.push_str(s);
            }
        } else {
            out.extend(&chars[start..end]);
        }
        i = end;
    }
    convert_ascii_fractions(&out)
}

fn is_yao_neighbor(c: char) -> bool {
    is_cn_digit(c).is_some() || c == '点' || c == '幺' || c.is_ascii_digit()
}

/// 多个点分段的汉字数字（IP/版本号式）：一二七点零点零点一 -> 127.0.0.1。
/// 单点小数/时刻不走这里；末段为空（“一点两点”）不转换，避免误伤口语句。
fn convert_dotted_digit_run(run: &[char]) -> Option<String> {
    if run.iter().filter(|c| **c == '点').count() < 2 {
        return None;
    }
    let mut out = String::new();
    let mut need_digit = true;
    for &c in run {
        if c == '点' {
            if need_digit {
                return None;
            }
            out.push('.');
            need_digit = true;
        } else {
            let d = is_cn_digit(c)?;
            out.push(char::from_digit(d, 10)?);
            need_digit = false;
        }
    }
    if need_digit {
        return None;
    }
    Some(out)
}

/// 已转成阿拉伯数字的中文分数：3分之1 -> 1/3，-3分之2 -> -2/3（分母/分子可为小数）。
fn convert_ascii_fractions(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0usize;
    while i < chars.len() {
        let mut j = i;
        if chars[j] == '-' {
            j += 1;
        }
        let n_start = j;
        while j < chars.len() && chars[j].is_ascii_digit() {
            j += 1;
        }
        if j == n_start {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        if j + 1 < chars.len() && chars[j] == '.' && chars[j + 1].is_ascii_digit() {
            j += 1;
            while j < chars.len() && chars[j].is_ascii_digit() {
                j += 1;
            }
        }
        if j + 1 < chars.len() && chars[j] == '分' && chars[j + 1] == '之' {
            let d_start = j + 2;
            let mut k = d_start;
            while k < chars.len() && chars[k].is_ascii_digit() {
                k += 1;
            }
            let mut has_den = k > d_start;
            if k < chars.len() && chars[k] == '.' {
                let dot = k;
                k += 1;
                let frac_start = k;
                while k < chars.len() && chars[k].is_ascii_digit() {
                    k += 1;
                }
                if k > frac_start {
                    has_den = true;
                } else {
                    k = dot;
                }
            }
            if has_den {
                let num: String = chars[i..j].iter().collect();
                let den: String = chars[d_start..k].iter().collect();
                if let Some(rest) = num.strip_prefix('-') {
                    out.push('-');
                    out.push_str(&den);
                    out.push('/');
                    out.push_str(rest);
                } else {
                    out.push_str(&den);
                    out.push('/');
                    out.push_str(&num);
                }
                i = k;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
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

/// 两个不同的小数字并列（两三、三五、三四…）表示概数，不是两位数。
fn is_approximate_pair_value(a: u32, b: u32) -> bool {
    (1..=9).contains(&a) && (1..=9).contains(&b) && a != b
}

/// 纯两位小数字后紧跟量词/单位时表示概数，例如“两三个 / 一两天 / 三五个”，
/// 不是数字 23 / 12 / 35。只对紧跟着量词/单位的纯两位小数字生效，不影响年份
/// （二零二六年）、电话号码、计数字串等真正的数字序列。
fn is_approximate_digit_pair(chars: &[char], start: usize, end: usize) -> bool {
    let run = &chars[start..end];
    if run.len() != 2 || !run.iter().all(|c| is_cn_digit(*c).is_some()) {
        return false;
    }
    let next = match chars.get(end) {
        Some(c) => *c,
        None => return false,
    };
    if !is_unit_after_number(next) {
        return false;
    }
    let a = is_cn_digit(run[0]).unwrap_or(0);
    let b = is_cn_digit(run[1]).unwrap_or(0);
    is_approximate_pair_value(a, b)
}

/// 两个不同小数字 + 十（三五十 / 七八十 / 一二十）是概数，不是 3510 / 7810。
fn is_approximate_tens(chars: &[char], start: usize, end: usize) -> bool {
    let run = &chars[start..end];
    if run.len() != 3 || run[2] != '十' {
        return false;
    }
    let (Some(a), Some(b)) = (is_cn_digit(run[0]), is_cn_digit(run[1])) else {
        return false;
    };
    is_approximate_pair_value(a, b)
}

/// 含十/百/千/万/亿的数词尾部用相邻数字表概数：
/// 四十五六岁（45–46）、一百二三十个（120–130）、一二百套（100–200）。
fn is_approximate_place_tail(run: &[char]) -> bool {
    let n = run.len();
    if n < 3 || !run.iter().any(|c| is_cn_unit(*c)) {
        return false;
    }
    let has_big = run.iter().any(|c| matches!(c, '百' | '千' | '万' | '亿'));
    // 末尾是十/百/千/万/亿：前面紧跟两个不同小数字（二三千、三五万、一二百）
    // 或“两个不同小数字 + 十”（三四十万、五六十亿）。
    if is_cn_unit(run[n - 1]) {
        if n == 3 || has_big {
            if let (Some(a), Some(b)) = (is_cn_digit(run[n - 3]), is_cn_digit(run[n - 2])) {
                if is_approximate_pair_value(a, b) {
                    return true;
                }
            }
        }
        if has_big && n >= 4 && run[n - 2] == '十' {
            if let (Some(a), Some(b)) = (is_cn_digit(run[n - 4]), is_cn_digit(run[n - 3])) {
                if is_approximate_pair_value(a, b) {
                    return true;
                }
            }
        }
    }
    // 四十五六 / 二十三四：末尾两个不同小数字并列表概数
    if let (Some(a), Some(b)) = (is_cn_digit(run[n - 2]), is_cn_digit(run[n - 1])) {
        if is_approximate_pair_value(a, b) && (has_big || (run.len() <= 4 && run.contains(&'十')))
        {
            return true;
        }
    }
    false
}

/// “两个三个 / 一个两个 / 一天两天”：同一量词重复的相邻小数字也是概数。
/// 返回应原样保留的字符数（4 = 数字+量词+数字+量词）。
fn paired_measure_approx_len(chars: &[char], start: usize) -> Option<usize> {
    let d1 = is_cn_digit(*chars.get(start)?)?;
    let u1 = *chars.get(start + 1)?;
    let d2 = is_cn_digit(*chars.get(start + 2)?)?;
    let u2 = *chars.get(start + 3)?;
    if u1 == u2 && is_unit_after_number(u1) && is_approximate_pair_value(d1, d2) {
        Some(4)
    } else {
        None
    }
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
            // “一个/一点”等保护词若前面紧接数字或“第”，说明它是更大数词的一部分
            // （二十一个、十一点、第一个），不能整段挡掉转换。
            if s > 0 && (is_cn_num(chars[s - 1]) || chars[s - 1] == '第') {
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
    let after_fen_zhi = start >= 2 && chars[start - 2] == '分' && chars[start - 1] == '之';
    // “两”保留为中文词（两个/两次/两点），不写成 2；两百/两千等仍然按数字转换。
    if chars[start] == '两' {
        return after_fen_zhi;
    }
    if start > 0 && chars[start - 1] == '第' {
        return true;
    }
    let prev = if start > 0 { chars[start - 1] } else { ' ' };
    if after_fen_zhi {
        return true;
    }
    // “三块五”里的“块”是量词；不能把“张三”的“张”也当量词上下文。
    let prev_measure_after_num = start >= 2
        && is_unit_after_number(prev)
        && (is_cn_num(chars[start - 2]) || chars[start - 2].is_ascii_digit());
    let prev_ok = start == 0
        || prev.is_whitespace()
        || is_punct(prev)
        || prev == '点'
        || prev_measure_after_num
        || after_fen_zhi;
    match chars.get(end) {
        Some(next) => {
            if is_cn_digit(*next).is_some() || is_cn_unit(*next) || is_unit_after_number(*next) {
                return true;
            }
            if *next == '多' || *next == '几' {
                return false;
            }
            // 单个数字后必须是标点/空白边界，否则多半是“三明治/统一/五花肉/张三”这类词。
            (next.is_whitespace() || is_punct(*next)) && prev_ok
        }
        None => prev_ok,
    }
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
    let has_shi = run.contains(&'十');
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
    let t = correct::capitalize_english_words_for(&t, hotwords);
    (collapse(&t), changes)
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

#[cfg(test)]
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
            let tight_unit = out.ends_with("4S") || out.ends_with("4s");
            if ((is_han(prev) && c.is_ascii_alphabetic())
                || (prev.is_ascii_alphabetic() && is_han(c)))
                && !out.ends_with(' ')
                && !tight_unit
            {
                out.push(' ');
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
        ("permille", "千分之三", "3‰"),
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
        ("approx-liang3", "两三个", "两三个"),
        ("approx-tens-tail", "四十五六岁", "四十五六岁"),
        ("approx-ji", "一百几十次", "一百几十次"),
        ("whitelist-sc", "四川", "四川"),
        ("whitelist-sandwich", "三明治", "三明治"),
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
    fn semantic_punct_does_not_split_word_internal_conjunctions() {
        assert_eq!(
            semantic_punct("我们大家之所以这样做"),
            "我们大家之所以这样做"
        );
        assert!(!semantic_punct("我们大家之所以这样做").contains("，所以"));
        assert_eq!(semantic_punct("这是理所当然的事情"), "这是理所当然的事情");
        assert_eq!(semantic_punct("这家公司其实力很强"), "这家公司其实力很强");
        assert_eq!(semantic_punct("他是名副其实的高手"), "他是名副其实的高手");
        assert_eq!(semantic_punct("我不知其所以然"), "我不知其所以然");
        assert!(semantic_punct("他完成了任务与此同时我们也完成了").contains("任务，与此同时"));
        assert!(semantic_punct("今天下雨了因此活动取消").contains("下雨了，因此"));
        assert!(semantic_punct("价格便宜然而质量不好").contains("便宜，然而"));
        assert_eq!(run_auto("你好，"), "你好。");
        assert_eq!(run_auto("你好、"), "你好。");
    }

    #[test]
    fn auto_punctuate_question_at_long_pause() {
        let raw = "你今天吃饭了吗我吃过了";
        let tokens: Vec<String> = raw.chars().map(|c| c.to_string()).collect();
        let mut starts = Vec::new();
        let mut t = 0.0f32;
        for (i, _) in tokens.iter().enumerate() {
            if i == 7 {
                t += 1.5; // “吗”后长停顿
            } else if i > 0 {
                t += 0.2;
            }
            starts.push(t);
        }
        let mut o = opts();
        o.auto_punc = true;
        let (out, _) = normalize(raw, &tokens, &starts, &o, &[]);
        assert_eq!(out, "你今天吃饭了吗？我吃过了。");
    }

    #[test]
    fn expanded_conjunctions_insert_and_guards() {
        assert_eq!(
            semantic_punct("换句话说这个方案不行"),
            "换句话说，这个方案不行"
        );
        assert_eq!(semantic_punct("也就是说我们得走了"), "也就是说，我们得走了");
        assert_eq!(semantic_punct("总的来说效果不错"), "总的来说，效果不错");
        assert_eq!(
            semantic_punct("与此同时我们也要努力"),
            "与此同时，我们也要努力"
        );
        assert_eq!(
            semantic_punct("另一方面我们要控制成本"),
            "另一方面，我们要控制成本"
        );
        assert!(semantic_punct("会议开始了在此之前我们已经准备好了")
            .contains("会议开始了，在此之前我们已经准备好了"));
        assert!(semantic_punct("会议结束了在此之后我们继续讨论")
            .contains("会议结束了，在此之后我们继续讨论"));
        assert!(
            semantic_punct("他拒绝了这个提议然而我们没有放弃").contains("提议，然而我们没有放弃")
        );
        assert!(semantic_punct("他很努力于是成功了").contains("他很努力，于是成功了"));
        assert!(
            semantic_punct("我讲完了接下来我们看第二点").contains("我讲完了，接下来我们看第二点")
        );
    }

    #[test]
    fn hotword_names_canonical_case_through_normalize() {
        let hot = vec![
            Hotword {
                word: "GitHub".into(),
                wrong: "开源项目".into(),
                py: String::new(),
                src: "手动".into(),
                ci: false,
                fuzzy: true,
            },
            Hotword {
                word: "Skill".into(),
                wrong: "技能".into(),
                py: String::new(),
                src: "手动".into(),
                ci: false,
                fuzzy: true,
            },
            Hotword {
                word: "Agent".into(),
                wrong: "智能体".into(),
                py: String::new(),
                src: "手动".into(),
                ci: false,
                fuzzy: true,
            },
        ];
        let mut o = opts();
        o.auto_punc = false;
        o.arabic_num = false;
        let (same, _) = normalize("GITHUB SKILL AGENT", &[], &[], &o, &hot);
        assert_eq!(same, "GitHub Skill Agent");
        let (mixed, _) = normalize("用github和skill以及agent", &[], &[], &o, &hot);
        assert_eq!(mixed, "用 GitHub 和 Skill 以及 Agent");
        let (corrected, _) = normalize("帮我打开开源项目，再看看技能和智能体", &[], &[], &o, &hot);
        assert_eq!(corrected, "帮我打开 GitHub，再看看 Skill 和 Agent");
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
        assert_eq!(run("千分之三"), "3‰");
        assert_eq!(run("千分之三点五"), "3.5‰");
        assert_eq!(run("千分之零点七"), "0.7‰");
        assert_eq!(run("千分之二百五十"), "250‰");
        assert_eq!(run("万分之五"), "5‱");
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
        // “两三个”是概数，不是 23 个
        assert_eq!(run("两三个"), "两三个");
        assert_eq!(run("两三天"), "两三天");
        assert_eq!(run("两三年"), "两三年");
        assert_eq!(run("一两次"), "一两次");
        assert_eq!(run("一两个"), "一两个");
        assert_eq!(run("三四个"), "三四个");
        assert_eq!(run("三五个"), "三五个");
        assert_eq!(run("七八个"), "七八个");
        assert_eq!(run("两三个人"), "两三个人");
        assert_eq!(run("两三个小时"), "两三个小时");
        assert_eq!(run("两个三个"), "两个三个");
        assert_eq!(run("一个两个"), "一个两个");
        assert_eq!(run("一天两天"), "一天两天");
        assert_eq!(run("三五十个"), "三五十个");
        assert_eq!(run("七八十个"), "七八十个");
        assert_eq!(run("四十五六岁"), "四十五六岁");
        assert_eq!(run("一二百套"), "一二百套");
        assert_eq!(run("一百二三十个"), "一百二三十个");
        assert_eq!(run("三四天"), "三四天");
        assert_eq!(run("五六米"), "五六米");
        assert_eq!(run("七八十岁"), "七八十岁");
        assert_eq!(run("十几"), "十几");
        assert_eq!(run("十几天"), "十几天");
        assert_eq!(run("几十年"), "几十年");
        assert_eq!(run("一百几十次"), "一百几十次");
        assert_eq!(run("几十万分之一"), "几十万分之一");
        assert_eq!(run("三五百套"), "三五百套");
        assert_eq!(run("三五千"), "三五千");
        assert_eq!(run("三五万"), "三五万");
        assert_eq!(run("三四万"), "三四万");
        assert_eq!(run("三四十万"), "三四十万");
        assert_eq!(run("五六十万"), "五六十万");
        assert_eq!(run("七百三四十"), "七百三四十");
        assert_eq!(run("一万六七"), "一万六七");
        assert_eq!(run("三万四五"), "三万四五");
        assert_eq!(run("三四十亿"), "三四十亿");
        assert_eq!(run("三四千"), "三四千");
        assert_eq!(run("二三百"), "二三百");
        assert_eq!(run("五六百块"), "五六百块");
        assert_eq!(run("一千六七"), "一千六七");
        assert_eq!(run("二千七八"), "二千七八");
        assert_eq!(run("三四万吨"), "三四万吨");
        assert_eq!(run("两三家"), "两三家");
        assert_eq!(run("两三种"), "两三种");
        assert_eq!(run("两三口人"), "两三口人");
        assert_eq!(run("三四人"), "三四人");
        assert_eq!(run("三两个"), "三两个");
        assert_eq!(run("三两个月"), "三两个月");
        // 精确数字仍正常转
        assert_eq!(run("二十三个"), "23个");
        assert_eq!(run("十五个"), "15个");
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
    fn common_non_numeric_words_kept_chinese() {
        for s in [
            "二维码",
            "统一",
            "星期一",
            "星期日",
            "四川",
            "三亚",
            "九寨沟",
            "一会儿",
            "一致",
            "一同",
            "一向",
            "三明治",
            "三角形",
            "三文鱼",
            "五花肉",
            "八宝粥",
            "二锅头",
            "九宫格",
            "一个",
            "一个多月",
            "一共有多少人",
            "不管三七二十一",
            "一点一滴",
            "一分之差",
            "十万八千里",
            "十二五",
            "十四五",
            "一段时间",
            "一方面",
            "另一方面",
            "一系列",
            "一部分",
            "一次性",
            "一体化",
            "一家人",
            "一门心思",
            "两回事",
            "三口之家",
            "零件",
            "零钱",
            "再三",
            "一块儿",
            "一半",
            "一问三不知",
            "一而再",
            "再而三",
            "一波三折",
            "一针见血",
            "三长两短",
            "五花大绑",
            "九牛二虎之力",
            "万事如意",
            "腊八粥",
            "八一建军节",
            "一带一路",
            "一国两制",
            "三国演义",
            "三体",
            "张三",
            "一贫如洗",
            "四大名著",
            "八达岭长城",
            "九华山",
            "十三香",
            "一千零一夜",
            "七十二变",
        ] {
            assert_eq!(run(s), s, "误转中文词: {s}");
        }
        assert_eq!(run("零下五度"), "零下5度");
        assert_eq!(run("一个苹果"), "一个苹果");
        assert_eq!(run("我叫张三"), "我叫张三");
        assert_eq!(run("张三丰"), "张三丰");
        assert_eq!(run("三个苹果"), "3个苹果");
        assert_eq!(run("五个人"), "5个人");
        assert_eq!(run("他是名副其实的高手"), "他是名副其实的高手");
        assert_eq!(run("十一点"), "11点");
        assert_eq!(run("二十一个"), "21个");
        assert_eq!(run("一百零一个"), "101个");
        assert_eq!(run("第一个"), "第1个");
        assert_eq!(run("有一个"), "有一个");
        assert_eq!(run("一百八"), "180");
        assert_eq!(run("一百二"), "120");
        assert_eq!(run("两百三"), "230");
        assert_eq!(run("一千八"), "1800");
        assert_eq!(run("一千二"), "1200");
        assert_eq!(run("一万八"), "18000");
        assert_eq!(run("一万二"), "12000");
        assert_eq!(run("一万二千五"), "12500");
        assert_eq!(run("一万二千零五"), "12005");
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

    #[test]
    fn unified_all_previous_points_coverage() {
        // WeTextProcessing（Apache-2.0）中文 ITN whitelist 82/82 逐条回归
        // （itn/chinese/data/default/whitelist.tsv，含 4 条复合词规范化）。
        let whitelist = [
            ("三七二十一", "三七二十一"),
            ("一共", "一共"),
            ("一个", "一个"),
            ("一下", "一下"),
            ("一些", "一些"),
            ("一起", "一起"),
            ("一会", "一会"),
            ("一路", "一路"),
            ("二维码", "二维码"),
            ("慢一点", "慢一点"),
            ("一般", "一般"),
            ("统一", "统一"),
            ("星期一", "星期一"),
            ("星期二", "星期二"),
            ("星期三", "星期三"),
            ("星期四", "星期四"),
            ("星期五", "星期五"),
            ("星期六", "星期六"),
            ("一年一度", "一年一度"),
            ("一点一滴", "一点一滴"),
            ("三心二意", "三心二意"),
            ("阳春三月", "阳春三月"),
            ("七嘴八舌", "七嘴八舌"),
            ("四分五裂", "四分五裂"),
            ("七荤八素", "七荤八素"),
            ("三纲五常", "三纲五常"),
            ("三姑六婆", "三姑六婆"),
            ("四大皆空", "四大皆空"),
            ("五体投地", "五体投地"),
            ("六神无主", "六神无主"),
            ("七窍生烟", "七窍生烟"),
            ("七擒七纵", "七擒七纵"),
            ("八仙过海", "八仙过海"),
            ("十恶不赦", "十恶不赦"),
            ("一言九鼎", "一言九鼎"),
            ("一应俱全", "一应俱全"),
            ("一窍不通", "一窍不通"),
            ("一盘散沙", "一盘散沙"),
            ("十全十美", "十全十美"),
            ("一五一十", "一五一十"),
            ("让你三分", "让你三分"),
            ("乱七八糟", "乱七八糟"),
            ("一日三餐", "一日三餐"),
            ("十分高兴", "十分高兴"),
            ("十万八千里", "十万八千里"),
            ("四川", "四川"),
            ("三明", "三明"),
            ("九寨沟", "九寨沟"),
            ("七里河", "七里河"),
            ("九江", "九江"),
            ("六安", "六安"),
            ("十堰", "十堰"),
            ("八公山", "八公山"),
            ("七台河", "七台河"),
            ("五常", "五常"),
            ("四平", "四平"),
            ("四子王旗", "四子王旗"),
            ("三亚", "三亚"),
            ("二连浩特", "二连浩特"),
            ("零陵", "零陵"),
            ("五台山", "五台山"),
            ("六盘水", "六盘水"),
            ("八宿", "八宿"),
            ("十二五", "十二五"),
            ("十三五", "十三五"),
            ("十四五", "十四五"),
            ("几十万", "几十万"),
            ("几百万", "几百万"),
            ("几千万", "几千万"),
            ("十几万", "十几万"),
            ("二十几万", "二十几万"),
            ("三十几万", "三十几万"),
            ("四十几万", "四十几万"),
            ("五十几万", "五十几万"),
            ("六十几万", "六十几万"),
            ("七十几万", "七十几万"),
            ("八十几万", "八十几万"),
            ("九十几万", "九十几万"),
            ("七乘二十四小时", "7x24小时"),
            ("七乘二十四个小时", "7x24个小时"),
            ("四S店", "4S店"),
            ("四s店", "4s店"),
        ];
        for (input, want) in whitelist {
            assert_eq!(run(input), want, "whitelist: {input}");
        }

        // 概数 / 单字边界 / 省略尾数单位 / 精确数字
        let numbers = [
            ("两三个", "两三个"),
            ("两个三个", "两个三个"),
            ("一两次", "一两次"),
            ("四十五六岁", "四十五六岁"),
            ("一二百套", "一二百套"),
            ("一百二三十", "一百二三十"),
            ("三五千", "三五千"),
            ("三五万", "三五万"),
            ("三四十万", "三四十万"),
            ("五六十万", "五六十万"),
            ("三四十亿", "三四十亿"),
            ("十几", "十几"),
            ("十几天", "十几天"),
            ("几十年", "几十年"),
            ("一百几十次", "一百几十次"),
            ("几十万分之一", "几十万分之一"),
            ("两三家", "两三家"),
            ("两三种", "两三种"),
            ("三四人", "三四人"),
            ("三个苹果", "3个苹果"),
            ("五个人", "5个人"),
            ("十一点", "11点"),
            ("第一个", "第1个"),
            ("二十一个", "21个"),
            ("一百零一个", "101个"),
            ("一百八", "180"),
            ("一百二", "120"),
            ("两百三", "230"),
            ("一千八", "1800"),
            ("一千二", "1200"),
            ("一万八", "18000"),
            ("一万二", "12000"),
            ("一万二千五", "12500"),
            ("一万二千零五", "12005"),
            ("二十三个", "23个"),
            ("十五个", "15个"),
            ("张三", "张三"),
            ("我叫张三", "我叫张三"),
            ("一贫如洗", "一贫如洗"),
            ("三明治", "三明治"),
            ("五花肉", "五花肉"),
            ("统一", "统一"),
            ("零下五度", "零下5度"),
            ("三分之一", "1/3"),
            ("二分之一", "1/2"),
            ("十六分之三", "3/16"),
            ("十二分之七", "7/12"),
            ("现场有十二分之七的观众", "现场有7/12的观众"),
            ("二分之三是一个假分数", "3/2是一个假分数"),
            ("负三分之二", "-2/3"),
            ("百分之百", "100%"),
            ("千分之三", "3‰"),
            ("千分之三点五", "3.5‰"),
            ("千分之零点七", "0.7‰"),
            ("千分之二百五十", "250‰"),
            ("万分之五", "5‱"),
            ("幺二三零六", "12306"),
            ("幺幺零", "110"),
            ("幺二七点零点零点幺", "127.0.0.1"),
            ("幺妹", "幺妹"),
            ("幺儿", "幺儿"),
            ("幺鸡", "幺鸡"),
        ];
        for (input, want) in numbers {
            assert_eq!(run(input), want, "number: {input}");
        }

        // 断句/标点：连词扩充、词内保护、问号与收尾
        assert_eq!(
            semantic_punct("我们大家之所以这样做"),
            "我们大家之所以这样做"
        );
        assert_eq!(semantic_punct("这是理所当然的事情"), "这是理所当然的事情");
        assert_eq!(semantic_punct("这家公司其实力很强"), "这家公司其实力很强");
        assert!(semantic_punct("换句话说这个方案不行").contains("换句话说，"));
        assert!(semantic_punct("他完成了任务与此同时我们也完成了").contains("任务，与此同时"));
        assert!(semantic_punct("今天下雨了因此活动取消").contains("下雨了，因此"));
        assert!(semantic_punct("价格便宜然而质量不好").contains("便宜，然而"));
        assert_eq!(run_auto("你好，"), "你好。");
        assert_eq!(run_auto("我不知道为什么"), "我不知道为什么。");
        assert_eq!(run_auto("这是为什么"), "这是为什么？");
        assert_eq!(run_auto("你叫什么"), "你叫什么？");
        assert_eq!(run_auto("这没什么"), "这没什么。");
        assert_eq!(run_auto("这不算什么"), "这不算什么。");
    }
}
