//! A video as the wallpaper: Windows' own media engine decodes the file on the GPU and copies each frame straight into
//! the swapchains of the wallpaper windows. Muted unless a volume is asked for.
//! (After `VideoSource` in LiteWallpaper, MIT, https://github.com/mybugga/LiteWallpaper.)

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use windows::Win32::Foundation::{E_POINTER, HMODULE, HWND, RECT};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CREATE_DEVICE_VIDEO_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice, ID3D11Device, ID3D11Multithread, ID3D11Texture2D};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_ALPHA_MODE_IGNORE, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{DXGI_PRESENT, DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_EFFECT_FLIP_DISCARD, DXGI_USAGE_RENDER_TARGET_OUTPUT, IDXGIAdapter, IDXGIDevice, IDXGIFactory2, IDXGISwapChain1};
use windows::Win32::Media::MediaFoundation::{
    CLSID_MFMediaEngineClassFactory, IMFAttributes, IMFDXGIDeviceManager, IMFMediaEngine, IMFMediaEngineClassFactory, IMFMediaEngineNotify, IMFMediaEngineNotify_Impl,
    MF_MEDIA_ENGINE_CALLBACK, MF_MEDIA_ENGINE_DXGI_MANAGER, MF_MEDIA_ENGINE_EVENT_ERROR, MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA, MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, MF_VERSION, MFARGB,
    MFCreateAttributes, MFCreateDXGIDeviceManager, MFSTARTUP_LITE, MFShutdown, MFStartup, MFVideoNormalizedRect,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::core::{BSTR, Interface, implement};

/// 0 = opening, 1 = playing, 2 = failed (a codec Windows does not have, a file that is no video).
type State = Arc<AtomicU32>;

#[implement(IMFMediaEngineNotify)]
struct Notify(State);

impl IMFMediaEngineNotify_Impl for Notify_Impl {
    fn EventNotify(&self, event: u32, _param1: usize, _param2: u32) -> windows::core::Result<()> {
        if event == MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA.0 as u32 {
            self.0.store(1, Ordering::Release);
        } else if event == MF_MEDIA_ENGINE_EVENT_ERROR.0 as u32 {
            self.0.store(2, Ordering::Release);
        }
        Ok(())
    }
}

struct Target {
    swap: IDXGISwapChain1,
    size: (u32, u32),
}

/// One video playing on every wallpaper window.
pub struct Player {
    engine: IMFMediaEngine,
    #[cfg(feature = "blend")]
    melt: Option<melt::Melt>,
    state: State,
    targets: Vec<Target>,
    _manager: IMFDXGIDeviceManager,
    _device: ID3D11Device,
    _runtime: Runtime,
}

/// Media Foundation, started for as long as this lives.
struct Runtime;

impl Runtime {
    fn start() -> windows::core::Result<Runtime> {
        unsafe { MFStartup(MF_VERSION, MFSTARTUP_LITE) }?;
        Ok(Runtime)
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        unsafe {
            let _ = MFShutdown();
        }
    }
}

impl Player {
    /// Open `file` (COM must be initialised, multithreaded, on this thread) for `windows` (HWND, width, height).
    /// `blend`: the end of the film melts into its beginning (a build without the feature just starts it over).
    pub fn open(file: &Path, windows: &[(isize, u32, u32)], blend: bool) -> Result<Player, String> {
        Self::build(file, windows, blend).map_err(|e| format!("video: {e}"))
    }

    fn build(file: &Path, windows: &[(isize, u32, u32)], blend: bool) -> windows::core::Result<Player> {
        unsafe {
            let runtime = Runtime::start()?;
            let mut device: Option<ID3D11Device> = None;
            D3D11CreateDevice(
                None::<&IDXGIAdapter>,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            )?;
            let device = device.ok_or_else(|| windows::core::Error::from(E_POINTER))?;
            // The decoder works on threads of its own.
            let _ = device.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
            let mut manager: Option<IMFDXGIDeviceManager> = None;
            let mut token = 0u32;
            MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
            let manager = manager.ok_or_else(|| windows::core::Error::from(E_POINTER))?;
            manager.ResetDevice(&device, token)?;

            let state = State::default();
            let notify: IMFMediaEngineNotify = Notify(state.clone()).into();
            let mut attributes: Option<IMFAttributes> = None;
            MFCreateAttributes(&mut attributes, 3)?;
            let attributes = attributes.ok_or_else(|| windows::core::Error::from(E_POINTER))?;
            attributes.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &manager)?;
            attributes.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &notify)?;
            attributes.SetUINT32(&MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32)?;
            let factory: IMFMediaEngineClassFactory = CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)?;
            let engine = factory.CreateInstance(0, &attributes)?;
            engine.SetMuted(true)?;
            engine.SetLoop(true)?;
            engine.SetAutoPlay(true)?;
            engine.SetSource(&BSTR::from(file.to_string_lossy().as_ref()))?;
            #[cfg(feature = "blend")]
            let melt = if blend {
                // A second copy waits at the beginning. If it cannot be made the film simply starts over.
                factory.CreateInstance(0, &attributes).and_then(|second| {
                    second.SetMuted(true)?;
                    second.SetAutoPlay(false)?;
                    second.SetSource(&BSTR::from(file.to_string_lossy().as_ref()))?;
                    melt::Melt::new(&device, second)
                }).ok()
            } else {
                None
            };
            #[cfg(not(feature = "blend"))]
            let _ = blend;

            let factory: IDXGIFactory2 = device.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent()?;
            let mut targets = Vec::new();
            for &(hwnd, width, height) in windows {
                let desc = DXGI_SWAP_CHAIN_DESC1 {
                    Width: width.max(1),
                    Height: height.max(1),
                    Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                    BufferCount: 2,
                    Scaling: DXGI_SCALING_STRETCH,
                    SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                    AlphaMode: DXGI_ALPHA_MODE_IGNORE,
                    ..Default::default()
                };
                let swap = factory.CreateSwapChainForHwnd(&device, HWND(hwnd as *mut core::ffi::c_void), &desc, None, None)?;
                targets.push(Target { swap, size: (desc.Width, desc.Height) });
            }
            Ok(Player {
                engine,
                #[cfg(feature = "blend")]
                melt,
                state, targets, _manager: manager, _device: device, _runtime: runtime })
        }
    }

    /// Windows could not play the file.
    pub fn failed(&self) -> bool {
        self.state.load(Ordering::Acquire) == 2
    }

    pub fn set_playing(&self, on: bool) {
        #[cfg(feature = "blend")]
        if let Some(m) = &self.melt {
            return m.set_playing(&self.engine, on);
        }
        unsafe {
            let _ = if on { self.engine.Play() } else { self.engine.Pause() };
        }
    }

    /// 0..1; 0 mutes it.
    pub fn set_volume(&self, volume: f64) {
        unsafe {
            #[cfg(feature = "blend")]
            if let Some(m) = &self.melt {
                let _ = m.second.SetMuted(volume <= 0.001);
                let _ = m.second.SetVolume(volume.clamp(0.0, 1.0));
            }
            let _ = self.engine.SetMuted(volume <= 0.001);
            let _ = self.engine.SetVolume(volume.clamp(0.0, 1.0));
        }
    }

    pub fn set_speed(&self, speed: f64) {
        unsafe {
            #[cfg(feature = "blend")]
            if let Some(m) = &self.melt {
                let _ = m.second.SetPlaybackRate(speed.clamp(0.25, 3.0));
            }
            let _ = self.engine.SetPlaybackRate(speed.clamp(0.25, 3.0));
        }
    }

    /// Once per frame, before the windows are drawn: start the next round when this one is about to end.
    pub fn step(&self) {
        #[cfg(feature = "blend")]
        if let Some(m) = self.melt.as_ref().filter(|_| self.state.load(Ordering::Acquire) == 1) {
            m.step(&self.engine);
        }
    }

    /// Show the current picture on window `i`, laid out as `fit` says (« cover », « contain », « stretch »).
    pub fn draw(&self, i: usize, fit: &str) {
        let Some(t) = self.targets.get(i) else { return };
        if self.state.load(Ordering::Acquire) != 1 {
            return;
        }
        let (mut vw, mut vh) = (0u32, 0u32);
        unsafe {
            if self.engine.GetNativeVideoSize(Some(&mut vw), Some(&mut vh)).is_err() || vw == 0 || vh == 0 {
                return;
            }
            let (src, dst) = layout(fit, (vw as f32, vh as f32), t.size);
            let Ok(back) = t.swap.GetBuffer::<ID3D11Texture2D>(0) else { return };
            let src = MFVideoNormalizedRect { left: src[0], top: src[1], right: src[2], bottom: src[3] };
            let dst = RECT { left: dst[0], top: dst[1], right: dst[2], bottom: dst[3] };
            let black = MFARGB { rgbBlue: 0, rgbGreen: 0, rgbRed: 0, rgbAlpha: 255 };
            #[cfg(feature = "blend")]
            if let Some(m) = &self.melt {
                if m.draw(&self.engine, &back, t.size, &src, &dst, &black) {
                    let _ = t.swap.Present(0, DXGI_PRESENT(0));
                }
                return;
            }
            if self.engine.TransferVideoFrame(&back, Some(&src), &dst, Some(&black)).is_ok() {
                let _ = t.swap.Present(0, DXGI_PRESENT(0));
            }
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        unsafe {
            #[cfg(feature = "blend")]
            if let Some(m) = &self.melt {
                let _ = m.second.Shutdown();
            }
            let _ = self.engine.Shutdown();
        }
    }
}

