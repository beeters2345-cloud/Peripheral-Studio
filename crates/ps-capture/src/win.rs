//! Windows implementation: DXGI Desktop Duplication, a tiny downsampling shader, DisplayConfig
//! for monitor names and HDR white levels.

use std::ffi::c_void;

use windows::core::{s, Interface, PCSTR};
use windows::Win32::Devices::Display::{
    DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QueryDisplayConfig, DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL,
    DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_MODE_INFO,
    DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SDR_WHITE_LEVEL, DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME, QDC_ONLY_ACTIVE_PATHS,
};
use windows::Win32::Foundation::{FILETIME, HMODULE};
use windows::Win32::Graphics::Direct3D::Fxc::{D3DCompile, D3DCOMPILE_OPTIMIZATION_LEVEL3};
use windows::Win32::Graphics::Direct3D::{ID3DBlob, D3D_DRIVER_TYPE_UNKNOWN, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020, DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::Threading::{GetCurrentProcess, GetCurrentThread, GetProcessTimes, GetSystemTimes, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};

use super::*;

fn wide(s: &[u16]) -> String {
    let n = s.iter().position(|&c| c == 0).unwrap_or(s.len());
    String::from_utf16_lossy(&s[..n])
}

/// Monitor names and SDR white levels by GDI device name.
fn display_config() -> Vec<(String, String, f32)> {
    let mut out = Vec::new();
    // SAFETY: DisplayConfig calls with buffers sized by GetDisplayConfigBufferSizes and packets
    // whose header carries their own size.
    unsafe {
        let (mut np, mut nm) = (0u32, 0u32);
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut np, &mut nm).is_err() {
            return out;
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize];
        if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut np, paths.as_mut_ptr(), &mut nm, modes.as_mut_ptr(), None).is_err() {
            return out;
        }
        for p in paths.iter().take(np as usize) {
            let mut src = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                    size: std::mem::size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
                    adapterId: p.sourceInfo.adapterId,
                    id: p.sourceInfo.id,
                },
                ..Default::default()
            };
            if DisplayConfigGetDeviceInfo(&mut src.header) != 0 {
                continue;
            }
            let mut tgt = DISPLAYCONFIG_TARGET_DEVICE_NAME {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
                    size: std::mem::size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32,
                    adapterId: p.targetInfo.adapterId,
                    id: p.targetInfo.id,
                },
                ..Default::default()
            };
            let name = if DisplayConfigGetDeviceInfo(&mut tgt.header) == 0 { wide(&tgt.monitorFriendlyDeviceName) } else { String::new() };
            let mut white: DISPLAYCONFIG_SDR_WHITE_LEVEL = std::mem::zeroed();
            white.header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL,
                size: std::mem::size_of::<DISPLAYCONFIG_SDR_WHITE_LEVEL>() as u32,
                adapterId: p.targetInfo.adapterId,
                id: p.targetInfo.id,
            };
            // 1000 = 80 nits.
            let nits = if DisplayConfigGetDeviceInfo(&mut white.header) == 0 && white.SDRWhiteLevel > 0 { white.SDRWhiteLevel as f32 / 1000.0 * 80.0 } else { 80.0 };
            out.push((wide(&src.viewGdiDeviceName), name, nits));
        }
    }
    out
}

struct Found {
    adapter: IDXGIAdapter1,
    output: IDXGIOutput,
    info: DisplayInfo,
}

