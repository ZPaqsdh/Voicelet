use std::path::PathBuf;

fn main() {
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let dst = out.join("uninstall.exe");
    if let Ok(src) = std::env::var("VOICELET_UNINSTALLER") {
        let src = PathBuf::from(src);
        if src.is_file() {
            std::fs::copy(&src, &dst).expect("copy embedded uninstaller");
        } else {
            std::fs::write(&dst, []).expect("empty embedded uninstaller");
        }
    } else {
        std::fs::write(&dst, []).expect("empty embedded uninstaller");
    }
    println!("cargo:rerun-if-env-changed=VOICELET_UNINSTALLER");
}
