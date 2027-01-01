//! Settings → Appearance → Typography：上游 `TypographySettings.tsx` 的
//! `SimpleFontRows`（Interface font + Monospace font）与 `FontSettingsGroup`
//! （Separate fonts 开启时四行），每行合并字体族输入与字号下拉，并附预览、
//! `SettingResetButton` 和末尾 `Advanced` 折叠行。

use rune::tok::type_;
use rune::{
    Color, El, Family, Key, KeyEvent, TextStyle, Tx, col, row, text as text_el, text_input,
};

use crate::app::{
    AppState, discard_font_draft, flush_font_draft, font_family_saved, persist_ui,
    set_interface_font_size,
};
use crate::settings::{SettingsSection, advanced_settings_row, settings_row_with_reset};
use crate::theme::{self, Palette};
use rune_kit::{
    Combobox, ComboboxOption, ComboboxState, ControlSize, Select, SelectAppearance, SelectOption,
    SelectState, Switch,
};

use super::font_picker::{is_in_catalog, picker_options};

/// 上游 `TypographySection` 的字体配置槽位：
/// 简单模式只有 Interface / Monospace 两行；高级模式拆为四行。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FontFamilySlot {
    Interface,
    Monospace,
    Prompt,
    Code,
    Terminal,
}

impl FontFamilySlot {
    fn index(self) -> usize {
        match self {
            Self::Interface => 0,
            Self::Prompt => 1,
            Self::Monospace | Self::Code => 2,
            Self::Terminal => 4,
        }
    }
}

/// 上游 `FontFamilySettingsRow` 的一行规格，字体族与字号在同一个控件组内。
struct FontRowSpec {
    slot: usize,
    require_monospace: bool,
    key: &'static str,
    title: &'static str,
    description: &'static str,
    reset_label: &'static str,
    size_label: &'static str,
    size_min: u8,
    size_max: u8,
    size_default: u8,
    family: fn(&AppState) -> &str,
    family_edit: fn(&AppState) -> &rune::TextEdit,
    family_edit_mut: fn(&mut AppState) -> &mut rune::TextEdit,
    size: fn(&AppState) -> u8,
    size_select: fn(&AppState) -> &SelectState,
    size_select_mut: fn(&mut AppState) -> &mut SelectState,
    apply_family: fn(&mut AppState, String),
    apply_size: fn(&mut AppState, u8),
    reset: fn(&mut AppState),
    style: fn() -> TextStyle,
}

fn interface_spec() -> FontRowSpec {
    FontRowSpec {
        slot: 0,
        require_monospace: false,
        key: "typography-interface-font",
        title: "Interface font",
        description: "Everything outside code blocks and the terminal.",
        reset_label: "Reset interface font to default",
        size_label: "Interface font size",
        size_min: crate::prefs::MIN_INTERFACE_FONT_SIZE,
        size_max: crate::prefs::MAX_INTERFACE_FONT_SIZE,
        size_default: crate::prefs::DEFAULT_INTERFACE_FONT_SIZE,
        family: |s| &s.font_family_sans,
        family_edit: |s| &s.font_family_sans_edit,
        family_edit_mut: |s| &mut s.font_family_sans_edit,
        size: |s| s.interface_font_size,
        size_select: |s| &s.typography_interface_size_select,
        size_select_mut: |s| &mut s.typography_interface_size_select,
        apply_family: |s, v| s.font_family_sans = v,
        apply_size: set_interface_font_size,
        reset: |s| {
            s.font_family_sans.clear();
            s.font_family_sans_edit.text.clear();
            set_interface_font_size(s, crate::prefs::DEFAULT_INTERFACE_FONT_SIZE);
        },
        style: || theme::ui_font(type_::BODY, false),
    }
}