fn enumerate() -> Result<Vec<Found>, CaptureError> {
    let names = display_config();
    let mut out = Vec::new();
    // SAFETY: plain DXGI enumeration; every returned interface is reference counted.
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1().map_err(|e| CaptureError::Unavailable(format!("DXGI: {e}")))?;
        let mut a = 0;
        while let Ok(adapter) = factory.EnumAdapters1(a) {
            a += 1;
            let mut o = 0;
            while let Ok(output) = adapter.EnumOutputs(o) {
                o += 1;
                let Ok(desc) = output.GetDesc() else { continue };
                if !desc.AttachedToDesktop.as_bool() {
                    continue;
                }
                let id = wide(&desc.DeviceName);
                let r = desc.DesktopCoordinates;
                let hdr = output.cast::<IDXGIOutput6>().ok().and_then(|o6| o6.GetDesc1().ok()).is_some_and(|d| d.ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020);
                let (name, nits) = names.iter().find(|(gdi, _, _)| *gdi == id).map(|(_, n, w)| (n.clone(), *w)).unwrap_or_default();
                let info = DisplayInfo {
                    name: if name.is_empty() { id.trim_start_matches(r"\\.\").to_string() } else { name },
                    id,
                    width: (r.right - r.left).max(0) as u32,
                    height: (r.bottom - r.top).max(0) as u32,
                    x: r.left,
                    y: r.top,
                    primary: r.left == 0 && r.top == 0,
                    hdr,
                    sdr_white_nits: if nits > 0.0 { nits } else { 80.0 },
                };
                out.push(Found { adapter: adapter.clone(), output, info });
            }
        }
    }
    Ok(out)
}

/// Displays attached to the desktop.
pub fn displays() -> Result<Vec<DisplayInfo>, CaptureError> {
    Ok(enumerate()?.into_iter().map(|f| f.info).collect())
}

const SHADER: &str = r#"
Texture2D src : register(t0);
SamplerState smp : register(s0);
struct VSOut { float4 pos : SV_Position; float2 uv : TEXCOORD0; };
VSOut vs(uint id : SV_VertexID) {
    VSOut o;
    float2 uv = float2((id << 1) & 2, id & 2);
    o.uv = uv;
    o.pos = float4(uv * float2(2, -2) + float2(-1, 1), 0, 1);
    return o;
}
float4 ps(VSOut i) : SV_Target {
    float2 cell = float2(ddx(i.uv.x), ddy(i.uv.y));
    float4 acc = 0;
    [unroll] for (int y = 0; y < 8; y++) {
        [unroll] for (int x = 0; x < 8; x++) {
            float2 off = (float2(x, y) + 0.5) / 8.0 - 0.5;
            acc += src.SampleLevel(smp, i.uv + off * cell, 0);
        }
    }
    return float4(acc.rgb / 64.0, 1);
}
"#;

/// Compiled once per process: reopening after a display change then costs no compile.
/// Vertex and pixel shader bytecode.
type Shaders = (Vec<u8>, Vec<u8>);

fn shaders() -> Result<&'static Shaders, CaptureError> {
    static CODE: std::sync::OnceLock<Result<Shaders, CaptureError>> = std::sync::OnceLock::new();
    CODE.get_or_init(|| Ok((compile(s!("vs"), s!("vs_4_0"))?, compile(s!("ps"), s!("ps_4_0"))?))).as_ref().map_err(|e| e.clone())
}

fn compile(entry: PCSTR, target: PCSTR) -> Result<Vec<u8>, CaptureError> {
    let mut code: Option<ID3DBlob> = None;
    let mut errors: Option<ID3DBlob> = None;
    // SAFETY: the source buffer outlives the call; blobs are reference counted.
    unsafe {
        let r = D3DCompile(SHADER.as_ptr() as *const c_void, SHADER.len(), s!("ambient"), None, None, entry, target, D3DCOMPILE_OPTIMIZATION_LEVEL3, 0, &mut code, Some(&mut errors));
        if let Err(e) = r {
            let msg = errors
                .map(|b| String::from_utf8_lossy(std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize())).into_owned())
                .unwrap_or_default();
            return Err(CaptureError::Unavailable(format!("shader: {e} {msg}")));
        }
        let b = code.ok_or_else(|| CaptureError::Unavailable("shader: no code".into()))?;
        Ok(std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()).to_vec())
    }
}

fn lost(e: windows::core::Error) -> CaptureError {
    let c = e.code();
    if c == DXGI_ERROR_ACCESS_LOST || c == DXGI_ERROR_DEVICE_REMOVED || c == DXGI_ERROR_INVALID_CALL || c == DXGI_ERROR_SESSION_DISCONNECTED {
        CaptureError::Lost(e.message())
    } else {
        CaptureError::Unavailable(format!("{e}"))
    }
}

fn unavailable(ctx: &str) -> impl Fn(windows::core::Error) -> CaptureError + '_ {
    move |e| {
        if e.code() == DXGI_ERROR_NOT_CURRENTLY_AVAILABLE {
            CaptureError::Unavailable(format!("{ctx}: too many apps are capturing this display"))
        } else if e.code() == windows::Win32::Foundation::E_ACCESSDENIED {
            CaptureError::Lost(format!("{ctx}: the secure desktop is showing (sign-in, UAC prompt or lock screen)"))
        } else {
            CaptureError::Unavailable(format!("{ctx}: {e}"))
        }
    }
}

