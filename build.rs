fn main() {
    println!("cargo:rerun-if-changed=assets/icon/voicelet.rc");
    println!("cargo:rerun-if-changed=assets/icon/voicelet.ico");
    let _ = embed_resource::compile("assets/icon/voicelet.rc", embed_resource::NONE);
}
