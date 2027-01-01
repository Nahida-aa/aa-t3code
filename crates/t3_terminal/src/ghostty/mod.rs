//! Owned handles over `libghostty-vt`; all unsafe calls live here.

#![allow(unsafe_code)]

use std::ffi::c_void;
use std::ptr::NonNull;

use crate::ffi::{
    GHOSTTY_OUT_OF_SPACE, GHOSTTY_SUCCESS, GhosttyAllocator, GhosttyBuffer, GhosttyCell,
    GhosttyColorRgb, GhosttyRenderStateColors, GhosttyRenderStateCursor, GhosttyResult, GhosttyRow,
    GhosttyString, GhosttyStyle, GhosttyTerminal,
};
use crate::ffi_fns;

/// RAII wrapper over an opaque `libghostty-vt` handle paired with its free function.
pub(crate) struct OwnedRaw {
    ptr: NonNull<c_void>,
    free: unsafe extern "C" fn(*mut c_void),
}

impl OwnedRaw {
    pub(crate) fn alloc(
        new_fn: unsafe extern "C" fn(*const GhosttyAllocator, *mut *mut c_void) -> GhosttyResult,
        free: unsafe extern "C" fn(*mut c_void),
        label: &str,
    ) -> Result<Self, String> {
        let mut raw: *mut c_void = std::ptr::null_mut();
        // SAFETY: allocator is NULL (default); `raw` is a valid out-pointer.
        let rc = unsafe { new_fn(std::ptr::null::<GhosttyAllocator>(), &mut raw) };
        if rc != GHOSTTY_SUCCESS {
            return Err(format!("{label} failed: {rc}"));
        }
        let ptr = NonNull::new(raw).ok_or_else(|| format!("{label} returned null"))?;
        Ok(Self { ptr, free })
    }

    pub(crate) fn as_ptr(&self) -> *mut c_void {
        self.ptr.as_ptr()
    }
}

impl Drop for OwnedRaw {
    fn drop(&mut self) {
        // SAFETY: `ptr` is exclusively owned and freed exactly once with its matching free fn.
        unsafe { (self.free)(self.ptr.as_ptr()) };
    }
}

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

/// Reusable `libghostty-vt` render-state scratch handles owned by one `VtCore`.
/// Field order preserves child-before-parent teardown.
pub(crate) struct RenderScratch {
    row_cells: OwnedRaw,
    row_iter: OwnedRaw,
    state: OwnedRaw,
}

impl RenderScratch {
    pub(crate) fn new() -> Result<Self, String> {
        let state = OwnedRaw::alloc(
            ffi_fns::ghostty_render_state_new,
            ffi_fns::ghostty_render_state_free,
            "ghostty_render_state_new",
        )?;
        let row_iter = OwnedRaw::alloc(
            ffi_fns::ghostty_render_state_row_iterator_new,
            ffi_fns::ghostty_render_state_row_iterator_free,
            "ghostty_render_state_row_iterator_new",
        )?;
        let row_cells = OwnedRaw::alloc(
            ffi_fns::ghostty_render_state_row_cells_new,
            ffi_fns::ghostty_render_state_row_cells_free,
            "ghostty_render_state_row_cells_new",
        )?;
        Ok(Self {
            row_cells,
            row_iter,
            state,
        })
    }

    pub(crate) fn update(&mut self, term: &OwnedTerminal) {
        // SAFETY: both handles are live; `&mut self` and `&OwnedTerminal` exclude concurrent mutation.
        unsafe {
            let _ = ffi_fns::ghostty_render_state_update(self.state.as_ptr(), term.as_ptr());
        }
    }

    pub(crate) fn clean(&self) {
        // SAFETY: `state` is live and no row/cell cursor borrows it.
        unsafe {
            let _ = ffi_fns::ghostty_render_state_clean(self.state.as_ptr());
        }
    }

    pub(crate) fn get<T>(&self, data: std::ffi::c_int, out: &mut T) -> bool {
        // SAFETY: `state` is live and `out` matches the C out-parameter type for `data`.
        unsafe {
            ffi_fns::ghostty_render_state_get(self.state.as_ptr(), data, (out as *mut T).cast())
                == GHOSTTY_SUCCESS
        }
    }

    pub(crate) fn rows_iter(&mut self) -> bool {
        let orig = self.row_iter.as_ptr();
        let mut ptr = orig;
        // SAFETY: `state` and `row_iter` are live pre-allocated handles populated in place.
        let rc = unsafe {
            ffi_fns::ghostty_render_state_get(
                self.state.as_ptr(),
                crate::ffi::GHOSTTY_RENDER_STATE_DATA_ROW_ITERATOR,
                (&mut ptr as *mut *mut c_void).cast(),
            )
        };
        rc == GHOSTTY_SUCCESS && ptr == orig
    }

    pub(crate) fn next_row(&mut self) -> bool {
        // SAFETY: `row_iter` was populated by `rows_iter` on the active render state.
        unsafe { ffi_fns::ghostty_render_state_row_iterator_next(self.row_iter.as_ptr()) }
    }

    pub(crate) fn row_get<T>(&self, data: std::ffi::c_int, out: &mut T) -> bool {
        // SAFETY: `row_iter` is positioned on a live row of the active render state.
        unsafe {
            ffi_fns::ghostty_render_state_row_get(
                self.row_iter.as_ptr(),
                data,
                (out as *mut T).cast(),
            ) == GHOSTTY_SUCCESS
        }
    }

