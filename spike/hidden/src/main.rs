mod wgc;
// Phase 1 spike: start an app on a hidden desktop, capture its windows two ways, click a button through UI Automation.
use std::{ffi::c_void, fs, time::Duration};
use uiautomation::{controls::ControlType, patterns::UIInvokePattern, types::Handle, UIAutomation};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows::Win32::System::StationsAndDesktops::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

struct Win {
    hwnd: HWND,
}

unsafe extern "system" fn collect(h: HWND, lp: LPARAM) -> BOOL {
    let v = &mut *(lp.0 as *mut Vec<Win>);
    if IsWindowVisible(h).as_bool() && GetWindow(h, GW_OWNER).map(|o| o.0.is_null()).unwrap_or(true) {
        v.push(Win { hwnd: h });
    }
    TRUE
}

fn title(h: HWND) -> String {
    let mut b = [0u16; 256];
    let n = unsafe { GetWindowTextW(h, &mut b) } as usize;
    String::from_utf16_lossy(&b[..n])
}

fn stats(px: &[u8]) -> (f64, usize) {
    // px is BGRA; return fraction of non-black pixels and number of distinct colours (capped sample).
    let total = px.len() / 4;
    let mut nonblack = 0usize;
    let mut set = std::collections::HashSet::new();
    for c in px.chunks_exact(4) {
        if c[0] != 0 || c[1] != 0 || c[2] != 0 { nonblack += 1; }
        if set.len() < 4096 { set.insert([c[0], c[1], c[2]]); }
    }
    (nonblack as f64 / total.max(1) as f64, set.len())
}

fn save_bmp(path: &str, w: i32, h: i32, px: &[u8]) {
    let mut f = Vec::new();
    let size = 54 + px.len() as u32;
    f.extend_from_slice(b"BM");
    f.extend_from_slice(&size.to_le_bytes());
    f.extend_from_slice(&[0, 0, 0, 0]);
    f.extend_from_slice(&54u32.to_le_bytes());
    f.extend_from_slice(&40u32.to_le_bytes());
    f.extend_from_slice(&w.to_le_bytes());
    f.extend_from_slice(&(-h).to_le_bytes());
    f.extend_from_slice(&1u16.to_le_bytes());
    f.extend_from_slice(&32u16.to_le_bytes());
    f.extend_from_slice(&[0; 24]);
    f.extend_from_slice(px);
    let _ = fs::write(path, f);
}

