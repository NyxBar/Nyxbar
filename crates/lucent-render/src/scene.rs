//! Live wallpaper scenes, the part with no GPU in it: a scene's WGSL (« Piko Wallpaper format », spec 1, MIT) joined
//! with the code Nyxbar adds around it, its properties, and the numbers it reads every frame.

/// A property a scene declares in its manifest: its name, its type and its default (a colour as `#rrggbb`).
#[derive(Clone, Debug, PartialEq)]
pub struct Prop {
    pub name: String,
    pub value: PropValue,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PropValue {
    Number(f32),
    /// `bool` and `select`: a whole number.
    Whole(u32),
    Color([f32; 3]),
}

pub const MAX_PROPS: usize = 8;
pub const CLICKS: usize = 8;
pub const TRAIL: usize = 32;
pub const BANDS: usize = 64;

/// The `[properties.<name>]` tables of a manifest. Only what a shader can read: `slider`, `bool`, `select`, `color`.
/// A line it does not understand is skipped, so a newer manifest still loads.
pub fn parse_props(manifest: &str) -> Vec<Prop> {
    #[derive(Default)]
    struct Raw {
        name: String,
        kind: String,
        default: String,
        options: Vec<String>,
    }
    fn finish(r: Option<Raw>, out: &mut Vec<Prop>) {
        let Some(r) = r else { return };
        let ok = r.name.starts_with(|c: char| c.is_ascii_lowercase()) && r.name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
        if !ok || out.len() >= MAX_PROPS {
            return;
        }
        let value = match r.kind.as_str() {
            "slider" => r.default.parse::<f32>().ok().filter(|v| v.is_finite()).map(PropValue::Number),
            "bool" => Some(PropValue::Whole(u32::from(r.default == "true"))),
            "select" => Some(PropValue::Whole(r.options.iter().position(|o| *o == r.default).unwrap_or(0) as u32)),
            "color" => parse_color(&r.default).map(PropValue::Color),
            _ => None,
        };
        if let Some(value) = value {
            out.push(Prop { name: r.name, value });
        }
    }
    let unquote = |v: &str| v.trim().trim_matches('"').to_string();
    let mut out = Vec::new();
    let mut now: Option<Raw> = None;
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            finish(now.take(), &mut out);
            now = line.strip_prefix("[properties.").and_then(|l| l.strip_suffix(']')).map(|name| Raw { name: name.trim().into(), ..Raw::default() });
        } else if let (Some(raw), Some((key, value))) = (now.as_mut(), line.split_once('=')) {
            match key.trim() {
                "type" => raw.kind = unquote(value),
                "default" => raw.default = unquote(value),
                "options" => raw.options = value.trim().trim_matches(['[', ']']).split(',').map(unquote).collect(),
                _ => {}
            }
        }
    }
    finish(now, &mut out);
    out
}

/// `#rrggbb` as 0..1 parts.
pub fn parse_color(hex: &str) -> Option<[f32; 3]> {
    let h = hex.strip_prefix('#').filter(|h| h.len() == 6 && h.is_ascii())?;
    let v = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok().map(|b| b as f32 / 255.0);
    Some([v(0)?, v(2)?, v(4)?])
}

/// What every scene may read (`piko` in the shader). Two fields at the end are Nyxbar' own: the colour controls and
/// the properties' values.
const PRELUDE: &str = "\
struct Piko {
    resolution: vec2f,
    mouse: vec2f,
    time: f32,
    delta: f32,
    frame: u32,
    mouse_down: u32,
    clicks: array<vec4f, 8>,
    trail: array<vec4f, 32>,
    audio: vec4f,
    spectrum: array<vec4f, 16>,
    cx_tune: vec4f,
    cx_props: array<vec4f, 8>,
}
@group(0) @binding(0) var<uniform> piko: Piko;

fn piko_band(index: i32) -> f32 {
    let i = clamp(index, 0, 63);
    let four = piko.spectrum[i / 4];
    let k = i % 4;
    if k == 0 { return four.x; }
    if k == 1 { return four.y; }
    if k == 2 { return four.z; }
    return four.w;
}
";

/// Hue turned about the grey axis, then saturation and brightness.
pub const TUNE: &str = "\
fn cx_tuned(color: vec3f, tune: vec4f) -> vec3f {
    let grey = vec3f(0.57735027);
    let c = cos(tune.x);
    let turned = color * c + cross(grey, color) * sin(tune.x) + grey * dot(grey, color) * (1.0 - c);
    let luma = dot(turned, vec3f(0.2126, 0.7152, 0.0722));
    return clamp((vec3f(luma) + (turned - vec3f(luma)) * tune.y) * tune.z, vec3f(0.0), vec3f(1.0));
}
";