    pub(crate) fn open_cells(&mut self) -> bool {
        let orig = self.row_cells.as_ptr();
        let mut ptr = orig;
        // SAFETY: `row_iter` is on a live row and `row_cells` is a live pre-allocated handle.
        let rc = unsafe {
            ffi_fns::ghostty_render_state_row_get(
                self.row_iter.as_ptr(),
                crate::ffi::GHOSTTY_RENDER_STATE_ROW_DATA_CELLS,
                (&mut ptr as *mut *mut c_void).cast(),
            )
        };
        rc == GHOSTTY_SUCCESS && ptr == orig
    }

    pub(crate) fn next_cell(&mut self) -> bool {
        // SAFETY: `row_cells` was populated by `open_cells` for the active row.
        unsafe { ffi_fns::ghostty_render_state_row_cells_next(self.row_cells.as_ptr()) }
    }

    pub(crate) fn cells_get<T>(&self, data: std::ffi::c_int, out: &mut T) -> bool {
        // SAFETY: `row_cells` is positioned on a live cell of the active row.
        unsafe {
            ffi_fns::ghostty_render_state_row_cells_get(
                self.row_cells.as_ptr(),
                data,
                (out as *mut T).cast(),
            ) == GHOSTTY_SUCCESS
        }
    }

    pub(crate) fn cells_get_buffer(
        &self,
        data: std::ffi::c_int,
        dst: &mut [u8],
    ) -> Result<usize, i32> {
        let mut buf = GhosttyBuffer {
            ptr: dst.as_mut_ptr(),
            cap: dst.len(),
            len: 0,
        };
        // SAFETY: `row_cells` is positioned on a live cell; `buf.ptr` has `cap` writable bytes.
        let rc = unsafe {
            ffi_fns::ghostty_render_state_row_cells_get(
                self.row_cells.as_ptr(),
                data,
                (&mut buf as *mut GhosttyBuffer).cast(),
            )
        };
        if rc == GHOSTTY_SUCCESS {
            Ok(buf.len.min(dst.len()))
        } else {
            Err(rc)
        }
    }

    pub(crate) fn cell_get<T>(
        &self,
        cell: GhosttyCell,
        data: std::ffi::c_int,
        out: &mut T,
    ) -> bool {
        // SAFETY: `cell` came from the active render state and `out` matches C's out type.
        unsafe { ffi_fns::ghostty_cell_get(cell, data, (out as *mut T).cast()) == GHOSTTY_SUCCESS }
    }
}

/// Reads a cell's grapheme UTF-8 into `small`, falling back to `overflow` when > 15 bytes.
pub(crate) fn grapheme_utf8<'b>(
    scratch: &RenderScratch,
    small: &'b mut [u8; 15],
    overflow: &'b mut Vec<u8>,
) -> &'b str {
    match scratch.cells_get_buffer(
        crate::ffi::GHOSTTY_RENDER_STATE_ROW_CELLS_DATA_GRAPHEMES_UTF8,
        small,
    ) {
        Ok(len) => std::str::from_utf8(&small[..len]).unwrap_or_default(),
        Err(rc) if rc == GHOSTTY_OUT_OF_SPACE => {
            // C wrote the required length into `small[..]`'s GhosttyBuffer.len; we only have the
            // truncated buffer here, so retry with a generous overflow allocation.
            overflow.resize(256, 0);
            match scratch.cells_get_buffer(
                crate::ffi::GHOSTTY_RENDER_STATE_ROW_CELLS_DATA_GRAPHEMES_UTF8,
                overflow,
            ) {
                Ok(len) => std::str::from_utf8(&overflow[..len]).unwrap_or_default(),
                Err(_) => "",
            }
        }
        Err(_) => "",
    }
}

pub(crate) fn row_wrap(row: GhosttyRow, out: &mut u8) -> bool {
    // SAFETY: `row` came from the active render state and `out` is a C bool byte.
    unsafe {
        ffi_fns::ghostty_row_get(
            row,
            crate::ffi::GHOSTTY_ROW_DATA_WRAP,
            (out as *mut u8).cast(),
        ) == GHOSTTY_SUCCESS
    }
}

pub(crate) fn read_colors(scratch: &RenderScratch) -> GhosttyRenderStateColors {
    let mut colors = GhosttyRenderStateColors::default();
    let _ = scratch.get(crate::ffi::GHOSTTY_RENDER_STATE_DATA_COLORS, &mut colors);
    colors
}

pub(crate) fn read_cursor(scratch: &RenderScratch) -> GhosttyRenderStateCursor {
    let mut cursor = GhosttyRenderStateCursor::default();
    let _ = scratch.get(crate::ffi::GHOSTTY_RENDER_STATE_DATA_CURSOR, &mut cursor);
    cursor
}

pub(crate) fn read_u16(scratch: &RenderScratch, data: std::ffi::c_int) -> u16 {
    let mut out: u16 = 0;
    let _ = scratch.get(data, &mut out);
    out
}

pub(crate) fn rgb_style_color(
    value: &crate::ffi::GhosttyStyleColor,
    colors: &GhosttyRenderStateColors,
) -> Option<GhosttyColorRgb> {
    match value.tag {
        crate::ffi::GHOSTTY_STYLE_COLOR_RGB => {
            // SAFETY: tag selects the rgb union variant.
            Some(unsafe { value.value.rgb })
        }
        crate::ffi::GHOSTTY_STYLE_COLOR_PALETTE => {
            // SAFETY: tag selects the palette union variant.
            let idx = unsafe { value.value.palette } as usize;
            colors.palette.get(idx).copied()
        }
        _ => None,
    }
}

pub(crate) fn read_style(scratch: &RenderScratch) -> GhosttyStyle {
    let mut style = GhosttyStyle::default();
    let _ = scratch.get(
        crate::ffi::GHOSTTY_RENDER_STATE_ROW_CELLS_DATA_STYLE,
        &mut style,
    );
    style
}