/// Where the round stands: how much of the next one shows, 0..1. `length` and `at`: seconds.
#[cfg_attr(not(feature = "blend"), allow(dead_code))]
fn melting(length: f64, at: f64) -> f32 {
    let fade = (length * 0.15).min(1.2);
    ((at - (length - fade)) / fade).clamp(0.0, 1.0) as f32
}

/// The end of the film melting into its beginning: two players of the same file take turns, and for about a second the
/// next round is drawn over the last one, more and more.
#[cfg(feature = "blend")]
mod melt {
    use std::cell::{Cell, RefCell};

    use windows::Win32::Foundation::{E_FAIL, RECT};
    use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
    use windows::Win32::Graphics::Direct3D::{D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, ID3DBlob, ID3DInclude};
    use windows::Win32::Graphics::Direct3D11::{
        D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_BLEND_BLEND_FACTOR, D3D11_BLEND_DESC, D3D11_BLEND_INV_BLEND_FACTOR, D3D11_BLEND_ONE, D3D11_BLEND_OP_ADD, D3D11_BLEND_ZERO,
        D3D11_COLOR_WRITE_ENABLE_ALL, D3D11_RENDER_TARGET_BLEND_DESC, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT, D3D11_VIEWPORT, ID3D11BlendState, ID3D11ClassLinkage, ID3D11DepthStencilView, ID3D11Device,
        ID3D11DeviceContext, ID3D11InputLayout, ID3D11PixelShader, ID3D11RenderTargetView, ID3D11ShaderResourceView, ID3D11Texture2D, ID3D11VertexShader,
    };
    use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
    use windows::Win32::Media::MediaFoundation::{IMFMediaEngine, MFARGB, MFVideoNormalizedRect};
    use windows::core::{Error, PCSTR, Result, s};

