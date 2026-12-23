//! Direct3D 11 path for Minazuki's built-in scene. The original fluid and
//! cell passes stay small. Only the final glyph pass touches the full desktop.
use anyhow::{ensure, Context, Result};
use minazuki::model::Options;
use std::{
    io::Read,
    ptr::null,
    time::{Duration, Instant},
};
use windows::{
    core::Interface,
    Win32::{
        Foundation::{HMODULE, HWND, RECT},
        Graphics::{
            Direct3D::*,
            Direct3D11::*,
            Dxgi::{Common::*, *},
        },
        UI::WindowsAndMessaging::GetClientRect,
    },
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, HWND as RawWindow},
    System::Threading::*,
    UI::WindowsAndMessaging::{MsgWaitForMultipleObjectsEx, MWMO_INPUTAVAILABLE, QS_ALLINPUT},
};

const RGBA: DXGI_FORMAT = DXGI_FORMAT_R8G8B8A8_UNORM;
const SAMPLE: DXGI_SAMPLE_DESC = DXGI_SAMPLE_DESC {
    Count: 1,
    Quality: 0,
};
const VERTEX: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/vertex.cso"));
const PIXELS: [&[u8]; 3] = [
    include_bytes!(concat!(env!("OUT_DIR"), "/fluid.cso")),
    include_bytes!(concat!(env!("OUT_DIR"), "/compose.cso")),
    include_bytes!(concat!(env!("OUT_DIR"), "/printASCII.cso")),
];

/// Matches the 16-byte rows in app/scene.hlsl.
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Frame {
    grid: [f32; 2],
    t: f32,
    aspect: f32,
    phase: f32,
    dt: f32,
    particles: f32,
    blood: f32,
    glow: f32,
    fog: f32,
    light: f32,
    motion: f32,
    density: f32,
    state: i32,
    neutral: i32,
    padding: f32,
}
const _: () = assert!(size_of::<Frame>() == 64);

