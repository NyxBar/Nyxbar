//! The Recycle Bin of every drive: what is in it, and emptying it (only ever after the in-panel confirmation).

use std::ffi::c_void;

use serde::Serialize;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bin {
    pub items: i64,
    pub bytes: i64,
}

/// SHQUERYRBINFO (64-bit layout: the two counters are 8-aligned).
#[repr(C)]
struct QueryInfo {
    size: u32,
    bytes: i64,
    items: i64,
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn SHQueryRecycleBinW(root: *const u16, info: *mut QueryInfo) -> i32;
    fn SHEmptyRecycleBinW(owner: *mut c_void, root: *const u16, flags: u32) -> i32;
}

/// Every drive's bin together.
pub fn state() -> Option<Bin> {
    let mut info = QueryInfo { size: std::mem::size_of::<QueryInfo>() as u32, bytes: 0, items: 0 };
    // SAFETY: a null root means every drive; `info` is writable and carries its own size.
    let hr = unsafe { SHQueryRecycleBinW(std::ptr::null(), &mut info) };
    (hr >= 0).then_some(Bin { items: info.items, bytes: info.bytes })
}

/// Deletes what is in it for good. The caller asked the user first: Windows' own question, progress box and sound are off.
pub fn empty() -> Result<(), String> {
    const NO_CONFIRMATION: u32 = 1;
    const NO_PROGRESS: u32 = 2;
    const NO_SOUND: u32 = 4;
    // An empty bin answers with an error: nothing to do is not a failure.
    if state().is_some_and(|b| b.items == 0) {
        return Ok(());
    }
    // SAFETY: no owner window, every drive.
    let hr = unsafe { SHEmptyRecycleBinW(std::ptr::null_mut(), std::ptr::null(), NO_CONFIRMATION | NO_PROGRESS | NO_SOUND) };
    if hr >= 0 { Ok(()) } else { Err(format!("SHEmptyRecycleBin: {hr:#010x}")) }
}