fn prompt_spec() -> FontRowSpec {
    FontRowSpec {
        slot: 1,
        require_monospace: false,
        key: "typography-prompt-font",
        title: "Prompt font",
        description: "Only the box you write prompts in. Mono works well here.",
        reset_label: "Reset prompt font to default",
        size_label: "Prompt font size",
        size_min: 12,
        size_max: 20,
        size_default: 14,
        family: |s| &s.font_family_prompt,
        family_edit: |s| &s.font_family_prompt_edit,
        family_edit_mut: |s| &mut s.font_family_prompt_edit,
        size: |s| s.font_size_prompt,
        size_select: |s| &s.typography_prompt_size_select,
        size_select_mut: |s| &mut s.typography_prompt_size_select,
        apply_family: |s, v| s.font_family_prompt = v,
        apply_size: |s, v| {
            s.font_size_prompt = v.clamp(12, 20);
            persist_ui(s);
        },
        reset: |s| {
            s.font_family_prompt.clear();
            s.font_family_prompt_edit.text.clear();
            s.font_size_prompt = 14;
            persist_ui(s);
        },
        style: || theme::ui_font_slot(type_::BODY, theme::FontSlot::Prompt),
    }
}

fn code_spec(advanced: bool) -> FontRowSpec {
    FontRowSpec {
        slot: 2,
        require_monospace: true,
        key: "typography-code-font",
        title: if advanced {
            "Code font"
        } else {
            "Monospace font"
        },
        description: if advanced {
            "Code blocks, diffs, and file previews."
        } else {
            "Code blocks, diffs, file previews, and the terminal."
        },
        reset_label: if advanced {
            "Reset code font to default"
        } else {
            "Reset monospace font to default"
        },
        size_label: "Code font size",
        size_min: 10,
        size_max: 18,
        size_default: 13,
        family: |s| &s.font_family_code,
        family_edit: |s| &s.font_family_code_edit,
        family_edit_mut: |s| &mut s.font_family_code_edit,
        size: |s| s.font_size_code,
        size_select: |s| &s.typography_code_size_select,
        size_select_mut: |s| &mut s.typography_code_size_select,
        apply_family: |s, v| s.font_family_code = v,
        apply_size: |s, v| {
            s.font_size_code = v.clamp(10, 18);
            persist_ui(s);
        },
        reset: |s| {
            s.font_family_code.clear();
            s.font_family_code_edit.text.clear();
            s.font_size_code = 13;
            persist_ui(s);
        },
        style: || theme::ui_font(type_::BODY, true),
    }
}

fn terminal_spec() -> FontRowSpec {
    FontRowSpec {
        slot: 4,
        require_monospace: true,
        key: "typography-terminal-font",
        title: "Terminal font",
        description: "Terminal output, independent from code blocks and diffs.",
        reset_label: "Reset terminal font to default",
        size_label: "Terminal font size",
        size_min: 8,
        size_max: 20,
        size_default: 12,
        family: |s| &s.font_family_terminal,
        family_edit: |s| &s.font_family_terminal_edit,
        family_edit_mut: |s| &mut s.font_family_terminal_edit,
        size: |s| s.font_size_terminal,
        size_select: |s| &s.typography_terminal_size_select,
        size_select_mut: |s| &mut s.typography_terminal_size_select,
        apply_family: |s, v| s.font_family_terminal = v,
        apply_size: |s, v| {
            s.font_size_terminal = v.clamp(8, 20);
            persist_ui(s);
        },
        reset: |s| {
            s.font_family_terminal.clear();
            s.font_family_terminal_edit.text.clear();
            s.font_size_terminal = 12;
            persist_ui(s);
        },
        style: || theme::ui_font_slot(type_::BODY, theme::FontSlot::Terminal),
    }
}

/// 上游 `SelectTrigger`：`w-22`（88pt）、显示 `{px} px`，
/// 选项为 `min..=max` 的整数（`settings.min` / `settings.max` 校验）。
fn size_select(s: &AppState, spec: &FontRowSpec, p: Palette, overlays: &mut Vec<El>) -> El {
    let options: Vec<SelectOption> = (spec.size_min..=spec.size_max)
        .map(|px| SelectOption::new(px.to_string(), format!("{px} px")))
        .collect();
    let current = (spec.size)(s).to_string();
    let apply = spec.apply_size;
    Select::options(format!("{}-size", spec.key), options)
        .current(Some(current.as_str()))
        .label(spec.size_label)
        .appearance(SelectAppearance::Field)
        .control_size(ControlSize::Small)
        .width(88.0)
        .max_height(300.0)
        .open_state((spec.size_select)(s), spec.size_select_mut)
        .on_choose(move |s: &mut AppState, id: &str, _: &mut Tx| {
            if let Ok(px) = id.parse::<u8>() {
                apply(s, px);
            }
        })
        .build(&theme::kit(&p), overlays)
}

