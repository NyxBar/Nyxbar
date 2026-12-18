//! Live wallpapers on the GPU: one device for every screen's wallpaper window, apart from the docks' (these windows
//! are plain children of the desktop, so their swapchains are made for the HWND, with no transparency), a scene's
//! shader or a stack of pictures, and one uniform write + one draw per screen and frame.

use std::sync::Mutex;

use crate::scene::{FULL_SCREEN, Frame, TUNE};

/// The last GPU error: a scene whose shader does not compile is reported, never shown.
static LAST_ERROR: Mutex<Option<String>> = Mutex::new(None);

fn take_error() -> Option<String> {
    LAST_ERROR.lock().ok().and_then(|mut e| e.take())
}

const LAYERS: &str = "\
struct Layer {
    // uv = at / size * scale + offset
    size: vec2f,
    scale: vec2f,
    offset: vec2f,
    // 1: repeats sideways, 0: black outside the picture
    repeats: f32,
    // 0: nothing in front of it, else `EFFECTS`, in order from 1
    effect: f32,
    tune: vec4f,
    // x: seconds
    clock: vec4f,
}
@group(0) @binding(0) var<uniform> layer: Layer;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var smp: sampler;

@fragment
fn cx_fs(@builtin(position) at: vec4f) -> @location(0) vec4f {
    var uv = at.xy / layer.size * layer.scale + layer.offset;
    let outside = layer.repeats < 0.5 && (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0);
    if layer.repeats > 0.5 {
        uv.x = fract(uv.x);
    }
    let c = textureSampleLevel(picture, smp, uv, 0.0);
    if outside {
        return vec4f(0.0, 0.0, 0.0, 1.0);
    }
    let own = cx_tuned(c.rgb, layer.tune);
    if layer.effect > 0.5 {
        return vec4f(in_front(own, vec2f(at.x, layer.size.y - at.y) / layer.size.y, layer.clock.x, i32(layer.effect + 0.5)), 1.0);
    }
    return vec4f(own, c.a);
}

fn cell_hash(p: vec2f) -> f32 {
    let q = fract(p * vec2f(0.1031, 0.1030));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * (r.x * 7.13 + r.y));
}

// Flakes of five depths over the picture; p: screen heights, y up. They never stop, so there is no seam.
fn in_front(picture: vec3f, p: vec2f, t: f32, kind: i32) -> vec3f {
    var c = picture;
    let px = 1.0 / layer.size.y;
    for (var i = 0; i < 5; i++) {
        let near = f32(i) / 4.0;
        // How many per screen height, how fast they go (screen heights a second).
        var dense = mix(13.0, 4.5, near);
        var run = vec2f(-0.05, -0.085) * (0.6 + near);
        var rare = 0.62;
        if kind == 2 { run = vec2f(0.012, -0.07) * (0.6 + near); dense = mix(20.0, 6.0, near); rare = 0.45; }
        if kind == 3 { run = vec2f(-0.12, -1.3) * (0.7 + 0.5 * near); dense = mix(24.0, 9.0, near); rare = 0.5; }
        if kind == 4 { run = vec2f(0.015, 0.075) * (0.6 + near); dense = mix(15.0, 7.0, near); rare = 0.66; }
        if kind == 5 { run = vec2f(-0.04, -0.1) * (0.6 + near); dense = mix(9.0, 3.4, near); rare = 0.7; }
        var g = (p - run * t) * dense;
        if kind == 3 { g.y /= 4.0; }
        let cell = floor(g);
        let h = cell_hash(cell + 17.0 * f32(i));
        if h < rare { continue; }
        let k = fract(h * 91.7);
        let sway = 0.17 * vec2f(sin(t * (0.7 + k) + h * 40.0), cos(t * (0.5 + 0.7 * k) + h * 25.0));
        var q = fract(g) - 0.5 - sway * select(1.0, 0.0, kind == 3) - 0.14 * vec2f(k - 0.5, h - 0.8);
        let soft = px * dense * 1.2;
        if kind == 1 || kind == 5 {
            let a = t * (0.6 + 1.2 * k) * select(-1.0, 1.0, k > 0.5) + h * 60.0;
            q = vec2f(q.x * cos(a) - q.y * sin(a), q.x * sin(a) + q.y * cos(a));
            // It turns over as it falls.
            let flip = 0.35 + 0.65 * abs(cos(t * (0.9 + k) + h * 30.0));
            let long = 0.115 + 0.05 * k;
            let u = clamp(q.x / long * 0.5 + 0.5, 0.0, 1.0);
            let half = long * 0.5 * flip * sin(u * 3.14159) * mix(1.15, 0.7, u);
            let d = max(abs(q.x) - long, abs(q.y) - half);
            var tint = mix(vec3f(1.0, 0.7, 0.8), vec3f(1.0, 0.9, 0.94), k + 0.25 * step(0.0, q.y));
            if kind == 5 { tint = mix(vec3f(0.78, 0.3, 0.12), vec3f(0.96, 0.67, 0.2), k) * (1.0 - 0.25 * step(abs(q.y), 0.006)); }
            c = mix(c, tint, (1.0 - smoothstep(-soft, soft, d)) * mix(0.6, 0.95, near));
        } else if kind == 3 {
            let d = abs(q.x + 0.09 * q.y);
            c += vec3f(0.72, 0.82, 0.95) * (1.0 - smoothstep(0.0, 0.014 + soft, d)) * smoothstep(0.42, 0.1, abs(q.y)) * mix(0.16, 0.36, near);
        } else if kind == 4 {
            let d = length(q);
            c += vec3f(1.0, 0.52, 0.16) * (exp(-d * d * 900.0) + 0.22 * exp(-d * 17.0)) * (0.55 + 0.45 * sin(t * (2.0 + 4.0 * k) + h * 90.0));
        } else {
            let r = 0.05 + 0.05 * k;
            c = mix(c, vec3f(0.97, 0.985, 1.0), smoothstep(r + soft, r * 0.25, length(q)) * mix(0.5, 0.9, near));
        }
    }
    return clamp(c, vec3f(0.0), vec3f(1.0));
}
";

