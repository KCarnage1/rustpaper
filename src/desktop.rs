//! Windows desktop integration.
//!
//! Live wallpapers work by drawing *behind* the desktop icons. Windows renders
//! the static wallpaper in a window called "WorkerW" owned by explorer.exe. We
//! ask Progman (the desktop manager) to spawn that WorkerW, find it, and then
//! reparent our own render window into it so our content sits behind the icons.
//!
//! On some customised shells WorkerW may not appear; in that case we fall back
//! to parenting onto Progman directly (content then sits behind icons too on
//! most setups, or on top of the static wallpaper at worst).

#![cfg(windows)]

use anyhow::{bail, Result};
use std::ptr::null_mut;
use winapi::shared::minwindef::{BOOL, LPARAM, TRUE, WPARAM};
use winapi::shared::windef::HWND;
use winapi::um::winuser::{
    EnumWindows, FindWindowExW, FindWindowW, GetWindowLongPtrW, SendMessageTimeoutW, SetParent,
    SetWindowLongPtrW, GWL_EXSTYLE, SMTO_NORMAL, WS_EX_NOACTIVATE,
};

/// Magic message that tells Progman to create the WorkerW window used for the
/// live-wallpaper layer. This is the well-known 0x052C undocumented message.
const WM_SPAWN_WORKERW: u32 = 0x052C;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Passed through EnumWindows so the callback can report the WorkerW it finds.
unsafe extern "system" fn enum_worker_proc(top: HWND, lparam: LPARAM) -> BOOL {
    // The desktop-icon host (SHELLDLL_DefView) lives inside one WorkerW; the
    // WorkerW we want is that window's *sibling* created just after it.
    let shell = FindWindowExW(top, null_mut(), wide("SHELLDLL_DefView").as_ptr(), null_mut());
    if !shell.is_null() {
        let worker = FindWindowExW(null_mut(), top, wide("WorkerW").as_ptr(), null_mut());
        if !worker.is_null() {
            let out = lparam as *mut HWND;
            if !out.is_null() {
                *out = worker;
            }
        }
    }
    TRUE
}

/// Ensure the WorkerW wallpaper layer exists and return a window we can parent
/// our content into (WorkerW if found, otherwise Progman as a fallback).
pub fn find_workerw() -> Result<Option<HWND>> {
    unsafe {
        let progman = FindWindowW(wide("Progman").as_ptr(), null_mut());
        if progman.is_null() {
            bail!("Desktop manager (Progman) not found — is explorer / your shell running?");
        }

        // Nudge Progman into creating the WorkerW behind the icons.
        let mut result: usize = 0;
        SendMessageTimeoutW(
            progman,
            WM_SPAWN_WORKERW,
            0 as WPARAM,
            0 as LPARAM,
            SMTO_NORMAL,
            1000,
            &mut result,
        );

        let mut worker: HWND = null_mut();
        EnumWindows(Some(enum_worker_proc), &mut worker as *mut HWND as LPARAM);

        if worker.is_null() {
            // No sibling WorkerW — common on custom shells. Do NOT fall back to
            // parenting onto Progman: on those shells it draws a black overlay
            // on top of everything. Report absence; the caller shows a preview.
            return Ok(None);
        }
        Ok(Some(worker))
    }
}

/// Reparent `child` into the desktop host and make it never steal focus.
pub fn attach_to_desktop(child: HWND, host: HWND) -> Result<()> {
    unsafe {
        if SetParent(child, host).is_null() {
            bail!("SetParent failed — could not attach the wallpaper window to the desktop");
        }
        let ex = GetWindowLongPtrW(child, GWL_EXSTYLE);
        SetWindowLongPtrW(child, GWL_EXSTYLE, ex | WS_EX_NOACTIVATE as isize);
        Ok(())
    }
}