/// method 0 = PrintWindow(PW_RENDERFULLCONTENT), 1 = BitBlt from the window DC
unsafe fn capture(hwnd: HWND, method: u8) -> Option<(i32, i32, Vec<u8>)> {
    let mut r = RECT::default();
    GetWindowRect(hwnd, &mut r).ok()?;
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 { return None; }
    let wdc = GetWindowDC(hwnd);
    let mdc = CreateCompatibleDC(wdc);
    let bmp = CreateCompatibleBitmap(wdc, w, h);
    let old = SelectObject(mdc, bmp);
    let ok = if method == 0 {
        PrintWindow(hwnd, mdc, PRINT_WINDOW_FLAGS(2)).as_bool()
    } else {
        BitBlt(mdc, 0, 0, w, h, wdc, 0, 0, SRCCOPY).is_ok()
    };
    let mut bi = BITMAPINFO::default();
    bi.bmiHeader = BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: 0, ..Default::default() };
    let mut px = vec![0u8; (w * h * 4) as usize];
    GetDIBits(mdc, bmp, 0, h as u32, Some(px.as_mut_ptr() as *mut c_void), &mut bi, DIB_RGB_COLORS);
    SelectObject(mdc, old);
    let _ = DeleteObject(bmp);
    let _ = DeleteDC(mdc);
    ReleaseDC(hwnd, wdc);
    if ok { Some((w, h, px)) } else { None }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let label = args[0].clone();
    let out = std::env::var("BKS_SCRATCH").unwrap_or_else(|_| ".".into());
    let cmdline = args[1..].join(" ");
    let wait_ms: u64 = std::env::var("BKS_WAIT_MS").ok().and_then(|s| s.parse().ok()).unwrap_or(4000);
    unsafe {
        let name: Vec<u16> = "bks_hidden\0".encode_utf16().collect();
        let real = std::env::var("BKS_REAL").is_ok();
        let hdesk = CreateDesktopW(PCWSTR(name.as_ptr()), None, None, DESKTOP_CONTROL_FLAGS(0), 0x1FF /*GENERIC_ALL-ish*/ | 0x10000000, None).expect("CreateDesktop");
        let mut si = STARTUPINFOW { cb: std::mem::size_of::<STARTUPINFOW>() as u32, lpDesktop: if real { PWSTR::null() } else { PWSTR(name.as_ptr() as *mut u16) }, ..Default::default() };
        let mut pi = PROCESS_INFORMATION::default();
        let mut cl: Vec<u16> = format!("{cmdline}\0").encode_utf16().collect();
        CreateProcessW(PCWSTR::null(), PWSTR(cl.as_mut_ptr()), None, None, false, PROCESS_CREATION_FLAGS(0), None, PCWSTR::null(), &mut si, &mut pi).expect("CreateProcess");
        println!("[{label}] started pid {} on {} desktop", if real {"REAL"} else {"hidden"}, pi.dwProcessId);
        if !real { SetThreadDesktop(hdesk).expect("SetThreadDesktop"); }
        std::thread::sleep(Duration::from_millis(wait_ms));

        let mut wins: Vec<Win> = Vec::new();
        if real { let _ = EnumWindows(Some(collect), LPARAM(&mut wins as *mut _ as isize)); wins.retain(|w| { let mut pid = 0u32; GetWindowThreadProcessId(w.hwnd, Some(&mut pid)); pid == pi.dwProcessId }); } else { let _ = EnumDesktopWindows(hdesk, Some(collect), LPARAM(&mut wins as *mut _ as isize)); }
        // keep only windows of our process tree is hard; report all visible top-level windows on the hidden desktop
        println!("[{label}] visible top-level windows on hidden desktop: {}", wins.len());
        let mut best: Option<HWND> = None;
        for (i, w) in wins.iter().enumerate() {
            let t = title(w.hwnd);
            for (m, mname) in [(0u8, "PrintWindow"), (1u8, "BitBlt")] {
                match capture(w.hwnd, m) {
                    Some((cw, ch, px)) => {
                        let (nb, colors) = stats(&px);
                        println!("[{label}] win{i} '{t}' {mname}: {cw}x{ch} nonblack={:.3} colors={colors}", nb);
                        save_bmp(&format!("{out}\\{label}-w{i}-{mname}.bmp"), cw, ch, &px);
                    }
                    None => println!("[{label}] win{i} '{t}' {mname}: capture failed"),
                }
            }
            if best.is_none() && !t.is_empty() { best = Some(w.hwnd); }
        }
        if let Some(h) = best {
            if std::env::var("BKS_WGC").is_ok() { println!("[{label}] WGC: {}", wgc::wgc_one(h.0 as isize, hdesk.0 as isize, !real)); }
            println!("[{label}] UIA target '{}'", title(h));
            let before = title(h);
            match (|| -> Result<(), String> {
                let ua = UIAutomation::new().map_err(|e| e.to_string())?;
                let el = ua.element_from_handle(Handle::from(h.0 as isize)).map_err(|e| format!("element_from_handle: {e}"))?;
                let btn = ua.create_matcher().from_ref(&el).name("Click me").timeout(15000).find_first().map_err(|e| format!("find button: {e}"))?;
                println!("[{label}] UIA found button '{}'", btn.get_name().unwrap_or_default());
                btn.get_pattern::<UIInvokePattern>().map_err(|e| format!("invoke pattern: {e}"))?.invoke().map_err(|e| format!("invoke: {e}"))?;
                Ok(())
            })() {
                Ok(()) => { std::thread::sleep(Duration::from_millis(800)); println!("[{label}] UIA invoke ok, title '{}' -> '{}'", before, title(h)); }
                Err(e) => println!("[{label}] UIA failed: {e}"),
            }
        }
        let _ = TerminateProcess(pi.hProcess, 0);
        let _ = CloseHandle(pi.hProcess);
        let _ = CloseHandle(pi.hThread);
        // kill any helper processes that were attached to the desktop is left to desktop teardown
        let _ = SetThreadDesktop(GetThreadDesktop(0).unwrap_or_default());
        let _ = CloseDesktop(hdesk);
    }
}