/// 上游 `onKeyDown` 的 Escape 拦截：仅在草稿与已保存值不同（或未 settle 且文本不同）时
/// 丢弃草稿并阻止 Escape 冒泡关闭设置页。
fn escape_guard(s: &mut AppState, ev: &KeyEvent, _tx: &mut Tx, slot: usize) -> bool {
    if ev.key != Key::Escape {
        return false;
    }
    let saved = font_family_saved(s, slot);
    let draft = &s.font_drafts[slot];
    let trimmed = draft.text.trim();
    let should_intercept =
        (!trimmed.is_empty() && trimmed != saved) || (!draft.dirty && draft.text != saved);
    if !should_intercept {
        return false;
    }
    discard_font_draft(s, slot);
    true
}

/// 字体族自由文本输入（枚举不可用或当前为自定义值时的回退路径）。
/// 对齐上游 `Input`：`maxLength=200`、`aria-invalid`、400ms 防抖、blur/Enter 提交、Escape 丢弃。
fn family_text_input(s: &AppState, spec: &FontRowSpec, p: Palette, default_label: &str) -> El {
    let slot = spec.slot;
    let saved = (spec.family)(s).to_owned();
    let invalid = s.font_drafts[slot].is_pending(&saved);
    let edit_access = spec.family_edit_mut;
    let key = spec.key;
    text_input((spec.family_edit)(s), (spec.style)())
        .key(format!("{key}-family-input"))
        .single_line()
        .w(176.0)
        .h(28.0)
        .px(8.0)
        .radius(6.0)
        .border(1.0, if invalid { p.destructive } else { p.input })
        .color(p.fg)
        .max_len(200)
        .placeholder(default_label, p.icon_muted)
        .label(format!("{} family", spec.title))
        .invalid(invalid)
        .on_edit(move |s: &mut AppState| {
            s.typography_font_error = None;
            let edit = edit_access(s);
            let text = edit.text.clone();
            // `on_edit` 不提供 Tx；把截止时间存进草稿，`poll` 用 `wake_after_key` 武装定时器。
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs_f64())
                .unwrap_or(0.0);
            s.font_drafts[slot].edit(text, &saved, now);
            edit_access(s)
        })
        .on_submit(move |s: &mut AppState, _tx: &mut Tx| {
            flush_font_draft(s, slot);
        })
        .on_focus_change(move |s: &mut AppState, focused: bool, _tx: &mut Tx| {
            if !focused {
                flush_font_draft(s, slot);
            }
        })
        .on_key_preview(move |s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
            escape_guard(s, ev, tx, slot)
        })
}

/// 上游 `useFontDefaultFamilies` 的默认族标签：Prompt 行跟随当前 Interface 字体，
/// 其余行取第一个已安装的上游默认字体名，找不到时回退 `System default` / `System monospace`。
fn default_family_label<'a>(s: &'a AppState, spec: &FontRowSpec) -> &'a str {
    if spec.slot == 1 && !s.font_family_sans.trim().is_empty() {
        return s.font_family_sans.trim();
    }
    super::font_picker::resolve_default_family(s.font_catalog.as_deref(), spec.require_monospace)
        .unwrap_or(if spec.require_monospace {
            "System monospace"
        } else {
            "System default"
        })
}