#[derive(Default, Clone, Copy, PartialEq, Eq)]
struct Settings {
    speed: i32,
    transition: i32,
    motion: i32,
    fps: i32,
    density: i32,
    size: i32,
    particles: i32,
    blood: i32,
    fog: i32,
    glow: i32,
    light: i32,
    neutral: bool,
    red: bool,
    paused: bool,
}
impl Settings {
    fn new(o: &Options, red: bool, paused: bool) -> Self {
        let s = &o.sliders;
        Self {
            speed: s["speed"],
            transition: s["transition"],
            motion: s["motion"],
            fps: s["fps"],
            density: s["density"],
            size: s["size"],
            particles: s["particles"],
            blood: s["blood"],
            fog: s["fog"],
            glow: s["glow"],
            light: s["light"],
            neutral: o.neutral,
            red,
            paused,
        }
    }
    fn grid(self, [w, h]: [u32; 2]) -> [u32; 2] {
        let size =
            self.size as f32 * (h as f32 / 1440.).max(1.) / (self.density as f32 / 100.).sqrt();
        [
            ((w as f32 / (size * 0.69).round().max(3.)).round() as u32).max(1),
            ((h as f32 / size.round()).round() as u32).max(1),
        ]
    }
}
impl Frame {
    // Mirror the browser preview's timing, including a reversal mid-transition.
    fn configure(&mut self, s: Settings, previous: Option<Settings>) {
        self.particles = s.particles as f32 / 100.;
        self.blood = s.blood as f32 / 100.;
        self.glow = s.glow as f32 / 100.;
        self.fog = s.fog as f32 / 100.;
        self.light = s.light as f32 / 100.;
        self.motion = s.motion as f32 / 100.;
        self.density = s.density as f32 / 100.;
        self.neutral = s.neutral as i32;
        if previous.is_some_and(|p| s.red == p.red) {
            return;
        }
        let end = if s.red { 2 } else { 0 };
        if previous.is_none_or(|p| p.paused) || s.paused {
            self.state = end;
            self.phase = 0.;
            return;
        }
        let reverse = match self.state {
            1 => Some((self.phase - 0.35) / 1.52),
            3 => Some((self.phase - 0.05) / 2.2),
            _ => None,
        };
        self.state = if s.red { 1 } else { 3 };
        self.phase = 0.;
        if let Some(u) = reverse {
            let v = 1. - u.clamp(0., 1.);
            if u <= 0. {
                self.state = end
            } else {
                self.phase = if s.red {
                    0.35 + v * 1.52
                } else {
                    0.05 + v * 2.2
                }
            }
        }
    }
    fn advance(&mut self, s: Settings, elapsed: f32) {
        if self.state % 2 != 0 {
            self.phase += elapsed * s.transition as f32 / 100.;
            if self.phase >= if self.state == 1 { 3.5 } else { 2.5 } {
                self.state = if self.state == 1 { 2 } else { 0 };
                self.phase = 0.;
            }
        }
        let dt = elapsed * s.speed as f32 / 100.
            * if self.state == 1 && self.phase < 0.35 {
                0.14
            } else {
                1.
            };
        self.t += dt;
        self.dt = dt.min(0.08);
    }
}
struct Target {
    size: [u32; 2],
    view: ID3D11RenderTargetView,
    sample: Option<ID3D11ShaderResourceView>,
}
impl Target {
    unsafe fn from_texture(
        dev: &ID3D11Device,
        tex: &ID3D11Texture2D,
        sample: bool,
    ) -> Result<Self> {
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        tex.GetDesc(&mut desc);
        let mut view = None;
        dev.CreateRenderTargetView(tex, None, Some(&mut view))?;
        let mut input = None;
        if sample {
            dev.CreateShaderResourceView(tex, None, Some(&mut input))?
        }
        Ok(Self {
            size: [desc.Width, desc.Height],
            view: view.context("Missing target")?,
            sample: input,
        })
    }
    unsafe fn new(dev: &ID3D11Device, [w, h]: [u32; 2]) -> Result<Self> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 1,
            ArraySize: 1,
            Format: RGBA,
            SampleDesc: SAMPLE,
            BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
            ..Default::default()
        };
        let mut tex = None;
        dev.CreateTexture2D(&desc, None, Some(&mut tex))?;
        Self::from_texture(dev, &tex.context("Missing texture")?, true)
    }
}
unsafe fn image(
    dev: &ID3D11Device,
    ctx: &ID3D11DeviceContext,
    [w, h]: [u32; 2],
    data: &[u8],
    actor: bool,
) -> Result<ID3D11ShaderResourceView> {
    let pitch = if actor { w * 2 } else { w };
    ensure!(data.len() == (pitch * h) as usize, "Invalid texture data");
    let mut desc = D3D11_TEXTURE2D_DESC {
        Width: w,
        Height: h,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_R8_UNORM,
        SampleDesc: SAMPLE,
        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as _,
        ..Default::default()
    };
    if actor {
        desc.Format = DXGI_FORMAT_R8G8_UNORM;
        desc.MipLevels = 0;
        desc.BindFlags |= D3D11_BIND_RENDER_TARGET.0 as u32;
        desc.MiscFlags = D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32;
    }
    let mut tex = None;
    dev.CreateTexture2D(&desc, None, Some(&mut tex))?;
    let tex = tex.context("Missing scene texture")?;
    ctx.UpdateSubresource(&tex, 0, None, data.as_ptr().cast(), pitch, 0);
    let mut view = None;
    dev.CreateShaderResourceView(&tex, None, Some(&mut view))?;
    let view = view.context("Missing texture view")?;
    if actor {
        ctx.GenerateMips(&view)
    }
    Ok(view)
}
unsafe fn static_resources(dev: &ID3D11Device, ctx: &ID3D11DeviceContext) -> Result<()> {
    let mut seed = 1719u32;
    let noise: Vec<u8> = (0..65536)
        .map(|_| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 24) as u8
        })
        .collect();
    let mut actor = vec![0u8; 800 * 800 * 2];
    flate2::read::ZlibDecoder::new(&include_bytes!("../../app/figure.rg.z")[..])
        .read_exact(&mut actor)?;
    let atlas = include_bytes!(concat!(env!("OUT_DIR"), "/atlas.r8"));
    let resources = [
        Some(image(dev, ctx, [256, 256], &noise, false)?),
        Some(image(dev, ctx, [800, 800], &actor, true)?),
        None,
        Some(image(dev, ctx, [288, 10], atlas, false)?),
    ];
    ctx.PSSetShaderResources(0, Some(&resources));
    for (slot, address) in [D3D11_TEXTURE_ADDRESS_CLAMP, D3D11_TEXTURE_ADDRESS_WRAP]
        .into_iter()
        .enumerate()
    {
        let desc = D3D11_SAMPLER_DESC {
            Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
            AddressU: address,
            AddressV: address,
            AddressW: address,
            ComparisonFunc: D3D11_COMPARISON_NEVER,
            MaxAnisotropy: 1,
            MaxLOD: f32::MAX,
            ..Default::default()
        };
        let mut sampler = None;
        dev.CreateSamplerState(&desc, Some(&mut sampler))?;
        ctx.PSSetSamplers(slot as _, Some(&[sampler]));
    }
    let mut vs = None;
    dev.CreateVertexShader(VERTEX, None, Some(&mut vs))?;
    ctx.VSSetShader(vs.as_ref(), None);
    ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
    Ok(())
}
struct Gpu {
    dev: ID3D11Device,
    ctx: ID3D11DeviceContext,
    swap: IDXGISwapChain,
    screen: Target,
    water: [Target; 2],
    cells: Target,
    shaders: Vec<ID3D11PixelShader>,
    constants: ID3D11Buffer,
}
impl Gpu {
    unsafe fn new(
        hwnd: RawWindow,
        size: [u32; 2],
        s: Settings,
        driver: D3D_DRIVER_TYPE,
    ) -> Result<Self> {
        let desc = DXGI_SWAP_CHAIN_DESC {
            BufferDesc: DXGI_MODE_DESC {
                Width: size[0],
                Height: size[1],
                Format: RGBA,
                ..Default::default()
            },
            SampleDesc: SAMPLE,
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 1,
            OutputWindow: HWND(hwnd),
            Windowed: true.into(),
            SwapEffect: DXGI_SWAP_EFFECT_DISCARD,
            ..Default::default()
        };
        let (mut dev, mut ctx, mut swap) = (None, None, None);
        D3D11CreateDeviceAndSwapChain(
            None,
            driver,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_SINGLETHREADED,
            Some(&[
                D3D_FEATURE_LEVEL_11_0,
                D3D_FEATURE_LEVEL_10_1,
                D3D_FEATURE_LEVEL_10_0,
            ]),
            D3D11_SDK_VERSION,
            Some(&desc),
            Some(&mut swap),
            Some(&mut dev),
            None,
            Some(&mut ctx),
        )?;
        let dev = dev.context("No D3D device")?;
        let ctx = ctx.context("No D3D context")?;
        let swap = swap.context("Missing presentation surface")?;
        if let Ok(dx) = dev.cast::<IDXGIDevice1>() {
            let _ = dx.SetMaximumFrameLatency(1);
        }
        static_resources(&dev, &ctx)?;
        let tex: ID3D11Texture2D = swap.GetBuffer(0)?;
        let screen = Target::from_texture(&dev, &tex, false)?;
        let water = [
            Target::new(&dev, [320, 180])?,
            Target::new(&dev, [320, 180])?,
        ];
        for layer in &water {
            ctx.ClearRenderTargetView(&layer.view, &[0., 128. / 255., 128. / 255., 1.]);
        }
        let cells = Target::new(&dev, s.grid(size))?;
        let mut shaders = Vec::with_capacity(3);
        for bytes in PIXELS {
            let mut shader = None;
            dev.CreatePixelShader(bytes, None, Some(&mut shader))?;
            shaders.push(shader.context("Missing pixel shader")?);
        }
        let mut buf = None;
        dev.CreateBuffer(
            &D3D11_BUFFER_DESC {
                ByteWidth: size_of::<Frame>() as u32,
                BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                ..Default::default()
            },
            None,
            Some(&mut buf),
        )?;
        ctx.PSSetConstantBuffers(0, Some(std::slice::from_ref(&buf)));
        Ok(Self {
            dev,
            ctx,
            swap,
            screen,
            water,
            cells,
            shaders,
            constants: buf.context("Missing frame data")?,
        })
    }
    unsafe fn pass(&self, index: usize, target: &Target) {
        self.ctx
            .OMSetRenderTargets(Some(&[Some(target.view.clone())]), None);
        self.ctx.RSSetViewports(Some(&[D3D11_VIEWPORT {
            Width: target.size[0] as f32,
            Height: target.size[1] as f32,
            MaxDepth: 1.,
            ..Default::default()
        }]));
        self.ctx.PSSetShader(&self.shaders[index], None);
        self.ctx.Draw(3, 0);
        self.ctx.OMSetRenderTargets(None, None);
    }
    unsafe fn draw(&mut self, frame: &mut Frame) {
        frame.grid = self.cells.size.map(|n| n as f32);
        frame.aspect = self.screen.size[0] as f32 / self.screen.size[1] as f32;
        self.ctx.UpdateSubresource(
            &self.constants,
            0,
            None,
            (frame as *const Frame).cast(),
            0,
            0,
        );
        if frame.state != 0 {
            self.ctx
                .PSSetShaderResources(2, Some(std::slice::from_ref(&self.water[0].sample)));
            self.pass(0, &self.water[1]);
            self.water.swap(0, 1);
        }
        self.ctx
            .PSSetShaderResources(2, Some(std::slice::from_ref(&self.water[0].sample)));
        self.pass(1, &self.cells);
        self.ctx
            .PSSetShaderResources(4, Some(std::slice::from_ref(&self.cells.sample)));
        self.pass(2, &self.screen);
        self.ctx.PSSetShaderResources(4, Some(&[None]));
    }
}
impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe {
            self.ctx.ClearState();
            self.ctx.Flush();
        }
    }
}

