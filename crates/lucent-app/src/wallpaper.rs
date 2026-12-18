//! Live wallpapers: the scenes Nyxbar ships, the user's own files, and the thread that draws them under the desktop
//! icons (`lucent_core::win32::desktop_layer`). The thread owns its windows and its GPU device: the dock never waits
//! for a wallpaper, and turning it off frees everything.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::sync::Mutex;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use lucent_core::storage::settings::Settings;

// ---------------------------------------------------------------- the library

pub enum Kind {
    /// A WGSL scene and its manifest; `true`: it moves with the music.
    Shader(&'static str, &'static str, bool),
    /// Pixel-art layers, back to front: the PNG and how fast it passes (its own px per second).
    Layers(&'static [(&'static [u8], f32)]),
}

pub struct Scene {
    pub id: &'static str,
    /// Ukrainian, Russian, English.
    pub name: [&'static str; 3],
    pub kind: Kind,
    thumb: &'static [u8],
}

macro_rules! shader {
    ($id:literal, $uk:literal, $ru:literal, $en:literal) => {
        shader!($id, $uk, $ru, $en, false)
    };
    ($id:literal, $uk:literal, $ru:literal, $en:literal, $audio:literal) => {
        Scene {
            id: $id,
            name: [$uk, $ru, $en],
            kind: Kind::Shader(include_str!(concat!("../assets/wallpapers/scenes/", $id, ".wgsl")), include_str!(concat!("../assets/wallpapers/scenes/", $id, ".toml")), $audio),
            thumb: include_bytes!(concat!("../assets/wallpapers/thumbs/", $id, ".jpg")),
        }
    };
}

macro_rules! layers {
    ($id:literal, $uk:literal, $ru:literal, $en:literal, [$(($file:literal, $speed:literal)),+]) => {
        Scene {
            id: $id,
            name: [$uk, $ru, $en],
            kind: Kind::Layers(&[$((include_bytes!(concat!("../assets/wallpapers/packs/", $id, "/", $file, ".png")), $speed)),+]),
            thumb: include_bytes!(concat!("../assets/wallpapers/thumbs/", $id, ".jpg")),
        }
    };
}

/// Where they come from and their licences: `assets/wallpapers/README.md` and CREDITS.md.
pub static SCENES: [Scene; 46] = [
    // Drawn in the manner of anime.
    shader!("sakura", "Брама сакури", "Врата сакуры", "Sakura gate"),
    shader!("summer", "Літнє небо", "Летнее небо", "Summer sky"),
    shader!("nightline", "Нічний потяг", "Ночной поезд", "Night line"),
    shader!("starfall", "Зорепад", "Звездопад", "Starfall"),
    shader!("spell", "Магічне коло", "Магический круг", "Spell"),
    // History.
    shader!("kyiv", "Давній Київ", "Древний Киев", "Old Kyiv"),
    shader!("steppe", "Козацький степ", "Казацкая степь", "Cossack steppe"),
    shader!("egypt", "Стародавній Єгипет", "Древний Египет", "Ancient Egypt"),
    shader!("viking", "Корабель вікінгів", "Корабль викингов", "Viking ship"),
    shader!("castle", "Середньовічний замок", "Средневековый замок", "Medieval castle"),
    shader!("temple", "Грецький храм", "Греческий храм", "Greek temple"),
    // The rest.
    shader!("aurora", "Полярне сяйво", "Полярное сияние", "Aurora"),
    shader!("bubbles", "Скляні бульбашки", "Стеклянные пузыри", "Glass bubbles"),
    shader!("ribbons", "Стрічки світла", "Ленты света", "Ribbons"),
    shader!("galaxy", "Галактика", "Галактика", "Galaxy"),
    shader!("nebula", "Туманність", "Туманность", "Nebula"),
    shader!("warp", "Політ крізь зорі", "Полёт сквозь звёзды", "Warp"),
    shader!("comet", "Комета за курсором", "Комета за курсором", "Comet"),
    shader!("outrun", "Неонова траса", "Неоновая трасса", "Outrun"),
    shader!("cipher", "Цифровий дощ", "Цифровой дождь", "Cipher"),
    shader!("rain", "Дощ у місті", "Дождь в городе", "Rain"),
    shader!("snowfall", "Снігопад", "Снегопад", "Snowfall"),
    shader!("fireworks", "Феєрверк", "Фейерверк", "Fireworks"),
    shader!("fireflies", "Світлячки", "Светлячки", "Fireflies"),
    shader!("lantern", "Ліхтар у лісі", "Фонарь в лесу", "Lantern"),
    shader!("ember", "Іскри вогнища", "Искры костра", "Ember"),
    shader!("lava", "Лава-лампа", "Лава-лампа", "Lava"),
    shader!("dusk", "Вечірні гори", "Вечерние горы", "Dusk"),
    shader!("tide", "Захід над морем", "Закат над морем", "Tide"),
    shader!("pond", "Ставок", "Пруд", "Pond"),
    shader!("ripple", "Брижі", "Рябь", "Ripple"),
    shader!("cumulus", "Хмари", "Облака", "Cumulus"),
    shader!("flow", "Рідкий градієнт", "Жидкий градиент", "Flow"),
    shader!("silk", "Шовк", "Шёлк", "Silk"),
    shader!("prism", "Кристали", "Кристаллы", "Prism"),
    shader!("contour", "Карта висот", "Карта высот", "Contour"),
    shader!("dots", "Живі точки", "Живые точки", "Dots"),
    shader!("needles", "Стрілки компаса", "Стрелки компаса", "Needles"),
    shader!("pulse", "Пульс музики", "Пульс музыки", "Pulse", true),
    shader!("spectrum", "Спектр музики", "Спектр музыки", "Spectrum", true),
    layers!("mountain-dusk", "Піксельні гори", "Пиксельные горы", "Pixel mountains", [("sky", 0.0), ("far-mountains", 1.0), ("mountains", 3.0), ("trees", 7.0), ("foreground-trees", 14.0)]),
    layers!("autumn-forest", "Осінній ліс", "Осенний лес", "Autumn forest", [("back-trees", 1.0), ("lights", 1.0), ("middle-trees", 4.0), ("front-trees", 10.0)]),
    layers!("tall-forest", "Високий ліс", "Высокий лес", "Tall forest", [("back", 1.0), ("far", 4.0), ("middle", 9.0)]),
    layers!("green-valley", "Зелена долина", "Зелёная долина", "Green valley", [("sky", 0.0), ("sun", 0.0), ("clouds", 3.0), ("mountains-far", 1.0), ("mountains-mid", 2.0), ("mountains-near", 4.0), ("rocks", 8.0), ("trees", 12.0)]),
    layers!("warped-city", "Кіберпанк-місто", "Киберпанк-город", "Warped city", [("sky", 0.0), ("far-buildings", 3.0), ("near-buildings", 8.0)]),
    layers!("bridge-city", "Місто мостів", "Город мостов", "Bridge city", [("sky", 0.0), ("far-buildings", 2.0), ("buildings", 5.0), ("bridges", 12.0)]),
];

pub fn scene(id: &str) -> Option<&'static Scene> {
    SCENES.iter().find(|s| s.id == id)
}