/// 上游 `FontFamilyPicker`：已安装字体族 Combobox，每项按自身字体渲染。
fn family_combobox(s: &AppState, spec: &FontRowSpec, p: Palette, overlays: &mut Vec<El>) -> El {
    let catalog = s
        .font_catalog
        .as_deref()
        .expect("combobox requires catalog");
    let default_label = super::font_picker::resolve_default_family(
        s.font_catalog.as_deref(),
        spec.require_monospace,
    )
    .unwrap_or(if spec.require_monospace {
        "System monospace"
    } else {
        "System default"
    });
    let triples = picker_options(catalog, default_label, spec.require_monospace);
    let options: Vec<ComboboxOption> = triples
        .iter()
        .map(|(id, label, enabled)| {
            ComboboxOption::new(id.clone(), label.clone()).disabled(!enabled)
        })
        .collect();
    let saved = (spec.family)(s).to_owned();
    let state = &s.font_picker_states[spec.slot];
    let access: fn(&mut AppState) -> &mut ComboboxState = match spec.slot {
        0 => |s| &mut s.font_picker_states[0],
        1 => |s| &mut s.font_picker_states[1],
        2 => |s| &mut s.font_picker_states[2],
        3 => |s| &mut s.font_picker_states[3],
        4 => |s| &mut s.font_picker_states[4],
        _ => unreachable!(),
    };
    let apply = spec.apply_family;
    let slot = spec.slot;
    let require_mono = spec.require_monospace;
    let catalog_arc = s.font_catalog.clone();
    let base_style = (spec.style)();
    let k = theme::kit(&p);
    let combo = Combobox::new(
        format!("{}-family-picker", spec.key),
        state,
        &options,
        access,
    )
    .label(spec.title)
    .current(Some(saved.as_str()))
    .current_label(Some(if saved.trim().is_empty() {
        default_label
    } else {
        saved.as_str()
    }))
    .placeholder(default_label)
    .width(176.0)
    .max_height(288.0)
    .show_check(true)
    .render_option(move |option, _selected| {
        let family = Family::try_intern(&option.label).unwrap_or(Family::Sans);
        let mut el = row().w_full().gap(8.0).items_center().child(
            text_el(option.label.clone())
                .font(TextStyle {
                    family,
                    ..base_style
                })
                .color(p.fg)
                .truncate(),
        );
        // 上游 `FontFamilyPicker` 默认项右侧的 `default` 小字徽标。
        if option.id.is_empty() {
            el = el.child(
                text_el("default".to_owned())
                    .font(theme::ui_font(type_::LABEL, false))
                    .color(p.icon_muted),
            );
        }
        el
    })
    .on_choose(move |s: &mut AppState, id: &str, _tx: &mut Tx| {
        // 上游 `FontFamilyPicker::handlePick`：非等宽字体弹 toast 拒绝并保留原值。
        if require_mono
            && !id.is_empty()
            && !catalog_arc.as_deref().is_some_and(|c| c.is_monospace(id))
        {
            s.typography_font_error = Some(id.to_owned());
            return;
        }
        s.typography_font_error = None;
        (apply)(s, id.to_owned());
        s.font_drafts[slot].adopt(id);
        persist_ui(s);
    });
    combo.build(&k, overlays)
}

/// 上游 `FontFamilySettingsRow`：同一行内左侧字体族选择/输入（176pt）+ 右侧字号下拉（88pt）。
pub(crate) fn font_family_row(
    s: &AppState,
    slot: FontFamilySlot,
    p: Palette,
    overlays: &mut Vec<El>,
) -> El {
    let spec = match slot {
        FontFamilySlot::Interface => interface_spec(),
        FontFamilySlot::Monospace => code_spec(false),
        FontFamilySlot::Prompt => prompt_spec(),
        FontFamilySlot::Code => code_spec(true),
        FontFamilySlot::Terminal => terminal_spec(),
    };
    let saved = (spec.family)(s).to_owned();
    let default_label = default_family_label(s, &spec);
    let use_combobox = s
        .font_catalog
        .as_deref()
        .is_some_and(|catalog| is_in_catalog(&saved, catalog, default_label));
    let family_control = if use_combobox {
        family_combobox(s, &spec, p, overlays)
    } else {
        family_text_input(s, &spec, p, default_label)
    };
    let control = row()
        .gap(8.0)
        .items_center()
        .child(family_control)
        .child(size_select(s, &spec, p, overlays));
    let is_default = saved.trim().is_empty() && (spec.size)(s) == spec.size_default;
    settings_row_with_reset(
        spec.key,
        spec.title,
        spec.description,
        control,
        is_default,
        spec.reset_label,
        p,
        move |s: &mut AppState, _: &mut Tx| {
            (spec.reset)(s);
            s.font_drafts[slot.index()].adopt("");
            persist_ui(s);
        },
    )
}

