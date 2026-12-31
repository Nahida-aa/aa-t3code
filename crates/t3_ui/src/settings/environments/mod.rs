//! Settings → Environments 页面：`This app` 区块 + `Environments` 区块组合。
//!
//! 子模块：`this_app`（本机环境开关与确认弹窗）、`environments`（环境列表/地图/
//! 添加表单/Load balancing/Pull request sharing；地图视图在 `environments/map.rs`）。

#[allow(clippy::module_inception)] // 按约定保留 environments/environments 子模块布局
mod environments;
mod this_app;

#[cfg(test)]
pub(crate) use self::environments::map;
pub(crate) use self::environments::{
    dialogs as env_dialogs, env_more_menu, rename_environment_dialog,
};
pub(crate) use self::this_app::confirm_dialog as local_env_confirm_dialog;
#[cfg(test)]
pub(crate) use self::this_app::{local_env_confirm_copy, local_env_description};
pub use crate::shared::environment_machine_icon::EnvironmentKind;

use super::SETTINGS_PAGE_W;
use rune::{El, col};
use t3_client::connection::catalog::ConnectionCatalogEntry;
use t3_client::connection::model::ConnectionTarget;

use crate::app::AppState;
use crate::settings::info_label;
use crate::theme::Palette;

/// 当前界面的环境 entry 列表：已保存目录条目 + 主环境（PrimaryConnectionTarget）。
/// 与上游一致，primary 不写入 `targets`，只在派生视图里作为第一条连接出现。
pub(crate) fn environment_entries(s: &AppState) -> Vec<ConnectionCatalogEntry> {
    let mut entries = s.env_catalog.entries();
    let current_id = s.server_info.environment_id.as_str();
    if current_id.is_empty()
        || entries
            .iter()
            .any(|e| e.target.environment_id() == current_id)
    {
        return entries;
    }
    let mut primary = ConnectionCatalogEntry::new(
        ConnectionTarget::primary(
            current_id,
            info_label(s),
            t3_protocol::http_base_url(&s.server_url),
            s.server_url.clone(),
        ),
        None,
        s.env_catalog.is_enabled(current_id),
    );
    primary.pinned = s.env_catalog.is_pinned(current_id);
    entries.insert(0, primary);
    entries
}

/// t3code `ConnectionsSettings` 的 `pickedEnvironmentsView`（`"map"` / `"list"`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EnvironmentsView {
    #[default]
    Map,
    List,
}

impl EnvironmentsView {
    pub fn from_pref(value: &str) -> Self {
        match value {
            "list" => Self::List,
            _ => Self::Map,
        }
    }

    pub fn as_pref(self) -> &'static str {
        match self {
            Self::Map => "map",
            Self::List => "list",
        }
    }
}

/// t3code `ConnectionsSettings` 页面：`max-w-4xl` 居中页面 + `This app` 区块 +
/// `Environments` 区块与折叠设置。
pub(crate) fn view(s: &AppState, p: Palette, overlays: &mut Vec<El>) -> El {
    let mut page = col()
        .key("env-page")
        .w(SETTINGS_PAGE_W)
        .gap(32.0)
        .child(self::this_app::section(s, p));
    for section in self::environments::sections(s, p, overlays) {
        page = page.child(section);
    }
    crate::settings::settings_page_container("env-page", page)
}