/// The picture behind a `wall:<id>` icon key.
pub fn thumb(key: &str) -> Option<&'static [u8]> {
    scene(key.strip_prefix("wall:")?).map(|s| s.thumb)
}

const IMAGES: [&str; 6] = ["png", "jpg", "jpeg", "webp", "gif", "bmp"];
const VIDEOS: [&str; 7] = ["mp4", "webm", "mkv", "mov", "m4v", "avi", "wmv"];

/// Files a wallpaper can be made of, for Windows' file dialog.
pub const PICK: &str = "*.mp4;*.webm;*.mkv;*.mov;*.m4v;*.avi;*.wmv;*.gif;*.png;*.jpg;*.jpeg;*.webp;*.bmp;*.wgsl";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    Image,
    Video,
    Shader,
}

pub fn file_kind(path: &Path) -> Option<FileKind> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    if IMAGES.contains(&ext.as_str()) {
        Some(FileKind::Image)
    } else if VIDEOS.contains(&ext.as_str()) {
        Some(FileKind::Video)
    } else {
        (ext == "wgsl").then_some(FileKind::Shader)
    }
}

/// The user's own wallpapers: every file put here shows up in Settings.
pub fn folder() -> PathBuf {
    lucent_core::storage::db::data_dir().join("wallpapers")
}

/// The files of `folder`, read again when they may have changed (Settings asks on every frame).
pub fn own_files() -> Vec<PathBuf> {
    static SEEN: Mutex<Option<(Instant, Vec<PathBuf>)>> = Mutex::new(None);
    let Ok(mut seen) = SEEN.lock() else { return Vec::new() };
    if let Some((at, files)) = &*seen {
        if at.elapsed() < Duration::from_secs(3) {
            return files.clone();
        }
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder()).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file() && file_kind(p).is_some()).collect();
    files.sort();
    files.truncate(60);
    *seen = Some((Instant::now(), files.clone()));
    files
}

