//! Rune 端共享终端视口（`TerminalViewport`）。
//!
//! 对应上游 `ThreadTerminalDrawer.tsx` 导出的 `TerminalViewport` 与 opencode
//! `features/terminal-surface/src/grid/` 的 Rune 渲染路径：消费 `t3_terminal::TerminalSnapshot`
//! 的纯 Rust cell 网格，按行绘制背景、前景 span 与光标；同时供抽屉、右面板、
//! 欢迎页与设置预览复用，保证唯一构造器。

use rune::{Color, El, LineCap, Shape, Span, TextStyle, canvas, col, el, rich};
use t3_shared::theme::Appearance;
use t3_terminal::{CellFlags, Rgb, TerminalSnapshot, TerminalTheme};

use crate::theme::Palette;

const DEFAULT_FONT_SIZE: f32 = 12.0;
const LINE_HEIGHT: f32 = 18.0;
const CHAR_WIDTH: f32 = 7.2;
const PADDING: f32 = 4.0;

/// 上游 `ThreadTerminalDrawer.tsx` 的 `TERMINAL_PALETTES`；其余 240 色由 Ghostty 默认表提供。
const ANSI_LIGHT: [u32; 16] = [
    0x000000, 0xcd3131, 0x107c10, 0x949800, 0x0451a5, 0xbc05bc, 0x0598bc, 0x555555, 0x666666,
    0xcd3131, 0x14ce14, 0xb5ba00, 0x0451a5, 0xbc05bc, 0x0598bc, 0xa5a5a5,
];
const ANSI_DARK: [u32; 16] = [
    0x000000, 0xcd3131, 0x0dbc79, 0xe5e510, 0x2472c8, 0xbc3fbc, 0x11a8cd, 0xe5e5e5, 0x666666,
    0xf14c4c, 0x23d18b, 0xf5f543, 0x3b8eea, 0xd670d6, 0x29b8db, 0xe5e5e5,
];

fn hex_rgb(hex: u32) -> Rgb {
    Rgb::new(
        ((hex >> 16) & 0xff) as u8,
        ((hex >> 8) & 0xff) as u8,
        (hex & 0xff) as u8,
    )
}

fn color_rgb(c: Color) -> Rgb {
    let enc = |v: f32| (rune::color::srgb_encode(v.clamp(0.0, 1.0)) * 255.0).round() as u8;
    Rgb::new(enc(c.r), enc(c.g), enc(c.b))
}

/// 由宿主 UI 色板派生 `VtCore` 主题色（对齐上游 `terminalThemeFromInputs`：
/// 终端背景/前景跟随抽屉背景/前景，光标取强调色，ANSI 16 色按深浅主题切换）。
pub fn terminal_theme_for(palette: &Palette, appearance: Appearance) -> TerminalTheme {
    let ansi = match appearance {
        Appearance::Light => ANSI_LIGHT,
        Appearance::Dark => ANSI_DARK,
    };
    TerminalTheme {
        fg: color_rgb(palette.fg),
        bg: color_rgb(palette.bg),
        cursor: color_rgb(palette.accent),
        ansi_base: ansi.map(hex_rgb),
    }
}

fn to_color(rgb: Rgb) -> Color {
    Color::srgb_u8(rgb.r, rgb.g, rgb.b)
}

/// 把一行 cell 折叠成连续的 `Span`，相邻同色/同字重的 cell 合并以减少 Rune 节点数。
fn row_spans(cells: &[t3_terminal::RenderedCell]) -> (String, Vec<Span>) {
    let mut text = String::new();
    let mut spans: Vec<Span> = Vec::new();
    for cell in cells {
        if cell.flags.contains(CellFlags::INVISIBLE)
            || cell.flags.contains(CellFlags::WIDE_SPACER_TAIL)
        {
            continue;
        }
        let ch = cell.grapheme.chars().next().unwrap_or(' ');
        let start = text.len();
        text.push(ch);
        let end = text.len();
        let color = cell.fg.map(to_color);
        let weight = cell.flags.contains(CellFlags::BOLD).then_some(700.0);
        let italic = cell.flags.contains(CellFlags::ITALIC);
        if let Some(last) = spans.last_mut()
            && last.end as usize == start
            && last.color == color
            && last.weight == weight
            && last.italic == italic
        {
            last.end = end as u32;
        } else {
            let mut sp = Span::new(start, end);
            sp.color = color;
            sp.weight = weight;
            sp.italic = italic;
            spans.push(sp);
        }
    }
    (text, spans)
}

