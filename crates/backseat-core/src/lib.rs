//! Hidden desktop sessions: start apps on a separate Windows desktop, capture them with PrintWindow,
//! read their UI tree and act through UI Automation. The real mouse and keyboard are never used.
//!
//! Every desktop-bound call runs on one worker thread per session, because a desktop is attached to a thread.

mod cdp;
pub mod doctor;
pub mod run;

use std::ffi::c_void;
use std::sync::mpsc::{channel, Sender};
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use uiautomation::{patterns::*, types::Handle, UIAutomation, UIElement};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows::Win32::System::JobObjects::*;
use windows::Win32::System::ProcessStatus::{EnumProcessModules, GetModuleBaseNameW};
use windows::Win32::System::StationsAndDesktops::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Appended to every tool result so a reader always sees the isolation level and capture limits.
pub const NOTE: &str = "isolation: none (no file or registry isolation; the app runs as the current user). \
capture: PrintWindow only. Win32 and WebView2 apps capture; WPF apps capture only their frame and GPU-rendered apps capture blank.";

type Job = Box<dyn FnOnce(&mut Ctx) + Send>;

struct Ctx {
    hdesk: HDESK,
    orig: HDESK,
    job: HANDLE,
    uia: UIAutomation,
    pids: Vec<u32>,
    debug_port: Option<u16>,
    dname: Vec<u16>,
}

pub struct Session {
    pub id: String,
    pub desktop: String,
    tx: Sender<Job>,
    join: std::sync::Mutex<Option<JoinHandle<()>>>,
}

static COUNTER: AtomicU32 = AtomicU32::new(0);

#[derive(Debug, Clone)]
pub struct WinInfo {
    pub index: usize,
    pub hwnd: isize,
    pub title: String,
    pub pid: u32,
    pub width: i32,
    pub height: i32,
}

pub enum Shot {
    Png(Vec<u8>, i32, i32),
    /// The client area is one flat colour: an empty window, or an app type this method cannot capture.
    Blank(i32, i32),
    /// The owning process loads a GPU graphics runtime and most of the client area is flat: the content is probably missing.
    Gpu(i32, i32, String),
}

fn dominant_fraction(px: &[u8], w: usize, h: usize) -> f64 {
    let mut counts: std::collections::HashMap<[u8; 3], usize> = std::collections::HashMap::new();
    let mut total = 0usize;
    for y in 40.min(h)..h.saturating_sub(10) {
        for x in 10.min(w)..w.saturating_sub(10) {
            let o = (y * w + x) * 4;
            *counts.entry([px[o], px[o + 1], px[o + 2]]).or_insert(0) += 1;
            total += 1;
        }
    }
    counts.values().copied().max().unwrap_or(0) as f64 / total.max(1) as f64
}

/// Graphics runtimes loaded in the process, a hint that its window content is drawn on the GPU.
fn gpu_modules(pid: u32) -> Vec<String> {
    const HINTS: [&str; 9] = ["d3d9.dll", "d3d11.dll", "d3d12.dll", "dxgi.dll", "wpfgfx_cor3.dll", "wpfgfx_v0400.dll", "vulkan-1.dll", "opengl32.dll", "presentationcore.dll"];
    let mut found = Vec::new();
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, pid) else { return found };
        let mut mods = [windows::Win32::Foundation::HMODULE::default(); 1024];
        let mut needed = 0u32;
        if EnumProcessModules(h, mods.as_mut_ptr(), std::mem::size_of_val(&mods) as u32, &mut needed).is_ok() {
            let n = (needed as usize / std::mem::size_of::<windows::Win32::Foundation::HMODULE>()).min(mods.len());
            for m in &mods[..n] {
                let mut name = [0u16; 260];
                let l = GetModuleBaseNameW(h, *m, &mut name) as usize;
                let s = String::from_utf16_lossy(&name[..l]).to_lowercase();
                if HINTS.contains(&s.as_str()) && !found.contains(&s) { found.push(s); }
            }
        }
        let _ = CloseHandle(h);
    }
    found
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