/// A wallpaper of motionbgs.com offered in Settings: its page name there, the number of its download, its name here.
/// Only names and numbers: the file comes from the site, to this PC, when the user clicks it.
pub struct Web {
    pub page: &'static str,
    pub id: u32,
    pub name: [&'static str; 3],
}

/// None of them shows a character of a film, an anime or a game.
pub static WEB: [Web; 12] = [
    Web { page: "full-moon-samurai", id: 4121, name: ["Самурай і повня", "Самурай и луна", "Full moon samurai"] },
    Web { page: "samurai-near-the-tree", id: 781, name: ["Самурай під деревом", "Самурай у дерева", "Samurai by the tree"] },
    Web { page: "japanese-village", id: 7177, name: ["Японське село", "Японская деревня", "Japanese village"] },
    Web { page: "japanese-garden-rain", id: 8216, name: ["Храм біля ставка", "Храм у пруда", "Temple by the pond"] },
    Web { page: "snowlit-torii-gate", id: 9011, name: ["Торії в снігу", "Тории в снегу", "Snowlit torii"] },
    Web { page: "sakura-with-full-moon", id: 5842, name: ["Сакура й місяць", "Сакура и луна", "Sakura and moon"] },
    Web { page: "large-sakura-tree", id: 9831, name: ["Велика сакура", "Большая сакура", "Large sakura"] },
    Web { page: "lofi-cafe-in-evening", id: 3695, name: ["Вечірнє кафе", "Вечернее кафе", "Evening cafe"] },
    Web { page: "autumn-train-at-golden-sunset", id: 10431, name: ["Осінній потяг", "Осенний поезд", "Autumn train"] },
    Web { page: "koi-pond-afternoon", id: 10355, name: ["Ставок із коропами", "Пруд с карпами", "Koi pond"] },
    Web { page: "mount-fujiyama", id: 8686, name: ["Фудзіяма", "Фудзияма", "Mount Fuji"] },
    Web { page: "cabin-covered-in-snow", id: 3981, name: ["Хатина в снігу", "Домик в снегу", "Cabin in the snow"] },
];

/// Where a wallpaper of the site is kept once downloaded.
pub fn web_file(page: &str) -> PathBuf {
    folder().join(format!("{page}.mp4"))
}

/// A download under way (percent), or why the last one failed.
#[derive(Clone, Debug, PartialEq)]
pub enum WebState {
    Loading(u8),
    Failed(String),
}

static WEB_STATE: Mutex<Option<(String, WebState)>> = Mutex::new(None);

pub fn web_state() -> Option<(String, WebState)> {
    WEB_STATE.lock().ok().and_then(|s| s.clone())
}

/// Downloads a wallpaper of the site, one at a time, and puts it on the desktop. `wallweb` tells Settings to repaint.
pub async fn web_download(host: lucent_core::host::HostRef, page: String, id: Option<u32>) {
    let tell = |s: Option<WebState>| {
        let pct = match &s { Some(WebState::Loading(p)) => i64::from(*p), Some(WebState::Failed(_)) => -1, None => 100 };
        if let Ok(mut slot) = WEB_STATE.lock() {
            *slot = s.map(|s| (page.clone(), s));
        }
        host.emit("wallweb", serde_json::json!({ "page": page, "percent": pct }));
    };
    if matches!(web_state(), Some((_, WebState::Loading(_)))) {
        return;
    }
    let to = web_file(&page);
    if !to.is_file() {
        tell(Some(WebState::Loading(0)));
        if let Err(e) = lucent_core::providers::motionbgs::download(&page, id, &to, |p| tell(Some(WebState::Loading(p)))).await {
            lucent_core::win32::exit_log(&format!("nyxbar: motionbgs: {page}: {e}"));
            return tell(Some(WebState::Failed(e)));
        }
    }
    tell(None);
    crate::widgets::act::edit_settings(&host, |s| {
        s.wallpaper_file = to.to_string_lossy().into_owned();
        s.wallpaper_scene = "file".into();
        s.wallpaper_on = true;
    });
}

/// Why the chosen wallpaper is not on the desktop (shown in Settings).
static PROBLEM: Mutex<Option<String>> = Mutex::new(None);

pub fn problem() -> Option<String> {
    PROBLEM.lock().ok().and_then(|p| p.clone())
}

fn set_problem(p: Option<String>) {
    if let Some(e) = &p {
        lucent_core::win32::exit_log(&format!("nyxbar: wallpaper: {e}"));
    }
    if let Ok(mut slot) = PROBLEM.lock() {
        *slot = p;
    }
}

// ---------------------------------------------------------------- what to draw

/// The settings the wallpaper thread reads.
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    on: bool,
    scene: String,
    file: String,
    fit: String,
    speed: f32,
    fps: u32,
    quality: f32,
    /// Hue in degrees, saturation, brightness.
    tune: [f32; 3],
    mouse: bool,
    volume: f64,
    pause: String,
    battery_pause: bool,
    all_screens: bool,
    rotate: u32,
    drift: bool,
    /// Its place in `EFFECTS`, from 1; 0 = none.
    effect: u32,
    blend: bool,
    fast_gpu: bool,
}

impl Config {
    pub fn of(s: &Settings) -> Config {
        Config {
            on: s.wallpaper_on,
            scene: s.wallpaper_scene.clone(),
            file: s.wallpaper_file.clone(),
            fit: s.wallpaper_fit.clone(),
            speed: s.wallpaper_speed as f32,
            fps: if s.eco_mode { s.wallpaper_fps.min(24) } else { s.wallpaper_fps },
            quality: s.wallpaper_quality as f32,
            tune: [s.wallpaper_hue as f32, s.wallpaper_saturation as f32, s.wallpaper_brightness as f32],
            mouse: s.wallpaper_mouse,
            volume: s.wallpaper_volume,
            pause: s.wallpaper_pause.clone(),
            battery_pause: s.wallpaper_battery_pause,
            all_screens: s.wallpaper_all_screens,
            rotate: s.wallpaper_rotate,
            drift: s.wallpaper_drift,
            effect: EFFECTS.iter().position(|e| *e == s.wallpaper_effect).map_or(0, |i| i as u32 + 1),
            blend: s.wallpaper_blend,
            fast_gpu: s.gpu_preference == "discrete",
        }
    }

    /// The content itself is another one: load it again.
    fn same_content(&self, o: &Config) -> bool {
        self.on == o.on && self.scene == o.scene && (self.scene != "file" || (self.file == o.file && self.blend == o.blend))
    }

    /// The windows or their size change.
    fn same_windows(&self, o: &Config) -> bool {
        self.quality == o.quality && self.all_screens == o.all_screens && self.fast_gpu == o.fast_gpu
    }
}

/// The next scene of the slide show: the list in order, without the ones that wait for music.
fn next_scene(now: &str) -> &'static str {
    let calm: Vec<&'static str> = SCENES.iter().filter(|s| !matches!(s.kind, Kind::Shader(_, _, true))).map(|s| s.id).collect();
    let i = calm.iter().position(|id| *id == now).map_or(0, |i| (i + 1) % calm.len());
    calm[i]
}

/// The app's end of the wallpaper: it starts the thread when a wallpaper is first wanted and ends it with the app.
#[derive(Default)]
pub struct Engine {
    live: Option<(Sender<Config>, JoinHandle<()>)>,
    sent: Option<Config>,
}