/// 上游 `SettingsFontPreviews.tsx` 的字体预览：按对应槽位字体与字号渲染一行示例文本。
fn preview_line(label: &str, size: f32, style: TextStyle, color: Color) -> El {
    text_el(label.to_owned())
        .font(TextStyle { size, ..style })
        .color(color)
        .wrap()
}

fn preview_box(p: Palette, lines: Vec<El>) -> El {
    col()
        .w_full()
        .gap(4.0)
        .px(12.0)
        .py(8.0)
        .radius(8.0)
        .border(1.0, p.border)
        .fill(p.card)
        .children(lines)
}

/// 上游 `SettingsFontPreviews.tsx` `PROMPT_PREVIEW_TEXT`。
const PROMPT_PREVIEW_TEXT: &str = "Use $frontend-design to fix the flaky test in [surface.test.ts](apps/web/src/terminal/ghostty/surface.test.ts) and align the header with [SettingsPanels.tsx](apps/web/src/components/settings/SettingsPanels.tsx) before shipping.";

/// 上游 `SettingsFontPreviews.tsx` `DIFF_PREVIEW_PATCH`。
const DIFF_PREVIEW_PATCH: &str = "diff --git a/src/formatUser.ts b/src/formatUser.ts\n--- a/src/formatUser.ts\n+++ b/src/formatUser.ts\n@@ -1,3 +1,3 @@\n export function formatUser(user: User) {\n-  return user.name.toUpperCase();\n+  return `${user.name} <${user.email}>`; // 0O 1lI\n }";

/// 上游 `SettingsFontPreviews.tsx` `TERMINAL_PREVIEW_TRANSCRIPT`（去除 ANSI 转义后的可见文本）。
const TERMINAL_PREVIEW_TEXT: &str = "→ t3code git:(main) ✗ vpr dev\n\n  VITE v7.1.1  ready in 1.24s\n\n  →  Local:    http://127.0.0.1:5173/\n  →  Network:  http://192.168.1.24:5173/\n\n  ✓ 85 passed   △ 2 warnings   ✗ 0 failed\n\n  READY watching for changes, press q to quit\n\n→ t3code git:(main) ✗ ";

fn prompt_preview(p: Palette) -> El {
    // 简单模式下 `--font-size-prompt` = `var(--text-sm)` = 14px，
    // composer 字体回退 `var(--font-sans)`。
    preview_box(
        p,
        vec![preview_line(
            PROMPT_PREVIEW_TEXT,
            14.0,
            theme::ui_font(type_::BODY, false),
            p.fg,
        )],
    )
}

fn code_preview(s: &AppState, p: Palette) -> El {
    let size = s.font_size_code as f32;
    let style = theme::code_font_style(type_::BODY, s.font_size_code);
    let lines = DIFF_PREVIEW_PATCH
        .lines()
        .map(|line| {
            let color = if line.starts_with('+') && !line.starts_with("+++") {
                p.success
            } else if line.starts_with('-') && !line.starts_with("---") {
                p.destructive
            } else if line.starts_with("@@") {
                p.accent
            } else {
                p.fg
            };
            preview_line(line, size, style, color)
        })
        .collect();
    preview_box(p, lines)
}

fn terminal_preview(s: &AppState, p: Palette) -> El {
    // 简单模式：`resolveTerminalFontPreference / SizePreference({ advanced: false })`
    // 均取 code 的字体与字号。
    let size = s.font_size_code as f32;
    let style = theme::code_font_style(type_::BODY, s.font_size_code);
    preview_box(
        p,
        TERMINAL_PREVIEW_TEXT
            .lines()
            .map(|line| preview_line(line, size, style, p.fg))
            .collect(),
    )
}

