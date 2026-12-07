//! 识别结果上屏门禁：纯数字/纯符号/过短内容不自动上屏，留给用户确认。

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateVerdict {
    Allow,
    Hold(&'static str),
}

fn is_han(c: char) -> bool {
    matches!(c, '\u{4e00}'..='\u{9fff}')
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
            | ','
            | '.'
            | '!'
            | '?'
            | ';'
            | ':'
            | '"'
            | '\''
            | '('
            | ')'
            | '['
            | ']'
    )
}

/// 规则：
/// - 纯数字/纯符号（无汉字且无字母）默认 Hold；
/// - 语义字符（汉字+字母+数字）少于 `hold_short_min` 时 Hold；
/// - 其余 Allow。Hold 只阻止自动上屏，不丢弃文本。
pub fn classify(text: &str, hold_numeric: bool, hold_short_min: u32) -> GateVerdict {
    let trimmed = text.trim();
    let stripped = trimmed.trim_end_matches(is_punct).trim();
    if stripped.is_empty() {
        return GateVerdict::Hold("空文本");
    }

    let mut han = 0usize;
    let mut alpha = 0usize;
    let mut digit = 0usize;
    let mut symbol = 0usize;
    for c in stripped.chars() {
        if is_han(c) {
            han += 1;
        } else if c.is_alphabetic() {
            alpha += 1;
        } else if c.is_numeric() {
            digit += 1;
        } else if !c.is_whitespace() {
            symbol += 1;
        }
    }

    if hold_numeric && han == 0 && alpha == 0 {
        return GateVerdict::Hold(if digit > 0 && symbol > 0 {
            "纯数字/符号"
        } else if digit > 0 {
            "纯数字"
        } else {
            "纯符号"
        });
    }

    if hold_short_min > 0 && han + alpha + digit < hold_short_min as usize {
        return GateVerdict::Hold("过短");
    }

    GateVerdict::Allow
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verdict(text: &str) -> GateVerdict {
        classify(text, true, 2)
    }

    #[test]
    fn holds_pure_digits_and_symbols() {
        assert_eq!(verdict("123456"), GateVerdict::Hold("纯数字"));
        assert_eq!(verdict("13800138000"), GateVerdict::Hold("纯数字"));
        assert_eq!(verdict("10086"), GateVerdict::Hold("纯数字"));
        assert_eq!(verdict("3.14"), GateVerdict::Hold("纯数字/符号"));
        assert_eq!(verdict("100%"), GateVerdict::Hold("纯数字/符号"));
        assert_eq!(verdict("#@$"), GateVerdict::Hold("纯符号"));
    }

    #[test]
    fn holds_short_semantic_text() {
        assert_eq!(verdict("嗯"), GateVerdict::Hold("过短"));
        assert_eq!(verdict("好"), GateVerdict::Hold("过短"));
        assert_eq!(verdict("A"), GateVerdict::Hold("过短"));
        assert_eq!(verdict("1"), GateVerdict::Hold("纯数字"));
    }

    #[test]
    fn allows_normal_text() {
        assert_eq!(verdict("OK"), GateVerdict::Allow);
        assert_eq!(verdict("第三季度营收增长"), GateVerdict::Allow);
        assert_eq!(verdict("ABC123"), GateVerdict::Allow);
        assert_eq!(verdict("你好。"), GateVerdict::Allow);
    }

    #[test]
    fn can_disable_each_rule() {
        assert_eq!(classify("123456", false, 2), GateVerdict::Allow);
        assert_eq!(classify("嗯", true, 0), GateVerdict::Allow);
        assert_eq!(classify("嗯", true, 1), GateVerdict::Allow);
    }
}