impl Engine {
    pub fn sync(&mut self, s: &Settings) {
        let config = Config::of(s);
        if self.sent.as_ref() == Some(&config) {
            return;
        }
        if !config.on {
            self.sent = Some(config);
            return self.stop();
        }
        if self.live.as_ref().is_none_or(|(_, t)| t.is_finished()) {
            let (tx, rx) = channel();
            match std::thread::Builder::new().name("nyxbar-wallpaper".into()).spawn(move || run(rx)) {
                Ok(t) => self.live = Some((tx, t)),
                Err(e) => return set_problem(Some(e.to_string())),
            }
        }
        if let Some((tx, _)) = &self.live {
            let _ = tx.send(config.clone());
        }
        self.sent = Some(config);
    }

    /// Windows' own wallpaper is back when this returns (or within a moment, if a driver hangs).
    pub fn stop(&mut self) {
        let Some((tx, thread)) = self.live.take() else { return };
        drop(tx);
        let until = Instant::now() + Duration::from_millis(1500);
        while !thread.is_finished() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        if thread.is_finished() {
            let _ = thread.join();
        }
        set_problem(None);
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.stop();
    }
}

/// How different two frames are, 0..255, from a few thousand of their pixels.
fn apart(a: &[u8], b: &[u8]) -> f32 {
    let step = (a.len().min(b.len()) / 4 / 4000).max(1) * 4;
    let mut sum = 0u64;
    let mut n = 0u64;
    for (x, y) in a.chunks_exact(4).step_by(step / 4).zip(b.chunks_exact(4).step_by(step / 4)) {
        sum += (0..3).map(|c| x[c].abs_diff(y[c]) as u64).sum::<u64>();
        n += 3;
    }
    sum as f32 / n.max(1) as f32
}

/// How many frames at the end of a film have to melt into its first ones so that it goes round without a jump.
/// 0: the last frame already leads to the first one, as in most live wallpapers.
fn seam(frames: &[&[u8]]) -> usize {
    let n = frames.len();
    if n < 8 {
        return 0;
    }
    let usual = frames.windows(2).map(|w| apart(w[0], w[1])).fold(0.0, f32::max);
    if apart(frames[n - 1], frames[0]) <= usual * 1.4 + 1.5 { 0 } else { (n / 4).clamp(2, 14) }
}

fn mix(a: &[u8], b: &[u8], k: f32) -> Vec<u8> {
    let k = (k.clamp(0.0, 1.0) * 256.0) as u32;
    a.iter().zip(b).map(|(x, y)| ((*x as u32 * (256 - k) + *y as u32 * k) >> 8) as u8).collect()
}

/// One round of a still picture's drift, seconds.
const DRIFT: f32 = 48.0;

/// The picture a little closer, going slowly round: back where it began after `DRIFT` seconds, at the same speed.
fn drifting(p: Placement, t: f32) -> Placement {
    let a = t / DRIFT * std::f32::consts::TAU;
    let zoom = 1.0 / (1.075 + 0.025 * a.cos());
    let scale = p.scale.map(|s| s * zoom);
    let room = [0, 1].map(|i| (p.scale[i] - scale[i]) / 2.0);
    Placement { scale, offset: [p.offset[0] + room[0] * (1.0 + 0.8 * a.sin()), p.offset[1] + room[1] * (1.0 + 0.6 * (2.0 * a).sin())], repeats: p.repeats }
}

/// Decoded frames of a picture file, at most as large as the largest screen.
type Frames = Vec<(image::RgbaImage, Duration)>;

/// Keep a long GIF from filling the memory: about 400 MB of frames, the rest of the film is cut.
const MOST_BYTES: usize = 400 << 20;

fn shrink(img: image::RgbaImage, most: (u32, u32)) -> image::RgbaImage {
    let (w, h) = img.dimensions();
    // Large enough to cover the screen, never enlarged here.
    let k = (most.0 as f32 / w as f32).max(most.1 as f32 / h as f32);
    if k >= 1.0 {
        return img;
    }
    image::imageops::resize(&img, ((w as f32 * k).round() as u32).max(1), ((h as f32 * k).round() as u32).max(1), image::imageops::FilterType::Triangle)
}

fn decode(path: &Path, most: (u32, u32)) -> Result<Frames, String> {
    use image::AnimationDecoder;
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if bytes.starts_with(b"GIF8") {
        let decoder = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(&bytes)).map_err(|e| e.to_string())?;
        let mut out: Frames = Vec::new();
        let mut held = 0;
        for f in decoder.into_frames() {
            let Ok(f) = f else { break };
            let (n, d) = f.delay().numer_denom_ms();
            let ms = if d == 0 { 100 } else { n / d };
            let img = shrink(f.into_buffer(), most);
            held += img.as_raw().len();
            out.push((img, Duration::from_millis(if ms <= 10 { 100 } else { ms as u64 })));
            if held > MOST_BYTES {
                break;
            }
        }
        if out.is_empty() {
            return Err("an empty GIF".into());
        }
        let size = out[0].0.dimensions();
        let held: Vec<&[u8]> = out.iter().map(|f| f.0.as_raw().as_slice()).collect();
        let melt = seam(&held);
        if melt > 0 {
            let n = out.len();
            for i in 0..melt {
                let k = (i + 1) as f32 / (melt + 1) as f32;
                let mixed = mix(out[n - melt + i].0.as_raw(), out[i].0.as_raw(), k);
                if let Some(img) = image::RgbaImage::from_raw(size.0, size.1, mixed) {
                    out[n - melt + i].0 = img;
                }
            }
            // Its first frames are inside its last ones now.
            out.drain(..melt);
        }
        return Ok(out);
    }
    let img = image::load_from_memory(&bytes).map_err(|e| e.to_string())?.to_rgba8();
    Ok(vec![(shrink(img, most), Duration::MAX)])
}

