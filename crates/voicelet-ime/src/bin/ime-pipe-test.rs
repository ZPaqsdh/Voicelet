use std::time::{Duration, Instant};
use voicelet_ime::server::PipeServer;
use voicelet_ime::PIPE_NAME;

fn main() {
    let srv = PipeServer::start();
    std::thread::sleep(Duration::from_millis(200));
    let pid = std::process::id();
    let t = std::thread::spawn(move || {
        // simulate DLL client
        let mut f = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(PIPE_NAME)
            .expect("client open");
        use std::io::{Read, Write};
        f.write_all(&pid.to_le_bytes()).unwrap();
        f.flush().unwrap();
        println!("client: hello sent");
        let mut len = [0u8; 4];
        f.read_exact(&mut len).expect("read len");
        let n = u32::from_le_bytes(len) as usize;
        let mut buf = vec![0u8; n];
        f.read_exact(&mut buf).expect("read body");
        println!(
            "client: got frame {} bytes: {}",
            n,
            String::from_utf8_lossy(&buf)
        );
        f.write_all(&[1u8]).unwrap();
        f.flush().unwrap();
        println!("client: ack sent");
        std::thread::sleep(Duration::from_secs(2));
    });
    std::thread::sleep(Duration::from_millis(500));
    println!("server connected pids: {:?}", srv.connected_pids());
    let t0 = Instant::now();
    let ok = srv.deliver_to_pid(
        pid,
        "你好test",
        Duration::from_millis(2000),
        Duration::from_millis(2000),
    );
    println!("deliver ok={ok} elapsed={}ms", t0.elapsed().as_millis());
    let _ = t.join();
}
