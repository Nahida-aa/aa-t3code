//! Safe headless `libghostty-vt` core for aa-t3code.
//!
//! The terminal server owns the PTY; this crate only parses output bytes into a VT grid
//! and tracks terminal metadata. All unsafe FFI is confined to `ffi_fns` and `ghostty`.

pub(crate) mod ffi;
#[allow(unsafe_code)]
pub(crate) mod ffi_fns;
pub(crate) mod ghostty;

use crate::ffi::{
    GHOSTTY_CELL_DATA_WIDE, GHOSTTY_RENDER_STATE_DATA_COLS, GHOSTTY_RENDER_STATE_DATA_ROWS,
    GHOSTTY_RENDER_STATE_ROW_CELLS_DATA_BG_COLOR, GHOSTTY_RENDER_STATE_ROW_CELLS_DATA_FG_COLOR,
    GHOSTTY_RENDER_STATE_ROW_CELLS_DATA_GRAPHEMES_LEN, GHOSTTY_RENDER_STATE_ROW_CELLS_DATA_RAW,
    GHOSTTY_RENDER_STATE_ROW_DATA_RAW, GHOSTTY_RENDER_STATE_ROW_DATA_WRAP,
    GHOSTTY_TERMINAL_DATA_CURSOR_X, GHOSTTY_TERMINAL_DATA_CURSOR_Y, GHOSTTY_TERMINAL_DATA_PWD,
    GHOSTTY_TERMINAL_DATA_TITLE, GHOSTTY_TERMINAL_OPT_SCROLLBACK_MAX_BYTES, GhosttyColorRgb,
};
use crate::ghostty::{InputEncoders, OwnedTerminal, RenderScratch};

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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

impl From<GhosttyColorRgb> for Rgb {
    fn from(value: GhosttyColorRgb) -> Self {
        Self {
            r: value.r,
            g: value.g,
            b: value.b,
        }
    }
}

impl From<Rgb> for GhosttyColorRgb {
    fn from(value: Rgb) -> Self {
        Self {
            r: value.r,
            g: value.g,
            b: value.b,
        }
    }
}

/// 终端主题色；前 16 项 ANSI 覆盖 xterm 默认表，其余 240 项保持 Ghostty 默认。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalTheme {
    pub fg: Rgb,
    pub bg: Rgb,
    pub cursor: Rgb,
    pub ansi_base: [Rgb; 16],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CellFlags(pub u16);

impl CellFlags {
    pub const WIDE: Self = Self(1 << 0);
    pub const WIDE_SPACER_TAIL: Self = Self(1 << 1);
    pub const BOLD: Self = Self(1 << 2);
    pub const ITALIC: Self = Self(1 << 3);
    pub const FAINT: Self = Self(1 << 4);
    pub const BLINK: Self = Self(1 << 5);
    pub const INVERSE: Self = Self(1 << 6);
    pub const INVISIBLE: Self = Self(1 << 7);
    pub const STRIKETHROUGH: Self = Self(1 << 8);
    pub const OVERLINE: Self = Self(1 << 9);
    pub const HYPERLINK: Self = Self(1 << 10);

