//! Windows-button power section: lock, sleep, restart, shut down. Restart and shut down are only
//! sent after the in-menu confirmation step. `LUCENT_POWER_DRY_RUN=1` logs the action to
//! exit.log instead of running it (end-to-end checks never power the machine off).

use std::os::windows::process::CommandExt;
use std::process::Command;

use windows::Win32::System::Power::SetSuspendState;
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerAction {
    Lock,
    Sleep,
    Restart,
    Shutdown,
}

impl PowerAction {
    pub fn parse(raw: &str) -> Option<PowerAction> {
        match raw {
            "lock" => Some(PowerAction::Lock),
            "sleep" => Some(PowerAction::Sleep),
            "restart" => Some(PowerAction::Restart),
            "shutdown" => Some(PowerAction::Shutdown),
            _ => None,
        }
    }

    /// `shutdown.exe` arguments (restart / shut down only). The normal session-end path runs, so
    /// WM_QUERYENDSESSION restores the taskbar before Windows goes down.
    fn shutdown_args(self) -> Option<[&'static str; 3]> {
        match self {
            PowerAction::Restart => Some(["/r", "/t", "0"]),
            PowerAction::Shutdown => Some(["/s", "/t", "0"]),
            PowerAction::Lock | PowerAction::Sleep => None,
        }
    }
}

fn dry_run() -> bool {
    std::env::var("LUCENT_POWER_DRY_RUN").is_ok_and(|v| v == "1")
}

