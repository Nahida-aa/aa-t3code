//! Safe headless `libghostty-vt` core for aa-t3code.
//!
//! The terminal server owns the PTY; this crate only parses output bytes into a VT grid
//! and tracks terminal metadata. All unsafe FFI is confined to `ffi_fns` and `ghostty`.

//! All unsafe FFI is confined to `ffi_fns` and `ghostty`.

pub(crate) mod ffi;
#[allow(unsafe_code)]
pub(crate) mod ffi_fns;
pub(crate) mod ghostty;

use crate::ffi::{
    GHOSTTY_TERMINAL_DATA_CURSOR_X, GHOSTTY_TERMINAL_DATA_CURSOR_Y, GHOSTTY_TERMINAL_DATA_PWD,
    GHOSTTY_TERMINAL_DATA_TITLE, GHOSTTY_TERMINAL_OPT_SCROLLBACK_MAX_BYTES,
};
use crate::ghostty::OwnedTerminal;

/// Default scrollback target in lines (aligned with opencode's `scrollback: 10_000`).
pub const DEFAULT_SCROLLBACK_LINES: usize = 10_000;
/// `libghostty-vt` standard page size in bytes.
const GHOSTTY_STD_PAGE_BYTES: usize = 392 * 1024;

/// Bytes-only scrollback cap sized to the terminal's column width.
/// Ghostty packs each row header and cell into 8 bytes (`src/terminal/page.zig`).
pub fn scrollback_max_bytes(scrollback_lines: usize, cols: u16, rows: u16) -> usize {
    if scrollback_lines == 0 {
        return 0;
    }
    let clamped_cols = usize::from(cols.clamp(80, 240));
    let row_bytes = 8 + 8 * clamped_cols;
    let total_rows = scrollback_lines.saturating_add(usize::from(rows.max(1)));
    let grid_bytes = total_rows.saturating_mul(row_bytes);
    grid_bytes
        .saturating_add(grid_bytes / 24)
        .saturating_add(GHOSTTY_STD_PAGE_BYTES * 2)
}

/// Minimal VT core: feed server output, resize, reset, and read derived metadata.
pub struct VtCore {
    term: OwnedTerminal,
    cols: u16,
    rows: u16,
    written: u64,
}

impl VtCore {
    pub fn new(cols: u16, rows: u16, scrollback_lines: usize) -> Result<Self, String> {
        let (cols, rows) = (cols.max(1), rows.max(1));
        let term = OwnedTerminal::new(cols, rows)?;
        let max_bytes = scrollback_max_bytes(scrollback_lines, cols, rows);
        let max_bytes_i = max_bytes as std::ffi::c_int;
        term.set(
            GHOSTTY_TERMINAL_OPT_SCROLLBACK_MAX_BYTES,
            (&max_bytes_i as *const i32).cast(),
        )?;
        Ok(Self {
            term,
            cols,
            rows,
            written: 0,
        })
    }

    /// Feed raw PTY bytes from a `terminal.open` / `terminal.attach` snapshot or `output` event.
    pub fn feed(&mut self, bytes: &[u8]) {
        self.written += bytes.len() as u64;
        self.term.vt_write(bytes);
    }

    /// Update the grid size; must match the server's `terminal.resize`.
    pub fn resize(
        &mut self,
        cols: u16,
        rows: u16,
        cell_w_px: u32,
        cell_h_px: u32,
    ) -> Result<(), String> {
        let (cols, rows) = (cols.max(1), rows.max(1));
        self.term.resize(cols, rows, cell_w_px, cell_h_px)?;
        self.cols = cols;
        self.rows = rows;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.term.reset();
    }

    pub fn cols(&self) -> u16 {
        self.cols
    }

    pub fn rows(&self) -> u16 {
        self.rows
    }

    pub fn written(&self) -> u64 {
        self.written
    }

    fn read_u16(&self, data: std::ffi::c_int) -> u16 {
        let mut out: u16 = 0;
        let _ = self.term.get(data, (&mut out as *mut u16).cast());
        out
    }

    fn read_string(&self, data: std::ffi::c_int) -> String {
        self.term.query_string(data)
    }

    pub fn cursor(&self) -> (u16, u16) {
        (
            self.read_u16(GHOSTTY_TERMINAL_DATA_CURSOR_X),
            self.read_u16(GHOSTTY_TERMINAL_DATA_CURSOR_Y),
        )
    }

    pub fn title(&self) -> String {
        self.read_string(GHOSTTY_TERMINAL_DATA_TITLE)
    }

    pub fn pwd(&self) -> String {
        self.read_string(GHOSTTY_TERMINAL_DATA_PWD)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrollback_bytes_scale_with_cols() {
        assert_eq!(scrollback_max_bytes(0, 80, 24), 0);
        let narrow = scrollback_max_bytes(10_000, 80, 24);
        let wide = scrollback_max_bytes(10_000, 200, 24);
        assert!(wide > narrow);
        assert_eq!(scrollback_max_bytes(10_000, 20, 24), narrow);
        assert_eq!(
            scrollback_max_bytes(10_000, 400, 24),
            scrollback_max_bytes(10_000, 240, 24)
        );
    }

    #[test]
    fn vt_core_roundtrip() {
        let mut core = VtCore::new(80, 24, 1_000).expect("libghostty-vt must link");
        assert_eq!((core.cols(), core.rows()), (80, 24));
        core.feed(b"hello world\r\n");
        assert_eq!(core.written(), 13);
        core.feed(b"\x1b]0;my title\x07");
        core.resize(100, 30, 8, 16).expect("resize");
        assert_eq!((core.cols(), core.rows()), (100, 30));
        core.reset();
    }
}
