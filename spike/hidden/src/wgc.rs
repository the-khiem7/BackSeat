// One-frame Windows Graphics Capture attempt for a window handle. Returns a one-line result.
use windows::core::{Interface, IInspectable};
use windows::Graphics::Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::StationsAndDesktops::*;
use windows::Win32::System::WinRT::Direct3D11::*;
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::System::WinRT::*;

pub fn wgc_one(hwnd: isize, hdesk: isize, set_desk: bool) -> String {
    std::thread::spawn(move || unsafe {
        if set_desk {
            if let Err(e) = SetThreadDesktop(HDESK(hdesk as _)) { return format!("SetThreadDesktop {e}"); }
        }
        if let Err(e) = RoInitialize(RO_INIT_MULTITHREADED) { return format!("RoInitialize {e}"); }
        let run = || -> Result<String, String> {
            let ctx = |s: &'static str| move |e: windows::core::Error| format!("{s}: {e}");
            let interop = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>().map_err(ctx("factory"))?;
            let item: GraphicsCaptureItem = interop.CreateForWindow(HWND(hwnd as _)).map_err(ctx("CreateForWindow"))?;
            let size = item.Size().map_err(ctx("Size"))?;
            let (mut dev, mut dctx) = (None, None);
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, None, D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut dctx)).map_err(ctx("D3D11CreateDevice"))?;
            let dev = dev.unwrap(); let dctx = dctx.unwrap();
            let dxgi: IDXGIDevice = dev.cast().map_err(ctx("cast dxgi"))?;
            let insp: IInspectable = CreateDirect3D11DeviceFromDXGIDevice(&dxgi).map_err(ctx("CreateDirect3D11Device"))?;
            let d3dd: IDirect3DDevice = insp.cast().map_err(ctx("cast IDirect3DDevice"))?;
            let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&d3dd, DirectXPixelFormat::B8G8R8A8UIntNormalized, 1, size).map_err(ctx("pool"))?;
            let session = pool.CreateCaptureSession(&item).map_err(ctx("session"))?;
            session.StartCapture().map_err(ctx("StartCapture"))?;
            let mut frame = None;
            for _ in 0..40 {
                if let Ok(f) = pool.TryGetNextFrame() { frame = Some(f); break; }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            let frame = frame.ok_or("no frame within 4 s")?;
            let access: IDirect3DDxgiInterfaceAccess = frame.Surface().map_err(ctx("Surface"))?.cast().map_err(ctx("cast access"))?;
            let tex: ID3D11Texture2D = access.GetInterface().map_err(ctx("GetInterface"))?;
            let mut d = D3D11_TEXTURE2D_DESC::default();
            tex.GetDesc(&mut d);
            d.Usage = D3D11_USAGE_STAGING; d.BindFlags = 0; d.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32; d.MiscFlags = 0;
            let mut st = None;
            dev.CreateTexture2D(&d, None, Some(&mut st)).map_err(ctx("staging"))?;
            let st = st.unwrap();
            dctx.CopyResource(&st, &tex);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            dctx.Map(&st, 0, D3D11_MAP_READ, 0, Some(&mut m)).map_err(ctx("Map"))?;
            let mut set = std::collections::HashSet::new();
            let mut nonblack = 0usize;
            for y in 0..d.Height as usize {
                let row = std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize), d.Width as usize * 4);
                for c in row.chunks_exact(4) {
                    if c[0] != 0 || c[1] != 0 || c[2] != 0 { nonblack += 1; }
                    if set.len() < 4096 { set.insert([c[0], c[1], c[2]]); }
                }
            }
            dctx.Unmap(&st, 0);
            let _ = session.Close(); let _ = pool.Close();
            Ok(format!("frame {}x{} nonblack={:.3} colors={}", d.Width, d.Height, nonblack as f64 / (d.Width * d.Height) as f64, set.len()))
        };
        match run() { Ok(s) => s, Err(e) => format!("failed: {e}") }
    }).join().unwrap_or_else(|_| "thread panicked".into())
}
