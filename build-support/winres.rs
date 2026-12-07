use std::path::PathBuf;

/// 为独立 bin 生成版本资源：版本来自 CARGO_PKG_VERSION，图标沿用项目 ico。
pub fn compile(original_filename: &str, description: &str) {
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".into());
    let mut parts: Vec<u32> = version
        .split('.')
        .map(|p| p.parse().unwrap_or(0))
        .collect();
    while parts.len() < 4 {
        parts.push(0);
    }
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let icon = manifest_dir
        .join("../../assets/icon/voicelet.ico")
        .display()
        .to_string()
        .replace('\\', "/");
    let rc = format!(
        r#"1 ICON "{icon}"

1 VERSIONINFO
FILEVERSION {a},{b},{c},{d}
PRODUCTVERSION {a},{b},{c},{d}
FILEOS 0x40004L
FILETYPE 0x1L
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "Voicelet"
      VALUE "FileDescription", "{description}"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "{original_filename}"
      VALUE "LegalCopyright", "(c) 2026 Voicelet contributors"
      VALUE "OriginalFilename", "{original_filename}"
      VALUE "ProductName", "Voicelet"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0409, 1200
  END
END
"#,
        a = parts[0],
        b = parts[1],
        c = parts[2],
        d = parts[3],
    );
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("winres.rc");
    std::fs::write(&out, rc).expect("write generated rc");
    embed_resource::compile(&out, embed_resource::NONE)
        .manifest_optional()
        .expect("winres compile failed");
    println!("cargo:rerun-if-changed=../../assets/icon/voicelet.ico");
}
