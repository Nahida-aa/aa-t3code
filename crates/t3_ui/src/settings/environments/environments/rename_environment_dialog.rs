//! t3code `RenameEnvironmentDialog`：把环境重命名为机器名（同步到 server settings）。
//!
//! 对齐上游规则：只有已连接、且 server 声明 `environmentName` capability 时允许保存；
//! 保存按钮在名称未变化或超过 64 字符时禁用；空名称回退到机器名。

use rune::{El, TextStyle, Tx, col, el, icon, row, text, text_input};
use rune_kit::headless;

use crate::app::{AppState, persist_env_catalog};
use crate::settings::{glass_scrim_alpha, selection_color, send_settings_update};
use crate::theme::{self, Palette, color};
use aa_ui_rune::icons;

/// t3code `ENVIRONMENT_NAME_MAX_LENGTH`（`packages/contracts/src/environment.ts:51`）。
pub(crate) const ENVIRONMENT_NAME_MAX_LENGTH: usize = 64;

pub(crate) const CONNECT_TO_RENAME: &str = "Connect to this environment to rename it.";
pub(crate) const UPDATE_TO_RENAME: &str = "Update T3 Code on this environment to rename it.";

/// 目标环境是否可以重命名：远端/未连接环境与旧版 server 都给出与上游一致的提示。
pub(crate) fn rename_blocked_reason(
    is_current: bool,
    connected: bool,
    supports_environment_name: bool,
) -> Option<&'static str> {
    if !is_current || !connected {
        Some(CONNECT_TO_RENAME)
    } else if !supports_environment_name {
        Some(UPDATE_TO_RENAME)
    } else {
        None
    }
}

/// 保存按钮条件：无阻塞、名称（裁剪后）确实变化、且不超过 64 字符。
pub(crate) fn can_save_rename(current_label: &str, draft: &str, blocked: bool) -> bool {
    if blocked {
        return false;
    }
    let trimmed = draft.trim();
    trimmed != current_label && trimmed.chars().count() <= ENVIRONMENT_NAME_MAX_LENGTH
}

/// 空名称交给 server 使用机器名；本地立即反馈时用 hostname，缺失则保留原名避免空白。
pub(crate) fn resolved_rename_label(trimmed: &str, machine_name: &str, fallback: &str) -> String {
    let trimmed = trimmed.trim();
    if !trimmed.is_empty() {
        return trimmed.to_owned();
    }
    let machine_name = machine_name.trim();
    if !machine_name.is_empty() {
        machine_name.to_owned()
    } else {
        fallback.to_owned()
    }
}

fn target_label(s: &AppState, id: &str) -> Option<String> {
    s.env_catalog
        .targets
        .iter()
        .find(|target| target.environment_id == id)
        .map(|target| target.label.clone())
}

fn blocked_for(s: &AppState, id: &str) -> Option<&'static str> {
    let is_current = id == s.server_info.environment_id;
    rename_blocked_reason(
        is_current,
        s.rx.is_some(),
        s.server_info.environment_name_capability,
    )
}

fn open(s: &mut AppState, environment_id: &str) {
    let Some(label) = target_label(s, environment_id) else {
        return;
    };
    let mut edit = rune::TextEdit::default();
    edit.insert(&label);
    edit.set_caret(label.len());
    s.env_rename_id = Some(environment_id.to_owned());
    s.env_rename = edit;
}

fn close(s: &mut AppState) {
    s.env_rename_id = None;
    s.env_rename.text.clear();
    s.env_rename.set_caret(0);
}

fn submit(s: &mut AppState) {
    let Some(id) = s.env_rename_id.clone() else {
        return;
    };
    let Some(current_label) = target_label(s, &id) else {
        close(s);
        return;
    };
    let blocked = blocked_for(s, &id).is_some();
    let draft = s.env_rename.text.clone();
    if !can_save_rename(&current_label, &draft, blocked) {
        return;
    }
    let trimmed = draft.trim();
    let label = resolved_rename_label(trimmed, &s.server_info.hostname, &current_label);
    if let Some(target) = s
        .env_catalog
        .targets
        .iter_mut()
        .find(|target| target.environment_id == id)
    {
        target.label = label.clone();
    }
    if id == s.server_info.environment_id {
        s.environment_label = Some(label.clone());
    }
    persist_env_catalog(s);
    send_settings_update(
        s,
        serde_json::json!({ "patch": { "environmentName": trimmed } }),
        format!("重命名环境为 {label}…"),
    );
    close(s);
}

fn close_button(p: Palette) -> El {
    row()
        .key("env-rename-close")
        .w(28.0)
        .h(28.0)
        .shrink()
        .radius(6.0)
        .center()
        .hover(p.hover)
        .role("button")
        .label("Close")
        .on_press(|s: &mut AppState, _: &mut Tx| close(s))
        .child(icon(&icons::X, 16.0).color(p.muted))
}

