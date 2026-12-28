//! 桌面端平台适配：给共享 `t3_ui::app::UiHost` 提供本机文件持久化实现。

use t3_client::platform::storage_document::ConnectionCatalogDocument;
use t3_contracts::settings::ClientSettings;
use t3_ui::app::UiHost;
use t3_ui::prefs::UiPrefs;

pub struct DesktopHost;

impl UiHost for DesktopHost {
    fn load_prefs(&self) -> UiPrefs {
        crate::prefs::load()
    }

    fn save_prefs(&self, prefs: &UiPrefs) {
        crate::prefs::save(prefs);
    }

    fn load_catalog(&self) -> ConnectionCatalogDocument {
        crate::environments::load_catalog()
    }

    fn save_catalog(&self, catalog: &ConnectionCatalogDocument) {
        if let Err(error) = crate::environments::save_catalog(catalog) {
            eprintln!("warn: could not save connection catalog: {error}");
        }
    }

    fn load_client_settings(&self) -> ClientSettings {
        crate::environments::load_client_settings()
    }

    fn save_client_settings(&self, settings: &ClientSettings) {
        if let Err(error) = crate::environments::save_client_settings(settings) {
            eprintln!("warn: could not save client settings: {error}");
        }
    }
}
