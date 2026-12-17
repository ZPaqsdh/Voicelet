use std::collections::HashMap;
use std::fs;
use std::path::Path;

use anyhow::{anyhow, bail, Context, Result};

pub struct Tokenizer {
    pub vocab: HashMap<String, u32>,
    pub id2tok: Vec<String>,
    pub added_ids: HashMap<u32, String>,
    merges: HashMap<(String, String), u32>,
    byte_to_unicode: [char; 256],
    unicode_to_byte: HashMap<char, u8>,
    specials: Vec<(String, u32)>,
    bpe_cache: HashMap<String, Vec<u32>>,
}

impl Tokenizer {
    pub fn load(dir: &Path) -> Result<Self> {
        let vocab_json: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(dir.join("vocab.json")).context("read vocab.json")?,
        )
        .context("parse vocab.json")?;
        let mut vocab = HashMap::new();
        let mut max_id = 0u32;
        for (k, v) in vocab_json
            .as_object()
            .ok_or_else(|| anyhow!("vocab.json is not an object"))?
        {
            let id = v.as_u64().ok_or_else(|| anyhow!("bad vocab id for {k}"))? as u32;
            max_id = max_id.max(id);
            vocab.insert(k.clone(), id);
        }

        let mut merges = HashMap::new();
        let merges_text = fs::read_to_string(dir.join("merges.txt")).context("read merges.txt")?;
        let mut rank = 0u32;
        for line in merges_text.lines() {
            let line = line.trim_end_matches('\r');
            if line.is_empty() || line.starts_with("#version") {
                continue;
            }
            let (a, b) = line
                .split_once(' ')
                .ok_or_else(|| anyhow!("bad merge line: {line}"))?;
            merges.entry((a.to_string(), b.to_string())).or_insert(rank);
            rank += 1;
        }

