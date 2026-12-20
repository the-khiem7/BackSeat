//! Minimal browser debugging protocol client over a loopback port (opt-in, WebView2 only).
use tungstenite::{connect, Message};

fn http_get(port: u16, path: &str) -> Result<String, String> {
    use std::io::{Read, Write};
    let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).map_err(|e| e.to_string())?;
    s.set_read_timeout(Some(std::time::Duration::from_secs(5))).ok();
    write!(s, "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n").map_err(|e| e.to_string())?;
    // Read the headers, then exactly Content-Length bytes: the server may keep the connection open.
    let mut buf: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 2048];
    let (head_end, len) = loop {
        let n = s.read(&mut chunk).map_err(|e| e.to_string())?;
        if n == 0 { return Err("connection closed before headers".into()); }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&buf[..p]).to_lowercase();
            let len = head.lines().find_map(|l| l.strip_prefix("content-length:").and_then(|v| v.trim().parse::<usize>().ok())).unwrap_or(0);
            break (p + 4, len);
        }
    };
    while buf.len() < head_end + len {
        let n = s.read(&mut chunk).map_err(|e| e.to_string())?;
        if n == 0 { break; }
        buf.extend_from_slice(&chunk[..n]);
    }
    Ok(String::from_utf8_lossy(&buf[head_end..]).to_string())
}
/// Evaluate a JavaScript expression in the first page and return its string result.
pub fn evaluate(port: u16, expr: &str) -> Result<String, String> {
    let mut list = Err("debugging port did not answer".to_string());
    for _ in 0..30 {
        match http_get(port, "/json/list") {
            Ok(b) => { list = Ok(b); break; }
            Err(e) => { list = Err(e); std::thread::sleep(std::time::Duration::from_millis(300)); }
        }
    }
    let v: serde_json::Value = serde_json::from_str(&list?).map_err(|e| e.to_string())?;
    let ws = v.as_array().and_then(|a| a.iter().find(|p| p["type"] == "page")).and_then(|p| p["webSocketDebuggerUrl"].as_str()).ok_or("no page target")?.to_string();
    let (mut sock, _) = connect(ws).map_err(|e| e.to_string())?;
    let msg = serde_json::json!({"id": 1, "method": "Runtime.evaluate", "params": {"expression": expr, "returnByValue": true}});
    sock.send(Message::text(msg.to_string())).map_err(|e| e.to_string())?;
    loop {
        match sock.read().map_err(|e| e.to_string())? {
            Message::Text(t) => {
                let r: serde_json::Value = serde_json::from_str(&t).map_err(|e| e.to_string())?;
                if r["id"] == 1 {
                    let _ = sock.close(None);
                    return Ok(r["result"]["result"]["value"].as_str().map(|s| s.to_string()).unwrap_or_else(|| r["result"].to_string()));
                }
            }
            _ => {}
        }
    }
}