/// What can fall or rise in front of a picture; the shader counts them from 1.
pub const EFFECTS: [&str; 5] = ["petals", "snow", "rain", "sparks", "leaves"];

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct LayerU {
    size: [f32; 2],
    scale: [f32; 2],
    offset: [f32; 2],
    repeats: f32,
    effect: f32,
    tune: [f32; 4],
    clock: [f32; 4],
}

/// The whole text of the picture shader.
pub fn layers_shader() -> String {
    format!("{LAYERS}{TUNE}{FULL_SCREEN}")
}

/// The device the wallpapers are drawn on.
pub struct Wall {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    format: wgpu::TextureFormat,
    pictures: Option<PicturePipeline>,
    lost: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

/// One screen's wallpaper window.
pub struct Screen {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
}

impl Screen {
    /// The size it is drawn at, px.
    pub fn size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }
}

/// A scene's compiled shader.
pub struct Scene {
    pipeline: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    group: wgpu::BindGroup,
}

struct PicturePipeline {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    smooth: wgpu::Sampler,
    sharp: wgpu::Sampler,
}

/// One picture of a stack (a pixel-art layer, or the user's own file).
pub struct Picture {
    texture: wgpu::Texture,
    uniforms: wgpu::Buffer,
    group: wgpu::BindGroup,
    pub size: (u32, u32),
}

/// Where a picture is drawn this frame: the uv of the screen's top-left corner and how much of it the screen spans.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub scale: [f32; 2],
    pub offset: [f32; 2],
    pub repeats: bool,
}

fn raw_surface(instance: &wgpu::Instance, hwnd: isize) -> Result<wgpu::Surface<'static>, String> {
    let raw = std::num::NonZeroIsize::new(hwnd).ok_or("no window")?;
    let handle = wgpu::rwh::RawWindowHandle::Win32(wgpu::rwh::Win32WindowHandle::new(raw));
    // SAFETY: the caller destroys `hwnd` only after the `Screen` built on it.
    unsafe { instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle { raw_display_handle: Some(wgpu::rwh::RawDisplayHandle::Windows(wgpu::rwh::WindowsDisplayHandle::new())), raw_window_handle: handle }) }.map_err(|e| format!("wallpaper surface: {e}"))
}