impl Session {
    /// Create a hidden desktop and the worker thread that owns it.
    pub fn start() -> Result<Session, String> {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let desktop = format!("backseat_{}_{}", std::process::id(), n);
        let id = format!("s{}", n + 1);
        let (tx, rx) = channel::<Job>();
        let (ready_tx, ready_rx) = channel::<Result<(), String>>();
        let dname = desktop.clone();
        let join = std::thread::spawn(move || unsafe {
            let orig = GetThreadDesktop(GetCurrentThreadId()).unwrap_or_default();
            let w = wide(&dname);
            let hdesk = match CreateDesktopW(PCWSTR(w.as_ptr()), None, None, DESKTOP_CONTROL_FLAGS(0), 0x1FF | 0x1000_0000, None) {
                Ok(h) => h,
                Err(e) => { let _ = ready_tx.send(Err(format!("CreateDesktop: {e}"))); return; }
            };
            if let Err(e) = SetThreadDesktop(hdesk) {
                let _ = CloseDesktop(hdesk);
                let _ = ready_tx.send(Err(format!("SetThreadDesktop: {e}")));
                return;
            }
            let job = match make_job() {
                Ok(j) => j,
                Err(e) => { let _ = SetThreadDesktop(orig); let _ = CloseDesktop(hdesk); let _ = ready_tx.send(Err(e)); return; }
            };
            let uia = match UIAutomation::new() {
                Ok(u) => u,
                Err(e) => { let _ = ready_tx.send(Err(format!("UI Automation: {e}"))); return; }
            };
            let mut ctx = Ctx { hdesk, orig, job, uia, pids: vec![], debug_port: None, dname: w.clone() };
            let _ = ready_tx.send(Ok(()));
            while let Ok(job) = rx.recv() {
                job(&mut ctx);
            }
            // Channel closed: tear everything down.
            let _ = TerminateJobObject(ctx.job, 1);
            let _ = CloseHandle(ctx.job);
            std::thread::sleep(Duration::from_millis(300));
            drop(ctx.uia);
            let _ = SetThreadDesktop(ctx.orig);
            let _ = CloseDesktop(ctx.hdesk);
        });
        ready_rx.recv().map_err(|e| e.to_string())??;
        Ok(Session { id, desktop, tx, join: std::sync::Mutex::new(Some(join)) })
    }

    fn call<R: Send + 'static>(&self, f: impl FnOnce(&mut Ctx) -> R + Send + 'static) -> Result<R, String> {
        let (rt, rr) = channel();
        self.tx.send(Box::new(move |c| { let _ = rt.send(f(c)); })).map_err(|_| "session is stopped".to_string())?;
        rr.recv_timeout(Duration::from_secs(60)).map_err(|_| "session did not answer in 60 s".to_string())
    }

    /// Start a command line on the hidden desktop. `debug_port` opts in to a loopback browser debugging port for WebView2 apps.
    pub fn launch(&self, command: String, debug_port: bool) -> Result<String, String> {
        self.call(move |c| unsafe { c.launch(&command, debug_port) })?
    }

    pub fn windows(&self) -> Result<Vec<WinInfo>, String> {
        self.call(|c| unsafe { c.windows() })
    }

    pub fn screenshot(&self, window: Option<String>, force: bool) -> Result<Shot, String> {
        self.call(move |c| unsafe { c.screenshot(window.as_deref(), force) })?
    }

    pub fn ui_tree(&self, window: Option<String>) -> Result<String, String> {
        self.call(move |c| unsafe { c.ui_tree(window.as_deref()) })?
    }

    pub fn click(&self, window: Option<String>, name: Option<String>, css: Option<String>) -> Result<String, String> {
        self.call(move |c| unsafe { c.click(window.as_deref(), name.as_deref(), css.as_deref()) })?
    }

    pub fn type_text(&self, window: Option<String>, name: String, text: String) -> Result<String, String> {
        self.call(move |c| unsafe { c.type_text(window.as_deref(), &name, &text) })?
    }

    /// End every process of the session, close the desktop and wait for the worker.
    pub fn stop(self) -> String {
        let pids = self.call(|c| c.pids.len()).unwrap_or(0);
        let Session { tx, join, .. } = self;
        drop(tx); // the worker loop ends, terminates the job and closes the desktop
        let handle = join.lock().unwrap().take();
        if let Some(j) = handle { let _ = j.join(); }
        format!("stopped; processes started by this session: {pids}, all ended; desktop closed")
    }
}

unsafe fn make_job() -> Result<HANDLE, String> {
    let job = CreateJobObjectW(None, PCWSTR::null()).map_err(|e| format!("CreateJobObject: {e}"))?;
    let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    SetInformationJobObject(job, JobObjectExtendedLimitInformation, &info as *const _ as *const c_void, std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32)
        .map_err(|e| format!("SetInformationJobObject: {e}"))?;
    Ok(job)
}