/// One display being duplicated.
pub struct Capture {
    info: DisplayInfo,
    ctx: ID3D11DeviceContext,
    device: ID3D11Device,
    dupl: IDXGIOutputDuplication,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    sampler: ID3D11SamplerState,
    rt: ID3D11Texture2D,
    rtv: ID3D11RenderTargetView,
    staging: ID3D11Texture2D,
    /// SRV for the duplicated desktop texture, cached by its address.
    srv: Option<(usize, ID3D11ShaderResourceView)>,
    /// Used only when a driver refuses a shader view on the desktop texture: a same-size copy.
    copy: Option<(ID3D11Texture2D, ID3D11ShaderResourceView)>,
    hdr_format: bool,
    method: &'static str,
    rotation: i32,
    tex: (u32, u32),
    small: (u32, u32),
    sdr_scale: f32,
    qpc_freq: i64,
}

impl Capture {
    /// Opens `display` (`None` = the primary display).
    pub fn open(display: Option<&str>) -> Result<Self, CaptureError> {
        let all = enumerate()?;
        let found = match display {
            Some(id) => all.into_iter().find(|f| f.info.id == id).ok_or_else(|| CaptureError::NotFound(id.to_string()))?,
            None => {
                let mut all = all;
                let i = all.iter().position(|f| f.info.primary).unwrap_or(0);
                if all.is_empty() {
                    return Err(CaptureError::NotFound("no display is attached".into()));
                }
                all.swap_remove(i)
            }
        };
        // SAFETY: D3D11/DXGI object creation with fully initialised descriptors.
        unsafe {
            let mut device = None;
            let mut ctx = None;
            D3D11CreateDevice(&found.adapter, D3D_DRIVER_TYPE_UNKNOWN, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut ctx))
                .map_err(unavailable("Direct3D device"))?;
            let device: ID3D11Device = device.ok_or_else(|| CaptureError::Unavailable("no Direct3D device".into()))?;
            let ctx = ctx.ok_or_else(|| CaptureError::Unavailable("no Direct3D context".into()))?;
            // Games and video first: our few draw calls wait behind them.
            if let Ok(d) = device.cast::<IDXGIDevice>() {
                let _ = d.SetGPUThreadPriority(-7);
            }
            let formats: [DXGI_FORMAT; 2] = [DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_FORMAT_B8G8R8A8_UNORM];
            let dup1 = found.output.cast::<IDXGIOutput5>().ok().and_then(|o5| o5.DuplicateOutput1(&device, 0, &formats).ok());
            let method = if dup1.is_some() { "DuplicateOutput1" } else { "DuplicateOutput" };
            let dupl = match dup1 {
                Some(d) => d,
                None => found.output.cast::<IDXGIOutput1>().map_err(unavailable("duplication"))?.DuplicateOutput(&device).map_err(unavailable("duplication"))?,
            };
            let dd = dupl.GetDesc();
            let tex = (dd.ModeDesc.Width, dd.ModeDesc.Height);
            let hdr_format = dd.ModeDesc.Format == DXGI_FORMAT_R16G16B16A16_FLOAT;
            let small = sample_size(tex.0, tex.1);

            let (vs_code, ps_code) = shaders()?;
            let mut vs = None;
            device.CreateVertexShader(vs_code, None, Some(&mut vs)).map_err(unavailable("vertex shader"))?;
            let mut ps = None;
            device.CreatePixelShader(ps_code, None, Some(&mut ps)).map_err(unavailable("pixel shader"))?;
            let sd = D3D11_SAMPLER_DESC {
                Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                MipLODBias: 0.0,
                MaxAnisotropy: 1,
                ComparisonFunc: D3D11_COMPARISON_NEVER,
                BorderColor: [0.0; 4],
                MinLOD: 0.0,
                MaxLOD: f32::MAX,
            };
            let mut sampler = None;
            device.CreateSamplerState(&sd, Some(&mut sampler)).map_err(unavailable("sampler"))?;
            let mut desc = D3D11_TEXTURE2D_DESC {
                Width: small.0,
                Height: small.1,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_R16G16B16A16_FLOAT,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
                CPUAccessFlags: 0,
                MiscFlags: 0,
            };
            let mut rt = None;
            device.CreateTexture2D(&desc, None, Some(&mut rt)).map_err(unavailable("render target"))?;
            let rt: ID3D11Texture2D = rt.ok_or_else(|| CaptureError::Unavailable("render target".into()))?;
            let mut rtv = None;
            device.CreateRenderTargetView(&rt, None, Some(&mut rtv)).map_err(unavailable("render target view"))?;
            desc.Usage = D3D11_USAGE_STAGING;
            desc.BindFlags = 0;
            desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            let mut staging = None;
            device.CreateTexture2D(&desc, None, Some(&mut staging)).map_err(unavailable("staging texture"))?;
            let mut qpc_freq = 0i64;
            let _ = QueryPerformanceFrequency(&mut qpc_freq);
            let sdr_scale = (found.info.sdr_white_nits / 80.0).max(0.1);
            Ok(Self {
                info: found.info,
                ctx,
                device,
                dupl,
                vs: vs.ok_or_else(|| CaptureError::Unavailable("vertex shader".into()))?,
                ps: ps.ok_or_else(|| CaptureError::Unavailable("pixel shader".into()))?,
                sampler: sampler.ok_or_else(|| CaptureError::Unavailable("sampler".into()))?,
                rt,
                rtv: rtv.ok_or_else(|| CaptureError::Unavailable("render target view".into()))?,
                staging: staging.ok_or_else(|| CaptureError::Unavailable("staging texture".into()))?,
                srv: None,
                copy: None,
                hdr_format,
                method,
                rotation: dd.Rotation.0,
                tex,
                small,
                sdr_scale,
                qpc_freq,
            })
        }
    }

    pub fn info(&self) -> &DisplayInfo {
        &self.info
    }

    /// Which duplication API is in use (`DuplicateOutput1` supports HDR desktops).
    pub fn method(&self) -> &'static str {
        self.method
    }

    /// Whether the desktop arrives as HDR (FP16 scRGB).
    pub fn hdr(&self) -> bool {
        self.hdr_format
    }

    /// Waits up to `timeout_ms` for a new desktop frame and, if there is one, samples it into
    /// `out` (reusing its buffer).
    pub fn grab(&mut self, timeout_ms: u32, out: &mut Image) -> Result<Grab, CaptureError> {
        let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
        let mut res: Option<IDXGIResource> = None;
        // SAFETY: standard Desktop Duplication sequence; every acquired frame is released before
        // returning, and the shader resource is unbound first.
        unsafe {
            match self.dupl.AcquireNextFrame(timeout_ms, &mut info, &mut res) {
                Ok(()) => {}
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(Grab::Unchanged),
                Err(e) => return Err(lost(e)),
            }
            // Only the cursor moved: nothing to sample.
            if info.LastPresentTime == 0 {
                let _ = self.dupl.ReleaseFrame();
                return Ok(Grab::Unchanged);
            }
            let r = self.draw(res);
            let released = self.dupl.ReleaseFrame();
            r?;
            released.map_err(lost)?;
            self.read(out)?;
            let mut now = 0i64;
            let _ = QueryPerformanceCounter(&mut now);
            let age_ms = (self.qpc_freq > 0 && now >= info.LastPresentTime).then(|| (now - info.LastPresentTime) as f32 * 1000.0 / self.qpc_freq as f32);
            Ok(Grab::New { age_ms })
        }
    }

    unsafe fn draw(&mut self, res: Option<IDXGIResource>) -> Result<(), CaptureError> {
        unsafe {
            let tex: ID3D11Texture2D = res.ok_or_else(|| CaptureError::Lost("no desktop image".into()))?.cast().map_err(lost)?;
            let key = tex.as_raw() as usize;
            if self.copy.is_none() && self.srv.as_ref().is_none_or(|(k, _)| *k != key) {
                let mut srv = None;
                match self.device.CreateShaderResourceView(&tex, None, Some(&mut srv)) {
                    Ok(()) => self.srv = srv.map(|s| (key, s)),
                    Err(e) => {
                        log::info!("desktop texture has no shader view ({e}); sampling a copy");
                        let mut d = D3D11_TEXTURE2D_DESC::default();
                        tex.GetDesc(&mut d);
                        d.MipLevels = 1;
                        d.Usage = D3D11_USAGE_DEFAULT;
                        d.BindFlags = D3D11_BIND_SHADER_RESOURCE.0 as u32;
                        d.CPUAccessFlags = 0;
                        d.MiscFlags = 0;
                        let mut t = None;
                        self.device.CreateTexture2D(&d, None, Some(&mut t)).map_err(lost)?;
                        let t: ID3D11Texture2D = t.ok_or_else(|| CaptureError::Lost("copy texture".into()))?;
                        let mut v = None;
                        self.device.CreateShaderResourceView(&t, None, Some(&mut v)).map_err(lost)?;
                        self.copy = v.map(|v| (t, v));
                    }
                }
            }
            let srv = match &self.copy {
                Some((t, v)) => {
                    self.ctx.CopyResource(t, &tex);
                    Some(v.clone())
                }
                None => self.srv.as_ref().map(|(_, s)| s.clone()),
            };
            let c = &self.ctx;
            c.OMSetRenderTargets(Some(&[Some(self.rtv.clone())]), None);
            c.RSSetViewports(Some(&[D3D11_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: self.small.0 as f32, Height: self.small.1 as f32, MinDepth: 0.0, MaxDepth: 1.0 }]));
            c.IASetInputLayout(None);
            c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            c.VSSetShader(&self.vs, None);
            c.PSSetShader(&self.ps, None);
            c.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            c.PSSetShaderResources(0, Some(&[srv]));
            c.Draw(3, 0);
            c.PSSetShaderResources(0, Some(&[None]));
            c.CopyResource(&self.staging, &self.rt);
            Ok(())
        }
    }

    unsafe fn read(&mut self, out: &mut Image) -> Result<(), CaptureError> {
        unsafe {
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx.Map(&self.staging, 0, D3D11_MAP_READ, 0, Some(&mut m)).map_err(lost)?;
            let (sw, sh) = (self.small.0 as usize, self.small.1 as usize);
            let rotated = matches!(self.rotation, 2 | 4);
            let (vw, vh) = if rotated { (sh, sw) } else { (sw, sh) };
            out.width = vw;
            out.height = vh;
            out.pixels.resize(vw * vh, Color::BLACK);
            let pitch = m.RowPitch as usize / 2; // in u16 units
            let data = std::slice::from_raw_parts(m.pData as *const u16, pitch * sh);
            let hdr = self.hdr_format;
            let k = 1.0 / self.sdr_scale;
            for y in 0..vh {
                for x in 0..vw {
                    let i = rotate_index(self.rotation, x, y, sw, sh);
                    let (tx, ty) = (i % sw, i / sw);
                    let p = &data[ty * pitch + tx * 4..ty * pitch + tx * 4 + 3];
                    let (r, g, b) = (half_to_f32(p[0]), half_to_f32(p[1]), half_to_f32(p[2]));
                    // B8G8R8A8 is read through the shader as RGBA already, gamma-encoded.
                    out.pixels[y * vw + x] = if hdr {
                        Color::new(linear_to_srgb(r * k), linear_to_srgb(g * k), linear_to_srgb(b * k))
                    } else {
                        Color::new(r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0))
                    };
                }
            }
            self.ctx.Unmap(&self.staging, 0);
            Ok(())
        }
    }

    /// Size of the duplicated desktop texture (unrotated).
    pub fn texture_size(&self) -> (u32, u32) {
        self.tex
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        // SAFETY: unbinding state on our own context before the objects are released.
        unsafe {
            self.ctx.ClearState();
            self.ctx.Flush();
        }
    }
}