// ---------------------------------------------------------------- the thread

use lucent_core::win32::desktop_layer::{self, Layer};
#[cfg(feature = "video")]
use lucent_core::win32::video_wall::Player;
use lucent_core::win32::{brightness, dock, loopback};
use lucent_render::scene::{self as wgsl, Frame, Prop};
use lucent_render::wallpaper::{EFFECTS, Picture, Placement, Scene as Compiled, Screen, Wall};
use windows::Win32::Foundation::{HWND, RECT};

/// Explorer restarted, screens changed, a game covers one of them: looked at this often.
const LOOK_AROUND: Duration = Duration::from_millis(400);
/// A scene's clock starts over now and then: an `f32` of seconds grows too coarse for smooth motion.
const CLOCK_WRAP: f32 = 4.0 * 3600.0;

/// One screen's window. The surface goes before the window it was made for.
struct Window {
    screen: Option<Screen>,
    hwnd: HWND,
    rect: RECT,
    /// Covered by a game or a window (or everything is paused): not drawn.
    covered: bool,
}

impl Drop for Window {
    fn drop(&mut self) {
        self.screen = None;
        desktop_layer::close(self.hwnd);
    }
}

enum Content {
    Shader { scene: Compiled, audio: bool },
    Layers(Vec<(Picture, f32)>),
    File { picture: Picture, frames: Frames, shown: usize, next: Instant },
    #[cfg(feature = "video")]
    Video(Player),
}

struct Stage {
    config: Config,
    /// The scene of the slide show, when it moved on from the chosen one.
    turned: Option<&'static str>,
    turn_at: Option<Instant>,
    layer: Option<Layer>,
    /// The screens as they were when the windows were made.
    rects: Vec<RECT>,
    windows: Vec<Window>,
    wall: Option<Wall>,
    content: Option<Content>,
    frame: Frame,
    props: Vec<Prop>,
    pressed: bool,
    trail_at: Instant,
    /// Nothing to draw until then (it failed, or Explorer is away).
    retry_at: Option<Instant>,
}

fn size(r: &RECT) -> (u32, u32) {
    ((r.right - r.left).max(1) as u32, (r.bottom - r.top).max(1) as u32)
}

impl Stage {
    fn scene_id(&self) -> &str {
        self.turned.unwrap_or(&self.config.scene)
    }

    fn wanted_screens(&self) -> Vec<RECT> {
        let mut rects = desktop_layer::screens();
        if !self.config.all_screens {
            rects.truncate(1);
        }
        rects
    }

    /// Take everything down, the windows last.
    fn clear(&mut self) {
        self.content = None;
        let had = !self.windows.is_empty();
        self.windows.clear();
        self.wall = None;
        if let Some(l) = self.layer.take().filter(|_| had) {
            l.repaint();
        }
    }