impl Wall {
    /// A device able to draw on the window `hwnd`. `fast`: the dedicated GPU first (Settings › « GPU »).
    pub fn new(hwnd: isize, fast: bool) -> Result<Wall, String> {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = wgpu::Backends::DX12;
        // As for the docks: Windows' own compiler, never a stray dxcompiler.dll found on PATH.
        desc.backend_options.dx12.shader_compiler = wgpu::Dx12Compiler::Fxc;
        let instance = wgpu::Instance::new(desc);
        let surface = raw_surface(&instance, hwnd)?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: if fast { wgpu::PowerPreference::HighPerformance } else { wgpu::PowerPreference::LowPower },
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .map_err(|e| format!("wallpaper: no GPU: {e}"))?;
        if adapter.get_info().device_type == wgpu::DeviceType::Cpu {
            return Err("wallpaper: only Windows' software renderer is available, too slow for an animated desktop".into());
        }
        let limits = wgpu::Limits { max_non_sampler_bindings: 4096, ..wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()) };
        let mut found = None;
        for limits in [limits, adapter.limits()] {
            if let Ok(d) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { label: Some("nyxbar wallpaper"), required_limits: limits, memory_hints: wgpu::MemoryHints::MemoryUsage, ..Default::default() })) {
                found = Some(d);
                break;
            }
        }
        let (device, queue) = found.ok_or("wallpaper: the GPU refused a device")?;
        device.on_uncaptured_error(std::sync::Arc::new(|e: wgpu::Error| {
            if let Ok(mut last) = LAST_ERROR.lock() {
                *last = Some(e.to_string());
            }
        }));
        let lost = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let gone = lost.clone();
        device.set_device_lost_callback(move |reason, _| {
            if reason == wgpu::DeviceLostReason::Unknown {
                gone.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        });
        // Colours are written as they are (sRGB values), like the docks.
        let caps = surface.get_capabilities(&adapter);
        let format = [wgpu::TextureFormat::Bgra8Unorm, wgpu::TextureFormat::Rgba8Unorm].into_iter().find(|f| caps.formats.contains(f)).ok_or("wallpaper: no 8-bit surface")?;
        Ok(Wall { instance, adapter, device, queue, format, pictures: None, lost })
    }

    /// The GPU device is gone: everything has to be built again.
    pub fn lost(&self) -> bool {
        self.lost.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// The window `hwnd`, drawn at `width` x `height` px and stretched by Windows to the window's own size.
    pub fn screen(&self, hwnd: isize, width: u32, height: u32) -> Result<Screen, String> {
        let surface = raw_surface(&self.instance, hwnd)?;
        let caps = surface.get_capabilities(&self.adapter);
        if !caps.formats.contains(&self.format) {
            return Err("wallpaper: this screen is driven by another GPU".into());
        }
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: self.format,
            width: width.max(1),
            height: height.max(1),
            // Paced by the wallpaper thread.
            present_mode: wgpu::PresentMode::AutoNoVsync,
            desired_maximum_frame_latency: 1,
            alpha_mode: caps.alpha_modes.first().copied().unwrap_or(wgpu::CompositeAlphaMode::Auto),
            view_formats: vec![],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&self.device, &config);
        Ok(Screen { surface, config })
    }

    fn uniform_buffer(&self, size: usize) -> wgpu::Buffer {
        self.device.create_buffer(&wgpu::BufferDescriptor { label: Some("wallpaper"), size: size as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false })
    }

    fn pipeline(&self, shader: &wgpu::ShaderModule, layout: &wgpu::BindGroupLayout, blend: Option<wgpu::BlendState>) -> wgpu::RenderPipeline {
        let pl = self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("wallpaper"), bind_group_layouts: &[Some(layout)], ..Default::default() });
        self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("wallpaper"),
            layout: Some(&pl),
            vertex: wgpu::VertexState { module: shader, entry_point: Some("cx_vs"), buffers: &[], compilation_options: Default::default() },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("cx_fs"),
                targets: &[Some(wgpu::ColorTargetState { format: self.format, blend, write_mask: wgpu::ColorWrites::ALL })],
                compilation_options: Default::default(),
            }),
            multiview_mask: None,
            cache: None,
        })
    }

    /// Compile a scene (`scene::compose`). The compiler's own message when it does not.
    pub fn scene(&self, code: &str) -> Result<Scene, String> {
        let _ = take_error();
        let shader = self.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("wallpaper scene"), source: wgpu::ShaderSource::Wgsl(code.to_string().into()) });
        if let Some(e) = take_error() {
            return Err(e);
        }
        let layout = self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("wallpaper scene"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let pipeline = self.pipeline(&shader, &layout, None);
        if let Some(e) = take_error() {
            return Err(e);
        }
        let uniforms = self.uniform_buffer(std::mem::size_of::<Frame>());
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("wallpaper scene"), layout: &layout, entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() }] });
        Ok(Scene { pipeline, uniforms, group })
    }

    fn build_pictures(&self) -> PicturePipeline {
        let shader = self.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("wallpaper pictures"), source: wgpu::ShaderSource::Wgsl(layers_shader().into()) });
        let layout = self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("wallpaper pictures"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry { binding: 2, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            ],
        });
        let pipeline = self.pipeline(&shader, &layout, Some(wgpu::BlendState::ALPHA_BLENDING));
        let sampler = |filter| self.device.create_sampler(&wgpu::SamplerDescriptor { label: Some("wallpaper pictures"), mag_filter: filter, min_filter: filter, ..Default::default() });
        PicturePipeline { pipeline, layout, smooth: sampler(wgpu::FilterMode::Linear), sharp: sampler(wgpu::FilterMode::Nearest) }
    }

    /// Upload a picture (straight-alpha RGBA8). `sharp`: pixel art, its pixels stay square.
    pub fn picture(&mut self, width: u32, height: u32, rgba: &[u8], sharp: bool) -> Result<Picture, String> {
        let most = self.device.limits().max_texture_dimension_2d;
        if width == 0 || height == 0 || width > most || height > most || rgba.len() != (width * height * 4) as usize {
            return Err(format!("wallpaper: a {width}x{height} picture does not fit this GPU"));
        }
        if self.pictures.is_none() {
            self.pictures = Some(self.build_pictures());
        }
        let Some(p) = &self.pictures else { return Err("wallpaper: no picture pipeline".into()) };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("wallpaper picture"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let uniforms = self.uniform_buffer(std::mem::size_of::<LayerU>());
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("wallpaper picture"),
            layout: &p.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(if sharp { &p.sharp } else { &p.smooth }) },
            ],
        });
        let picture = Picture { texture, uniforms, group, size: (width, height) };
        self.update(&picture, rgba);
        Ok(picture)
    }

    /// New pixels of the same size (the next frame of a GIF).
    pub fn update(&self, picture: &Picture, rgba: &[u8]) {
        let (width, height) = picture.size;
        if rgba.len() != (width * height * 4) as usize {
            return;
        }
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &picture.texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            rgba,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 4), rows_per_image: Some(height) },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
    }

    fn present(&self, screen: &Screen, paint: impl FnOnce(&mut wgpu::RenderPass)) -> bool {
        let frame = match screen.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                screen.surface.configure(&self.device, &screen.config);
                return false;
            }
            _ => return false,
        };
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("wallpaper") });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("wallpaper"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            paint(&mut pass);
        }
        self.queue.submit([encoder.finish()]);
        self.queue.present(frame);
        true
    }

    /// Draw a scene's frame. False when the window took none (hidden, just resized).
    pub fn draw_scene(&self, screen: &Screen, scene: &Scene, frame: &Frame) -> bool {
        self.queue.write_buffer(&scene.uniforms, 0, bytemuck::bytes_of(frame));
        self.present(screen, |pass| {
            pass.set_pipeline(&scene.pipeline);
            pass.set_bind_group(0, &scene.group, &[]);
            pass.draw(0..3, 0..1);
        })
    }

    /// Draw a stack of pictures, the first one at the back.
    /// `effect`: what is in front (its place in `EFFECTS`, from 1; 0 = nothing) and the clock it follows, seconds.
    pub fn draw_pictures(&self, screen: &Screen, stack: &[(&Picture, Placement)], tune: [f32; 4], effect: (u32, f32)) -> bool {
        let Some(p) = &self.pictures else { return false };
        let (w, h) = screen.size();
        for (picture, at) in stack {
            let u = LayerU { size: [w as f32, h as f32], scale: at.scale, offset: at.offset, repeats: f32::from(u8::from(at.repeats)), effect: effect.0 as f32, tune, clock: [effect.1, 0.0, 0.0, 0.0] };
            self.queue.write_buffer(&picture.uniforms, 0, bytemuck::bytes_of(&u));
        }
        self.present(screen, |pass| {
            pass.set_pipeline(&p.pipeline);
            for (picture, _) in stack {
                pass.set_bind_group(0, &picture.group, &[]);
                pass.draw(0..3, 0..1);
            }
        })
    }
}

#[cfg(test)]
mod tests {
    fn check(name: &str, code: &str) {
        let module = naga::front::wgsl::parse_str(code).unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(code)));
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty()).validate(&module).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!(module.entry_points.len(), 2, "{name}");
    }

    #[test]
    fn the_picture_shader_compiles() {
        check("pictures", &super::layers_shader());
    }

    #[test]
    fn every_scene_compiles() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../lucent-app/assets/wallpapers/scenes");
        let mut n = 0;
        for path in std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "wgsl")) {
            let props = crate::scene::parse_props(&std::fs::read_to_string(path.with_extension("toml")).unwrap());
            check(&path.display().to_string(), &crate::scene::compose(&std::fs::read_to_string(&path).unwrap(), &props));
            n += 1;
        }
        assert_eq!(n, 40);
    }
}
