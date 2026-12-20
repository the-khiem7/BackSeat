//! Scripted MCP client and evidence collector for hidden desktop mode.
//! usage: mcp-check <backseat.exe> <fixture-native.exe> <fixture-wpf.exe> <fixture-wv2.exe>
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{atomic::{AtomicBool, AtomicU32, Ordering}, Arc};
use base64::Engine;
use serde_json::{json, Value};
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetForegroundWindow};

struct Mcp { child: Child, tx: ChildStdin, rx: BufReader<ChildStdout>, next: u64 }

impl Mcp {
    fn spawn(exe: &str) -> Mcp {
        let mut child = Command::new(exe).arg("serve").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::inherit()).spawn().expect("spawn server");
        let tx = child.stdin.take().unwrap();
        let rx = BufReader::new(child.stdout.take().unwrap());
        Mcp { child, tx, rx, next: 1 }
    }
    fn send(&mut self, v: Value) { writeln!(self.tx, "{v}").unwrap(); self.tx.flush().unwrap(); }
    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next; self.next += 1;
        self.send(json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}));
        loop {
            let mut line = String::new();
            if self.rx.read_line(&mut line).unwrap() == 0 { panic!("server closed"); }
            let v: Value = match serde_json::from_str(line.trim()) { Ok(v) => v, Err(_) => continue };
            if v["id"] == json!(id) { return v; }
        }
    }
    fn call(&mut self, tool: &str, args: Value) -> Value { self.request("tools/call", json!({"name": tool, "arguments": args})) }
}

fn text_of(r: &Value) -> String {
    r["result"]["content"].as_array().map(|a| a.iter().filter_map(|c| c["text"].as_str()).collect::<Vec<_>>().join("\n")).unwrap_or_else(|| r.to_string())
}
fn is_error(r: &Value) -> bool { r["result"]["isError"] == json!(true) || r.get("error").is_some() }
fn image_of(r: &Value) -> Option<Vec<u8>> {
    r["result"]["content"].as_array()?.iter().find(|c| c["type"] == "image").and_then(|c| c["data"].as_str()).and_then(|d| base64::engine::general_purpose::STANDARD.decode(d).ok())
}
fn png_colors(bytes: &[u8]) -> usize {
    let dec = png::Decoder::new(bytes);
    let mut r = match dec.read_info() { Ok(r) => r, Err(_) => return 0 };
    let mut buf = vec![0; r.output_buffer_size()];
    let info = match r.next_frame(&mut buf) { Ok(i) => i, Err(_) => return 0 };
    let ch = info.color_type.samples();
    let mut set = std::collections::HashSet::new();
    for p in buf[..info.buffer_size()].chunks_exact(ch) { set.insert(p.to_vec()); if set.len() > 50 { break; } }
    set.len()
}
fn pid_alive(pid: u32) -> bool {
    let o = Command::new("tasklist").args(["/FI", &format!("PID eq {pid}"), "/NH"]).output().unwrap();
    String::from_utf8_lossy(&o.stdout).contains(&pid.to_string())
}
fn pid_in(text: &str) -> Option<u32> {
    let i = text.find("started pid ")? + 12;
    text[i..].split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}
