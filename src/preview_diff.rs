//! 预览草稿 → 最终离线文本的字符级差异，用于强弱高亮。
//!
//! 不依赖 textnorm 内部偏移（阿拉伯数字/空格/大小写/句末都可能改变长度），
//! 只对最终文本做 LCS diff；热词命中另用子串定位，强高亮优先。

use crate::correct::Change;

#[derive(Default, Debug, Clone)]
pub struct Spans {
    pub hot: Vec<(usize, usize)>,
    pub weak: Vec<(usize, usize)>,
}

/// 只按 changes 的 to 子串定位热词/纠错范围（字符索引，闭开区间），用于实时预览与最终预览。
pub fn hot_spans_for(text: &str, changes: &[Change]) -> Vec<(usize, usize)> {
    let out: Vec<char> = text.chars().collect();
    if out.is_empty() {
        return Vec::new();
    }
    let mut hot = Vec::new();
    for c in changes {
        if c.to.is_empty() {
            continue;
        }
        let needle: Vec<char> = c.to.chars().collect();
        let mut i = 0;
        while i + needle.len() <= out.len() {
            if out[i..i + needle.len()] == needle[..] {
                hot.push((i, i + needle.len()));
                i += needle.len();
            } else {
                i += 1;
            }
        }
    }
    merge_limited(hot, 20)
}

pub fn build(preview: &str, final_text: &str, changes: &[Change]) -> Spans {
    let out: Vec<char> = final_text.chars().collect();
    if out.is_empty() {
        return Spans::default();
    }
    let src: Vec<char> = preview.chars().collect();
    let raw = if src.is_empty() || src.len() > 1200 || out.len() > 1200 {
        Vec::new()
    } else {
        diff_spans(&src, &out)
    };
    let hot = hot_spans_for(final_text, changes);
    let mut weak = Vec::new();
    for r in raw {
        if hot.iter().any(|h| h.0 < r.1 && h.1 > r.0) {
            continue;
        }
        // 纯标点插入只淡入，不画虚线；这里保留 span，前端按内容不再额外强调。
        weak.push(r);
    }
    weak = merge_limited(weak, 40);
    Spans { hot, weak }
}

fn diff_spans(a: &[char], b: &[char]) -> Vec<(usize, usize)> {
    let n = a.len();
    let m = b.len();
    if n == 0 || m == 0 {
        return Vec::new();
    }
    let mut dp = vec![vec![0u16; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i][j] = if a[i] == b[j] {
                dp[i + 1][j + 1].saturating_add(1)
            } else {
                dp[i + 1][j].max(dp[i][j + 1])
            };
        }
    }
    let mut i = 0;
    let mut j = 0;
    let mut spans = Vec::new();
    let mut start: Option<usize> = None;
    while i < n && j < m {
        if a[i] == b[j] {
            if let Some(s) = start.take() {
                spans.push((s, j));
            }
            i += 1;
            j += 1;
        } else if dp[i + 1][j] >= dp[i][j + 1] {
            i += 1;
        } else {
            if start.is_none() {
                start = Some(j);
            }
            j += 1;
        }
    }
    while j < m {
        if start.is_none() {
            start = Some(j);
        }
        j += 1;
    }
    if let Some(s) = start {
        spans.push((s, m));
    }
    // 单个字符且最终是标点：保留为弱 span，前端淡入。
    spans
}

fn merge_limited(mut v: Vec<(usize, usize)>, limit: usize) -> Vec<(usize, usize)> {
    v.sort_unstable();
    let mut out: Vec<(usize, usize)> = Vec::new();
    for r in v {
        if r.1 <= r.0 {
            continue;
        }
        if let Some(last) = out.last_mut() {
            if r.0 <= last.1 {
                last.1 = last.1.max(r.1);
                continue;
            }
        }
        out.push(r);
        if out.len() >= limit {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_has_no_diff() {
        let s = build("你好世界", "你好世界", &[]);
        assert!(s.hot.is_empty() && s.weak.is_empty());
    }

    #[test]
    fn replacement_is_weak() {
        let s = build("太放时间", "开放时间", &[]);
        assert!(!s.weak.is_empty());
    }

    #[test]
    fn hotword_is_hot() {
        let c = Change {
            from: "并娇".into(),
            to: "病娇".into(),
            layer: "词库".into(),
            src: "手动".into(),
        };
        let s = build("并娇", "病娇", &[c]);
        assert!(s.hot.contains(&(0, 2)));
    }

    #[test]
    fn hot_spans_for_locates_all_occurrences() {
        let c = Change {
            from: "前文".into(),
            to: "千问".into(),
            layer: "词库".into(),
            src: "手动".into(),
        };
        let spans = hot_spans_for("今天千问和千问", &[c]);
        assert_eq!(spans, vec![(2, 4), (5, 7)]);
    }
}