        let cfg: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(dir.join("tokenizer_config.json"))
                .context("read tokenizer_config.json")?,
        )
        .context("parse tokenizer_config.json")?;
        let mut added_ids = HashMap::new();
        let mut specials = Vec::new();
        if let Some(atd) = cfg.get("added_tokens_decoder").and_then(|v| v.as_object()) {
            for (k, v) in atd {
                let id: u32 = k.parse().context("added token id")?;
                let content = v
                    .get("content")
                    .and_then(|c| c.as_str())
                    .ok_or_else(|| anyhow!("added token without content"))?
                    .to_string();
                max_id = max_id.max(id);
                added_ids.insert(id, content.clone());
                specials.push((content, id));
            }
        }
        // Longest first so overlapping special strings match deterministically.
        specials.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then(a.0.cmp(&b.0)));

        let mut id2tok = vec![String::new(); (max_id + 1) as usize];
        for (t, &i) in &vocab {
            id2tok[i as usize] = t.clone();
        }
        for (&i, t) in &added_ids {
            id2tok[i as usize] = t.clone();
        }

        let (byte_to_unicode, unicode_to_byte) = bytes_to_unicode_tables();

        Ok(Self {
            vocab,
            id2tok,
            added_ids,
            merges,
            byte_to_unicode,
            unicode_to_byte,
            specials,
            bpe_cache: HashMap::new(),
        })
    }

    pub fn token_id(&self, token: &str) -> Option<u32> {
        if let Some(&id) = self.vocab.get(token) {
            return Some(id);
        }
        self.added_ids
            .iter()
            .find(|(_, content)| content.as_str() == token)
            .map(|(&id, _)| id)
    }

    pub fn require_token(&self, token: &str) -> Result<u32> {
        self.token_id(token)
            .ok_or_else(|| anyhow!("tokenizer missing token {token}"))
    }

    pub fn encode(&mut self, text: &str) -> Result<Vec<u32>> {
        let mut ans = Vec::new();
        let mut pos = 0usize;
        while pos < text.len() {
            let rest = &text[pos..];
            let mut matched = None;
            for (tok, id) in &self.specials {
                if rest.starts_with(tok.as_str()) {
                    matched = Some((tok.len(), *id));
                    break;
                }
            }
            if let Some((len, id)) = matched {
                ans.push(id);
                pos += len;
                continue;
            }
            let mut next_special = text.len();
            for (tok, _) in &self.specials {
                if let Some(p) = text[pos..].find(tok.as_str()) {
                    if pos + p < next_special {
                        next_special = pos + p;
                    }
                }
            }
            let chunk = &text[pos..next_special];
            for piece in split_qwen_pattern(chunk) {
                self.append_piece_ids(piece, &mut ans)?;
            }
            pos = next_special;
        }
        Ok(ans)
    }

    fn append_piece_ids(&mut self, piece: &str, out: &mut Vec<u32>) -> Result<()> {
        if piece.is_empty() {
            return Ok(());
        }
        let encoded: String = piece
            .bytes()
            .map(|b| self.byte_to_unicode[b as usize])
            .collect();
        if let Some(ids) = self.bpe_cache.get(&encoded) {
            out.extend_from_slice(ids);
            return Ok(());
        }
        let ids = self.bpe_encode(&encoded)?;
        self.bpe_cache.insert(encoded, ids.clone());
        out.extend_from_slice(&ids);
        Ok(())
    }

    fn bpe_encode(&self, encoded: &str) -> Result<Vec<u32>> {
        let mut symbols: Vec<String> = encoded.chars().map(|c| c.to_string()).collect();
        while symbols.len() > 1 {
            let mut best: Option<(u32, usize)> = None;
            for i in 0..symbols.len() - 1 {
                if let Some(&rank) = self
                    .merges
                    .get(&(symbols[i].clone(), symbols[i + 1].clone()))
                {
                    if best.map_or(true, |(r, _)| rank < r) {
                        best = Some((rank, i));
                    }
                }
            }
            let Some((_, idx)) = best else { break };
            let merged = format!("{}{}", symbols[idx], symbols[idx + 1]);
            symbols.splice(idx..idx + 2, [merged]);
        }
        let mut ids = Vec::with_capacity(symbols.len());
        for sym in symbols {
            if let Some(&id) = self.vocab.get(&sym) {
                ids.push(id);
            } else {
                // Fall back to per-character token ids (byte-level symbols are single chars).
                for ch in sym.chars() {
                    let s = ch.to_string();
                    if let Some(&id) = self.vocab.get(&s) {
                        ids.push(id);
                    } else {
                        bail!("tokenizer symbol not in vocab: {sym:?}");
                    }
                }
            }
        }
        Ok(ids)
    }

    fn decode_bytes(&self, buf: &str) -> String {
        let mut out = Vec::with_capacity(buf.len() + 8);
        for ch in buf.chars() {
            if let Some(&b) = self.unicode_to_byte.get(&ch) {
                out.push(b);
            } else {
                let mut tmp = [0u8; 4];
                out.extend_from_slice(ch.encode_utf8(&mut tmp).as_bytes());
            }
        }
        String::from_utf8_lossy(&out).into_owned()
    }

    /// Mirrors sherpa QwenAsrTokenizer::Decode: byte-level buffer with special
    /// tokens emitted verbatim (im_start/im_end skipped).
    pub fn decode(&self, ids: &[u32]) -> String {
        let mut ans = String::new();
        let mut buf = String::new();
        for &id in ids {
            let tok = self
                .id2tok
                .get(id as usize)
                .map(|s| s.as_str())
                .unwrap_or("");
            let is_special = self.added_ids.contains_key(&id) || is_pipe_special(tok);
            if is_special {
                if tok == "<|im_start|>" || tok == "<|im_end|>" {
                    continue;
                }
                if !buf.is_empty() {
                    ans.push_str(&self.decode_bytes(&buf));
                    buf.clear();
                }
                ans.push_str(tok);
            } else {
                buf.push_str(tok);
            }
        }
        if !buf.is_empty() {
            ans.push_str(&self.decode_bytes(&buf));
        }
        ans
    }
}

fn is_pipe_special(tok: &str) -> bool {
    tok.len() >= 5 && tok.starts_with("<|") && tok.ends_with("|>")
}

fn bytes_to_unicode_tables() -> ([char; 256], HashMap<char, u8>) {
    let mut bs: Vec<u32> = Vec::new();
    bs.extend(33u32..=126);
    bs.extend(161u32..=172);
    bs.extend(174u32..=255);
    let mut cs = bs.clone();
    let mut n = 0u32;
    for b in 0..256u32 {
        if !bs.contains(&b) {
            bs.push(b);
            cs.push(256 + n);
            n += 1;
        }
    }
    let mut b2u = ['\0'; 256];
    let mut u2b = HashMap::new();
    for (b, c) in bs.into_iter().zip(cs) {
        let ch = char::from_u32(c).unwrap();
        b2u[b as usize] = ch;
        u2b.insert(ch, b as u8);
    }
    (b2u, u2b)
}

// ---------- Qwen/GPT-2 style pre-tokenization (single-pass, regex-free) ----------