/// 终端视口唯一构造器；`frame` 为 `None` 时显示空画布占位。
pub fn terminal_viewport(frame: Option<&TerminalSnapshot>, key: &str) -> El {
    let Some(frame) = frame else {
        return el()
            .key(key)
            .w_full()
            .h_full()
            .fill(Color::srgb_u8(24, 24, 28));
    };
    let style = TextStyle::new(DEFAULT_FONT_SIZE, 400.0);
    let mut shape = Shape::new();
    let mut rows = Vec::with_capacity(frame.cells.len());

    for (row_idx, row) in frame.cells.iter().enumerate() {
        let y = PADDING + row_idx as f32 * LINE_HEIGHT;
        // 行内非默认背景以 canvas 矩形绘制（cell 背景色很少连续变化，按 cell 逐段）。
        let mut run_start: Option<(u16, Rgb)> = None;
        for (col_idx, cell) in row.cells.iter().enumerate() {
            let bg = cell.bg;
            match (run_start, bg) {
                (Some((start, color)), Some(b)) if color == b => {
                    run_start = Some((start, b));
                }
                (Some((start, color)), _) => {
                    let x = PADDING + f32::from(start) * CHAR_WIDTH;
                    let w = f32::from(col_idx as u16 - start) * CHAR_WIDTH;
                    shape = shape.rect([x, y, w, LINE_HEIGHT], to_color(color));
                    run_start = bg.map(|b| (col_idx as u16, b));
                }
                (None, Some(b)) => run_start = Some((col_idx as u16, b)),
                (None, None) => {}
            }
        }
        if let Some((start, color)) = run_start {
            let x = PADDING + f32::from(start) * CHAR_WIDTH;
            let w = f32::from(row.cells.len() as u16 - start) * CHAR_WIDTH;
            shape = shape.rect([x, y, w, LINE_HEIGHT], to_color(color));
        }

        let (text, spans) = row_spans(&row.cells);
        rows.push(
            el().key(format!("{key}-row-{row_idx}"))
                .absolute(PADDING, y)
                .h(LINE_HEIGHT)
                .child(rich(text, spans).font(style)),
        );
    }

    // 光标以 canvas 竖条/块绘制，避免额外文本节点。
    let cur = frame.cursor;
    let cx = PADDING + f32::from(cur.col) * CHAR_WIDTH;
    let cy = PADDING + f32::from(cur.row) * LINE_HEIGHT;
    if cur.visible {
        let color = to_color(frame.cursor_color);
        shape = match cur.visual_style {
            1 => shape.rect([cx, cy, CHAR_WIDTH, LINE_HEIGHT], color),
            2 => shape.rect([cx, cy + LINE_HEIGHT - 2.0, CHAR_WIDTH, 2.0], color),
            _ => shape.segment([cx, cy], [cx, cy + LINE_HEIGHT], 2.0, LineCap::Butt, color),
        };
    }

    let width = PADDING * 2.0 + f32::from(frame.cols) * CHAR_WIDTH;
    let height = PADDING * 2.0 + f32::from(frame.rows) * LINE_HEIGHT;
    el().key(key)
        .w_full()
        .h_full()
        .fill(to_color(frame.bg))
        .child(
            col()
                .key(format!("{key}-content"))
                .absolute(0.0, 0.0)
                .size(width, height)
                .child(canvas(shape).absolute(0.0, 0.0).size(width, height).inert())
                .children(rows),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use t3_terminal::{RenderedCell, TerminalRow};

    #[test]
    fn row_spans_merges_adjacent_equal_style() {
        let cells = vec![
            RenderedCell {
                grapheme: "a".into(),
                ..Default::default()
            },
            RenderedCell {
                grapheme: "b".into(),
                ..Default::default()
            },
            RenderedCell {
                grapheme: "c".into(),
                fg: Some(Rgb { r: 255, g: 0, b: 0 }),
                ..Default::default()
            },
        ];
        let (text, spans) = row_spans(&cells);
        assert_eq!(text, "abc");
        assert_eq!(spans.len(), 2);
        assert_eq!((spans[0].start, spans[0].end), (0, 2));
        assert_eq!((spans[1].start, spans[1].end), (2, 3));
    }

    #[test]
    fn viewport_builds_without_panic() {
        let frame = TerminalSnapshot {
            cols: 10,
            rows: 2,
            cells: vec![TerminalRow {
                cells: vec![RenderedCell {
                    grapheme: "x".into(),
                    ..Default::default()
                }],
                wrapped: false,
            }],
            ..Default::default()
        };
        let _ = terminal_viewport(Some(&frame), "terminal-viewport");
        let _ = terminal_viewport(None, "terminal-empty");
    }
}