pub(crate) fn dialog(s: &AppState, p: Palette, layer: &mut Vec<El>) {
    let Some(id) = s.env_rename_id.as_deref() else {
        return;
    };
    let Some(current_label) = target_label(s, id) else {
        return;
    };
    let blocked = blocked_for(s, id);
    let can_save = can_save_rename(&current_label, &s.env_rename.text, blocked.is_some());

    let header = row()
        .key("env-rename-header")
        .w_full()
        .px(24.0)
        .py(24.0)
        .gap(12.0)
        .items_start()
        .child(
            text("Rename environment".to_owned())
                .key("env-rename-title")
                .font(theme::ui_font(TextStyle::new(18.0, 600.0), false))
                .color(p.fg)
                .grow(1.0)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
        .child(close_button(p));

    let input = row()
        .key("env-rename-input-row")
        .w_full()
        .h(32.0)
        .px(10.0)
        .radius(6.0)
        .border(1.0, p.input)
        .items_center()
        .opacity(if blocked.is_some() { 0.6 } else { 1.0 })
        .child(
            text_input(&s.env_rename, TextStyle::new(13.0, 400.0))
                .key("env-rename-input")
                .single_line()
                .grow(1.0)
                .min_w(0.0)
                .color(p.fg)
                .placeholder("Machine name", p.muted)
                .label("Name")
                .on_edit(|s: &mut AppState| &mut s.env_rename)
                .on_submit(|s: &mut AppState, _: &mut Tx| submit(s)),
        );

    let mut field = col()
        .key("env-rename-field")
        .w_full()
        .gap(6.0)
        .child(
            text("Name".to_owned())
                .key("env-rename-label")
                .font(theme::ui_font(TextStyle::new(13.0, 500.0), false))
                .color(p.fg)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
        .child(input);
    if let Some(reason) = blocked {
        field = field.child(
            text(reason.to_owned())
                .key("env-rename-blocked")
                .font(theme::ui_font(TextStyle::new(14.0, 400.0), false))
                .color(p.muted)
                .wrap()
                .selectable(true)
                .selection_color(selection_color(p)),
        );
    }

    let body = col()
        .key("env-rename-body")
        .w_full()
        .px(24.0)
        .pb(24.0)
        .child(field);

    let cancel = row()
        .key("env-rename-cancel")
        .h(32.0)
        .px(12.0)
        .radius(8.0)
        .center()
        .border(1.0, p.input)
        .fill(p.selected)
        .hover(p.hover)
        .role("button")
        .label("Cancel")
        .on_press(|s: &mut AppState, _: &mut Tx| close(s))
        .child(
            text("Cancel".to_owned())
                .font(theme::ui_font(TextStyle::new(13.0, 500.0), false))
                .color(p.fg)
                .selectable(true)
                .selection_color(selection_color(p)),
        );

    let save = row()
        .key("env-rename-save")
        .h(32.0)
        .px(12.0)
        .radius(8.0)
        .center()
        .border(1.0, p.accent)
        .fill(if can_save {
            p.accent
        } else {
            p.accent.alpha(0.4)
        })
        .hover(if can_save {
            p.action
        } else {
            p.accent.alpha(0.4)
        })
        .opacity(if can_save { 1.0 } else { 0.5 })
        .role("button")
        .label("Save")
        .on_press(|s: &mut AppState, _: &mut Tx| submit(s))
        .child(
            text("Save".to_owned())
                .font(theme::ui_font(TextStyle::new(13.0, 500.0), false))
                .color(p.action_fg)
                .selectable(true)
                .selection_color(selection_color(p)),
        );

    let footer = row()
        .key("env-rename-footer")
        .w_full()
        .justify_end()
        .gap(8.0)
        .px(24.0)
        .py(16.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], p.border)
        .fill(p.selected)
        .child(cancel)
        .child(save);

    let panel = col()
        .key("env-rename-panel")
        .w(448.0)
        .radius(16.0)
        .border_layout()
        .border(1.0, p.border)
        .clip_rounded(16.0)
        .shadow(24.0, 72.0, color("#000000").alpha(0.9))
        .fill(p.bg)
        .child(header)
        .child(body)
        .child(footer);

    let scrim = el()
        .fill(p.bg.alpha(glass_scrim_alpha(s.glass_opacity)))
        .backdrop_blur(4.0);
    headless::Dialog::new("env-rename-dialog")
        .open(true)
        .modal(true)
        .click_outside(true)
        .label("Rename environment")
        .scrim(scrim)
        .layer_box(col().padding(16.0).center())
        .content(panel)
        .content_key("env-rename-panel")
        .on_close(|s: &mut AppState| close(s))
        .build(layer);
}

/// 从 More actions 菜单打开：供 `environments/mod.rs` 调用。
pub(crate) fn open_from_menu(s: &mut AppState, environment_id: &str) {
    open(s, environment_id);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocked_reason_matches_upstream_connection_and_capability_states() {
        assert_eq!(
            rename_blocked_reason(false, true, true),
            Some(CONNECT_TO_RENAME)
        );
        assert_eq!(
            rename_blocked_reason(true, false, true),
            Some(CONNECT_TO_RENAME)
        );
        assert_eq!(
            rename_blocked_reason(true, true, false),
            Some(UPDATE_TO_RENAME)
        );
        assert_eq!(rename_blocked_reason(true, true, true), None);
    }

    #[test]
    fn save_requires_changed_trimmed_name_within_limit() {
        assert!(!can_save_rename("dev", "dev", false));
        assert!(!can_save_rename("dev", "  dev  ", false));
        assert!(can_save_rename("dev", "workstation", false));
        assert!(can_save_rename("dev", "", false));
        assert!(!can_save_rename("dev", "workstation", true));
        assert!(!can_save_rename("dev", &"a".repeat(65), false));
        assert!(can_save_rename("dev", &"a".repeat(64), false));
    }

    #[test]
    fn empty_rename_uses_machine_name_then_falls_back_to_current_label() {
        assert_eq!(resolved_rename_label("  work  ", "host", "dev"), "work");
        assert_eq!(resolved_rename_label("", "  garuda ", "dev"), "garuda");
        assert_eq!(resolved_rename_label("", "  ", "dev"), "dev");
    }
}