    const SHADER: &[u8] = b"Texture2D t : register(t0);
float4 vs(uint i : SV_VertexID) : SV_Position { float2 p = float2((i << 1) & 2, i & 2); return float4(p * float2(2, -2) + float2(-1, 1), 0, 1); }
float4 ps(float4 at : SV_Position) : SV_Target { return float4(t.Load(int3(at.xy, 0)).rgb, 1); }";

    struct Copy {
        size: (u32, u32),
        texture: ID3D11Texture2D,
        view: ID3D11ShaderResourceView,
    }

    pub struct Melt {
        pub second: IMFMediaEngine,
        /// The second player has this round.
        swapped: Cell<bool>,
        /// The next round has begun.
        begun: Cell<bool>,
        amount: Cell<f32>,
        device: ID3D11Device,
        context: ID3D11DeviceContext,
        vs: ID3D11VertexShader,
        ps: ID3D11PixelShader,
        mix: ID3D11BlendState,
        copy: RefCell<Option<Copy>>,
    }

    fn compile(entry: PCSTR, target: PCSTR) -> Result<ID3DBlob> {
        let mut code: Option<ID3DBlob> = None;
        unsafe { D3DCompile(SHADER.as_ptr().cast(), SHADER.len(), PCSTR::null(), None, None::<&ID3DInclude>, entry, target, 0, 0, &mut code, None) }?;
        code.ok_or_else(|| Error::from(E_FAIL))
    }

