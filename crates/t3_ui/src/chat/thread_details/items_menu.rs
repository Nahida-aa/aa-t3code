//! 上游 `ThreadDetailsItemsMenuItems`：显示项勾选列表与重置逻辑。
//!
//! 详情卡右键菜单与 Settings → Appearance → Interface 共用这一份列表构造器和动作，
//! 避免两处维护同一组 16 个显示项的开关与默认顺序。

use rune::{Align, El, Side, Tx, text};
use rune_kit::{PopupItem, PopupList};
use t3_shared::thread_details::{THREAD_DETAILS_ITEMS, is_visible, set_item_visibility};

use crate::app::{AppState, persist_ui};
use crate::chat::thread_details::card::{
    CHOOSE_KEY, DETAILS_LIST_PADDING, ITEMS_MENU_KEY, POPOVER_KEY, VISIBILITY_KEY, details_divider,
    details_kit, details_label, section,
};
use crate::theme::Theme;

/// 上游 `ThreadDetailsItemsMenuItems` 的 16 个勾选行 + `Reset to default`。
pub(crate) fn items_menu_rows(s: &AppState, theme: &Theme) -> Vec<PopupItem> {
    let mut items = vec![section("items-header", "Show in thread details", theme)];
    for (id, label, _) in THREAD_DETAILS_ITEMS {
        let checked = is_visible(&s.thread_details_prefs.items, id);
        items.push(
            PopupItem::new(format!("toggle-{id}"), *label)
                .label_with(details_label(
                    theme,
                    label,
                    format!("thread-details-item-{id}"),
                ))
                .trailing(
                    text(if checked { "✓" } else { " " }.to_owned()).color(if checked {
                        theme.palette.accent
                    } else {
                        theme.palette.muted
                    }),
                ),
        );
    }
    items.push(details_divider(theme, "items-divider"));
    items.push(
        PopupItem::new("reset", "Reset to default").label_with(details_label(
            theme,
            "Reset to default",
            "thread-details-reset",
        )),
    );
    items
}

/// 上游 `RESET_THREAD_DETAILS_ITEMS` 与勾选切换的唯一实现。
pub(crate) fn choose_items_action(s: &mut AppState, id: &str) {
    if id == "reset" {
        s.thread_details_prefs.items.clear();
        s.thread_details_prefs.order.clear();
    } else if let Some(item_id) = id.strip_prefix("toggle-") {
        let visible = !is_visible(&s.thread_details_prefs.items, item_id);
        set_item_visibility(&mut s.thread_details_prefs.items, item_id, visible);
    }
    persist_ui(s);
}

/// 详情卡上的「Choose what to show」菜单，点击即时切换并持久化到 `UiPrefs`。
pub(crate) fn items_menu(s: &AppState, theme: &Theme, layer: &mut Vec<El>) {
    PopupList::<AppState>::new(ITEMS_MENU_KEY, CHOOSE_KEY)
        .anchored(CHOOSE_KEY, Side::Bottom, Align::End, 4.0)
        .width(320.0)
        .max_height(440.0)
        .padding(DETAILS_LIST_PADDING)
        .open(true)
        .label("Show in thread details")
        .items(items_menu_rows(s, theme))
        .exclude_dismiss_key(POPOVER_KEY)
        .exclude_dismiss_key(VISIBILITY_KEY)
        .on_choose(|s: &mut AppState, id: &str, _: &mut Tx| choose_items_action(s, id))
        .on_close(|s: &mut AppState| {
            s.thread_details_items_open = false;
        })
        .build(&details_kit(theme), layer);
}