    /// Build the windows and load the content. On an error nothing is left on the desktop.
    fn build(&mut self) -> Result<(), String> {
        self.clear();
        let layer = desktop_layer::find().ok_or("the desktop is not ready")?;
        self.layer = Some(layer);
        self.rects = self.wanted_screens();
        for rect in self.rects.clone() {
            let hwnd = layer.window(rect).ok_or("Windows refused the wallpaper window")?;
            self.windows.push(Window { screen: None, hwnd, rect, covered: false });
        }
        if self.windows.is_empty() {
            return Err("no screen".into());
        }
        let file = (self.scene_id() == "file").then(|| PathBuf::from(&self.config.file));
        if let Some(path) = &file {
            if file_kind(path) == Some(FileKind::Video) {
                return self.open_video(path);
            }
        }
        let mut wall = Wall::new(self.windows[0].hwnd.0 as isize, self.config.fast_gpu)?;
        // Pixel art and photographs keep every pixel; a scene is drawn smaller and stretched.
        let whole = file.as_ref().is_some_and(|p| file_kind(p) == Some(FileKind::Image)) || scene(self.scene_id()).is_some_and(|s| matches!(s.kind, Kind::Layers(_)));
        let k = if whole { 1.0 } else { self.config.quality };
        let mut left_out = None;
        for w in &mut self.windows {
            let (sw, sh) = size(&w.rect);
            match wall.screen(w.hwnd.0 as isize, (sw as f32 * k) as u32, (sh as f32 * k) as u32) {
                Ok(s) => w.screen = Some(s),
                Err(e) => left_out = Some(e),
            }
        }
        // A screen on another GPU keeps Windows' wallpaper; with none at all there is nothing to show.
        self.windows.retain(|w| w.screen.is_some());
        if self.windows.is_empty() {
            return Err(left_out.unwrap_or_else(|| "no screen".into()));
        }
        let most = self.windows.iter().map(|w| size(&w.rect)).fold((1, 1), |a, b| (a.0.max(b.0), a.1.max(b.1)));
        self.frame = Frame::default();
        self.props.clear();
        self.content = Some(match &file {
            Some(path) => match file_kind(path) {
                Some(FileKind::Shader) => {
                    let code = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
                    let manifest = [path.with_extension("toml"), path.with_file_name("wallpaper.toml")].iter().find_map(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
                    self.props = wgsl::parse_props(&manifest);
                    Content::Shader { scene: wall.scene(&wgsl::compose(&code, &self.props))?, audio: manifest.contains("\"audio\"") }
                }
                Some(FileKind::Image) => {
                    let frames = decode(path, most)?;
                    let first = &frames[0].0;
                    let picture = wall.picture(first.width(), first.height(), first.as_raw(), false)?;
                    let next = Instant::now() + frames[0].1.min(Duration::from_secs(3600));
                    Content::File { picture, frames, shown: 0, next }
                }
                _ => return Err(format!("{}: not a wallpaper file", path.display())),
            },
            None => match &scene(self.scene_id()).ok_or("an unknown scene")?.kind {
                Kind::Shader(code, manifest, audio) => {
                    self.props = wgsl::parse_props(manifest);
                    Content::Shader { scene: wall.scene(&wgsl::compose(code, &self.props))?, audio: *audio }
                }
                Kind::Layers(list) => {
                    let mut stack = Vec::new();
                    for (png, speed) in list.iter() {
                        let img = image::load_from_memory(png).map_err(|e| e.to_string())?.to_rgba8();
                        stack.push((wall.picture(img.width(), img.height(), img.as_raw(), true)?, *speed));
                    }
                    Content::Layers(stack)
                }
            },
        });
        self.wall = Some(wall);
        Ok(())
    }

    #[cfg(feature = "video")]
    fn open_video(&mut self, path: &Path) -> Result<(), String> {
        if !path.is_file() {
            return Err(format!("{}: no such file", path.display()));
        }
        let windows: Vec<(isize, u32, u32)> = self.windows.iter().map(|w| (w.hwnd.0 as isize, size(&w.rect).0, size(&w.rect).1)).collect();
        let player = Player::open(path, &windows, self.config.blend)?;
        player.set_volume(self.config.volume);
        player.set_speed(self.config.speed as f64);
        self.content = Some(Content::Video(player));
        Ok(())
    }

    #[cfg(not(feature = "video"))]
    fn open_video(&mut self, _: &Path) -> Result<(), String> {
        Err("this build has no video support".into())
    }

    /// New settings: only what they touch is done again.
    fn take(&mut self, new: Config) {
        let old = std::mem::replace(&mut self.config, new);
        if !old.same_content(&self.config) {
            self.turned = None;
        }
        if old.rotate != self.config.rotate || !old.same_content(&self.config) {
            self.turn_at = (self.config.rotate > 0 && self.config.scene != "file").then(|| Instant::now() + Duration::from_secs(60 * self.config.rotate as u64));
        }
        if self.content.is_none() || !old.same_content(&self.config) || !old.same_windows(&self.config) {
            self.rebuild();
        }
        #[cfg(feature = "video")]
        if let Some(Content::Video(p)) = &self.content {
            p.set_volume(self.config.volume);
            p.set_speed(self.config.speed as f64);
        }
    }

    fn rebuild(&mut self) {
        match self.build() {
            Ok(()) => {
                self.retry_at = None;
                set_problem(None);
                self.look_around();
            }
            Err(e) => {
                self.clear();
                self.retry_at = Some(Instant::now() + Duration::from_secs(10));
                set_problem(Some(e));
            }
        }
    }

    /// Screens, Explorer, and what covers each screen now.
    fn look_around(&mut self) {
        if self.content.is_none() {
            if self.retry_at.is_some_and(|t| Instant::now() >= t) {
                self.rebuild();
            }
            return;
        }
        // The card also goes away (a driver update, waking from sleep).
        if self.wanted_screens() != self.rects || !self.layer.is_some_and(|l| l.alive()) || self.wall.as_ref().is_some_and(Wall::lost) {
            return self.rebuild();
        }
        #[cfg(feature = "video")]
        if matches!(&self.content, Some(Content::Video(p)) if p.failed()) {
            self.clear();
            self.retry_at = None;
            return set_problem(Some("Windows cannot play this video (a codec is missing, or the file is damaged)".into()));
        }
        let battery = self.config.battery_pause && brightness::on_battery();
        let front = dock::foreground_info(unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() });
        let d3d = dock::d3d_fullscreen();
        for w in &mut self.windows {
            w.covered = battery
                || match self.config.pause.as_str() {
                    "never" => false,
                    "maximized" => dock::should_hide_for(front.as_ref(), w.rect, d3d) || crate::watch::any_maximized_on(w.rect),
                    _ => dock::should_hide_for(front.as_ref(), w.rect, d3d),
                };
        }
        #[cfg(feature = "video")]
        if let Some(Content::Video(p)) = &self.content {
            p.set_playing(self.windows.iter().any(|w| !w.covered));
        }
    }

    fn drawing(&self) -> bool {
        self.content.is_some() && self.windows.iter().any(|w| !w.covered)
    }

    /// Nothing moves: one frame is enough until something changes.
    fn still(&self) -> bool {
        !self.config.drift && self.config.effect == 0 && matches!(&self.content, Some(Content::File { frames, .. }) if frames.len() < 2)
    }