    fn bytes(blob: &ID3DBlob) -> &[u8] {
        unsafe { std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize()) }
    }

    impl Melt {
        pub fn new(device: &ID3D11Device, second: IMFMediaEngine) -> Result<Melt> {
            let (v, p) = (compile(s!("vs"), s!("vs_4_0"))?, compile(s!("ps"), s!("ps_4_0"))?);
            let (mut vs, mut ps, mut mix) = (None, None, None);
            let mut desc = D3D11_BLEND_DESC::default();
            desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: D3D11_BLEND_BLEND_FACTOR,
                DestBlend: D3D11_BLEND_INV_BLEND_FACTOR,
                BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_ONE,
                DestBlendAlpha: D3D11_BLEND_ZERO,
                BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
            };
            let context = unsafe {
                device.CreateVertexShader(bytes(&v), None::<&ID3D11ClassLinkage>, Some(&mut vs))?;
                device.CreatePixelShader(bytes(&p), None::<&ID3D11ClassLinkage>, Some(&mut ps))?;
                device.CreateBlendState(&desc, Some(&mut mix))?;
                device.GetImmediateContext()?
            };
            let none = || Error::from(E_FAIL);
            Ok(Melt {
                second,
                swapped: Cell::new(false),
                begun: Cell::new(false),
                amount: Cell::new(0.0),
                device: device.clone(),
                context,
                vs: vs.ok_or_else(none)?,
                ps: ps.ok_or_else(none)?,
                mix: mix.ok_or_else(none)?,
                copy: RefCell::new(None),
            })
        }

        /// The player of this round, and the one that waits.
        fn pair<'a>(&'a self, first: &'a IMFMediaEngine) -> (&'a IMFMediaEngine, &'a IMFMediaEngine) {
            if self.swapped.get() { (&self.second, first) } else { (first, &self.second) }
        }

        pub fn set_playing(&self, first: &IMFMediaEngine, on: bool) {
            let (now, next) = self.pair(first);
            unsafe {
                let _ = if on { now.Play() } else { now.Pause() };
                if self.begun.get() {
                    let _ = if on { next.Play() } else { next.Pause() };
                }
            }
        }

        pub fn step(&self, first: &IMFMediaEngine) {
            let (now, next) = self.pair(first);
            unsafe {
                let length = now.GetDuration();
                // Too short to melt, or of no known length: it starts over by itself.
                let melts = length.is_finite() && length >= 2.0;
                let _ = now.SetLoop(!melts);
                if !melts {
                    return;
                }
                let k = super::melting(length, now.GetCurrentTime());
                if k > 0.0 && !self.begun.get() {
                    let _ = next.SetLoop(false);
                    let _ = next.SetCurrentTime(0.0);
                    let _ = next.Play();
                    self.begun.set(true);
                }
                self.amount.set(k);
                if k >= 1.0 {
                    let _ = now.Pause();
                    self.swapped.set(!self.swapped.get());
                    self.begun.set(false);
                    self.amount.set(0.0);
                }
            }
        }

        /// This round, and the next one over it. False when there is no new picture.
        pub fn draw(&self, first: &IMFMediaEngine, back: &ID3D11Texture2D, size: (u32, u32), src: &MFVideoNormalizedRect, dst: &RECT, black: &MFARGB) -> bool {
            let (now, next) = self.pair(first);
            if unsafe { now.TransferVideoFrame(back, Some(src), dst, Some(black)) }.is_err() {
                return false;
            }
            if self.begun.get() {
                let _ = self.over(next, back, size, src, dst, black);
            }
            true
        }

        fn over(&self, next: &IMFMediaEngine, back: &ID3D11Texture2D, size: (u32, u32), src: &MFVideoNormalizedRect, dst: &RECT, black: &MFARGB) -> Result<()> {
            let mut held = self.copy.borrow_mut();
            if held.as_ref().is_none_or(|c| c.size != size) {
                let desc = D3D11_TEXTURE2D_DESC {
                    Width: size.0,
                    Height: size.1,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
                    ..Default::default()
                };
                let (mut texture, mut view) = (None, None);
                unsafe { self.device.CreateTexture2D(&desc, None, Some(&mut texture)) }?;
                let texture: ID3D11Texture2D = texture.ok_or_else(|| Error::from(E_FAIL))?;
                unsafe { self.device.CreateShaderResourceView(&texture, None, Some(&mut view)) }?;
                *held = Some(Copy { size, texture, view: view.ok_or_else(|| Error::from(E_FAIL))? });
            }
            let Some(copy) = held.as_ref() else { return Ok(()) };
            unsafe {
                next.TransferVideoFrame(&copy.texture, Some(src), dst, Some(black))?;
                let mut target: Option<ID3D11RenderTargetView> = None;
                self.device.CreateRenderTargetView(back, None, Some(&mut target))?;
                let c = &self.context;
                c.OMSetRenderTargets(Some(&[target]), None::<&ID3D11DepthStencilView>);
                c.OMSetBlendState(&self.mix, Some(&[self.amount.get(); 4]), u32::MAX);
                c.RSSetViewports(Some(&[D3D11_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: size.0 as f32, Height: size.1 as f32, MinDepth: 0.0, MaxDepth: 1.0 }]));
                c.IASetInputLayout(None::<&ID3D11InputLayout>);
                c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                c.VSSetShader(&self.vs, None);
                c.PSSetShader(&self.ps, None);
                c.PSSetShaderResources(0, Some(&[Some(copy.view.clone())]));
                c.Draw(3, 0);
                // Let go of both, or the next transfer finds them in use.
                c.PSSetShaderResources(0, Some(&[None]));
                c.OMSetRenderTargets(None, None::<&ID3D11DepthStencilView>);
            }
            Ok(())
        }
    }
}