fn size(hwnd: RawWindow) -> Result<[u32; 2]> {
    let mut r = RECT::default();
    unsafe { GetClientRect(HWND(hwnd), &mut r)? }
    Ok([r.right.max(1) as _, r.bottom.max(1) as _])
}
pub struct Native {
    hwnd: RawWindow,
    gpu: Gpu,
    settings: Settings,
    frame: Frame,
    last: Option<Instant>,
    next: Instant,
    invalid: bool,
}
impl Native {
    pub fn new(hwnd: RawWindow, o: &Options, red: bool, paused: bool) -> Result<Self> {
        Self::on_driver(hwnd, o, red, paused, D3D_DRIVER_TYPE_HARDWARE)
    }
    fn on_driver(
        hwnd: RawWindow,
        o: &Options,
        red: bool,
        paused: bool,
        driver: D3D_DRIVER_TYPE,
    ) -> Result<Self> {
        let settings = Settings::new(o, red, paused);
        let gpu = unsafe { Gpu::new(hwnd, size(hwnd)?, settings, driver)? };
        let mut frame = Frame::default();
        frame.configure(settings, None);
        let mut scene = Self {
            hwnd,
            gpu,
            settings,
            frame,
            last: None,
            next: Instant::now(),
            invalid: true,
        };
        scene.paint()?;
        Ok(scene)
    }
    pub fn resized(&self) -> bool {
        size(self.hwnd).ok() != Some(self.gpu.screen.size)
    }
    pub fn configure(&mut self, o: &Options, red: bool, paused: bool) -> Result<()> {
        let settings = Settings::new(o, red, paused);
        if settings == self.settings {
            return Ok(());
        }
        let grid = settings.grid(self.gpu.screen.size);
        if self.gpu.cells.size != grid {
            self.gpu.cells = unsafe { Target::new(&self.gpu.dev, grid)? }
        }
        self.frame.configure(settings, Some(self.settings));
        if settings.paused != self.settings.paused {
            self.last = None
        }
        self.settings = settings;
        self.invalid = true;
        Ok(())
    }
    pub fn deadline(&self) -> Option<Instant> {
        if self.invalid {
            Some(Instant::now())
        } else if self.settings.paused {
            None
        } else {
            Some(self.next)
        }
    }
    pub fn paint(&mut self) -> Result<()> {
        let now = Instant::now();
        let dt = self
            .last
            .map_or(0., |t| now.duration_since(t).as_secs_f32().min(0.25));
        self.frame.advance(self.settings, dt);
        unsafe {
            self.gpu.draw(&mut self.frame);
            self.gpu.swap.Present(0, DXGI_PRESENT(0)).ok()?;
        }
        self.last = Some(now);
        self.invalid = false;
        let interval = Duration::from_secs_f64(1. / self.settings.fps as f64);
        self.next = if self.next > now || now - self.next > interval {
            now + interval
        } else {
            self.next + interval
        };
        Ok(())
    }
}

/// A one-shot timer keeps the chosen FPS without a busy loop or system-wide
/// timer-resolution changes. Normal Windows messages wake this wait immediately.
pub struct Pacer(HANDLE);
impl Pacer {
    pub fn new() -> Self {
        unsafe {
            Self(CreateWaitableTimerExW(
                null(),
                null(),
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS,
            ))
        }
    }
    pub fn wait(&self, until: Instant) {
        unsafe {
            let delay = until.saturating_duration_since(Instant::now());
            if delay.is_zero() {
                return;
            }
            let due = -((delay.as_nanos() / 100).max(1) as i64);
            if !self.0.is_null() && SetWaitableTimer(self.0, &due, 0, None, null(), 0) != 0 {
                MsgWaitForMultipleObjectsEx(1, &self.0, 100, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            } else {
                MsgWaitForMultipleObjectsEx(
                    0,
                    null(),
                    delay.as_millis().max(1) as u32,
                    QS_ALLINPUT,
                    MWMO_INPUTAVAILABLE,
                );
            }
        }
    }
}
impl Drop for Pacer {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

#[cfg(test)]
mod tests;
