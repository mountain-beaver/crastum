//! Memory baseline for stage 06 (docs/quality.md): the same Tauri host with one WebView that
//! shows a static page and nothing else (no commands, no store, no Atlas UI). The gate runs it
//! under the same display and measures the idle PSS of its process tree, so the figure of
//! the application can be split into "the system WebView" and "Atlas".
//!
//! `cargo build --release -p atlas-desktop --example webview_baseline`

use std::io::{Read, Write};
use std::net::TcpListener;

use tauri::{WebviewUrl, WebviewWindowBuilder};

const PAGE: &str = "<!doctype html><title>baseline</title><p>baseline";

fn main() {
    // A loopback server for one static page (tauri has no data: URLs without a feature).
    let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
    let port = listener.local_addr().expect("its address").port();
    std::thread::spawn(move || {
        for mut conn in listener.incoming().flatten() {
            let mut buf = [0u8; 1024];
            let _ = conn.read(&mut buf);
            let reply = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{PAGE}",
                PAGE.len()
            );
            let _ = conn.write_all(reply.as_bytes());
        }
    });
    tauri::Builder::default()
        .setup(move |app| {
            let page: tauri::Url = format!("http://127.0.0.1:{port}/")
                .parse()
                .expect("a loopback URL");
            WebviewWindowBuilder::new(app, "main", WebviewUrl::External(page))
                .title("baseline")
                .inner_size(1200.0, 760.0)
                .on_document_title_changed(|_, title| {
                    // The same log line the application writes, so one reader serves both.
                    eprintln!("atlas-desktop: window title {title:?}");
                })
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("the baseline window failed");
}