/// 带预览的字体行：上游 `FontFamilySettingsRow` 的 `preview` 子节点位于行下方。
fn row_with_preview(row: El, preview: El) -> El {
    col().w_full().gap(8.0).child(row).child(preview)
}

/// 上游 `settingsSearch.ts` `isAdvancedTypographyTarget`：
/// 搜索命中 Prompt / Terminal 字体时自动打开并持久化 `t3code:typography-advanced`。
pub(crate) fn is_advanced_typography_query(query: &str) -> bool {
    let q = query.trim().to_lowercase();
    q.contains("prompt font")
        || q.contains("prompt-font")
        || q.contains("terminal font")
        || q.contains("terminal-font")
        || (q.contains("prompt") && q.contains("font"))
        || (q.contains("terminal") && q.contains("font"))
}

/// 上游 `AdvancedSettings` 的 `targetIds`：命中 Separate fonts / Font smoothing 时展开 Advanced 折叠。
pub(crate) fn is_advanced_settings_query(query: &str) -> bool {
    let q = query.trim().to_lowercase();
    q.contains("separate fonts")
        || q.contains("separate-fonts")
        || q.contains("font smoothing")
        || q.contains("font-smoothing")
        || (q.contains("grayscale") && q.contains("macos"))
}

/// 搜索框编辑时联动 Advanced 折叠态（对应 `revealSettingsSearchTarget` + `AdvancedSettings`）。
pub(crate) fn reveal_advanced_for_search(s: &mut AppState) {
    if is_advanced_typography_query(&s.settings_search.text) {
        s.typography_advanced_open = true;
        s.separate_fonts = true;
        persist_ui(s);
    } else if is_advanced_settings_query(&s.settings_search.text) {
        s.typography_advanced_open = true;
    }
}