pub fn run(action: PowerAction) -> Result<(), String> {
    if dry_run() {
        super::exit_log(&format!("power action (dry run): {action:?}"));
        return Ok(());
    }
    if let Some(args) = action.shutdown_args() {
        return Command::new("shutdown.exe")
            .args(args)
            .creation_flags(CREATE_NO_WINDOW.0)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("shutdown.exe: {e}"));
    }
    unsafe {
        match action {
            PowerAction::Lock => LockWorkStation().map_err(|e| e.to_string()),
            // Sleep (not hibernate), wake events allowed.
            _ => {
                if SetSuspendState(false, false, false) {
                    Ok(())
                } else {
                    Err("SetSuspendState failed".into())
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PowerAction;

    #[test]
    fn only_known_actions_parse_and_only_restart_shutdown_use_shutdown_exe() {
        assert_eq!(PowerAction::parse("lock"), Some(PowerAction::Lock));
        assert_eq!(PowerAction::parse("sleep"), Some(PowerAction::Sleep));
        assert_eq!(PowerAction::parse("hibernate"), None);
        assert_eq!(PowerAction::parse("Shutdown"), None);
        assert_eq!(PowerAction::Restart.shutdown_args(), Some(["/r", "/t", "0"]));
        assert_eq!(PowerAction::Shutdown.shutdown_args(), Some(["/s", "/t", "0"]));
        assert_eq!(PowerAction::Lock.shutdown_args(), None);
        assert_eq!(PowerAction::Sleep.shutdown_args(), None);
    }
}

/// The PC actually has a battery (a laptop, tablet or handheld). A desktop reports "no system battery" on mains
/// power, and its tile would only ever read "Plugged in": the widget stays out of the bar and the picker.
pub fn has_battery() -> bool {
    // BATTERY_FLAG_NO_BATTERY: the one flag of SYSTEM_POWER_STATUS::BatteryFlag a desktop reports.
    const NO_BATTERY: u8 = 128;
    let mut status = windows::Win32::System::Power::SYSTEM_POWER_STATUS::default();
    unsafe { windows::Win32::System::Power::GetSystemPowerStatus(&mut status) }.is_ok() && status.BatteryFlag != NO_BATTERY
}

/// Windows' battery saver (Energy saver) is on right now.
pub fn battery_saver() -> bool {
    let mut status = windows::Win32::System::Power::SYSTEM_POWER_STATUS::default();
    unsafe { windows::Win32::System::Power::GetSystemPowerStatus(&mut status) }.is_ok() && status.SystemStatusFlag == 1
}

/// Turns battery saver on or off through its threshold: 100 % starts it at once (on battery), 20 % is Windows' default.
// shortcut: no public API toggles it directly; on mains power Windows only applies it once the PC runs on battery.
pub fn set_battery_saver(on: bool) -> Result<(), String> {
    let level = if on { "100" } else { "20" };
    for args in [&["/setdcvalueindex", "SCHEME_CURRENT", "SUB_ENERGYSAVER", "ESBATTTHRESHOLD", level][..], &["/setactive", "SCHEME_CURRENT"][..]] {
        let ok = Command::new("powercfg").args(args).creation_flags(CREATE_NO_WINDOW.0).status().map_err(|e| e.to_string())?.success();
        if !ok {
            return Err(format!("powercfg {}", args.join(" ")));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- Nyxbar: power mode and « keep the screen on »

/// Windows 11's « Power mode » (Settings › System › Power): the three overlays it puts over the Balanced plan. Works on a
/// desktop and on a laptop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerMode {
    Efficiency,
    Balanced,
    Performance,
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct OverlayId(u32, u16, u16, [u8; 8]);

impl PowerMode {
    pub const ALL: [PowerMode; 3] = [PowerMode::Efficiency, PowerMode::Balanced, PowerMode::Performance];

    fn overlay(self) -> OverlayId {
        match self {
            PowerMode::Efficiency => OverlayId(0x961c_c777, 0x2547, 0x4f9d, [0x81, 0x74, 0x7d, 0x86, 0x18, 0x1b, 0x8a, 0x7a]),
            PowerMode::Balanced => OverlayId::default(),
            PowerMode::Performance => OverlayId(0xded5_74b5, 0x45a0, 0x4f42, [0x87, 0x37, 0x46, 0x34, 0x5c, 0x09, 0xc2, 0x38]),
        }
    }

    /// Any overlay Windows does not name in its list (an OEM's own, « Better performance ») reads as Balanced.
    fn of(id: OverlayId) -> PowerMode {
        PowerMode::ALL.into_iter().find(|m| m.overlay() == id).unwrap_or(PowerMode::Balanced)
    }
}

mod overlay_api {
    //! powrprof.dll exports these since Windows 10 1709, with no header: looked up at run time, so a Windows without them
    //! only loses this switch instead of refusing to start the app.
    use super::OverlayId;
    use std::ffi::c_void;
    use std::sync::OnceLock;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryExW(name: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
    }
    const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x800;

    type Get = unsafe extern "system" fn(*mut OverlayId) -> u32;
    type Set = unsafe extern "system" fn(OverlayId) -> u32;

    fn api() -> Option<(Get, Set)> {
        static API: OnceLock<Option<(Get, Set)>> = OnceLock::new();
        *API.get_or_init(|| {
            let dll: Vec<u16> = "powrprof.dll\0".encode_utf16().collect();
            // SAFETY: both names are NUL-terminated, the module stays loaded for the whole process, and the two exports
            // have these signatures (a GUID written through a pointer; a GUID passed by value).
            unsafe {
                let module = LoadLibraryExW(dll.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
                if module.is_null() {
                    return None;
                }
                let get = GetProcAddress(module, c"PowerGetEffectiveOverlayScheme".as_ptr().cast());
                let set = GetProcAddress(module, c"PowerSetActiveOverlayScheme".as_ptr().cast());
                if get.is_null() || set.is_null() {
                    return None;
                }
                Some((std::mem::transmute::<*mut c_void, Get>(get), std::mem::transmute::<*mut c_void, Set>(set)))
            }
        })
    }

    pub fn get() -> Option<OverlayId> {
        let (get, _) = api()?;
        let mut id = OverlayId::default();
        // SAFETY: `id` is a writable GUID.
        (unsafe { get(&mut id) } == 0).then_some(id)
    }

    pub fn set(id: OverlayId) -> Result<(), String> {
        let (_, set) = api().ok_or("power modes are not available on this Windows")?;
        // SAFETY: plain value argument.
        match unsafe { set(id) } {
            0 => Ok(()),
            code => Err(format!("power mode: error {code}")),
        }
    }
}

/// The mode in force; None when this Windows has no power modes.
pub fn mode() -> Option<PowerMode> {
    overlay_api::get().map(PowerMode::of)
}

pub fn set_mode(mode: PowerMode) -> Result<(), String> {
    overlay_api::set(mode.overlay())
}

static KEEP_AWAKE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// « Keep the screen on » is in force. Never saved: a restart goes back to Windows' own timeouts.
pub fn keep_awake() -> bool {
    KEEP_AWAKE.load(std::sync::atomic::Ordering::Relaxed)
}

/// Windows ties the request to the thread that made it, so one parked thread makes it and takes it back; it ends with the
/// process, and the request with it.
pub fn set_keep_awake(on: bool) -> Result<(), String> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetThreadExecutionState(flags: u32) -> u32;
    }
    const CONTINUOUS: u32 = 0x8000_0000;
    const SYSTEM: u32 = 0x1;
    const DISPLAY: u32 = 0x2;
    static TX: std::sync::Mutex<Option<std::sync::mpsc::Sender<bool>>> = std::sync::Mutex::new(None);
    let mut tx = TX.lock().unwrap_or_else(|e| e.into_inner());
    if tx.is_none() {
        let (sender, rx) = std::sync::mpsc::channel::<bool>();
        std::thread::Builder::new()
            .name("nyxbar-awake".into())
            .spawn(move || {
                while let Ok(on) = rx.recv() {
                    let flags = if on { CONTINUOUS | SYSTEM | DISPLAY } else { CONTINUOUS };
                    // SAFETY: flags only; 0 means refused.
                    let ok = unsafe { SetThreadExecutionState(flags) } != 0;
                    KEEP_AWAKE.store(on && ok, std::sync::atomic::Ordering::Relaxed);
                }
            })
            .map_err(|e| e.to_string())?;
        *tx = Some(sender);
    }
    tx.as_ref().map_or(Ok(()), |t| t.send(on).map_err(|e| e.to_string()))
}

#[cfg(test)]
mod mode_tests {
    use super::*;

    #[test]
    fn every_mode_has_its_own_overlay_and_unknown_ones_read_as_balanced() {
        for m in PowerMode::ALL {
            assert_eq!(PowerMode::of(m.overlay()), m);
        }
        assert_eq!(PowerMode::of(OverlayId(1, 2, 3, [4; 8])), PowerMode::Balanced);
        assert_eq!(std::mem::size_of::<OverlayId>(), 16);
    }
}