fn port_in(text: &str) -> Option<u16> {
    let i = text.find("debugging port ")? + 15;
    text[i..].split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (server, native, wpf, wv2) = (&a[1], &a[2], &a[3], &a[4]);
    let win32 = std::path::Path::new(native).with_file_name("fixture-win32.exe").to_string_lossy().to_string();
    let out_dir = std::env::var("BKS_OUT").unwrap_or_else(|_| ".".into());
    let mut fails = 0;
    let mut check = |name: &str, ok: bool, detail: String| {
        println!("{} {name}: {detail}", if ok { "PASS" } else { "FAIL" });
        if !ok { fails += 1; }
    };

    // Pointer and foreground sampler.
    let (p0, f0) = unsafe { let mut p = POINT::default(); let _ = GetCursorPos(&mut p); (p, GetForegroundWindow().0 as isize) };
    let stop = Arc::new(AtomicBool::new(false));
    let samples = Arc::new(AtomicU32::new(0));
    let moved = Arc::new(AtomicU32::new(0));
    let fgchg = Arc::new(AtomicU32::new(0));
    let th = { let (s, n, m, f) = (stop.clone(), samples.clone(), moved.clone(), fgchg.clone());
        std::thread::spawn(move || while !s.load(Ordering::SeqCst) {
            unsafe {
                let mut p = POINT::default(); let _ = GetCursorPos(&mut p);
                if p.x != p0.x || p.y != p0.y { m.fetch_add(1, Ordering::SeqCst); }
                if GetForegroundWindow().0 as isize != f0 { f.fetch_add(1, Ordering::SeqCst); }
            }
            n.fetch_add(1, Ordering::SeqCst);
            std::thread::sleep(std::time::Duration::from_millis(50));
        }) };
    let desktops_before = backseat_core::desktop_names();

    let mut m = Mcp::spawn(server);
    let init = m.request("initialize", json!({"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"mcp-check","version":"0"}}));
    check("initialize", init.get("result").is_some(), init["result"]["serverInfo"].to_string());
    m.send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
    let tools = m.request("tools/list", json!({}));
    let names: Vec<String> = tools["result"]["tools"].as_array().map(|a| a.iter().filter_map(|t| t["name"].as_str().map(String::from)).collect()).unwrap_or_default();
    check("tools/list", ["start","launch","screenshot","ui_tree","click","type_text","stop"].iter().all(|t| names.contains(&t.to_string())), names.join(","));

    // --- Win32 fixture: screenshot, tree, click.
    let r = m.call("start", json!({})); let sid = text_of(&r).split_whitespace().nth(1).unwrap_or("").to_string();
    check("start", !is_error(&r) && sid.starts_with('s'), text_of(&r).lines().next().unwrap_or("").into());
    let during = backseat_core::desktop_names();
    check("hidden desktop exists", during.len() == desktops_before.len() + 1, format!("{} -> {} desktops", desktops_before.len(), during.len()));
    let r = m.call("launch", json!({"session": sid, "command": format!("\"{win32}\"")}));
    let t = text_of(&r); let win32_pid = pid_in(&t);
    check("launch win32", !is_error(&r) && win32_pid.is_some(), t.lines().next().unwrap_or("").into());
    let r = m.call("screenshot", json!({"session": sid}));
    let img = image_of(&r);
    if let Some(b) = &img { let _ = std::fs::write(format!("{out_dir}\\win32.png"), b); }
    check("win32 screenshot", img.as_ref().map(|b| png_colors(b) >= 3).unwrap_or(false), format!("{} bytes, {} colours", img.as_ref().map(|b| b.len()).unwrap_or(0), img.as_ref().map(|b| png_colors(b)).unwrap_or(0)));
    check("response states isolation and limits", text_of(&r).contains("no file or registry isolation"), "note present".into());
    let r = m.call("ui_tree", json!({"session": sid}));
    check("win32 ui_tree lists the button", text_of(&r).contains("'Click me'"), text_of(&r).lines().take(3).collect::<Vec<_>>().join(" | "));
    let r = m.call("click", json!({"session": sid, "name": "Click me"}));
    check("win32 click", !is_error(&r), text_of(&r).lines().next().unwrap_or("").into());
    std::thread::sleep(std::time::Duration::from_millis(500));
    let r = m.call("ui_tree", json!({"session": sid}));
    check("win32 click had effect (title changed)", text_of(&r).contains("'clicked:1'"), text_of(&r).lines().next().unwrap_or("").into());
    // type_text: value pattern on a text box, window-message fallback on a key sink.
    let r = m.call("ui_tree", json!({"session": sid}));
    println!("INFO tree:\n{}", text_of(&r));
    let r = m.call("type_text", json!({"session": sid, "name": "Name box", "text": "hello"}));
    check("type_text value pattern", !is_error(&r) && text_of(&r).contains("value pattern"), text_of(&r).lines().next().unwrap_or("").into());
    let r = m.call("ui_tree", json!({"session": sid}));
    check("text box holds the typed text", text_of(&r).contains("value='hello'"), "value read back through UI Automation".into());
    let r = m.call("type_text", json!({"session": sid, "name": "Key sink", "text": "abc"}));
    check("type_text fallback is stated", !is_error(&r) && text_of(&r).contains("fallback: window messages"), text_of(&r).lines().next().unwrap_or("").into());
    std::thread::sleep(std::time::Duration::from_millis(300));
    let r = m.call("ui_tree", json!({"session": sid}));
    check("key sink received the characters", text_of(&r).contains("'chars:abc'"), text_of(&r).lines().next().unwrap_or("").into());
    let r = m.call("stop", json!({"session": sid}));
    check("stop win32 session", !is_error(&r), text_of(&r).lines().next().unwrap_or("").into());
    std::thread::sleep(std::time::Duration::from_millis(800));
    check("no win32 process after stop", !pid_alive(win32_pid.unwrap_or(0)), format!("pid {:?}", win32_pid));
    check("no hidden desktop after stop", backseat_core::desktop_names().len() == desktops_before.len(), format!("{} desktops", backseat_core::desktop_names().len()));

    // --- WebView2 fixture with the debugging-port opt-in.
    let r = m.call("start", json!({})); let sid = text_of(&r).split_whitespace().nth(1).unwrap_or("").to_string();
    let r = m.call("launch", json!({"session": sid, "command": format!("\"{wv2}\""), "debug_port": true}));
    let t = text_of(&r); let wv_pid = pid_in(&t); let port = port_in(&t);
    check("launch webview2 with debug port opt-in", !is_error(&r) && port.is_some(), t.lines().next().unwrap_or("").into());
    std::thread::sleep(std::time::Duration::from_secs(4));
    let r = m.call("screenshot", json!({"session": sid}));
    let img = image_of(&r);
    if let Some(b) = &img { let _ = std::fs::write(format!("{out_dir}\\wv2.png"), b); }
    check("webview2 screenshot", img.as_ref().map(|b| png_colors(b) >= 3).unwrap_or(false), format!("{} colours", img.as_ref().map(|b| png_colors(b)).unwrap_or(0)));
    let r = m.call("click", json!({"session": sid, "css": "button"}));
    check("webview2 click via debug port", !is_error(&r) && text_of(&r).contains("clicked"), text_of(&r).lines().next().unwrap_or("").into());
    std::thread::sleep(std::time::Duration::from_millis(500));
    let r = m.call("ui_tree", json!({"session": sid}));
    check("webview2 click had effect (title changed)", text_of(&r).contains("'clicked:1'"), text_of(&r).lines().next().unwrap_or("").into());
    let r = m.call("stop", json!({"session": sid}));
    check("stop webview2 session", !is_error(&r), "".into());
    std::thread::sleep(std::time::Duration::from_millis(1000));
    check("no webview2 process after stop", !pid_alive(wv_pid.unwrap_or(0)), format!("pid {:?}", wv_pid));
    check("debug port closed after stop", port.map(|p| std::net::TcpStream::connect(("127.0.0.1", p)).is_err()).unwrap_or(false), format!("port {:?}", port));

    // --- Not capturable types.
    for (label, cmd) in [("wpf", format!("\"{wpf}\"")), ("gpu", format!("\"{native}\" d3d"))] {
        let r = m.call("start", json!({})); let sid = text_of(&r).split_whitespace().nth(1).unwrap_or("").to_string();
        let r = m.call("launch", json!({"session": sid, "command": cmd}));
        let pid = pid_in(&text_of(&r));
        std::thread::sleep(std::time::Duration::from_secs(3));
        let r = m.call("screenshot", json!({"session": sid}));
        check(&format!("{label} reported not capturable"), is_error(&r) && image_of(&r).is_none() && text_of(&r).contains("not capturable"), text_of(&r).lines().next().unwrap_or("").into());
        let r = m.call("click", json!({"session": sid, "name": "Click me"}));
        check(&format!("{label} click still works through UI Automation"), !is_error(&r), text_of(&r).lines().next().unwrap_or("").into());
        let _ = m.call("stop", json!({"session": sid}));
        std::thread::sleep(std::time::Duration::from_millis(800));
        check(&format!("no {label} process after stop"), !pid_alive(pid.unwrap_or(0)), format!("pid {:?}", pid));
    }

    // --- Phase 3: run reports and doctor.
    let work = std::path::PathBuf::from(&out_dir).join("p3");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).unwrap();
    let pass = json!({"name": "pass-case", "steps": [
        {"action": "launch", "command": format!("\"{win32}\"")},
        {"action": "wait", "ms": 500},
        {"action": "screenshot", "label": "main"},
        {"action": "ui_tree"},
        {"action": "click", "name": "Click me"},
        {"action": "expect_text", "contains": "clicked:1"},
        {"action": "type", "name": "Name box", "text": "hello"},
        {"action": "expect_text", "contains": "value='hello'"},
        {"action": "screenshot", "label": "after"}]});
    let fail = json!({"name": "fail-case", "steps": [
        {"action": "launch", "command": format!("\"{win32}\"")},
        {"action": "click", "name": "No such button"},
        {"action": "screenshot"}]});
    let gpu = json!({"name": "gpu-case", "steps": [
        {"action": "launch", "command": format!("\"{native}\" d3d")},
        {"action": "wait", "ms": 1500},
        {"action": "screenshot"}]});
    for (n, s) in [("pass", &pass), ("fail", &fail), ("gpu", &gpu)] { std::fs::write(work.join(format!("{n}.json")), s.to_string()).unwrap(); }
    let cli = |args: &[&str]| Command::new(server).args(args).output().expect("run cli");
    let latest = |prefix: &str| -> Option<std::path::PathBuf> {
        std::fs::read_dir(work.join("reports")).ok()?.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.file_name().unwrap().to_string_lossy().starts_with(prefix)).max()
    };
    let reports = work.join("reports");
    let o = cli(&["run", work.join("pass.json").to_str().unwrap(), "--out", reports.to_str().unwrap()]);
    check("run: passing script exits 0", o.status.code() == Some(0), format!("exit {:?}", o.status.code()));
    if let Some(d) = latest("pass-case") {
        let rj: Value = serde_json::from_str(&std::fs::read_to_string(d.join("report.json")).unwrap_or_default()).unwrap_or(json!({}));
        check("report.json says passed with 9 steps", rj["status"] == "passed" && rj["steps"].as_array().map(|a| a.len()) == Some(9) && rj["steps"].as_array().unwrap().iter().all(|s| s["status"] == "passed"), format!("{}", rj["status"]));
        let imgs: Vec<_> = std::fs::read_dir(&d).unwrap().filter_map(|e| e.ok()).filter(|e| e.path().extension().map(|x| x == "png").unwrap_or(false)).collect();
        let good = imgs.iter().all(|e| png_colors(&std::fs::read(e.path()).unwrap()) >= 3);
        check("one correct PNG per screenshot step", imgs.len() == 2 && good, format!("{} PNG files", imgs.len()));
        let md = std::fs::read_to_string(d.join("report.md")).unwrap_or_default();
        check("report.md states isolation and cleanup", md.contains("no file or registry isolation") && md.contains("desktop closed"), "present".into());
        check("report has no html", std::fs::read_dir(&d).unwrap().filter_map(|e| e.ok()).all(|e| e.path().extension().map(|x| x != "html").unwrap_or(true)), "json, md, png only".into());
    } else { check("pass report folder exists", false, "missing".into()); }
    let o = cli(&["run", work.join("fail.json").to_str().unwrap(), "--out", reports.to_str().unwrap()]);
    check("run: failing script exits 1", o.status.code() == Some(1), format!("exit {:?}", o.status.code()));
    if let Some(d) = latest("fail-case") {
        let rj: Value = serde_json::from_str(&std::fs::read_to_string(d.join("report.json")).unwrap_or_default()).unwrap_or(json!({}));
        let st: Vec<String> = rj["steps"].as_array().map(|a| a.iter().map(|s| s["status"].as_str().unwrap_or("").to_string()).collect()).unwrap_or_default();
        check("fail report: failed step named, later step skipped, cleaned up", rj["status"] == "failed" && st == ["passed", "failed", "skipped"] && rj["steps"][1]["detail"].as_str().unwrap_or("").contains("no element named") && rj["cleanup"].as_str().unwrap_or("").contains("desktop closed"), st.join(","));
    } else { check("fail report folder exists", false, "missing".into()); }
    let o = cli(&["run", work.join("gpu.json").to_str().unwrap(), "--out", reports.to_str().unwrap()]);
    check("run: GPU app step fails as not capturable", o.status.code() == Some(1) && latest("gpu-case").map(|d| std::fs::read_to_string(d.join("report.json")).unwrap_or_default().contains("not capturable")).unwrap_or(false), format!("exit {:?}", o.status.code()));
    std::thread::sleep(std::time::Duration::from_millis(800));
    let left = String::from_utf8_lossy(&Command::new("tasklist").args(["/FI", "IMAGENAME eq fixture-win32.exe", "/NH"]).output().unwrap().stdout).contains("fixture-win32");
    let left2 = String::from_utf8_lossy(&Command::new("tasklist").args(["/FI", "IMAGENAME eq fixture-native.exe", "/NH"]).output().unwrap().stdout).contains("fixture-native");
    check("no test process and no desktop left after the runs", !left && !left2 && backseat_core::desktop_names().len() == desktops_before.len(), format!("{} desktops", backseat_core::desktop_names().len()));
    // The same pass script through the MCP tool.
    let r = m.call("run", json!({"script": pass, "out": work.join("mcp-reports").to_str().unwrap()}));
    check("MCP run tool passes and names the report folder", !is_error(&r) && text_of(&r).contains("report folder:") && text_of(&r).contains("Status: **passed**"), text_of(&r).lines().next().unwrap_or("").into());
    // doctor
    let o = cli(&["doctor", "--json"]);
    let dj: Value = serde_json::from_slice(&o.stdout).unwrap_or(json!({}));
    check("doctor: Windows version, edition, hidden desktop", dj["windows"]["version"].as_str().unwrap_or("").starts_with("10.0.") && dj["windows"]["edition"] == "Pro" && dj["hidden_desktop_mode"] == "supported", format!("{} {} {}", dj["windows"]["name"], dj["windows"]["version"], dj["windows"]["edition"]));
    check("doctor: sandbox not available with enable steps, WebView2 present", dj["clean_windows_mode"]["windows_sandbox"].as_str().unwrap_or("").starts_with("not available") && dj["clean_windows_mode"]["enable_steps"].as_str().unwrap_or("").contains("Windows Sandbox") && dj["webview2_runtime"] == "present", format!("{}", dj["clean_windows_mode"]["windows_sandbox"]));
    check("doctor: WPF and GPU listed as not capturable", dj["capturable_app_types"].to_string().contains("WPF") && dj["capturable_app_types"].to_string().contains("not capturable"), "listed".into());
    let r = m.call("doctor", json!({}));
    check("MCP doctor tool", !is_error(&r) && text_of(&r).contains("Hidden desktop mode: supported"), "ok".into());
    check("doctor left no desktop", backseat_core::desktop_names().len() == desktops_before.len(), format!("{} desktops", backseat_core::desktop_names().len()));
    let _ = std::fs::remove_dir_all(&work);
    // --- Client goes away with a session open: server must clean up.
    let r = m.call("start", json!({})); let sid = text_of(&r).split_whitespace().nth(1).unwrap_or("").to_string();
    let r = m.call("launch", json!({"session": sid, "command": format!("\"{win32}\"")}));
    let orphan = pid_in(&text_of(&r));
    drop(m.tx);
    let _ = m.child.wait();
    std::thread::sleep(std::time::Duration::from_millis(800));
    check("server end cleans an open session", orphan.map(|p| !pid_alive(p)).unwrap_or(false) && backseat_core::desktop_names().len() == desktops_before.len(), format!("pid {:?}, {} desktops", orphan, backseat_core::desktop_names().len()));

    stop.store(true, Ordering::SeqCst);
    let _ = th.join();
    check("owner pointer unchanged", moved.load(Ordering::SeqCst) == 0, format!("{} samples, {} moves", samples.load(Ordering::SeqCst), moved.load(Ordering::SeqCst)));
    check("foreground window unchanged", fgchg.load(Ordering::SeqCst) == 0, format!("{} changes", fgchg.load(Ordering::SeqCst)));
    println!("{}", if fails == 0 { "ALL PASS" } else { "FAILURES" });
    std::process::exit(if fails == 0 { 0 } else { 1 });
}