pub(crate) fn section(s: &AppState, p: Palette, overlays: &mut Vec<El>) -> El {
    let k = theme::kit(&p);
    let mut rows = Vec::new();
    if s.separate_fonts {
        // 上游 `FontSettingsGroup`：四行，无预览。
        rows.push(font_family_row(s, FontFamilySlot::Interface, p, overlays));
        rows.push(font_family_row(s, FontFamilySlot::Prompt, p, overlays));
        rows.push(font_family_row(s, FontFamilySlot::Code, p, overlays));
        rows.push(font_family_row(s, FontFamilySlot::Terminal, p, overlays));
    } else {
        // 上游 `SimpleFontRows`：Interface + Monospace 两行，附三张独立预览卡片。
        rows.push(row_with_preview(
            font_family_row(s, FontFamilySlot::Interface, p, overlays),
            prompt_preview(p),
        ));
        rows.push(row_with_preview(
            font_family_row(s, FontFamilySlot::Monospace, p, overlays),
            col()
                .w_full()
                .gap(8.0)
                .child(code_preview(s, p))
                .child(terminal_preview(s, p)),
        ));
    }
    rows.push(settings_row_with_reset(
        "typography-word-wrap",
        "",
        "Wrap long lines in code blocks, diffs, and file previews by default.",
        Switch::new(s.word_wrap)
            .key("typography-word-wrap-switch")
            .label("Wrap code, diffs, and file previews by default")
            .hide_label()
            .control_size(ControlSize::Small)
            .track_on_color(p.action)
            .on_toggle_tx(|s: &mut AppState, _: &mut Tx| {
                s.word_wrap = !s.word_wrap;
                persist_ui(s);
            })
            .build(&k),
        s.word_wrap == crate::prefs::DEFAULT_WORD_WRAP,
        "Reset word wrapping to default",
        p,
        |s: &mut AppState, _: &mut Tx| {
            s.word_wrap = crate::prefs::DEFAULT_WORD_WRAP;
            persist_ui(s);
        },
    ));
    // 上游 `AdvancedSettings`：Separate fonts + FontSmoothing(macOS only)，默认折叠。
    let advanced_body = if s.typography_advanced_open {
        let body = col().w_full().child(crate::settings::settings_row_with_title_actions(
            "typography-separate-fonts",
            "",
            "Set the prompt, code, and terminal fonts separately instead of one monospace font.",
            Vec::new(),
            Some(
                Switch::new(s.separate_fonts)
                    .key("typography-separate-fonts-switch")
                    .label("Separate fonts")
                    .hide_label()
                    .control_size(ControlSize::Small)
                    .track_on_color(p.action)
                    .on_toggle_tx(|s: &mut AppState, _: &mut Tx| {
                        s.separate_fonts = !s.separate_fonts;
                        persist_ui(s);
                    })
                    .build(&k),
            ),
            p,
        ));
        #[cfg(target_os = "macos")]
        let body = body.child(settings_row_with_reset(
            "typography-font-smoothing",
            "Font smoothing",
            "Use thinner grayscale text smoothing instead of the macOS default.",
            Switch::new(s.font_smoothing)
                .key("typography-font-smoothing-switch")
                .label("Font smoothing")
                .hide_label()
                .control_size(ControlSize::Small)
                .track_on_color(p.action)
                .on_toggle_tx(|s: &mut AppState, _: &mut Tx| {
                    s.font_smoothing = !s.font_smoothing;
                    persist_ui(s);
                })
                .build(&k),
            s.font_smoothing == crate::prefs::DEFAULT_FONT_SMOOTHING,
            "Reset font smoothing to default",
            p,
            |s: &mut AppState, _: &mut Tx| {
                s.font_smoothing = crate::prefs::DEFAULT_FONT_SMOOTHING;
                persist_ui(s);
            },
        ));
        Some(body)
    } else {
        None
    };
    rows.push(advanced_settings_row(
        "typography-advanced",
        "Advanced",
        s.typography_advanced_hover,
        p,
        |s: &mut AppState, _: &mut Tx| {
            s.typography_advanced_open = !s.typography_advanced_open;
        },
        |s: &mut AppState, hovered: bool, tx: &mut Tx| {
            s.typography_advanced_hover = hovered;
            tx.request_poll();
        },
        advanced_body,
    ));
    // 上游 `FontFamilyPicker::handlePick` 的非等宽错误 toast（行内 alert 呈现）。
    if let Some(font) = &s.typography_font_error {
        rows.push(
            row()
                .key("typography-font-error")
                .w_full()
                .px(16.0)
                .py(8.0)
                .gap(8.0)
                .items_center()
                .role("alert")
                .child(
                    text_el(format!("\"{font}\" isn't monospace"))
                        .font(theme::ui_font(type_::BODY, false))
                        .color(p.destructive),
                )
                .child(
                    text_el(
                        "Code and terminal need a fixed-width font, so the current font was kept."
                            .to_owned(),
                    )
                    .font(theme::ui_font(type_::LABEL, false))
                    .color(p.muted)
                    .wrap(),
                ),
        );
    }
    SettingsSection::new("appearance-typography-section", "Typography")
        .rows(rows)
        .build(&k)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advanced_typography_search_queries_match_upstream_targets() {
        assert!(is_advanced_typography_query("Prompt font"));
        assert!(is_advanced_typography_query("prompt-font"));
        assert!(is_advanced_typography_query("terminal font"));
        assert!(is_advanced_typography_query("Terminal font size"));
        assert!(!is_advanced_typography_query("Interface font"));
        assert!(!is_advanced_typography_query("Word wrap"));

        assert!(is_advanced_settings_query("Separate fonts"));
        assert!(is_advanced_settings_query("font-smoothing"));
        assert!(is_advanced_settings_query("grayscale macos"));
        assert!(!is_advanced_settings_query("font"));
    }

    #[test]
    fn preview_text_matches_upstream_copy() {
        assert!(PROMPT_PREVIEW_TEXT.starts_with("Use $frontend-design to fix the flaky test"));
        assert!(PROMPT_PREVIEW_TEXT.contains("[surface.test.ts]("));
        assert!(DIFF_PREVIEW_PATCH.contains("return `${user.name} <${user.email}>`; // 0O 1lI"));
        assert!(TERMINAL_PREVIEW_TEXT.contains("VITE v7.1.1  ready in 1.24s"));
    }
}
