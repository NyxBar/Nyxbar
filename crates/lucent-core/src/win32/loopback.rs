//! What the computer is playing, as 64 bands for the wallpapers that move with the music: a WASAPI loopback of the
//! default output (never a microphone), a 1024-point FFT, and levels that jump up and fall back slowly. It runs only
//! while something reads it.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use once_cell::sync::Lazy;
use parking_lot::Mutex;

pub const BANDS: usize = 64;
const SIZE: usize = 1024;

/// Loudness now, everything in 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Levels {
    /// Overall, bass (under 250 Hz), mids (to 2 kHz), treble.
    pub sums: [f32; 4],
    pub bands: [f32; BANDS],
}

impl Default for Levels {
    fn default() -> Levels {
        Levels { sums: [0.0; 4], bands: [0.0; BANDS] }
    }
}

static NOW: Lazy<Mutex<Levels>> = Lazy::new(|| Mutex::new(Levels::default()));
static RUNNING: AtomicBool = AtomicBool::new(false);
static ASKED: AtomicU64 = AtomicU64::new(0);
static T0: Lazy<Instant> = Lazy::new(Instant::now);

fn now_ms() -> u64 {
    T0.elapsed().as_millis() as u64
}

/// The levels now; the first call starts listening, and a few seconds without one stop it.
pub fn levels() -> Levels {
    ASKED.store(now_ms(), Ordering::Relaxed);
    if !RUNNING.swap(true, Ordering::AcqRel) {
        let spawned = std::thread::Builder::new().name("nyxbar-loopback".into()).spawn(|| {
            listen::run();
            *NOW.lock() = Levels::default();
            RUNNING.store(false, Ordering::Release);
        });
        if spawned.is_err() {
            RUNNING.store(false, Ordering::Release);
        }
    }
    *NOW.lock()
}

fn wanted() -> bool {
    now_ms().saturating_sub(ASKED.load(Ordering::Relaxed)) < 3000
}

/// Radix-2 FFT in place.
fn fft(re: &mut [f32; SIZE], im: &mut [f32; SIZE]) {
    let mut j = 0;
    for i in 1..SIZE {
        let mut bit = SIZE >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= SIZE {
        let step = -std::f32::consts::TAU / len as f32;
        for start in (0..SIZE).step_by(len) {
            for k in 0..len / 2 {
                let (s, c) = (step * k as f32).sin_cos();
                let (a, b) = (start + k, start + k + len / 2);
                let (tr, ti) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                (re[b], im[b]) = (re[a] - tr, im[a] - ti);
                (re[a], im[a]) = (re[a] + tr, im[a] + ti);
            }
        }
        len *= 2;
    }
}

/// The levels of the last `SIZE` mono samples at `rate` Hz, before smoothing. Bands run from 40 Hz to 16 kHz in equal
/// steps of pitch; 60 dB of range fill 0..1.
fn analyse(samples: &[f32; SIZE], rate: f32) -> Levels {
    let (mut re, mut im) = ([0.0f32; SIZE], [0.0f32; SIZE]);
    for (i, (out, s)) in re.iter_mut().zip(samples).enumerate() {
        // Hann window.
        *out = s * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / SIZE as f32).cos());
    }
    fft(&mut re, &mut im);
    let size = |k: usize| (re[k] * re[k] + im[k] * im[k]).sqrt() * 4.0 / SIZE as f32;
    let level = |v: f32| ((20.0 * v.max(1e-6).log10() + 60.0) / 60.0).clamp(0.0, 1.0);
    let edge = |b: usize| 40.0 * (16_000.0f32 / 40.0).powf(b as f32 / BANDS as f32);
    let mut out = Levels::default();
    for b in 0..BANDS {
        let from = ((edge(b) * SIZE as f32 / rate) as usize).clamp(1, SIZE / 2 - 1);
        let to = ((edge(b + 1) * SIZE as f32 / rate).ceil() as usize).clamp(from + 1, SIZE / 2);
        out.bands[b] = level((from..to).map(size).fold(0.0, f32::max));
    }
    let mean = |from: f32, to: f32| {
        let (mut sum, mut n) = (0.0, 0.0f32);
        for (b, v) in out.bands.iter().enumerate() {
            if edge(b) >= from && edge(b) < to {
                sum += v;
                n += 1.0;
            }
        }
        sum / n.max(1.0)
    };
    let rms = (samples.iter().map(|s| s * s).sum::<f32>() / SIZE as f32).sqrt();
    out.sums = [level(rms * 1.4), mean(0.0, 250.0), mean(250.0, 2000.0), mean(2000.0, 20_000.0)];
    out
}

