//! 线程详情：卡片容器（`card.rs`，对齐 `ThreadDetailsCard.tsx`）、内容面板
//! （`panel.rs`，对齐 `ThreadDetailsPanel.tsx`）与显示项勾选菜单（`items_menu.rs`，
//! 对齐 `ThreadDetailsItemsMenuItems`）。

mod card;
mod items_menu;
mod panel;

pub(crate) use card::{
    details_kit, inline_reserve, is_inline_mode, is_open, thread_details_card, toggle_open,
};
pub(crate) use items_menu::{choose_items_action, items_menu_rows};