    pub fn contains(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RenderedCell {
    pub grapheme: String,
    pub flags: CellFlags,
    pub fg: Option<Rgb>,
    pub bg: Option<Rgb>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TerminalRow {
    pub cells: Vec<RenderedCell>,
    pub wrapped: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CursorSnapshot {
    pub col: u16,
    pub row: u16,
    pub visible: bool,
    pub blinking: bool,
    pub wide_tail: bool,
    pub password_input: bool,
    pub visual_style: i32,
}

pub use crate::ffi::GhosttyKey as Key;
pub use crate::ffi::{
    GHOSTTY_MODS_ALT as MOD_ALT, GHOSTTY_MODS_CTRL as MOD_CTRL, GHOSTTY_MODS_SHIFT as MOD_SHIFT,
    GHOSTTY_MODS_SUPER as MOD_SUPER,
};
pub type Mods = u16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyAction {
    Release,
    Press,
    Repeat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseAction {
    Press,
    Release,
    Move,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    WheelUp,
    WheelDown,
    WheelLeft,
    WheelRight,
}

#[derive(Clone, Copy, Debug)]
pub struct MouseParams {
    pub columns: u16,
    pub rows: u16,
    pub cell_width: u32,
    pub cell_height: u32,
    pub action: MouseAction,
    pub button: Option<MouseButton>,
    pub mods: Mods,
    pub x_px: f32,
    pub y_px: f32,
}

/// Pure-Rust frame extracted from `libghostty-vt` for Rune canvas rendering.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TerminalSnapshot {
    pub cols: u16,
    pub rows: u16,
    pub cells: Vec<TerminalRow>,
    pub cursor: CursorSnapshot,
    pub fg: Rgb,
    pub bg: Rgb,
    pub cursor_color: Rgb,
    pub palette: Vec<Rgb>,
    pub title: String,
    pub pwd: String,
}

/// VT core: feed server output, resize, reset, and extract renderable snapshots.
pub struct VtCore {
    term: OwnedTerminal,
    render: RenderScratch,
    input: InputEncoders,
    cols: u16,
    rows: u16,
    written: u64,
    overflow: Vec<u8>,
}

impl VtCore {
    pub fn new(cols: u16, rows: u16, scrollback_lines: usize) -> Result<Self, String> {
        let (cols, rows) = (cols.max(1), rows.max(1));
        let term = OwnedTerminal::new(cols, rows)?;
        let render = RenderScratch::new()?;
        let input = InputEncoders::new()?;
        let max_bytes = scrollback_max_bytes(scrollback_lines, cols, rows);
        let max_bytes_i = max_bytes as std::ffi::c_int;
        term.set(
            GHOSTTY_TERMINAL_OPT_SCROLLBACK_MAX_BYTES,
            (&max_bytes_i as *const i32).cast(),
        )?;
        Ok(Self {
            term,
            render,
            input,
            cols,
            rows,
            written: 0,
            overflow: Vec::new(),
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

    /// 同步宿主主题色：默认前景/背景/光标与 16 色 ANSI 基底，其余 240 色沿用 Ghostty 默认表。
    pub fn set_theme(&mut self, theme: &TerminalTheme) {
        let mut palette = ghostty::default_palette();
        for (slot, rgb) in theme.ansi_base.iter().enumerate() {
            palette[slot] = (*rgb).into();
        }
        self.term.apply_theme_colors(
            theme.fg.into(),
            theme.bg.into(),
            theme.cursor.into(),
            &palette,
        );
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

    /// 编码一次按键为要发给 server `terminal.write` 的字节。
    /// `utf8` 传字符文本，`unshifted` 传未按 Shift 时的基础字符（用于 kitty 键盘协议）。
    pub fn encode_key(
        &mut self,
        action: KeyAction,
        key: Key,
        mods: Mods,
        utf8: &str,
        unshifted: Option<char>,
    ) -> Vec<u8> {
        self.input
            .encode_key(&self.term, action, key, mods, utf8, unshifted)
    }

    /// 编码一次鼠标事件为要发给 server `terminal.write` 的字节。
    pub fn encode_mouse(&mut self, params: MouseParams) -> Vec<u8> {
        self.input.encode_mouse(&self.term, params)
    }

    /// Extract a viewport frame. All unsafe calls stay inside `ghostty` helpers.
    pub fn snapshot(&mut self) -> TerminalSnapshot {
        self.render.update(&self.term);
        let colors = ghostty::read_colors(&self.render);
        let cursor_raw = ghostty::read_cursor(&self.render);
        let cols = ghostty::read_u16(&self.render, GHOSTTY_RENDER_STATE_DATA_COLS);
        let rows = ghostty::read_u16(&self.render, GHOSTTY_RENDER_STATE_DATA_ROWS);
        let default_fg = Rgb::from(colors.foreground);

        let mut cells = Vec::with_capacity(usize::from(rows));
        if self.render.rows_iter() {
            while self.render.next_row() {
                let mut wrapped: u8 = 0;
                let mut raw_row: u64 = 0;
                if self
                    .render
                    .row_get(GHOSTTY_RENDER_STATE_ROW_DATA_RAW, &mut raw_row)
                {
                    let _ = ghostty::row_wrap(raw_row, &mut wrapped);
                }
                let _ = self
                    .render
                    .row_get(GHOSTTY_RENDER_STATE_ROW_DATA_WRAP, &mut wrapped);
                let mut row = TerminalRow {
                    wrapped: wrapped != 0,
                    cells: Vec::with_capacity(usize::from(cols)),
                };
                if self.render.open_cells() {
                    while self.render.next_cell() {
                        row.cells
                            .push(extract_cell(&self.render, &mut self.overflow, default_fg));
                    }
                }
                cells.push(row);
            }
        }
        self.render.clean();

        TerminalSnapshot {
            cols,
            rows,
            cells,
            cursor: CursorSnapshot {
                col: cursor_raw.viewport_x,
                row: cursor_raw.viewport_y,
                visible: cursor_raw.visible,
                blinking: cursor_raw.blinking,
                wide_tail: cursor_raw.wide_tail,
                password_input: cursor_raw.password_input,
                visual_style: cursor_raw.visual_style,
            },
            fg: default_fg,
            bg: Rgb::from(colors.background),
            cursor_color: Rgb::from(colors.cursor),
            palette: colors.palette.iter().copied().map(Rgb::from).collect(),
            title: self.title(),
            pwd: self.pwd(),
        }
    }
}

fn extract_cell(render: &RenderScratch, overflow: &mut Vec<u8>, default_fg: Rgb) -> RenderedCell {
    let mut flags = CellFlags(0);
    let mut grapheme_len: u32 = 0;
    let mut raw_cell: u64 = 0;
    let mut wide: i32 = 0;
    if render.cells_get(GHOSTTY_RENDER_STATE_ROW_CELLS_DATA_RAW, &mut raw_cell) {
        let _ = render.cell_get(raw_cell, GHOSTTY_CELL_DATA_WIDE, &mut wide);
    }
    let _ = render.cells_get(
        GHOSTTY_RENDER_STATE_ROW_CELLS_DATA_GRAPHEMES_LEN,
        &mut grapheme_len,
    );
    if wide == 1 {
        flags.insert(CellFlags::WIDE);
    } else if wide == 2 || wide == 3 {
        flags.insert(CellFlags::WIDE_SPACER_TAIL);
    }

    let style = ghostty::read_style(render);
    if style.bold {
        flags.insert(CellFlags::BOLD);
    }
    if style.italic {
        flags.insert(CellFlags::ITALIC);
    }
    if style.faint {
        flags.insert(CellFlags::FAINT);
    }
    if style.blink {
        flags.insert(CellFlags::BLINK);
    }
    if style.inverse {
        flags.insert(CellFlags::INVERSE);
    }
    if style.invisible {
        flags.insert(CellFlags::INVISIBLE);
    }
    if style.strikethrough {
        flags.insert(CellFlags::STRIKETHROUGH);
    }
    if style.overline {
        flags.insert(CellFlags::OVERLINE);
    }
    let colors = ghostty::read_colors(render);
    let _ = ghostty::rgb_style_color(&style.underline_color, &colors);

    let mut fg_rgb = GhosttyColorRgb::default();
    let mut bg_rgb = GhosttyColorRgb::default();
    let has_fg = render.cells_get(GHOSTTY_RENDER_STATE_ROW_CELLS_DATA_FG_COLOR, &mut fg_rgb);
    let has_bg = render.cells_get(GHOSTTY_RENDER_STATE_ROW_CELLS_DATA_BG_COLOR, &mut bg_rgb);
    let mut fg = if has_fg {
        Rgb::from(fg_rgb)
    } else {
        default_fg
    };
    let mut bg = has_bg.then_some(Rgb::from(bg_rgb));
    if flags.contains(CellFlags::INVERSE) {
        let original_bg = bg.unwrap_or(default_fg);
        bg = Some(fg);
        fg = original_bg;
    }

    let grapheme = if grapheme_len > 0 && !flags.contains(CellFlags::WIDE_SPACER_TAIL) {
        let mut small = [0u8; 15];
        ghostty::grapheme_utf8(render, &mut small, overflow).to_owned()
    } else if flags.contains(CellFlags::WIDE_SPACER_TAIL) {
        String::new()
    } else {
        " ".to_owned()
    };

    RenderedCell {
        grapheme,
        flags,
        fg: Some(fg),
        bg,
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
    fn vt_core_snapshot_extracts_grid() {
        let mut core = VtCore::new(20, 5, 1_000).expect("libghostty-vt must link");
        core.feed(b"hello\r\nworld");
        let snap = core.snapshot();
        assert_eq!(snap.cols, 20);
        assert_eq!(snap.rows, 5);
        assert_eq!(snap.cells.len(), 5);
        let text: String = snap.cells[0]
            .cells
            .iter()
            .map(|c| c.grapheme.as_str())
            .collect();
        assert!(text.starts_with("hello"));
        assert_eq!(snap.cursor.row, 1);
        assert_eq!(snap.cursor.col, 5);
        core.resize(30, 10, 8, 16).expect("resize");
        assert_eq!((core.cols(), core.rows()), (30, 10));
        core.reset();
    }

    #[test]
    fn key_and_mouse_encoding_uses_ghostty() {
        let mut core = VtCore::new(20, 5, 100).expect("libghostty-vt must link");
        // Enter with no modifiers should encode as CR.
        let enter = core.encode_key(KeyAction::Press, Key::Enter, 0, "\r", Some('\r'));
        assert_eq!(enter, b"\r");
        // Ctrl+C should encode as ETX.
        let ctrl_c = core.encode_key(KeyAction::Press, Key::C, MOD_CTRL, "c", Some('c'));
        assert_eq!(ctrl_c, b"\x03");
        // Arrow up (application cursor mode off) emits CSI A.
        let up = core.encode_key(KeyAction::Press, Key::ArrowUp, 0, "", None);
        assert_eq!(up, b"\x1b[A");
        // Mouse tracking is off initially, so no mouse bytes are emitted.
        let mouse = core.encode_mouse(MouseParams {
            columns: 20,
            rows: 5,
            cell_width: 8,
            cell_height: 16,
            action: MouseAction::Press,
            button: Some(MouseButton::Left),
            mods: 0,
            x_px: 8.0,
            y_px: 16.0,
        });
        assert!(mouse.is_empty() || mouse.starts_with(b"\x1b["));
    }

    #[test]
    fn set_theme_syncs_default_colors_and_ansi_palette() {
        let mut core = VtCore::new(20, 5, 100).expect("libghostty-vt must link");
        let mut ansi_base = [Rgb::new(0, 0, 0); 16];
        ansi_base[1] = Rgb::new(0xaa, 0x11, 0x22);
        core.set_theme(&TerminalTheme {
            fg: Rgb::new(0x11, 0x22, 0x33),
            bg: Rgb::new(0x44, 0x55, 0x66),
            cursor: Rgb::new(0x77, 0x88, 0x99),
            ansi_base,
        });
        core.feed(b"\x1b[31mred");
        let snap = core.snapshot();
        assert_eq!(snap.fg, Rgb::new(0x11, 0x22, 0x33));
        assert_eq!(snap.bg, Rgb::new(0x44, 0x55, 0x66));
        assert_eq!(snap.cursor_color, Rgb::new(0x77, 0x88, 0x99));
        assert_eq!(snap.palette[1], Rgb::new(0xaa, 0x11, 0x22));
        assert_eq!(snap.palette.len(), 256);
        assert_eq!(snap.cells[0].cells[0].fg, Some(Rgb::new(0xaa, 0x11, 0x22)));
    }
}
