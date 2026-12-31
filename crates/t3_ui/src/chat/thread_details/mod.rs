//! 线程详情：卡片容器（`card.rs`，对齐 `ThreadDetailsCard.tsx`）与内容面板
//! （`panel.rs`，对齐 `ThreadDetailsPanel.tsx`）。

mod card;
mod panel;

pub(crate) use card::{inline_reserve, is_inline_mode, is_open, thread_details_card, toggle_open};
