//! `.vpack` 词包解析与加载。
//!
//! 词包只描述“包里的词”，不直接写 config.hotwords；由 main 的 PackCache
//! 把启用包和手动热词合并。格式是 UTF-8 TSV，首行 `# voicelet-pack v1`。

use std::path::Path;

use crate::config::{Hotword, PackMeta};
use crate::correct::hotword_py;

pub const PACK_MAX: usize = 500;

#[derive(Clone, Debug)]
pub struct ParsedPack {
    pub meta: PackMeta,
    pub entries: Vec<Hotword>,
}

fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if c == '-' || c == '_' {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let out = out.trim_matches('-').to_string();
    if !out.is_empty() {
        return out;
    }
    // 中文名没有 ASCII 时用稳定 FNV-1a 派生 id。
    let mut h: u64 = 0xcbf29ce484222325;
    for b in name.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("pack-{h:016x}")
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

fn meta_value(line: &str) -> Option<(&str, &str)> {
    let body = line.trim_start_matches('#').trim();
    let (k, v) = body.split_once('\t')?;
    Some((k.trim(), v.trim()))
}

/// 解析词包文本。任何坏数据行整包拒绝，避免“看起来导入成功但少词”。
pub fn parse_pack(text: &str, source: &str) -> Result<ParsedPack, String> {
    let text = text.trim_start_matches('\u{feff}');
    let mut header = false;
    let mut name = String::new();
    let mut id = String::new();
    let mut version = String::new();
    let mut license = String::new();
    let mut description = String::new();
    let mut mode = String::new();
    let mut rows = Vec::<Hotword>::new();
    let mut errors = Vec::<String>::new();

    for (idx, raw) in text.lines().enumerate() {
        let line = raw.trim_end_matches('\r');
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with('#') {
            if let Some((k, v)) = meta_value(trimmed) {
                match k.to_ascii_lowercase().as_str() {
                    "voicelet-pack" => header = true,
                    "name" => name = v.to_string(),
                    "id" => id = v.to_string(),
                    "version" => version = v.to_string(),
                    "license" => license = v.to_string(),
                    "description" => description = v.to_string(),
                    "mode" => mode = v.to_string(),
                    _ => {}
                }
            }
            continue;
        }
        if !header {
            errors.push(format!(
                "第{}行：数据行出现在 # voicelet-pack v1 之前",
                idx + 1
            ));
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let word = cols.first().map(|s| s.trim()).unwrap_or("");
        let wrong = cols.get(1).map(|s| s.trim()).unwrap_or("");
        let py = cols.get(2).map(|s| s.trim()).unwrap_or("");
        let ci = cols
            .get(3)
            .map(|s| matches!(s.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
            .unwrap_or(false);
        if word.is_empty() {
            errors.push(format!("第{}行：word 为空", idx + 1));
            continue;
        }
        rows.push(Hotword {
            word: word.to_string(),
            wrong: wrong.to_string(),
            py: if py.is_empty() {
                hotword_py(word)
            } else {
                py.to_string()
            },
            src: String::new(),
            ci,
        });
    }

    if !header {
        return Err("缺少 # voicelet-pack v1 头".into());
    }
    if name.trim().is_empty() {
        return Err("缺少 # name".into());
    }
    if !errors.is_empty() {
        return Err(errors.join("；"));
    }
    if rows.len() > PACK_MAX {
        return Err(format!("词包最多 {PACK_MAX} 条，当前 {} 条", rows.len()));
    }
    if rows.is_empty() {
        return Err("词包没有词条".into());
    }
    let mode = if mode.is_empty() {
        "replace".into()
    } else {
        mode
    };
    if mode != "replace" {
        return Err(format!("暂不支持 mode={mode}；v1 只支持 replace"));
    }
    if version.trim().is_empty() {
        version = "1".into();
    }
    let id = if id.trim().is_empty() {
        slug(&name)
    } else {
        id.trim().to_ascii_lowercase()
    };
    if !valid_id(&id) {
        return Err("id 只能包含小写字母、数字、-、_".into());
    }
    let src = format!("词包:{name}@{version}");
    for h in &mut rows {
        h.src = src.clone();
    }
    let file = format!("{id}.vpack");
    let meta = PackMeta {
        id,
        name,
        version,
        license,
        description,
        source: source.to_string(),
        enabled: true,
        file,
        count: rows.len(),
        mode,
    };
    Ok(ParsedPack {
        meta,
        entries: rows,
    })
}

pub fn load_pack(path: &Path, source: &str) -> Result<ParsedPack, String> {
    let text =
        std::fs::read_to_string(path).map_err(|e| format!("读取 {} 失败：{e}", path.display()))?;
    let mut pack = parse_pack(&text, source)?;
    if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
        pack.meta.file = name.to_string();
    }
    Ok(pack)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "# voicelet-pack\tv1\r\n# name\t测试包\r\n# version\t2\r\n# license\tCC0-1.0\r\n# mode\treplace\r\n# columns\tword\twrong\tpy\tci\ttags\r\n千问\t前文\t\t0\tAI\r\n上班时间\t放时间\t\t0\t办公\r\n";

    #[test]
    fn parses_bom_crlf_and_metadata() {
        let text = format!("\u{feff}{SAMPLE}");
        let p = parse_pack(&text, "user").unwrap();
        assert_eq!(p.meta.name, "测试包");
        assert_eq!(p.meta.version, "2");
        assert_eq!(p.meta.count, 2);
        assert_eq!(p.entries[0].word, "千问");
        assert_eq!(p.entries[0].src, "词包:测试包@2");
        assert!(p.entries[0].py.contains("qian"));
    }

    #[test]
    fn rejects_suggest_and_bad_rows() {
        let suggest = SAMPLE.replace("# mode\treplace", "# mode\tsuggest");
        assert!(parse_pack(&suggest, "user")
            .unwrap_err()
            .contains("suggest"));
        let bad = SAMPLE.replace("千问\t前文", "\t前文");
        assert!(parse_pack(&bad, "user").unwrap_err().contains("word 为空"));
    }

    #[test]
    fn derives_stable_id_for_chinese_name() {
        let p = parse_pack(SAMPLE, "user").unwrap();
        assert!(valid_id(&p.meta.id));
        let p2 = parse_pack(SAMPLE, "user").unwrap();
        assert_eq!(p.meta.id, p2.meta.id);
    }

    #[test]
    fn rejects_missing_header_and_too_many() {
        assert!(parse_pack("千问\t前文\n", "user").is_err());
        let mut many = String::from("# voicelet-pack\tv1\n# name\t大包\n");
        for i in 0..=PACK_MAX {
            many.push_str(&format!("词{i}\n"));
        }
        assert!(parse_pack(&many, "user").unwrap_err().contains("最多"));
    }
}