/// A triangle over the whole target.
pub const FULL_SCREEN: &str = "\
@vertex
fn cx_vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4f(x * 2.0 - 1.0, y * 2.0 - 1.0, 0.0, 1.0);
}
";

/// The scene's own file with everything around it. Its properties become a private `piko_props`, filled from the
/// uniform at the start of every pixel: no memory layout to get wrong.
pub fn compose(source: &str, props: &[Prop]) -> String {
    let mut out = String::with_capacity(source.len() + 3000);
    out.push_str(PRELUDE);
    if !props.is_empty() {
        out.push_str("struct piko_props_t {\n");
        for p in props {
            let ty = match p.value {
                PropValue::Number(_) => "f32",
                PropValue::Whole(_) => "u32",
                PropValue::Color(_) => "vec3f",
            };
            out.push_str(&format!("    {}: {ty},\n", p.name));
        }
        out.push_str("}\nvar<private> piko_props: piko_props_t;\n");
    }
    out.push_str(source);
    out.push('\n');
    out.push_str(TUNE);
    out.push_str(FULL_SCREEN);
    out.push_str("@fragment\nfn cx_fs(@builtin(position) at: vec4f) -> @location(0) vec4f {\n");
    for (i, p) in props.iter().enumerate() {
        let read = match p.value {
            PropValue::Number(_) => format!("piko.cx_props[{i}].x"),
            PropValue::Whole(_) => format!("u32(piko.cx_props[{i}].x)"),
            PropValue::Color(_) => format!("piko.cx_props[{i}].xyz"),
        };
        out.push_str(&format!("    piko_props.{} = {read};\n", p.name));
    }
    out.push_str("    return vec4f(cx_tuned(clamp(piko_main(at.xy).rgb, vec3f(0.0), vec3f(1.0)), piko.cx_tune), 1.0);\n}\n");
    out
}

/// One frame's numbers, laid out as the shader's `Piko`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Frame {
    pub resolution: [f32; 2],
    pub mouse: [f32; 2],
    pub time: f32,
    pub delta: f32,
    pub frame: u32,
    pub mouse_down: u32,
    pub clicks: [[f32; 4]; CLICKS],
    pub trail: [[f32; 4]; TRAIL],
    pub audio: [f32; 4],
    pub spectrum: [[f32; 4]; BANDS / 4],
    /// Hue (radians), saturation, brightness, unused.
    pub tune: [f32; 4],
    pub props: [[f32; 4]; MAX_PROPS],
}

/// « Never »: the time of a click or a trail point that did not happen.
pub const LONG_AGO: f32 = -100_000.0;

impl Default for Frame {
    fn default() -> Frame {
        Frame {
            resolution: [1.0, 1.0],
            mouse: [-1.0, -1.0],
            time: 0.0,
            delta: 0.0,
            frame: 0,
            mouse_down: 0,
            clicks: [[0.0, 0.0, LONG_AGO, 0.0]; CLICKS],
            trail: [[0.0, 0.0, LONG_AGO, 0.0]; TRAIL],
            audio: [0.0; 4],
            spectrum: [[0.0; 4]; BANDS / 4],
            tune: [0.0, 1.0, 1.0, 0.0],
            props: [[0.0; 4]; MAX_PROPS],
        }
    }
}

impl Frame {
    pub fn set_props(&mut self, props: &[Prop]) {
        for (slot, p) in self.props.iter_mut().zip(props) {
            *slot = match p.value {
                PropValue::Number(v) => [v, 0.0, 0.0, 0.0],
                PropValue::Whole(v) => [v as f32, 0.0, 0.0, 0.0],
                PropValue::Color([r, g, b]) => [r, g, b, 0.0],
            };
        }
    }

    pub fn set_tune(&mut self, hue_deg: f32, saturation: f32, brightness: f32) {
        self.tune = [hue_deg.to_radians(), saturation, brightness, 0.0];
    }

    /// The newest click first (screen px, the scene's clock).
    pub fn click(&mut self, at: (f32, f32)) {
        self.clicks.copy_within(0..CLICKS - 1, 1);
        self.clicks[0] = [at.0, at.1, self.time, 0.0];
    }

    /// A point of the cursor's path, newest first.
    pub fn step_trail(&mut self, at: (f32, f32)) {
        self.trail.copy_within(0..TRAIL - 1, 1);
        self.trail[0] = [at.0, at.1, self.time, 0.0];
    }