/// Up almost at once, down over about half a second.
fn ease(old: &mut Levels, new: &Levels, dt: f32) {
    let (up, down) = (1.0 - (-dt * 40.0).exp(), 1.0 - (-dt * 5.0).exp());
    let step = |o: &mut f32, n: f32| *o += (n - *o) * if n > *o { up } else { down };
    old.sums.iter_mut().zip(new.sums).for_each(|(o, n)| step(o, n));
    old.bands.iter_mut().zip(new.bands).for_each(|(o, n)| step(o, n));
}

mod listen {
    use super::*;
    use windows::Win32::Media::Audio::{AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender};
    use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize};

    pub fn run() {
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        // The output changed (headphones plugged in) or there is none: try the one of the moment again.
        while wanted() {
            if unsafe { capture() }.is_err() {
                *NOW.lock() = Levels::default();
                std::thread::sleep(Duration::from_millis(1000));
            }
        }
        if com.is_ok() {
            unsafe { CoUninitialize() };
        }
    }

    unsafe fn capture() -> windows::core::Result<()> {
        unsafe {
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = devices.GetDefaultAudioEndpoint(eRender, eConsole)?;
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
            let format = client.GetMixFormat()?;
            let (channels, rate, bits) = ((*format).nChannels.max(1) as usize, (*format).nSamplesPerSec as f32, (*format).wBitsPerSample);
            let started = client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 1_000_000, 0, format, None);
            CoTaskMemFree(Some(format as *const core::ffi::c_void));
            started?;
            let reader: IAudioCaptureClient = client.GetService()?;
            client.Start()?;
            let mut ring = [0.0f32; SIZE];
            let mut at = 0;
            let mut eased = Levels::default();
            let mut last = Instant::now();
            let mut heard = Instant::now();
            while wanted() {
                std::thread::sleep(Duration::from_millis(16));
                while reader.GetNextPacketSize()? > 0 {
                    let mut data: *mut u8 = std::ptr::null_mut();
                    let (mut frames, mut flags) = (0u32, 0u32);
                    reader.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                    let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() || bits != 32;
                    for f in 0..frames as usize {
                        // The mixer's format is 32-bit float, its channels side by side.
                        let v = if silent { 0.0 } else { (0..channels).map(|c| *(data as *const f32).add(f * channels + c)).sum::<f32>() / channels as f32 };
                        ring[at] = v;
                        at = (at + 1) % SIZE;
                    }
                    reader.ReleaseBuffer(frames)?;
                    heard = Instant::now();
                }
                // Nothing plays: no packets at all, the bars fall.
                if heard.elapsed() > Duration::from_millis(80) {
                    ring = [0.0; SIZE];
                }
                let mut line = [0.0f32; SIZE];
                for (i, v) in line.iter_mut().enumerate() {
                    *v = ring[(at + i) % SIZE];
                }
                let dt = last.elapsed().as_secs_f32();
                last = Instant::now();
                ease(&mut eased, &analyse(&line, rate), dt);
                *NOW.lock() = eased;
            }
            client.Stop()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f32, loud: f32) -> [f32; SIZE] {
        std::array::from_fn(|i| loud * (std::f32::consts::TAU * hz * i as f32 / 48_000.0).sin())
    }

    #[test]
    fn a_tone_lights_its_own_band() {
        for hz in [1000.0f32, 4000.0, 9000.0] {
            let l = analyse(&tone(hz, 0.8), 48_000.0);
            let best = (0..BANDS).max_by(|a, b| l.bands[*a].total_cmp(&l.bands[*b])).unwrap();
            let want = (BANDS as f32 * (hz / 40.0).ln() / (400.0f32).ln()) as usize;
            assert!(best.abs_diff(want) <= 1, "{hz} Hz: band {best}, not {want}");
            assert!(l.bands[best] > 0.9 && l.sums[0] > 0.8, "{l:?}");
        }
        let bass = analyse(&tone(80.0, 0.8), 48_000.0);
        assert!(bass.sums[1] > bass.sums[2] && bass.sums[1] > bass.sums[3]);
        assert_eq!(analyse(&[0.0; SIZE], 48_000.0), Levels::default());
    }

    #[test]
    fn levels_jump_up_and_fall_slowly() {
        let loud = Levels { sums: [1.0; 4], bands: [1.0; BANDS] };
        let mut l = Levels::default();
        ease(&mut l, &loud, 0.033);
        assert!(l.bands[0] > 0.7);
        let top = l.bands[0];
        ease(&mut l, &Levels::default(), 0.033);
        assert!(l.bands[0] > top * 0.8 && l.bands[0] < top);
    }
}
