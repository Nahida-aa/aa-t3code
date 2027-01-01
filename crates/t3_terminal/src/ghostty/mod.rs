//! Owned handles over `libghostty-vt`; all unsafe calls live here.

#![allow(unsafe_code)]

use std::ffi::c_void;
use std::ptr::NonNull;

use crate::ffi::{
    GHOSTTY_SUCCESS, GhosttyAllocator, GhosttyResult, GhosttyString, GhosttyTerminal,
};
use crate::ffi_fns;

/// RAII wrapper over `GhosttyTerminal` with a matching free function.
/// `NonNull` keeps the handle `!Send` and `!Sync`.
pub(crate) struct OwnedTerminal {
    ptr: NonNull<c_void>,
}

// SAFETY: `ghostty_terminal_new` returned a non-null, exclusively owned terminal handle.
impl OwnedTerminal {
    pub(crate) fn new(cols: u16, rows: u16) -> Result<Self, String> {
        let mut raw: GhosttyTerminal = std::ptr::null_mut();
        // SAFETY: allocator is NULL (default); `raw` is a valid out-pointer.
        let rc: GhosttyResult = unsafe {
            ffi_fns::ghostty_terminal_new(
                std::ptr::null::<GhosttyAllocator>(),
                &mut raw,
                cols,
                rows,
            )
        };
        if rc != GHOSTTY_SUCCESS {
            return Err(format!("ghostty_terminal_new failed: {rc}"));
        }
        let ptr =
            NonNull::new(raw).ok_or_else(|| "ghostty_terminal_new returned null".to_owned())?;
        Ok(Self { ptr })
    }

    pub(crate) fn as_ptr(&self) -> GhosttyTerminal {
        self.ptr.as_ptr()
    }

    pub(crate) fn set(&self, option: std::ffi::c_int, value: *const c_void) -> Result<(), String> {
        // SAFETY: `self.ptr` is live; `value` points to a valid option value for `option`.
        let rc = unsafe { ffi_fns::ghostty_terminal_set(self.as_ptr(), option, value) };
        if rc != GHOSTTY_SUCCESS {
            return Err(format!("ghostty_terminal_set({option}) failed: {rc}"));
        }
        Ok(())
    }

    pub(crate) fn get(&self, data: std::ffi::c_int, out: *mut c_void) -> Result<(), String> {
        // SAFETY: `self.ptr` is live; `out` points to a valid destination for `data`.
        let rc = unsafe { ffi_fns::ghostty_terminal_get(self.as_ptr(), data, out) };
        if rc != GHOSTTY_SUCCESS {
            return Err(format!("ghostty_terminal_get({data}) failed: {rc}"));
        }
        Ok(())
    }

    /// Borrowed string valid until the next mutating call on the terminal.
    pub(crate) fn query_string(&self, data: std::ffi::c_int) -> String {
        let mut gs = GhosttyString::default();
        if self
            .get(data, (&mut gs as *mut GhosttyString).cast())
            .is_err()
            || gs.ptr.is_null()
            || gs.len == 0
            || gs.len > isize::MAX as usize
        {
            return String::new();
        }
        // SAFETY: `GhosttyString` points to `len` borrowed bytes owned by the live terminal.
        unsafe { String::from_utf8_lossy(std::slice::from_raw_parts(gs.ptr, gs.len)).into_owned() }
    }

    pub(crate) fn vt_write(&self, bytes: &[u8]) {
        // SAFETY: `self.ptr` is live; `bytes` is a valid slice.
        unsafe { ffi_fns::ghostty_terminal_vt_write(self.as_ptr(), bytes.as_ptr(), bytes.len()) };
    }

    pub(crate) fn resize(
        &self,
        cols: u16,
        rows: u16,
        cell_w_px: u32,
        cell_h_px: u32,
    ) -> Result<(), String> {
        // SAFETY: `self.ptr` is live.
        let rc = unsafe {
            ffi_fns::ghostty_terminal_resize(self.as_ptr(), cols, rows, cell_w_px, cell_h_px)
        };
        if rc != GHOSTTY_SUCCESS {
            return Err(format!("ghostty_terminal_resize failed: {rc}"));
        }
        Ok(())
    }

    pub(crate) fn reset(&self) {
        // SAFETY: `self.ptr` is live.
        unsafe { ffi_fns::ghostty_terminal_reset(self.as_ptr()) };
    }
}

impl Drop for OwnedTerminal {
    fn drop(&mut self) {
        // SAFETY: `self.ptr` is exclusively owned and freed exactly once here.
        unsafe { ffi_fns::ghostty_terminal_free(self.as_ptr()) };
    }
}