    /// The same frame seen by a screen whose top-left is at `origin`, drawn at `scale` of its size.
    pub fn for_screen(&self, origin: (f32, f32), size: (u32, u32), scale: (f32, f32)) -> Frame {
        let local = |p: [f32; 4]| if p[2] <= LONG_AGO { p } else { [(p[0] - origin.0) * scale.0, (p[1] - origin.1) * scale.1, p[2], p[3]] };
        let mut out = *self;
        out.resolution = [size.0 as f32, size.1 as f32];
        if self.mouse != [-1.0, -1.0] {
            out.mouse = [(self.mouse[0] - origin.0) * scale.0, (self.mouse[1] - origin.1) * scale.1];
        }
        out.clicks = self.clicks.map(local);
        out.trail = self.trail.map(local);
        out
    }
}

/// Where a picture of `image` px lands on a screen of `screen` px: (uv scale, uv offset) for the whole screen.
/// Outside 0..1 the screen shows black (« contain »).
pub fn fit(kind: &str, image: (f32, f32), screen: (f32, f32)) -> ([f32; 2], [f32; 2]) {
    let (ia, sa) = (image.0 / image.1.max(1.0), screen.0 / screen.1.max(1.0));
    let scale = match kind {
        "stretch" => [1.0, 1.0],
        "contain" => if ia > sa { [1.0, ia / sa] } else { [sa / ia, 1.0] },
        _ => if ia > sa { [sa / ia, 1.0] } else { [1.0, ia / sa] },
    };
    (scale, [(1.0 - scale[0]) / 2.0, (1.0 - scale[1]) / 2.0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn properties_come_from_the_manifest() {
        let p = parse_props("name = \"x\"\n[properties.speed]\ntype = \"slider\"\nlabel = \"Speed\"\nmin = 0.0\nmax = 3.0\ndefault = 1.5\n\n[properties.sun]\ntype = \"color\"\ndefault = \"#ff408c\"\n[properties.stars]\ntype = \"bool\"\ndefault = true\n[properties.quality]\ntype = \"select\"\noptions = [\"low\", \"high\"]\ndefault = \"high\"\n[properties.Bad-name]\ntype = \"slider\"\ndefault = 1\n[properties.note]\ntype = \"text\"\n[other]\ndefault = 9");
        assert_eq!(p.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["speed", "sun", "stars", "quality"]);
        assert_eq!(p[0].value, PropValue::Number(1.5));
        assert_eq!(p[1].value, PropValue::Color([1.0, 64.0 / 255.0, 140.0 / 255.0]));
        assert_eq!((p[2].value, p[3].value), (PropValue::Whole(1), PropValue::Whole(1)));
        assert!(parse_color("#12345é").is_none() && parse_color("red").is_none());
    }

    #[test]
    fn the_frame_matches_the_shader_struct() {
        // 2 x vec2f, 4 x 4 bytes, then vec4f arrays: 16 + 16 + 128 + 512 + 16 + 256 + 16 + 128.
        assert_eq!(std::mem::size_of::<Frame>(), 1088);
        assert_eq!(std::mem::offset_of!(Frame, clicks), 32);
        assert_eq!(std::mem::offset_of!(Frame, audio), 32 + 128 + 512);
        assert_eq!(std::mem::offset_of!(Frame, tune), 944);
    }

    #[test]
    fn a_screen_sees_the_cursor_in_its_own_pixels() {
        let mut f = Frame { time: 3.0, mouse: [2000.0, 100.0], ..Frame::default() };
        f.click((2100.0, 200.0));
        f.click((1920.0, 0.0));
        let s = f.for_screen((1920.0, 0.0), (960, 540), (0.5, 0.5));
        assert_eq!(s.mouse, [40.0, 50.0]);
        assert_eq!(s.clicks[0][..3], [0.0, 0.0, 3.0]);
        assert_eq!(s.clicks[1][..3], [90.0, 100.0, 3.0]);
        assert_eq!(s.clicks[2][2], LONG_AGO);
        assert_eq!(Frame::default().for_screen((1920.0, 0.0), (960, 540), (0.5, 0.5)).mouse, [-1.0, -1.0]);
    }

    #[test]
    fn pictures_fill_or_fit() {
        // 16:9 on a 16:10 screen: cut at the sides, or bars above and below.
        let (s, o) = fit("cover", (1600.0, 900.0), (1600.0, 1000.0));
        assert!((s[0] - 0.9).abs() < 1e-5 && s[1] == 1.0 && (o[0] - 0.05).abs() < 1e-5);
        let (s, o) = fit("contain", (1600.0, 900.0), (1600.0, 1000.0));
        assert!(s[0] == 1.0 && (s[1] - 1.1111).abs() < 1e-3 && o[1] < 0.0);
        assert_eq!(fit("stretch", (1.0, 9.0), (9.0, 1.0)), ([1.0, 1.0], [0.0, 0.0]));
    }
}