    /// False when no window took the frame.
    fn draw(&mut self, dt: f32) -> bool {
        let mut taken = false;
        let config = &self.config;
        let f = &mut self.frame;
        f.delta = dt;
        f.time = (f.time + dt * config.speed) % CLOCK_WRAP;
        f.frame = f.frame.wrapping_add(1);
        f.set_tune(config.tune[0], config.tune[1], config.tune[2]);
        f.set_props(&self.props);
        if config.mouse {
            if let Some((p, on_desktop)) = desktop_layer::cursor() {
                let at = (p.x as f32, p.y as f32);
                // An empty corner of the desktop stands for « no cursor » in the scenes' format.
                f.mouse = [at.0, at.1];
                let down = crate::watch::left_down();
                if down && !self.pressed && on_desktop {
                    f.click(at);
                }
                self.pressed = down;
                f.mouse_down = u32::from(down && on_desktop);
                if self.trail_at.elapsed() >= Duration::from_millis(33) {
                    self.trail_at = Instant::now();
                    f.step_trail(at);
                }
            }
        } else {
            f.mouse = [-1.0, -1.0];
            f.mouse_down = 0;
        }
        let tune = f.tune;
        match &mut self.content {
            Some(Content::Shader { scene, audio }) => {
                if *audio {
                    let l = loopback::levels();
                    f.audio = l.sums;
                    for (slot, four) in f.spectrum.iter_mut().zip(l.bands.chunks_exact(4)) {
                        slot.copy_from_slice(four);
                    }
                }
                let Some(wall) = &self.wall else { return false };
                for w in self.windows.iter().filter(|w| !w.covered) {
                    let Some(screen) = &w.screen else { continue };
                    let (to, from) = (screen.size(), size(&w.rect));
                    let own = f.for_screen((w.rect.left as f32, w.rect.top as f32), to, (to.0 as f32 / from.0 as f32, to.1 as f32 / from.1 as f32));
                    taken |= wall.draw_scene(screen, scene, &own);
                }
            }
            Some(Content::Layers(stack)) => {
                let Some(wall) = &self.wall else { return false };
                for w in self.windows.iter().filter(|w| !w.covered) {
                    let Some(screen) = &w.screen else { continue };
                    let at: Vec<(&Picture, Placement)> = stack.iter().map(|(p, speed)| (p, parallax(p.size, screen.size(), f.time * speed))).collect();
                    taken |= wall.draw_pictures(screen, &at, tune, (0, 0.0));
                }
            }
            Some(Content::File { picture, frames, shown, next }) => {
                let Some(wall) = &self.wall else { return false };
                let now = Instant::now();
                if frames.len() > 1 && now >= *next {
                    *shown = (*shown + 1) % frames.len();
                    wall.update(&*picture, frames[*shown].0.as_raw());
                    *next = now + frames[*shown].1.div_f32(config.speed.max(0.1));
                }
                for w in self.windows.iter().filter(|w| !w.covered) {
                    let Some(screen) = &w.screen else { continue };
                    let to = screen.size();
                    let (scale, offset) = wgsl::fit(&config.fit, (picture.size.0 as f32, picture.size.1 as f32), (to.0 as f32, to.1 as f32));
                    let mut at = Placement { scale, offset, repeats: false };
                    // A film has its own motion, and a picture shown whole has no room around it.
                    if config.drift && frames.len() < 2 && config.fit != "contain" {
                        at = drifting(at, f.time);
                    }
                    taken |= wall.draw_pictures(screen, &[(&*picture, at)], tune, (config.effect, f.time));
                }
            }
            #[cfg(feature = "video")]
            Some(Content::Video(p)) => {
                p.step();
                for (i, w) in self.windows.iter().enumerate() {
                    if !w.covered {
                        p.draw(i, &config.fit);
                        taken = true;
                    }
                }
            }
            None => {}
        }
        taken
    }
}

/// A layer as tall as the screen, repeated sideways and slid by `shift` of its own px.
fn parallax(layer: (u32, u32), screen: (u32, u32), shift: f32) -> Placement {
    let shown = layer.1 as f32 * screen.0 as f32 / screen.1.max(1) as f32;
    let w = layer.0.max(1) as f32;
    Placement { scale: [shown / w, 1.0], offset: [(shift / w).fract(), 0.0], repeats: true }
}

