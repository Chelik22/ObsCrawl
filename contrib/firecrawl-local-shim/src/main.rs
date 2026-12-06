//! Shim that makes firecrawl-local believe it launched a Chromium browser.
//!
//! chromiumoxide (firecrawl-local's CDP client) spawns the configured
//! executable with Chromium-style flags and waits for stderr to print
//! `DevTools listening on ws://...`. This shim ignores the flags, makes sure
//! an `obscura serve --port 9222` process is running, prints that exact line
//! pointing at Obscura's real CDP endpoint, and stays alive until the parent
//! kills it. Obscura keeps running after the shim dies, so the next render
//! reuses the warm engine.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const PORT: u16 = 9223; // 9222 is swallowed by a Windows svchost reservation on this machine

fn server_up() -> bool {
    let addr = format!("127.0.0.1:{PORT}");
    let Ok(mut stream) = TcpStream::connect_timeout(
        &addr.parse().expect("static addr parses"),
        Duration::from_millis(300),
    ) else {
        return false;
    };
    let request = format!("GET /json/version HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
    if stream.write_all(request.as_bytes()).is_err() {
        return false;
    }
    let mut head = [0u8; 512];
    let Ok(read) = stream.read(&mut head) else {
        return false;
    };
    let head = String::from_utf8_lossy(&head[..read]);
    head.starts_with("HTTP/1.1 200") || head.starts_with("HTTP/1.0 200")
}

fn main() {
    // Chromium-style args (--headless, --user-data-dir, proxy flags...) are
    // deliberately ignored: Obscura runs its own transport and its own
    // private-network protection, the loopback policy proxy does not apply.
    if !server_up() {
        // Detached: the serve engine outlives this shim and is reused warm.
        let _ = Command::new(r"D:\bin\obscura\obscura.exe")
            .args(["serve", "--port", &PORT.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline && !server_up() {
        std::thread::sleep(Duration::from_millis(200));
    }
    eprintln!("DevTools listening on ws://127.0.0.1:{PORT}/devtools/browser");
    // Hold the process open; the parent (chromiumoxide) terminates it when the
    // browser pool shuts down.
    loop {
        std::thread::sleep(Duration::from_secs(3600));
    }
}