fn is_letter_cp(cp: u32) -> bool {
    if cp < 128 {
        return (cp as u8 as char).is_ascii_alphabetic();
    }
    // Approximate Unicode \p{L} ranges handled by sherpa's tokenizer splitter.
    match cp {
        0x00C0..=0x00D6 | 0x00D8..=0x00F6 | 0x00F8..=0x00FF => true,
        0x0100..=0x017F | 0x0180..=0x024F | 0x1E00..=0x1EFF => true,
        0x0370..=0x03FF | 0x0400..=0x052F => true,
        0x0590..=0x05FF | 0x0600..=0x06FF => true,
        0x0900..=0x097F => true,
        0x3040..=0x30FF => true,
        0x3400..=0x4DBF | 0x4E00..=0x9FFF => true,
        0xAC00..=0xD7AF => true,
        0x20000..=0x2FA1F => true,
        _ => false,
    }
}

fn is_number_cp(cp: u32) -> bool {
    match cp {
        0x30..=0x39 => true,
        0x0660..=0x0669 | 0x0966..=0x096F | 0xFF10..=0xFF19 => true,
        0x00B2 | 0x00B3 | 0x00B9 => true,
        _ => false,
    }
}

fn is_ws_cp(cp: u32) -> bool {
    match cp {
        0x20 | 0x09 | 0x0A | 0x0D | 0x0B | 0x0C => true,
        0x00A0 | 0x1680 | 0x2000..=0x200A | 0x2028 | 0x2029 | 0x202F | 0x205F | 0x3000 => true,
        _ => false,
    }
}

fn is_nl_cp(cp: u32) -> bool {
    cp == 0x0A || cp == 0x0D
}

/// Returns byte ranges covering the whole input.
fn split_qwen_pattern(text: &str) -> Vec<&str> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let n = chars.len();
    let mut out = Vec::new();
    let mut i = 0usize;
    let cp_at = |k: usize| -> u32 { chars[k].1 as u32 };
    let byte_at = |k: usize| -> usize {
        if k < n {
            chars[k].0
        } else {
            text.len()
        }
    };
    while i < n {
        let cp = cp_at(i);
        // 1) English contractions
        if cp == b'\'' as u32 && i + 1 < n {
            let mut matched = 0usize;
            let c1 = (cp_at(i + 1) as u8 as char).to_ascii_lowercase();
            if matches!(c1, 's' | 't' | 'm' | 'd') {
                matched = 2;
            } else if i + 2 < n {
                let c2 = (cp_at(i + 2) as u8 as char).to_ascii_lowercase();
                if (c1 == 'r' && c2 == 'e') || (c1 == 'v' && c2 == 'e') || (c1 == 'l' && c2 == 'l')
                {
                    matched = 3;
                }
            }
            if matched > 0 {
                out.push(&text[byte_at(i)..byte_at(i + matched)]);
                i += matched;
                continue;
            }
        }
        let cur_is_letter = is_letter_cp(cp);
        let cur_is_num = is_number_cp(cp);
        // 2) optional prefix char + letters, or letters directly
        let prefix_ok = !is_nl_cp(cp) && !cur_is_letter && !cur_is_num;
        if cur_is_letter || (prefix_ok && i + 1 < n && is_letter_cp(cp_at(i + 1))) {
            let mut j = if cur_is_letter { i } else { i + 1 };
            while j < n && is_letter_cp(cp_at(j)) {
                j += 1;
            }
            out.push(&text[byte_at(i)..byte_at(j)]);
            i = j;
            continue;
        }
        // 3) numbers
        if cur_is_num {
            let mut j = i + 1;
            while j < n && is_number_cp(cp_at(j)) {
                j += 1;
            }
            out.push(&text[byte_at(i)..byte_at(j)]);
            i = j;
            continue;
        }
        // 4) punctuation run (with optional leading single space) + trailing newlines
        let is_punct = |c: u32| !is_ws_cp(c) && !is_letter_cp(c) && !is_number_cp(c);
        let space_then_punct = cp == 0x20 && i + 1 < n && is_punct(cp_at(i + 1));
        if space_then_punct || is_punct(cp) {
            let mut j = if space_then_punct { i + 1 } else { i };
            while j < n && is_punct(cp_at(j)) {
                j += 1;
            }
            while j < n && is_nl_cp(cp_at(j)) {
                j += 1;
            }
            out.push(&text[byte_at(i)..byte_at(j)]);
            i = j;
            continue;
        }
        // 5) whitespace runs (newlines or plain whitespace)
        if is_ws_cp(cp) {
            let mut j = i;
            while j < n && is_ws_cp(cp_at(j)) {
                j += 1;
            }
            out.push(&text[byte_at(i)..byte_at(j)]);
            i = j;
            continue;
        }
        // fallback: single char
        out.push(&text[byte_at(i)..byte_at(i + 1)]);
        i += 1;
    }
    out
}