unsafe extern "system" fn collect(h: HWND, lp: LPARAM) -> BOOL {
    let v = &mut *(lp.0 as *mut Vec<HWND>);
    if IsWindowVisible(h).as_bool() && GetWindow(h, GW_OWNER).map(|o| o.0.is_null()).unwrap_or(true) {
        v.push(h);
    }
    TRUE
}

fn window_title(h: HWND) -> String {
    let mut b = [0u16; 512];
    let n = unsafe { GetWindowTextW(h, &mut b) } as usize;
    String::from_utf16_lossy(&b[..n])
}

impl Ctx {
    unsafe fn launch(&mut self, command: &str, debug_port: bool) -> Result<String, String> {
        if command.trim().is_empty() { return Err("empty command".into()); }
        let name = self.dname.clone();
        let mut env_block: Option<Vec<u16>> = None;
        let mut port_used = None;
        if debug_port {
            // Pick a free loopback port; it is released as soon as the app stops.
            let l = std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
            let port = l.local_addr().map_err(|e| e.to_string())?.port();
            drop(l);
            let mut block: Vec<u16> = Vec::new();
            for (k, v) in std::env::vars_os() {
                let k = k.to_string_lossy().to_string();
                if k.eq_ignore_ascii_case("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS") { continue; }
                block.extend(format!("{k}={}", v.to_string_lossy()).encode_utf16());
                block.push(0);
            }
            block.extend(format!("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port={port} --remote-allow-origins=http://127.0.0.1:{port}").encode_utf16());
            block.push(0);
            block.push(0);
            env_block = Some(block);
            port_used = Some(port);
        }
        let mut si = STARTUPINFOW { cb: std::mem::size_of::<STARTUPINFOW>() as u32, lpDesktop: PWSTR(name.as_ptr() as *mut u16), ..Default::default() };
        let mut pi = PROCESS_INFORMATION::default();
        let mut cl = wide(command);
        let flags = CREATE_SUSPENDED | if env_block.is_some() { CREATE_UNICODE_ENVIRONMENT } else { PROCESS_CREATION_FLAGS(0) };
        let envp = env_block.as_ref().map(|b| b.as_ptr() as *const c_void);
        CreateProcessW(PCWSTR::null(), PWSTR(cl.as_mut_ptr()), None, None, false, flags, envp, PCWSTR::null(), &mut si, &mut pi)
            .map_err(|e| format!("CreateProcess: {e}"))?;
        let assigned = AssignProcessToJobObject(self.job, pi.hProcess);
        ResumeThread(pi.hThread);
        let _ = CloseHandle(pi.hThread);
        let _ = CloseHandle(pi.hProcess);
        assigned.map_err(|e| format!("AssignProcessToJobObject: {e}"))?;
        self.pids.push(pi.dwProcessId);
        if port_used.is_some() { self.debug_port = port_used; }
        // Give the first window time to appear.
        for _ in 0..50 {
            if !self.windows().is_empty() { break; }
            std::thread::sleep(Duration::from_millis(100));
        }
        Ok(format!("started pid {}{}", pi.dwProcessId, port_used.map(|p| format!(", debugging port {p} on 127.0.0.1 (closed on stop)")).unwrap_or_default()))
    }

    unsafe fn windows(&self) -> Vec<WinInfo> {
        let mut v: Vec<HWND> = Vec::new();
        let _ = EnumDesktopWindows(self.hdesk, Some(collect), LPARAM(&mut v as *mut _ as isize));
        v.into_iter().enumerate().map(|(i, h)| {
            let mut r = RECT::default();
            let _ = GetWindowRect(h, &mut r);
            let mut pid = 0u32;
            GetWindowThreadProcessId(h, Some(&mut pid));
            WinInfo { index: i, hwnd: h.0 as isize, title: window_title(h), pid, width: r.right - r.left, height: r.bottom - r.top }
        }).collect()
    }

    fn pick(&self, sel: Option<&str>) -> Result<WinInfo, String> {
        let list = unsafe { self.windows() };
        if list.is_empty() { return Err("no visible window on the hidden desktop".into()); }
        match sel {
            None => Ok(list.into_iter().find(|w| !w.title.is_empty()).ok_or("no titled window")?),
            Some(s) => {
                if let Ok(i) = s.parse::<usize>() { if let Some(w) = list.iter().find(|w| w.index == i) { return Ok(w.clone()); } }
                list.into_iter().find(|w| w.title.to_lowercase().contains(&s.to_lowercase())).ok_or_else(|| format!("no window matches '{s}'"))
            }
        }
    }

