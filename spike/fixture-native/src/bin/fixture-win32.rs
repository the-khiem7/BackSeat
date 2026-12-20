// Throwaway test fixture: plain GDI window with one button. Links no graphics runtime, unlike fixture-native in d3d mode.
use std::cell::RefCell;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

thread_local! { static COUNT: RefCell<u32> = RefCell::new(0); }

unsafe extern "system" fn sinkproc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if m == WM_CHAR {
        // Key sink: has a window handle but no UI Automation value pattern. Collects characters into the parent title.
        thread_local! { static TYPED: RefCell<String> = RefCell::new(String::new()); }
        let s = TYPED.with(|t| { t.borrow_mut().push(char::from_u32(wp.0 as u32).unwrap_or('?')); t.borrow().clone() });
        let t: Vec<u16> = format!("chars:{s}\0").encode_utf16().collect();
        if let Ok(p) = GetParent(h) { let _ = SetWindowTextW(p, PCWSTR(t.as_ptr())); }
        return LRESULT(0);
    }
    DefWindowProcW(h, m, wp, lp)
}

unsafe extern "system" fn wndproc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_CREATE => {
            let inst = GetModuleHandleW(None).unwrap();
            let _ = CreateWindowExW(Default::default(), w!("BUTTON"), w!("Click me"), WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_PUSHBUTTON as u32), 20, 20, 120, 40, h, HMENU(1 as _), inst, None);
            let _ = CreateWindowExW(Default::default(), w!("STATIC"), w!("Name box"), WS_CHILD | WS_VISIBLE, 20, 80, 80, 20, h, HMENU(3 as _), inst, None);
            let _ = CreateWindowExW(WS_EX_CLIENTEDGE, w!("EDIT"), w!(""), WS_CHILD | WS_VISIBLE | WS_TABSTOP, 110, 78, 200, 24, h, HMENU(2 as _), inst, None);
            let _ = CreateWindowExW(Default::default(), w!("BksSink"), w!("Key sink"), WS_CHILD | WS_VISIBLE, 20, 120, 200, 40, h, HMENU(4 as _), inst, None);
            LRESULT(0)
        }
        WM_COMMAND => {
            let n = COUNT.with(|c| { *c.borrow_mut() += 1; *c.borrow() });
            let t: Vec<u16> = format!("clicked:{n}\0").encode_utf16().collect();
            let _ = SetWindowTextW(h, PCWSTR(t.as_ptr()));
            LRESULT(0)
        }
        WM_DESTROY => { PostQuitMessage(0); LRESULT(0) }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

fn main() {
    unsafe {
        let inst = GetModuleHandleW(None).unwrap();
        let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst.into(), lpszClassName: w!("BksFixtureGdi"), hbrBackground: windows::Win32::Graphics::Gdi::HBRUSH(6 as _), ..Default::default() };
        RegisterClassW(&wc);
        let sc = WNDCLASSW { lpfnWndProc: Some(sinkproc), hInstance: inst.into(), lpszClassName: w!("BksSink"), ..Default::default() };
        RegisterClassW(&sc);
        let _ = CreateWindowExW(Default::default(), w!("BksFixtureGdi"), w!("fixture-win32"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 100, 100, 416, 339, None, None, inst, None).unwrap();
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
