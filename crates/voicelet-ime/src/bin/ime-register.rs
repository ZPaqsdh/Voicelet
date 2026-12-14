fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let unreg = args.iter().any(|a| a == "--unregister");
    let dll_arg = args
        .iter()
        .position(|a| a == "--dll")
        .and_then(|i| args.get(i + 1));
    let r = if unreg {
        voicelet_ime::unregister_server()
    } else {
        let dll = match dll_arg {
            Some(p) => std::path::PathBuf::from(p),
            None => std::env::current_exe()
                .expect("current_exe")
                .parent()
                .expect("parent")
                .join("voicelet_ime.dll"),
        };
        eprintln!("register dll = {}", dll.display());
        voicelet_ime::register_server_at(&dll)
    };
    match r {
        Ok(()) => println!("OK"),
        Err(e) => println!("ERR: {e:?}"),
    }
}