    unsafe fn screenshot(&mut self, sel: Option<&str>, force: bool) -> Result<Shot, String> {
        let w = self.pick(sel)?;
        let hwnd = HWND(w.hwnd as _);
        let (width, height) = (w.width, w.height);
        if width <= 0 || height <= 0 { return Err("window has no size".into()); }
        let wdc = GetWindowDC(hwnd);
        let mdc = CreateCompatibleDC(wdc);
        let bmp = CreateCompatibleBitmap(wdc, width, height);
        let old = SelectObject(mdc, bmp);
        // PW_RENDERFULLCONTENT (2). BitBlt is never used: on a hidden desktop it returns pixels of the real screen.
        let ok = PrintWindow(hwnd, mdc, PRINT_WINDOW_FLAGS(2)).as_bool();
        let mut bi = BITMAPINFO::default();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: 40, biWidth: width, biHeight: -height, biPlanes: 1, biBitCount: 32, biCompression: 0, ..Default::default() };
        let mut px = vec![0u8; (width * height * 4) as usize];
        GetDIBits(mdc, bmp, 0, height as u32, Some(px.as_mut_ptr() as *mut c_void), &mut bi, DIB_RGB_COLORS);
        SelectObject(mdc, old);
        let _ = DeleteObject(bmp);
        let _ = DeleteDC(mdc);
        ReleaseDC(hwnd, wdc);
        if !ok { return Err("PrintWindow failed".into()); }
        // Flat-client-area check: below the title bar and inside the invisible border.
        let mut colors = std::collections::HashSet::new();
        for y in 40.min(height as usize)..(height as usize).saturating_sub(10) {
            for x in 10.min(width as usize)..(width as usize).saturating_sub(10) {
                let o = (y * width as usize + x) * 4;
                colors.insert([px[o], px[o + 1], px[o + 2]]);
                if colors.len() >= 3 { break; }
            }
            if colors.len() >= 3 { break; }
        }
        if colors.len() < 3 && !force { return Ok(Shot::Blank(width, height)); }
        // GPU hint: the owning process loads a graphics runtime and most of the client area is one colour.
        if !force {
            let gpu = gpu_modules(w.pid);
            if !gpu.is_empty() && dominant_fraction(&px, width as usize, height as usize) > 0.5 {
                return Ok(Shot::Gpu(width, height, gpu.join(", ")));
            }
        }
        let mut rgb = Vec::with_capacity((width * height * 3) as usize);
        for c in px.chunks_exact(4) { rgb.extend_from_slice(&[c[2], c[1], c[0]]); }
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, width as u32, height as u32);
            enc.set_color(png::ColorType::Rgb);
            enc.set_depth(png::BitDepth::Eight);
            let mut wr = enc.write_header().map_err(|e| e.to_string())?;
            wr.write_image_data(&rgb).map_err(|e| e.to_string())?;
        }
        Ok(Shot::Png(out, width, height))
    }

    fn root(&self, sel: Option<&str>) -> Result<UIElement, String> {
        let w = self.pick(sel)?;
        self.uia.element_from_handle(Handle::from(w.hwnd)).map_err(|e| format!("element_from_handle: {e}"))
    }

    unsafe fn ui_tree(&mut self, sel: Option<&str>) -> Result<String, String> {
        let root = self.root(sel)?;
        let walker = self.uia.get_control_view_walker().map_err(|e| e.to_string())?;
        let mut out = String::new();
        let mut count = 0usize;
        fn rec(w: &uiautomation::UITreeWalker, el: &UIElement, depth: usize, out: &mut String, count: &mut usize) {
            if *count >= 300 || depth > 8 { return; }
            *count += 1;
            let ct = el.get_control_type().map(|c| format!("{c:?}")).unwrap_or_else(|_| "?".into());
            let name = el.get_name().unwrap_or_default();
            let id = el.get_automation_id().unwrap_or_default();
            let value = el.get_pattern::<UIValuePattern>().ok().and_then(|p| p.get_value().ok()).map(|v| format!(" value='{v}'")).unwrap_or_default();
            out.push_str(&format!("{}{} '{}'{}{}\n", "  ".repeat(depth), ct, name, if id.is_empty() { String::new() } else { format!(" [id={id}]") }, value));
            if let Ok(mut ch) = w.get_first_child(el) {
                loop {
                    rec(w, &ch, depth + 1, out, count);
                    match w.get_next_sibling(&ch) { Ok(n) => ch = n, Err(_) => break }
                }
            }
        }
        rec(&walker, &root, 0, &mut out, &mut count);
        if count >= 300 { out.push_str("(tree cut at 300 nodes)\n"); }
        Ok(out)
    }

    /// All elements with this name, so an action can prefer the one that supports it (a label and its text box share a name).
    fn find_all(&self, sel: Option<&str>, name: &str) -> Result<Vec<UIElement>, String> {
        let root = self.root(sel)?;
        let v = self.uia.create_matcher().from_ref(&root).name(name).timeout(3000).find_all().map_err(|e| format!("no element named '{name}': {e}"))?;
        if v.is_empty() { return Err(format!("no element named '{name}'")); }
        Ok(v)
    }

    unsafe fn click(&mut self, sel: Option<&str>, name: Option<&str>, css: Option<&str>) -> Result<String, String> {
        if let Some(css) = css {
            let port = self.debug_port.ok_or("css clicks need a session launched with the debugging port opt-in")?;
            let expr = format!("(function(){{var e=document.querySelector({});if(!e)return 'no match';e.click();return 'clicked';}})()", serde_json::to_string(css).unwrap());
            return cdp::evaluate(port, &expr).map(|r| format!("{r} (via browser debugging port)"));
        }
        let name = name.ok_or("give a name or a css selector")?;
        let all = self.find_all(sel, name)?;
        let el = all.iter().find(|e| e.get_pattern::<UIInvokePattern>().is_ok() || e.get_pattern::<UITogglePattern>().is_ok() || e.get_pattern::<UISelectionItemPattern>().is_ok()).unwrap_or(&all[0]).clone();
        if let Ok(p) = el.get_pattern::<UIInvokePattern>() { p.invoke().map_err(|e| format!("invoke: {e}"))?; return Ok(format!("invoked '{name}' (UI Automation)")); }
        if let Ok(p) = el.get_pattern::<UITogglePattern>() { p.toggle().map_err(|e| format!("toggle: {e}"))?; return Ok(format!("toggled '{name}' (UI Automation)")); }
        if let Ok(p) = el.get_pattern::<UISelectionItemPattern>() { p.select().map_err(|e| format!("select: {e}"))?; return Ok(format!("selected '{name}' (UI Automation)")); }
        Err(format!("'{name}' supports no invoke, toggle or select action"))
    }

    unsafe fn type_text(&mut self, sel: Option<&str>, name: &str, text: &str) -> Result<String, String> {
        let all = self.find_all(sel, name)?;
        // Prefer a writable value holder, then anything with its own window handle.
        let el = all.iter().find(|e| e.get_pattern::<UIValuePattern>().map(|p| !p.is_readonly().unwrap_or(true)).unwrap_or(false))
            .or_else(|| all.iter().find(|e| e.get_native_window_handle().map(|h| { let r: isize = h.into(); r != 0 }).unwrap_or(false)))
            .unwrap_or(&all[0]).clone();
        if let Ok(p) = el.get_pattern::<UIValuePattern>() {
            if p.set_value(text).is_ok() { return Ok(format!("set value of '{name}' (UI Automation value pattern)")); }
        }
        // Stated fallback: character messages posted to the element's own window. The real keyboard is never used.
        let h = el.get_native_window_handle().map_err(|e| format!("no value pattern and no window handle: {e}"))?;
        let raw: isize = h.into();
        let hwnd = HWND(raw as _);
        if hwnd.0.is_null() { return Err("no value pattern and the element has no window".into()); }
        for ch in text.encode_utf16() { let _ = PostMessageW(hwnd, WM_CHAR, WPARAM(ch as usize), LPARAM(0)); }
        Ok(format!("posted {} character messages to '{name}' (fallback: window messages)", text.encode_utf16().count()))
    }
}

/// Names of the desktops in the current window station (used to prove a session's desktop is gone).
pub fn desktop_names() -> Vec<String> {
    unsafe extern "system" fn cb(name: PCWSTR, lp: LPARAM) -> BOOL {
        let v = &mut *(lp.0 as *mut Vec<String>);
        v.push(name.to_string().unwrap_or_default());
        TRUE
    }
    let mut v: Vec<String> = Vec::new();
    unsafe {
        if let Ok(ws) = GetProcessWindowStation() { let _ = EnumDesktopsW(ws, Some(cb), LPARAM(&mut v as *mut _ as isize)); }
    }
    v
}
