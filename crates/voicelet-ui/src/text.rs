//! B2 文本模型：单/多行编辑、选区、光标、IME 组合串、UTF-16 映射。
//! 只存字符（`char`），不依赖 Win32/D2D；排版与命中测试在 render.rs。

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    None,
    Single,
    Multi,
}

impl Focus {
    pub fn label(self) -> &'static str {
        match self {
            Focus::None => "无",
            Focus::Single => "单行",
            Focus::Multi => "多行",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Composition {
    /// 组合串在 `chars` 中的起始索引。
    pub start: usize,
    /// 组合串长度（字符数）。
    pub len: usize,
    /// IME 光标在组合串内的字符偏移。
    pub cursor: usize,
}

#[derive(Clone, Debug, Default)]
pub struct TextEditor {
    pub chars: Vec<char>,
    pub caret: usize,
    pub anchor: usize,
    pub comp: Option<Composition>,
    pub scroll_x: f32,
    pub scroll_y: f32,
    pending_high: Option<u16>,
}

impl TextEditor {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.chars.len()
    }

    pub fn is_empty(&self) -> bool {
        self.chars.is_empty()
    }

    pub fn text(&self) -> String {
        self.chars.iter().collect()
    }

    pub fn is_composing(&self) -> bool {
        self.comp.is_some()
    }

    fn clamp_pos(&self, pos: usize) -> usize {
        pos.min(self.chars.len())
    }

    pub fn selection(&self) -> Option<(usize, usize)> {
        if self.caret == self.anchor {
            None
        } else if self.caret < self.anchor {
            Some((self.caret, self.anchor))
        } else {
            Some((self.anchor, self.caret))
        }
    }

    pub fn selected_text(&self) -> Option<String> {
        self.selection()
            .map(|(a, b)| self.chars[a..b].iter().collect())
    }

    pub fn delete_selection(&mut self) -> bool {
        if let Some((a, b)) = self.selection() {
            self.chars.drain(a..b);
            self.caret = a;
            self.anchor = a;
            if let Some(c) = self.comp {
                if b <= c.start {
                    // 选区在组合串之前，组合串整体左移。
                    self.comp = Some(Composition {
                        start: c.start - (b - a),
                        ..c
                    });
                } else if a >= c.start + c.len {
                    // 选区在组合串之后，组合串不动。
                } else {
                    self.comp = None;
                }
            }
            true
        } else {
            false
        }
    }

    pub fn set_caret(&mut self, pos: usize) {
        self.caret = self.clamp_pos(pos);
        self.anchor = self.caret;
    }

    pub fn extend_caret_to(&mut self, pos: usize) {
        self.caret = self.clamp_pos(pos);
    }

    pub fn select_all(&mut self) {
        self.cancel_composition();
        self.anchor = 0;
        self.caret = self.chars.len();
    }

    pub fn insert_char(&mut self, c: char) {
        self.cancel_composition();
        self.delete_selection();
        let at = self.caret.min(self.chars.len());
        self.chars.insert(at, c);
        self.caret = at + 1;
        self.anchor = self.caret;
    }

    /// 处理 WM_CHAR 的 UTF-16 码元，代理对会先缓存高代理。
    pub fn push_utf16_unit(&mut self, unit: u16) -> bool {
        if (0xD800..=0xDBFF).contains(&unit) {
            self.pending_high = Some(unit);
            return false;
        }
        if (0xDC00..=0xDFFF).contains(&unit) {
            if let Some(hi) = self.pending_high.take() {
                if let Some(Ok(c)) = char::decode_utf16([hi, unit]).next() {
                    self.insert_char(c);
                    return true;
                }
            }
            return false;
        }
        self.pending_high = None;
        if let Some(c) = char::from_u32(unit as u32) {
            self.insert_char(c);
            true
        } else {
            false
        }
    }

    pub fn insert_str(&mut self, s: &str) {
        self.cancel_composition();
        self.delete_selection();
        let at = self.caret.min(self.chars.len());
        let n = s.chars().count();
        if n == 0 {
            return;
        }
        self.chars.splice(at..at, s.chars());
        self.caret = at + n;
        self.anchor = self.caret;
    }

    pub fn backspace(&mut self) -> bool {
        if self.comp.is_some() {
            return false;
        }
        if self.delete_selection() {
            return true;
        }
        if self.caret > 0 {
            self.caret -= 1;
            self.chars.remove(self.caret);
            self.anchor = self.caret;
            true
        } else {
            false
        }
    }

    pub fn delete_forward(&mut self) -> bool {
        if self.comp.is_some() {
            return false;
        }
        if self.delete_selection() {
            return true;
        }
        if self.caret < self.chars.len() {
            self.chars.remove(self.caret);
            self.anchor = self.caret;
            true
        } else {
            false
        }
    }

    pub fn move_left(&mut self, extend: bool, by_word: bool) {
        self.cancel_composition();
        let mut pos = self.caret;
        if !extend {
            if let Some((a, _)) = self.selection() {
                pos = a;
            } else {
                pos = self.step_left(pos, by_word);
            }
            self.set_caret(pos);
        } else {
            pos = self.step_left(pos, by_word);
            self.extend_caret_to(pos);
        }
        self.comp = None;
    }

    pub fn move_right(&mut self, extend: bool, by_word: bool) {
        self.cancel_composition();
        let mut pos = self.caret;
        if !extend {
            if let Some((_, b)) = self.selection() {
                pos = b;
            } else {
                pos = self.step_right(pos, by_word);
            }
            self.set_caret(pos);
        } else {
            pos = self.step_right(pos, by_word);
            self.extend_caret_to(pos);
        }
    }

    fn step_left(&self, pos: usize, by_word: bool) -> usize {
        if pos == 0 {
            return 0;
        }
        if !by_word {
            return pos - 1;
        }
        let mut i = pos;
        while i > 0 && self.chars[i - 1].is_whitespace() {
            i -= 1;
        }
        let mut kind = None;
        while i > 0 {
            let c = self.chars[i - 1];
            let k = char_class(c);
            match kind {
                None => kind = Some(k),
                Some(prev) if prev == k => {}
                _ => break,
            }
            i -= 1;
        }
        i
    }

    fn step_right(&self, pos: usize, by_word: bool) -> usize {
        if pos >= self.chars.len() {
            return self.chars.len();
        }
        if !by_word {
            return pos + 1;
        }
        let mut i = pos;
        while i < self.chars.len() && self.chars[i].is_whitespace() {
            i += 1;
        }
        let mut kind = None;
        while i < self.chars.len() {
            let c = self.chars[i];
            let k = char_class(c);
            match kind {
                None => kind = Some(k),
                Some(prev) if prev == k => {}
                _ => break,
            }
            i += 1;
        }
        i
    }

    pub fn home(&mut self, extend: bool) {
        self.cancel_composition();
        let line_start = self.chars[..self.caret.min(self.chars.len())]
            .iter()
            .rposition(|&c| c == '\n')
            .map(|i| i + 1)
            .unwrap_or(0);
        if extend {
            self.extend_caret_to(line_start);
        } else {
            self.set_caret(line_start);
        }
        self.comp = None;
    }

    pub fn end(&mut self, extend: bool) {
        self.cancel_composition();
        let line_end = self.chars[self.caret.min(self.chars.len())..]
            .iter()
            .position(|&c| c == '\n')
            .map(|i| self.caret + i)
            .unwrap_or(self.chars.len());
        if extend {
            self.extend_caret_to(line_end);
        } else {
            self.set_caret(line_end);
        }
    }

    pub fn up(&mut self, extend: bool) {
        self.cancel_composition();
        let caret = self.caret.min(self.chars.len());
        let line_start = self.chars[..caret]
            .iter()
            .rposition(|&c| c == '\n')
            .map(|i| i + 1)
            .unwrap_or(0);
        if line_start == 0 {
            if extend {
                self.extend_caret_to(0);
            } else {
                self.set_caret(0);
            }
            return;
        }
        let col = caret - line_start;
        let prev_end = line_start - 1;
        let prev_start = self.chars[..prev_end]
            .iter()
            .rposition(|&c| c == '\n')
            .map(|i| i + 1)
            .unwrap_or(0);
        let pos = (prev_start + col).min(prev_end);
        if extend {
            self.extend_caret_to(pos);
        } else {
            self.set_caret(pos);
        }
    }

    pub fn down(&mut self, extend: bool) {
        self.cancel_composition();
        let caret = self.caret.min(self.chars.len());
        let line_start = self.chars[..caret]
            .iter()
            .rposition(|&c| c == '\n')
            .map(|i| i + 1)
            .unwrap_or(0);
        let line_end = self.chars[caret..]
            .iter()
            .position(|&c| c == '\n')
            .map(|i| caret + i)
            .unwrap_or(self.chars.len());
        if line_end == self.chars.len() {
            if extend {
                self.extend_caret_to(self.chars.len());
            } else {
                self.set_caret(self.chars.len());
            }
            return;
        }
        let col = caret - line_start;
        let next_start = line_end + 1;
        let next_end = self.chars[next_start..]
            .iter()
            .position(|&c| c == '\n')
            .map(|i| next_start + i)
            .unwrap_or(self.chars.len());
        let pos = (next_start + col).min(next_end);
        if extend {
            self.extend_caret_to(pos);
        } else {
            self.set_caret(pos);
        }
    }

    /// IME 组合开始：先删掉选区，避免候选串覆盖选区语义不清。
    pub fn prepare_composition(&mut self) {
        self.cancel_composition();
        self.delete_selection();
        self.pending_high = None;
    }

    /// 更新组合串（GCS_COMPSTR）：替换旧组合串，不写入已提交文本。
    pub fn composition_update(&mut self, comp: &str, cursor: Option<usize>) {
        let mut start = self.caret.min(self.chars.len());
        if let Some(c) = self.comp.take() {
            self.chars.drain(c.start..c.start + c.len);
            start = c.start;
        }
        self.delete_selection();
        start = start.min(self.chars.len());
        let comp_chars: Vec<char> = comp.chars().collect();
        let n = comp_chars.len();
        self.chars.splice(start..start, comp_chars);
        let cur = cursor.unwrap_or(n).min(n);
        self.comp = if n == 0 {
            None
        } else {
            Some(Composition {
                start,
                len: n,
                cursor: cur,
            })
        };
        self.caret = start + cur;
        self.anchor = self.caret;
    }

    /// 提交 IME 结果（GCS_RESULTSTR）：组合串位置替换成结果串。
    pub fn composition_result(&mut self, result: &str) {
        let start = if let Some(c) = self.comp.take() {
            self.chars.drain(c.start..c.start + c.len);
            c.start
        } else {
            self.caret.min(self.chars.len())
        };
        self.delete_selection();
        let at = start.min(self.chars.len());
        let n = result.chars().count();
        self.chars.splice(at..at, result.chars());
        self.caret = at + n;
        self.anchor = self.caret;
        self.comp = None;
    }

    pub fn cancel_composition(&mut self) {
        if let Some(c) = self.comp.take() {
            self.chars.drain(c.start..c.start + c.len);
            self.caret = c.start;
            self.anchor = c.start;
        }
    }

    pub fn char_to_utf16(&self, char_idx: usize) -> u32 {
        self.chars[..char_idx.min(self.chars.len())]
            .iter()
            .map(|c| c.len_utf16() as u32)
            .sum()
    }

    pub fn utf16_to_char(&self, utf16_idx: u32) -> usize {
        let mut u = 0u32;
        for (i, c) in self.chars.iter().enumerate() {
            let n = c.len_utf16() as u32;
            if u + n > utf16_idx {
                return i;
            }
            u += n;
        }
        self.chars.len()
    }

    pub fn comp_utf16_range(&self) -> Option<(u32, u32)> {
        self.comp.map(|c| {
            (
                self.char_to_utf16(c.start),
                self.char_to_utf16(c.start + c.len) - self.char_to_utf16(c.start),
            )
        })
    }

    pub fn caret_utf16(&self) -> u32 {
        self.char_to_utf16(self.caret)
    }
}

fn char_class(c: char) -> u8 {
    if c.is_whitespace() {
        0
    } else if c.is_alphanumeric() {
        1
    } else {
        2
    }
}
