//! « Підсвітка від екрана »: the colours at the left, middle and right of the primary screen, for the bar's rim to
//! glow with the game or film being played. GDI shrinks the screen into a 3×1 picture (HALFTONE averages every pixel
//! of each third), eight times a second, on a thread of its own. It runs only while the bar asks for it, and stops
//! three seconds after the last ask: a hidden bar, a bar on battery or the glow turned off cost nothing.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use once_cell::sync::Lazy;
use parking_lot::Mutex;

/// Left, middle and right, linear-ish sRGB 0..1, already smoothed.
pub type Glow = [[f32; 3]; 3];

static NOW: Lazy<Mutex<Option<Glow>>> = Lazy::new(|| Mutex::new(None));
static RUNNING: AtomicBool = AtomicBool::new(false);
static ASKED: AtomicU64 = AtomicU64::new(0);
static T0: Lazy<Instant> = Lazy::new(Instant::now);

const EVERY: Duration = Duration::from_millis(125);

fn now_ms() -> u64 {
    T0.elapsed().as_millis() as u64
}

fn wanted() -> bool {
    now_ms().saturating_sub(ASKED.load(Ordering::Relaxed)) < 3000
}

/// The latest colours (None until the first reading); starts the reader if it is not running.
pub fn colours() -> Option<Glow> {
    ASKED.store(now_ms(), Ordering::Relaxed);
    if !RUNNING.swap(true, Ordering::AcqRel) {
        let spawned = std::thread::Builder::new().name("nyxbar-ambient".into()).spawn(|| {
            let mut last: Option<Glow> = None;
            while wanted() {
                if let Some(raw) = sample() {
                    let next = blend(last, raw);
                    last = Some(next);
                    *NOW.lock() = Some(next);
                }
                std::thread::sleep(EVERY);
            }
            *NOW.lock() = None;
            RUNNING.store(false, Ordering::Release);
        });
        if spawned.is_err() {
            RUNNING.store(false, Ordering::Release);
        }
    }
    *NOW.lock()
}

/// Eases towards the new colours (a cut in a film fades in ~0.4 s, no flicker) and lifts dark scenes so the rim
/// still reads as a light.
pub fn blend(last: Option<Glow>, raw: Glow) -> Glow {
    let lifted = raw.map(|c| {
        let peak = c[0].max(c[1]).max(c[2]);
        if peak < 0.05 {
            return [0.12, 0.12, 0.16];
        }
        // Scale up to a bright colour of the same hue, then keep a little of the original darkness.
        let k = (0.92 / peak).min(4.0);
        c.map(|v| (v * k * 0.85 + v * 0.15).min(1.0))
    });
    match last {
        None => lifted,
        Some(prev) => {
            let mut out = prev;
            for i in 0..3 {
                for ch in 0..3 {
                    out[i][ch] += (lifted[i][ch] - prev[i][ch]) * 0.35;
                }
            }
            out
        }
    }
}

#[cfg(windows)]
fn sample() -> Option<Glow> {
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, HALFTONE, ReleaseDC, SRCCOPY, SelectObject,
        SetStretchBltMode, StretchBlt,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

    unsafe {
        let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        if w <= 0 || h <= 0 {
            return None;
        }
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            return None;
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: 3,
                biHeight: -1,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let Ok(bmp) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = DeleteDC(dc);
            return None;
        };
        let old = SelectObject(dc, bmp.into());
        SetStretchBltMode(dc, HALFTONE);
        let screen = GetDC(None);
        // The band from 8 % to 82 % of the height: not the bar, not a title strip.
        let (top, band) = (h * 8 / 100, h * 74 / 100);
        let ok = StretchBlt(dc, 0, 0, 3, 1, Some(screen), 0, top, w, band, SRCCOPY).as_bool();
        ReleaseDC(None, screen);
        let mut out = None;
        if ok && !bits.is_null() {
            let px = std::slice::from_raw_parts(bits as *const u32, 3);
            let c = |p: u32| [((p >> 16) & 0xFF) as f32 / 255.0, ((p >> 8) & 0xFF) as f32 / 255.0, (p & 0xFF) as f32 / 255.0];
            out = Some([c(px[0]), c(px[1]), c(px[2])]);
        }
        SelectObject(dc, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(dc);
        out
    }
}

#[cfg(not(windows))]
fn sample() -> Option<Glow> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_black_scene_still_glows_and_colours_keep_their_hue() {
        let g = blend(None, [[0.0; 3], [0.2, 0.05, 0.05], [0.0, 0.3, 0.6]]);
        assert!(g[0].iter().all(|v| *v > 0.1));
        assert!(g[1][0] > 0.65 && g[1][1] < 0.3, "{:?}", g[1]);
        assert!(g[2][2] > 0.85 && g[2][1] > 0.4 && g[2][1] < g[2][2]);
    }

    #[test]
    fn colours_ease_rather_than_jump() {
        let a = blend(None, [[1.0, 0.0, 0.0]; 3]);
        let b = blend(Some(a), [[0.0, 0.0, 1.0]; 3]);
        assert!(b[0][0] > 0.5 && b[0][2] < 0.5);
    }
}
