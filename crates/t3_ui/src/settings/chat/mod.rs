//! Settings → Chat（对齐上游
//! [SettingsPanels.tsx:1345](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/SettingsPanels.tsx:1345)
//! 的 `ChatSettingsPanel`）。
//!
//! 这些字段属于上游 `ClientSettingsSchema`，客户端本地持久化在 `UiPrefs.chat`，
//! 不通过 `server.updateSettings` 写入 server。
//! 页面按上游 `SettingsSection` 拆分为同名子模块，这里只留共享构造与页面组合。

mod activity;
mod composer;
mod file_links;
mod follow_ups;
mod opening_threads;
mod screen_reader;
mod subagents_and_side_chats;

use rune::{El, Tx, col};
use rune_kit::{Select, SelectAppearance, SelectOption, SelectState};

use crate::app::AppState;
use crate::settings::{SETTINGS_PAGE_W, settings_page_container};
use crate::theme::{self, Palette};
use t3_shared::chat_settings::CHAT_SEARCH_TERMS;
use t3_shared::prefs::ChatSettingsPrefs;

/// 上游 `DEFAULT_UNIFIED_SETTINGS` 的 Chat 字段（`ClientSettingsSchema` 默认值）。
/// 用 `'static` 引用以便各段重置按钮闭包捕获。
static DEFAULT_CHAT: std::sync::LazyLock<ChatSettingsPrefs> =
    std::sync::LazyLock::new(ChatSettingsPrefs::default);

pub(super) fn defaults() -> &'static ChatSettingsPrefs {
    &DEFAULT_CHAT
}

/// 所有 Chat Select 的唯一构造器，避免每项重复一遍 `rune_kit::Select` 装配。
#[allow(clippy::too_many_arguments)]
fn chat_select(
    id: &'static str,
    label: &'static str,
    options: &'static [(&'static str, &'static str)],
    current: &str,
    width: f32,
    state: &SelectState,
    access: fn(&mut AppState) -> &mut SelectState,
    on_choose: fn(&mut AppState, &str, &mut Tx),
) -> Select {
    Select::options(
        id,
        options
            .iter()
            .map(|(value, text)| SelectOption::new(*value, *text)),
    )
    .current(Some(current))
    .label(label)
    .appearance(SelectAppearance::Field)
    .width(width)
    .open_state(state, access)
    .on_choose(on_choose)
}

/// Chat Select 下拉列表统一挂到窗口根 layer（与 General → Display 同样的方式）。
pub(crate) fn chat_select_menu(s: &AppState, p: Palette, layer: &mut Vec<El>) {
    let k = theme::kit(&p);
    composer::send_shortcut_select(s).build_overlay(&k, layer);
    follow_ups::select(s).build_overlay(&k, layer);
    subagents_and_side_chats::select(s).build_overlay(&k, layer);
    file_links::select(s).build_overlay(&k, layer);
    activity::select(s).build_overlay(&k, layer);
    screen_reader::select(s).build_overlay(&k, layer);
}

pub(crate) fn view(s: &AppState, p: Palette) -> El {
    settings_page_container(
        "settings-chat-page",
        col()
            .key("settings-chat-page")
            .w(SETTINGS_PAGE_W)
            .gap(32.0)
            .child(composer::section(s, p))
            .child(follow_ups::section(s, p))
            .child(subagents_and_side_chats::section(s, p))
            .child(file_links::section(s, p))
            .child(opening_threads::section(s, p))
            .child(activity::section(s, p))
            .child(screen_reader::section(s, p)),
    )
}

/// 对齐 `settingsSearch.ts` 的 Chat 设置项搜索词，供设置导航过滤使用。
pub(crate) const SEARCH_TERMS: &str = CHAT_SEARCH_TERMS;