fn run(orders: Receiver<Config>) {
    use windows::Win32::Graphics::Dwm::DwmFlush;
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
    let Ok(first) = orders.recv() else { return };
    let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let mut stage = Stage {
        config: Config { on: false, ..first.clone() },
        turned: None,
        turn_at: None,
        layer: None,
        rects: Vec::new(),
        windows: Vec::new(),
        wall: None,
        content: None,
        frame: Frame::default(),
        props: Vec::new(),
        pressed: false,
        trail_at: Instant::now(),
        retry_at: None,
    };
    stage.take(first);
    let (mut looked, mut drawn, mut due) = (Instant::now(), Instant::now(), Instant::now());
    let mut fresh = true;
    loop {
        let moving = stage.drawing() && !(stage.still() && !fresh);
        // Drawing follows the screen's refresh; otherwise the thread sleeps until an order or the next look around.
        let order = if moving {
            match orders.try_recv() {
                Ok(c) => Some(c),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => break,
            }
        } else {
            match orders.recv_timeout(Duration::from_millis(150)) {
                Ok(c) => Some(c),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        };
        if let Some(mut c) = order {
            // A slider sends many: the last one counts.
            while let Ok(newer) = orders.try_recv() {
                c = newer;
            }
            stage.take(c);
            fresh = true;
        }
        desktop_layer::pump();
        let now = Instant::now();
        if now - looked >= LOOK_AROUND {
            looked = now;
            let was = stage.drawing();
            stage.look_around();
            fresh |= !was && stage.drawing();
        }
        if stage.turn_at.is_some_and(|t| now >= t) {
            stage.turned = Some(next_scene(stage.scene_id()));
            stage.turn_at = Some(now + Duration::from_secs(60 * stage.config.rotate.max(1) as u64));
            stage.rebuild();
            fresh = true;
        }
        if !stage.drawing() || (stage.still() && !fresh) {
            drawn = now;
            continue;
        }
        // A frame is due a little early rather than one refresh late.
        if now + Duration::from_millis(2) >= due || fresh {
            let dt = (now - drawn).as_secs_f32().min(0.25);
            drawn = now;
            let step = Duration::from_secs_f32(1.0 / stage.config.fps.max(1) as f32);
            due = (due + step).max(now);
            // Right after a build the surface may still refuse a frame: a still picture is tried again.
            fresh = !stage.draw(dt) && stage.still();
        }
        if unsafe { DwmFlush() }.is_err() {
            std::thread::sleep(Duration::from_millis(8));
        }
    }
    stage.clear();
    drop(stage);
    if com.is_ok() {
        unsafe { CoUninitialize() };
    }
}

/// A file's name in Settings.
pub fn label(path: &Path) -> String {
    path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_scene_has_a_name_a_picture_and_compiles() {
        let mut seen = std::collections::HashSet::new();
        for s in &SCENES {
            assert!(seen.insert(s.id) && s.name.iter().all(|n| !n.is_empty()), "{}", s.id);
            assert!(image::load_from_memory(s.thumb).is_ok(), "{}", s.id);
            match &s.kind {
                Kind::Shader(code, manifest, audio) => {
                    assert!(code.contains("fn piko_main("), "{}", s.id);
                    assert!(!wgsl::parse_props(manifest).is_empty(), "{}", s.id);
                    assert_eq!(*audio, manifest.contains("\"audio\""), "{}", s.id);
                    assert!(manifest.contains("MIT"), "{}", s.id);
                }
                Kind::Layers(l) => assert!(l.iter().all(|(png, _)| image::load_from_memory(png).is_ok()), "{}", s.id),
            }
        }
        assert!(scene(&Settings::default().wallpaper_scene).is_some());
    }

    #[test]
    fn the_slide_show_goes_round_without_the_music_scenes() {
        let mut id = "aurora";
        let mut n = 0;
        loop {
            id = next_scene(id);
            n += 1;
            assert!(id != "pulse" && id != "spectrum");
            if id == "aurora" {
                break;
            }
        }
        assert_eq!(n, SCENES.len() - 2);
        assert_eq!(next_scene("file"), SCENES[0].id);
    }

    #[test]
    fn only_content_and_window_changes_build_again() {
        let s = Settings { wallpaper_on: true, ..Settings::default() };
        let a = Config::of(&s);
        let b = Config::of(&Settings { wallpaper_hue: 40.0, wallpaper_speed: 2.0, wallpaper_file: "x.mp4".into(), ..s.clone() });
        assert!(a != b && a.same_content(&b) && a.same_windows(&b));
        assert!(!a.same_content(&Config::of(&Settings { wallpaper_scene: "warp".into(), ..s.clone() })));
        assert!(!a.same_windows(&Config::of(&Settings { wallpaper_quality: 1.0, ..s.clone() })));
        assert_eq!(Config::of(&Settings { eco_mode: true, wallpaper_fps: 60, ..s }).fps, 24);
    }

    #[test]
    fn wallpapers_of_the_site_are_named_once_and_by_their_page() {
        for (i, w) in WEB.iter().enumerate() {
            assert_eq!(lucent_core::providers::motionbgs::slug(&format!("https://motionbgs.com/{}", w.page)).as_deref(), Some(w.page));
            assert!(WEB[..i].iter().all(|o| o.page != w.page && o.id != w.id) && w.name.iter().all(|n| !n.is_empty()));
            assert_eq!(file_kind(&web_file(w.page)), Some(FileKind::Video));
        }
    }

    #[test]
    fn a_film_that_jumps_is_closed_and_a_loop_is_left_alone() {
        let frame = |v: u8| vec![v; 64 * 4];
        let round: Vec<Vec<u8>> = (0..16).map(|i| frame((100.0 + 80.0 * (i as f32 / 16.0 * std::f32::consts::TAU).sin()) as u8)).collect();
        assert_eq!(seam(&round.iter().map(Vec::as_slice).collect::<Vec<_>>()), 0);
        let jumps: Vec<Vec<u8>> = (0..40).map(|i| frame(i * 5)).collect();
        assert_eq!(seam(&jumps.iter().map(Vec::as_slice).collect::<Vec<_>>()), 10);
        assert_eq!(seam(&[&jumps[0], &jumps[39]]), 0);
        assert_eq!(mix(&[0, 200], &[100, 0], 0.5), [50, 100]);
    }

    #[test]
    fn a_still_picture_drifts_in_a_closed_round_and_never_shows_its_edge() {
        let p = Placement { scale: [0.8, 1.0], offset: [0.1, 0.0], repeats: false };
        let (a, b) = (drifting(p, 3.0), drifting(p, 3.0 + DRIFT));
        assert!((a.offset[0] - b.offset[0]).abs() < 1e-4 && (a.scale[1] - b.scale[1]).abs() < 1e-4);
        for i in 0..480 {
            let q = drifting(p, i as f32 / 10.0);
            assert!((0..2).all(|k| q.offset[k] >= p.offset[k] - 1e-6 && q.offset[k] + q.scale[k] <= p.offset[k] + p.scale[k] + 1e-6), "{i}");
        }
    }

    #[test]
    fn layers_cover_the_screen_and_slide() {
        let p = parallax((272, 160), (1920, 1080), 0.0);
        assert!((p.scale[0] - 160.0 * 1920.0 / 1080.0 / 272.0).abs() < 1e-5 && p.offset == [0.0, 0.0]);
        assert!((parallax((272, 160), (1920, 1080), 272.0 * 3.25).offset[0] - 0.25).abs() < 1e-4);
        assert_eq!(file_kind(Path::new("a.MP4")), Some(FileKind::Video));
        assert_eq!(file_kind(Path::new("a.txt")), None);
    }
}
