// Throwaway test fixture. Modes: `win32` (plain GDI window + button) and `d3d` (Direct3D 11 swapchain fills the client area).
use std::cell::RefCell;
use windows::core::{w, Interface as _, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

struct Gpu {
    dev: ID3D11Device,
    ctx: ID3D11DeviceContext,
    rtv: ID3D11RenderTargetView,
    sc: IDXGISwapChain,
}
thread_local! {
    static GPU: RefCell<Option<Gpu>> = RefCell::new(None);
    static COUNT: RefCell<u32> = RefCell::new(0);
}

unsafe fn init_gpu(hwnd: HWND) -> windows::core::Result<Gpu> {
    let desc = DXGI_SWAP_CHAIN_DESC {
        BufferDesc: DXGI_MODE_DESC { Width: 400, Height: 300, Format: DXGI_FORMAT_B8G8R8A8_UNORM, ..Default::default() },
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
        BufferCount: 1,
        OutputWindow: hwnd,
        Windowed: true.into(),
        SwapEffect: DXGI_SWAP_EFFECT_DISCARD,
        ..Default::default()
    };
    let (mut dev, mut ctx, mut sc) = (None, None, None);
    D3D11CreateDeviceAndSwapChain(None, D3D_DRIVER_TYPE_HARDWARE, None, D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&desc), Some(&mut sc), Some(&mut dev), None, Some(&mut ctx))?;
    let (dev, ctx, sc) = (dev.unwrap(), ctx.unwrap(), sc.unwrap());
    let back: ID3D11Texture2D = sc.GetBuffer(0)?;
    let mut rtv = None;
    dev.CreateRenderTargetView(&back, None, Some(&mut rtv))?;
    Ok(Gpu { dev, ctx, rtv: rtv.unwrap(), sc })
}

// App-renders-itself route: read the swapchain buffer back inside the app and write a text summary.
unsafe fn selfshot(g: &Gpu, path: &str) {
    let back: ID3D11Texture2D = match g.sc.GetBuffer(0) { Ok(b) => b, Err(_) => return };
    let mut d = D3D11_TEXTURE2D_DESC::default();
    back.GetDesc(&mut d);
    d.Usage = D3D11_USAGE_STAGING; d.BindFlags = 0; d.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32; d.MiscFlags = 0;
    let mut st = None;
    if g.dev.CreateTexture2D(&d, None, Some(&mut st)).is_err() { return; }
    let st = st.unwrap();
    g.ctx.CopyResource(&st, &back);
    let mut m = D3D11_MAPPED_SUBRESOURCE::default();
    if g.ctx.Map(&st, 0, D3D11_MAP_READ, 0, Some(&mut m)).is_err() { return; }
    let off = (d.Height as usize / 2) * m.RowPitch as usize + (d.Width as usize / 2) * 4;
    let px = std::slice::from_raw_parts((m.pData as *const u8).add(off), 4);
    let s = format!("{}x{} center bgra={},{},{},{}", d.Width, d.Height, px[0], px[1], px[2], px[3]);
    g.ctx.Unmap(&st, 0);
    let _ = std::fs::write(path, s);
}

unsafe extern "system" fn wndproc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_CREATE => {
            let inst = GetModuleHandleW(None).unwrap();
            let _ = CreateWindowExW(Default::default(), w!("BUTTON"), w!("Click me"), WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_PUSHBUTTON as u32), 20, 20, 120, 40, h, HMENU(1 as _), inst, None);
            LRESULT(0)
        }
        WM_COMMAND => {
            let n = COUNT.with(|c| { *c.borrow_mut() += 1; *c.borrow() });
            let t: Vec<u16> = format!("clicked:{n}\0").encode_utf16().collect();
            let _ = SetWindowTextW(h, PCWSTR(t.as_ptr()));
            LRESULT(0)
        }
        WM_TIMER => {
            GPU.with(|g| {
                if let Some(g) = g.borrow().as_ref() {
                    g.ctx.ClearRenderTargetView(&g.rtv, &[0.1, 0.6, 0.2, 1.0]);
                    if let Ok(path) = std::env::var("BKS_SELFSHOT") { if !std::path::Path::new(&path).exists() { selfshot(g, &path); } }
                    let r = g.sc.Present(0, DXGI_PRESENT(0)); if r.is_err() { let _ = std::fs::write(std::env::temp_dir().join("bks-fx.txt"), format!("{r:?}")); }
                }
            });
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_DESTROY => { PostQuitMessage(0); LRESULT(0) }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

fn main() {
    let d3d = std::env::args().nth(1).as_deref() == Some("d3d");
    unsafe {
        let inst = GetModuleHandleW(None).unwrap();
        let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst.into(), lpszClassName: w!("BksFixture"), hbrBackground: windows::Win32::Graphics::Gdi::HBRUSH(6 as _), ..Default::default() };
        RegisterClassW(&wc);
        let title = if d3d { w!("fixture-d3d") } else { w!("fixture-win32") };
        let h = CreateWindowExW(Default::default(), w!("BksFixture"), title, WS_OVERLAPPEDWINDOW | WS_VISIBLE | WS_CLIPCHILDREN, 100, 100, 416, 339, None, None, inst, None).unwrap();
        if d3d {
            let g = match init_gpu(h) { Ok(g) => g, Err(e) => { let _ = std::fs::write(std::env::temp_dir().join("bks-fx.txt"), format!("init {e:?}")); return; } };
            GPU.with(|c| *c.borrow_mut() = Some(g));
            SetTimer(h, 1, 33, None);
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
