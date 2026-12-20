//! Read-only checks of what this PC supports. Nothing is enabled and no registry is read.
use std::path::Path;
use serde_json::{json, Value};
use windows::Wdk::System::SystemServices::RtlGetVersion;
use windows::Win32::System::SystemInformation::{GetProductInfo, OSVERSIONINFOW, OS_PRODUCT_TYPE};

pub const ENABLE_STEPS: &str = "To get clean Windows mode later: use Windows 10 1903 or newer on Pro, Enterprise or Education, turn on virtualization in the firmware, then enable the optional feature Windows Sandbox (Windows Features dialog, or in an elevated PowerShell: Enable-WindowsOptionalFeature -Online -FeatureName Containers-DisposableClientVM -All) and restart. Home editions cannot run it; use hidden desktop mode there. BackSeat does not change any of this itself.";

fn edition(code: u32) -> (String, &'static str) {
    // (name, sandbox class): "yes" can have the feature, "no" cannot, "?" unknown
    match code {
        0x62 | 0x63 | 0x64 | 0x65 => ("Home".into(), "no"),
        0x30 | 0x31 | 0xA1 | 0xA2 => ("Pro".into(), "yes"),
        0x04 | 0x1B | 0x46 | 0x48 | 0x7D | 0x7E => ("Enterprise".into(), "yes"),
        0x79 | 0x7A => ("Education".into(), "yes"),
        c => (format!("other edition (code {c:#x})"), "?"),
    }
}

pub struct Doctor { pub json: Value, pub text: String }

pub fn run() -> Doctor {
    let (major, minor, build) = unsafe {
        let mut v = OSVERSIONINFOW { dwOSVersionInfoSize: std::mem::size_of::<OSVERSIONINFOW>() as u32, ..Default::default() };
        let _ = RtlGetVersion(&mut v);
        (v.dwMajorVersion, v.dwMinorVersion, v.dwBuildNumber)
    };
    let mut ptype = OS_PRODUCT_TYPE::default();
    let code = unsafe { if GetProductInfo(major, minor, 0, 0, &mut ptype).as_bool() { ptype.0 } else { 0 } };
    let (ed, class) = edition(code);
    let windows_name = if major == 10 && build >= 22000 { "Windows 11" } else { "Windows 10" };
    let sys32 = std::env::var("SystemRoot").map(|r| Path::new(&r).join("System32")).unwrap_or_else(|_| "C:\\Windows\\System32".into());
    let sandbox_exe = sys32.join("WindowsSandbox.exe").exists();
    let wsb = sys32.join("wsb.exe").exists();
    let pf86 = std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| "C:\\Program Files (x86)".into());
    let webview2 = Path::new(&pf86).join("Microsoft\\EdgeWebView\\Application").exists();
    let hidden = match crate::Session::start() { Ok(s) => { s.stop(); Ok(()) } Err(e) => Err(e) };
    let build_ok = build >= 18362;
    let sandbox = if sandbox_exe { "available".to_string() }
        else if class == "no" { "not available (Home edition)".to_string() }
        else if !build_ok { "not available (Windows older than 1903)".to_string() }
        else { "not available (edition or feature off)".to_string() };
    let capture = json!([
        {"app_type": "Win32 (GDI)", "capture": "works"},
        {"app_type": "WebView2", "capture": "works (UI Automation does not reach the page; an opt-in debugging port can click it)"},
        {"app_type": "WPF", "capture": "frame only; reported as not capturable"},
        {"app_type": "GPU-rendered (Direct3D, OpenGL, Vulkan)", "capture": "blank; reported as not capturable"},
    ]);
    let j = json!({
        "windows": {"name": windows_name, "version": format!("{major}.{minor}.{build}"), "edition": ed},
        "hidden_desktop_mode": if hidden.is_ok() { "supported".to_string() } else { format!("not working: {}", hidden.clone().unwrap_err()) },
        "clean_windows_mode": {"status": "not built yet", "windows_sandbox": sandbox, "wsb_command": wsb, "enable_steps": ENABLE_STEPS},
        "webview2_runtime": if webview2 { "present" } else { "not found" },
        "isolation": "none in hidden desktop mode: no file or registry isolation",
        "capturable_app_types": capture,
    });
    let mut t = String::new();
    t.push_str(&format!("Windows: {windows_name} {major}.{minor}.{build}, edition {ed}\n"));
    t.push_str(&format!("Hidden desktop mode: {}\n", j["hidden_desktop_mode"].as_str().unwrap()));
    t.push_str(&format!("Clean Windows mode: not built yet. Windows Sandbox: {sandbox}. wsb command: {}\n", if wsb { "present" } else { "absent" }));
    t.push_str(&format!("WebView2 runtime: {}\n", j["webview2_runtime"].as_str().unwrap()));
    t.push_str("Isolation in hidden desktop mode: none (no file or registry isolation)\nCapturable app types:\n");
    for c in capture.as_array().unwrap() { t.push_str(&format!("  - {}: {}\n", c["app_type"].as_str().unwrap(), c["capture"].as_str().unwrap())); }
    t.push_str(&format!("{ENABLE_STEPS}\n"));
    Doctor { json: j, text: t }
}