/// Per-monitor DPI awareness (v2), as the app's window toolkit sets it. Only for tools: it makes
/// display coordinates physical pixels.
pub fn dpi_aware() {
    use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
    // SAFETY: process-wide setting, called before any window exists.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

/// Lowers the calling thread's CPU priority (capture threads), so typing and games come first.
pub fn lower_thread_priority() {
    // SAFETY: changes only the calling thread's priority.
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
    }
}

fn ft(f: FILETIME) -> u64 {
    (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime)
}

/// Whole-system CPU load between calls to [`SystemLoad::sample`].
#[derive(Default)]
pub struct SystemLoad {
    last: Option<(u64, u64)>,
}

impl SystemLoad {
    /// Busy fraction 0..1 since the previous call (`None` on the first call).
    pub fn sample(&mut self) -> Option<f32> {
        let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        // SAFETY: plain query into local structs.
        unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).ok()? };
        let total = ft(kernel) + ft(user); // kernel time includes idle time
        let now = (ft(idle), total);
        let prev = self.last.replace(now)?;
        let (di, dt) = (now.0.saturating_sub(prev.0), now.1.saturating_sub(prev.1));
        (dt > 0).then(|| 1.0 - di as f32 / dt as f32)
    }
}

/// CPU time and memory of this process.
#[derive(Debug, Clone, Copy, Default)]
pub struct ProcessStats {
    /// User + kernel CPU seconds since the process started.
    pub cpu_seconds: f64,
    /// Working set in bytes.
    pub working_set: u64,
}

pub fn process_stats() -> Option<ProcessStats> {
    // SAFETY: queries about the current process into local structs.
    unsafe {
        let p = GetCurrentProcess();
        let (mut c, mut e, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        GetProcessTimes(p, &mut c, &mut e, &mut k, &mut u).ok()?;
        let mut mem = PROCESS_MEMORY_COUNTERS { cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32, ..Default::default() };
        GetProcessMemoryInfo(p, &mut mem, mem.cb).ok()?;
        Some(ProcessStats { cpu_seconds: (ft(k) + ft(u)) as f64 / 1e7, working_set: mem.WorkingSetSize as u64 })
    }
}
