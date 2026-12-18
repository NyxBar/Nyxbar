//! The room between the desktop icons and Windows' own wallpaper, where a live wallpaper's windows live.
//!
//! Explorer opens it on the undocumented message 0x052C sent to « Progman ». Up to Windows 11 23H2 it is an empty
//! top-level « WorkerW » right after the window that holds the icons (`SHELLDLL_DefView`); from 24H2 the icons and that
//! WorkerW are both children of Progman, and a wallpaper has to sit between the two.
//! (Same approach as LiteWallpaper, MIT, https://github.com/mybugga/LiteWallpaper.)

use std::time::Duration;

use once_cell::sync::Lazy;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{HDC, HMONITOR, EnumDisplayMonitors, RDW_ALLCHILDREN, RDW_ERASE, RDW_INVALIDATE, RDW_UPDATENOW, RedrawWindow, ScreenToClient};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EnumWindows, FindWindowExW, FindWindowW, GetClassNameW, GetCursorPos, IsWindow, MSG, PM_REMOVE, PeekMessageW,
    RegisterClassW, SMTO_NORMAL, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SendMessageTimeoutW, SetWindowPos, TranslateMessage, WNDCLASSW, WS_CHILD, WS_CLIPSIBLINGS, WS_DISABLED,
    WS_EX_NOACTIVATE, WS_VISIBLE, WindowFromPoint,
};
use windows::core::{BOOL, w};

const SPAWN_WORKER: u32 = 0x052C;

/// Where the wallpaper windows go: their parent, and the window they sit right under (24H2 and later).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    parent: HWND,
    under: Option<HWND>,
}

fn child(parent: Option<HWND>, after: Option<HWND>, class: windows::core::PCWSTR) -> Option<HWND> {
    unsafe { FindWindowExW(parent, after, class, None) }.ok().filter(|h| !h.is_invalid())
}

/// The WorkerW that follows the top-level window holding the icons (before 24H2).
fn legacy_worker() -> Option<HWND> {
    unsafe extern "system" fn each(top: HWND, data: LPARAM) -> BOOL {
        if child(Some(top), None, w!("SHELLDLL_DefView")).is_some() {
            let out = unsafe { &mut *(data.0 as *mut Option<HWND>) };
            *out = child(None, Some(top), w!("WorkerW"));
            return BOOL(0);
        }
        BOOL(1)
    }
    let mut out: Option<HWND> = None;
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut out as *mut _ as isize));
    }
    out
}

/// Ask Explorer for the layer. None while Explorer is starting (or is not the shell): try again later.
pub fn find() -> Option<Layer> {
    let progman = unsafe { FindWindowW(w!("Progman"), None) }.ok().filter(|h| !h.is_invalid())?;
    unsafe {
        let _ = SendMessageTimeoutW(progman, SPAWN_WORKER, WPARAM(0xD), LPARAM(0x1), SMTO_NORMAL, 1000, None);
    }
    for _ in 0..10 {
        if let (Some(icons), Some(_)) = (child(Some(progman), None, w!("SHELLDLL_DefView")), child(Some(progman), None, w!("WorkerW"))) {
            return Some(Layer { parent: progman, under: Some(icons) });
        }
        if let Some(worker) = legacy_worker() {
            return Some(Layer { parent: worker, under: None });
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    None
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

fn register() -> bool {
    static CLASS: Lazy<bool> = Lazy::new(|| unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: instance.into(), lpszClassName: w!("NyxbarWallpaper"), ..Default::default() }) != 0
    });
    *CLASS
}

impl Layer {
    /// Explorer is still the one it was when the layer was found.
    pub fn alive(&self) -> bool {
        unsafe { IsWindow(Some(self.parent)) }.as_bool() && self.under.is_none_or(|u| unsafe { IsWindow(Some(u)) }.as_bool())
    }

    /// A window over `rect` (screen px) under the icons, deaf to the mouse. It belongs to the calling thread, which has
    /// to `pump` and to `close` it.
    pub fn window(&self, rect: RECT) -> Option<HWND> {
        if !register() {
            return None;
        }
        let mut at = POINT { x: rect.left, y: rect.top };
        unsafe {
            let _ = ScreenToClient(self.parent, &mut at);
            let instance = GetModuleHandleW(None).ok()?;
            let hwnd = CreateWindowExW(
                WS_EX_NOACTIVATE,
                w!("NyxbarWallpaper"),
                w!(""),
                WS_CHILD | WS_VISIBLE | WS_DISABLED | WS_CLIPSIBLINGS,
                at.x,
                at.y,
                rect.right - rect.left,
                rect.bottom - rect.top,
                Some(self.parent),
                None,
                Some(instance.into()),
                None,
            )
            .ok()?;
            if let Some(icons) = self.under {
                let _ = SetWindowPos(hwnd, Some(icons), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
            Some(hwnd)
        }
    }

    /// Windows paints its own wallpaper again where ours was.
    pub fn repaint(&self) {
        if self.alive() {
            unsafe {
                let _ = RedrawWindow(Some(self.parent), None, None, RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW);
            }
        }
    }
}

/// Explorer took the window down with itself, or not.
pub fn close(hwnd: HWND) {
    unsafe {
        if IsWindow(Some(hwnd)).as_bool() {
            let _ = DestroyWindow(hwnd);
        }
    }
}

/// Answer this thread's window messages: Explorer waits for them.
pub fn pump() {
    let mut msg = MSG::default();
    unsafe {
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// Every screen, the main one (at the origin) first.
pub fn screens() -> Vec<RECT> {
    unsafe extern "system" fn each(_: HMONITOR, _: HDC, r: *mut RECT, data: LPARAM) -> BOOL {
        let out = unsafe { &mut *(data.0 as *mut Vec<RECT>) };
        out.push(unsafe { *r });
        BOOL(1)
    }
    let mut out: Vec<RECT> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut out as *mut _ as isize));
    }
    out.sort_by_key(|r| (r.left, r.top) != (0, 0));
    out
}

/// The cursor (screen px), and whether it is over the desktop itself (the icons or the empty wallpaper).
pub fn cursor() -> Option<(POINT, bool)> {
    let mut p = POINT::default();
    unsafe { GetCursorPos(&mut p) }.ok()?;
    let mut name = [0u16; 32];
    let n = unsafe { GetClassNameW(WindowFromPoint(p), &mut name) } as usize;
    let class = String::from_utf16_lossy(&name[..n.min(name.len())]);
    Some((p, matches!(class.as_str(), "SysListView32" | "SHELLDLL_DefView" | "Progman" | "WorkerW")))
}