/// The part of the picture shown (0..1) and where it goes on the window (px).
fn layout(fit: &str, video: (f32, f32), window: (u32, u32)) -> ([f32; 4], [i32; 4]) {
    let (w, h) = (window.0 as f32, window.1 as f32);
    let (va, wa) = (video.0 / video.1.max(1.0), w / h.max(1.0));
    let whole = [0, 0, window.0 as i32, window.1 as i32];
    match fit {
        "stretch" => ([0.0, 0.0, 1.0, 1.0], whole),
        "contain" => {
            let (dw, dh) = if va > wa { (w, w / va) } else { (h * va, h) };
            let (x, y) = ((w - dw) / 2.0, (h - dh) / 2.0);
            ([0.0, 0.0, 1.0, 1.0], [x as i32, y as i32, (x + dw) as i32, (y + dh) as i32])
        }
        _ => {
            let (sw, sh) = if va > wa { (wa / va, 1.0) } else { (1.0, va / wa) };
            ([(1.0 - sw) / 2.0, (1.0 - sh) / 2.0, (1.0 + sw) / 2.0, (1.0 + sh) / 2.0], whole)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{layout, melting};

    #[test]
    fn the_next_round_comes_in_over_the_last_second() {
        assert_eq!((melting(10.0, 8.0), melting(10.0, 10.0)), (0.0, 1.0));
        assert!((melting(10.0, 9.4) - 0.5).abs() < 1e-5 && (melting(4.0, 3.7) - 0.5).abs() < 1e-5);
    }

    #[test]
    fn a_video_fills_or_fits_its_window() {
        assert_eq!(layout("stretch", (4.0, 3.0), (1920, 1080)), ([0.0, 0.0, 1.0, 1.0], [0, 0, 1920, 1080]));
        assert_eq!(layout("contain", (1440.0, 1080.0), (1920, 1080)).1, [240, 0, 1680, 1080]);
        let (src, dst) = layout("cover", (1440.0, 1080.0), (1920, 1080));
        assert_eq!(dst, [0, 0, 1920, 1080]);
        assert!(src[0] == 0.0 && (src[1] - 0.125).abs() < 1e-5 && (src[3] - 0.875).abs() < 1e-5);
    }
}
