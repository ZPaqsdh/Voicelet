//! `.vpack` 词包解析与加载。
//!
//! 词包只描述“包里的词”，不直接写 config.hotwords；由 main 的 PackCache
//! 把启用包和手动热词合并。格式是 UTF-8 TSV，首行 `# voicelet-pack v1`。

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::config::{Hotword, PackMeta};
use crate::correct::hotword_py;

pub const PACK_MAX: usize = 500;
pub const EFFECTIVE_MAX: usize = 2000;

#[derive(Clone, Debug)]
pub struct LoadedPack {
    pub meta: PackMeta,
    pub entries: Vec<Hotword>,
    pub error: Option<String>,
}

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
    let mut fuzzy = true;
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
                    "fuzzy" => {
                        fuzzy =
                            !matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "false" | "no")
                    }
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
            fuzzy,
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
        hits: 0,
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

pub fn pack_path(program_root: &Path, data_root: &Path, meta: &PackMeta) -> PathBuf {
    let base = if meta.source == "builtin" {
        program_root.join("packs")
    } else {
        data_root.join("packs")
    };
    base.join(&meta.file)
}

/// 读取配置中登记的包；坏文件/缺文件不会拖垮启动，错误留给 UI 显示。
pub fn load_configured(
    program_root: &Path,
    data_root: &Path,
    metas: &[PackMeta],
) -> Vec<LoadedPack> {
    metas
        .iter()
        .map(|meta| {
            let path = pack_path(program_root, data_root, meta);
            match load_pack(&path, &meta.source) {
                Ok(mut p) => {
                    p.meta.id = meta.id.clone();
                    p.meta.source = meta.source.clone();
                    p.meta.file = meta.file.clone();
                    p.meta.enabled = meta.enabled;
                    let count = p.entries.len();
                    p.meta.count = count;
                    LoadedPack {
                        meta: p.meta,
                        entries: p.entries,
                        error: None,
                    }
                }
                Err(e) => LoadedPack {
                    meta: PackMeta {
                        count: 0,
                        ..meta.clone()
                    },
                    entries: vec![],
                    error: Some(e),
                },
            }
        })
        .collect()
}

/// 手动/学习热词在前，启用的包在后；按 (word,wrong) 保留首次出现。
pub fn merge_hotwords(manual: &[Hotword], packs: &[LoadedPack]) -> Vec<Hotword> {
    let mut out = Vec::new();
    let mut seen = HashSet::<(String, String)>::new();
    for h in manual {
        if h.word.trim().is_empty() {
            continue;
        }
        if seen.insert((h.word.clone(), h.wrong.clone())) {
            out.push(h.clone());
        }
    }
    for p in packs {
        if !p.meta.enabled || p.error.is_some() {
            continue;
        }
        for h in &p.entries {
            if out.len() >= EFFECTIVE_MAX {
                return out;
            }
            if seen.insert((h.word.clone(), h.wrong.clone())) {
                out.push(h.clone());
            }
        }
    }
    out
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
        let exact = SAMPLE.replace("# mode\treplace\r\n", "# mode\treplace\r\n# fuzzy\t0\r\n");
        assert!(!parse_pack(&exact, "user").unwrap().entries[0].fuzzy);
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

    fn loaded(name: &str, enabled: bool, entries: &[(&str, &str)]) -> LoadedPack {
        let meta = PackMeta {
            id: name.into(),
            name: name.into(),
            enabled,
            ..PackMeta::default()
        };
        LoadedPack {
            meta,
            entries: entries
                .iter()
                .map(|(w, wrong)| Hotword {
                    word: (*w).into(),
                    wrong: (*wrong).into(),
                    py: String::new(),
                    src: format!("词包:{name}@1"),
                    ci: false,
                    fuzzy: true,
                })
                .collect(),
            error: None,
        }
    }

    #[test]
    fn merge_keeps_manual_first_and_skips_disabled() {
        let manual = vec![Hotword {
            word: "千问".into(),
            wrong: "前文".into(),
            py: String::new(),
            src: "手动".into(),
            ci: false,
            fuzzy: true,
        }];
        let packs = vec![
            loaded("a", true, &[("千问", "前文"), ("上班时间", "放时间")]),
            loaded("b", false, &[("大模型", "")]),
            loaded("c", true, &[("大模型", "")]),
        ];
        let out = merge_hotwords(&manual, &packs);
        assert_eq!(out.len(), 3);
        assert_eq!(out[0].word, "千问");
        assert_eq!(out[1].word, "上班时间");
        assert_eq!(out[2].word, "大模型");
    }

    #[test]
    fn builtin_packs_load_from_app_packs() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let metas = vec![
            PackMeta {
                id: "base-chat".into(),
                name: "基础聊天".into(),
                source: "builtin".into(),
                file: "base-chat.vpack".into(),
                ..PackMeta::default()
            },
            PackMeta {
                id: "base-office".into(),
                name: "办公常用".into(),
                source: "builtin".into(),
                file: "base-office.vpack".into(),
                ..PackMeta::default()
            },
        ];
        let got = load_configured(&root.join("app"), &root, &metas);
        assert_eq!(got.len(), 2);
        assert!(
            got.iter().all(|p| p.error.is_none()),
            "{:?}",
            got.iter().map(|p| &p.error).collect::<Vec<_>>()
        );
        assert_eq!(got[0].meta.count, 20);
        assert_eq!(got[1].meta.count, 20);
        assert!(got[0].entries.iter().all(|e| e.fuzzy));
        assert!(got[1].entries.iter().all(|e| e.fuzzy));
        let chat = &got[0].entries;
        assert_eq!(
            crate::correct::apply("帮我打开同义千问", chat, true).0,
            "帮我打开通义千问"
        );
        let office = &got[1].entries;
        assert_eq!(
            crate::correct::apply("打开腾讯会意", office, true).0,
            "打开腾讯会议"
        );
    }

    #[test]
    fn load_configured_reports_missing_file() {
        let root = std::env::temp_dir().join(format!("voicelet-pack-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("packs")).unwrap();
        let meta = PackMeta {
            id: "base-chat".into(),
            name: "基础聊天".into(),
            source: "builtin".into(),
            file: "missing.vpack".into(),
            ..PackMeta::default()
        };
        let got = load_configured(&root, &root, &[meta]);
        assert_eq!(got.len(), 1);
        assert!(got[0].error.is_some());
        let _ = std::fs::remove_dir_all(&root);
    }
}
