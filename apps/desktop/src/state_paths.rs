//! 状态目录解析，对齐 t3code `apps/desktop/src/app/DesktopStatePaths.ts`：
//! `baseDir = $T3CODE_HOME`（支持 `~`）或 `~/.t3`，`stateDir = baseDir/dev`（未配置
//! `T3CODE_HOME` 的 debug 开发构建）或 `baseDir/userdata`。
//!
//! `AA_T3CODE_STATE` 保留为整目录覆盖入口，供自动化测试/隔离环境使用。
//! 本模块是当前 Rune 桌面客户端（`apps/desktop`）的私有平台适配；项目后续的 web / mobile /
//! CLI 客户端各自实现平台持久化，不直接依赖这里的本地目录规则。共享层（`crates/t3_client`）
//! 只提供持久化文档结构，不读取 `HOME` 或环境变量。

use std::path::{Path, PathBuf};

pub const CONNECTION_CATALOG_FILE_NAME: &str = "connection-catalog.json";
pub const CLIENT_SETTINGS_FILE_NAME: &str = "client-settings.json";
pub const UI_PREFS_FILE_NAME: &str = "ui.json";

fn normalize_configured(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

/// 对齐 `resolveDesktopBaseDir`：默认 `$HOME/.t3`，配置了 `T3CODE_HOME` 时以其为准并展开 `~`。
pub fn resolve_base_dir(home: Option<&Path>, t3_home: Option<&str>) -> Option<PathBuf> {
    match normalize_configured(t3_home) {
        Some("~") => home.map(Path::to_path_buf),
        Some(path) if path.starts_with("~/") || path.starts_with("~\\") => {
            home.map(|home| home.join(&path[2..]))
        }
        Some(path) => Some(PathBuf::from(path)),
        None => home.map(|home| home.join(".t3")),
    }
}

/// 对齐 `resolveDesktopStateDir`：显式配置 `T3CODE_HOME` 时不再区分 dev 子目录。
pub fn resolve_state_dir(
    base_dir: &Path,
    configured_t3_home: bool,
    is_development: bool,
) -> PathBuf {
    let use_dev_subdir = is_development && !configured_t3_home;
    base_dir.join(if use_dev_subdir { "dev" } else { "userdata" })
}

/// 纯函数版本：`direct_state`（`AA_T3CODE_STATE`）优先，其次按上游 baseDir/stateDir 规则解析。
pub fn resolve_state_dir_from(
    direct_state: Option<&Path>,
    home: Option<&Path>,
    t3_home: Option<&str>,
    is_development: bool,
) -> Option<PathBuf> {
    if let Some(dir) = direct_state {
        return Some(dir.to_path_buf());
    }
    let configured = normalize_configured(t3_home);
    let base_dir = resolve_base_dir(home, configured)?;
    Some(resolve_state_dir(
        &base_dir,
        configured.is_some(),
        is_development,
    ))
}

/// 当前进程的状态目录；无 HOME 且无覆盖时为 `None`。
pub fn state_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    let t3_home = std::env::var("T3CODE_HOME").ok();
    let direct_state = std::env::var_os("AA_T3CODE_STATE")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    resolve_state_dir_from(
        direct_state.as_deref(),
        home.as_deref(),
        t3_home.as_deref(),
        cfg!(debug_assertions),
    )
}

/// 状态目录下的单个文件名。
pub fn state_path(file_name: &str) -> Option<PathBuf> {
    state_dir().map(|dir| dir.join(file_name))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: &str = "/home/user";

    fn dir(parts: &[&str]) -> PathBuf {
        let mut path = PathBuf::from(HOME);
        path.extend(parts);
        path
    }

    #[test]
    fn default_base_dir_and_dev_subdir_follow_upstream() {
        let home = Path::new(HOME);
        let base = resolve_base_dir(Some(home), None).unwrap();
        assert_eq!(base, dir(&[".t3"]));
        assert_eq!(
            resolve_state_dir_from(None, Some(home), None, true).unwrap(),
            dir(&[".t3", "dev"])
        );
        assert_eq!(
            resolve_state_dir_from(None, Some(home), None, false).unwrap(),
            dir(&[".t3", "userdata"])
        );
    }

    #[test]
    fn t3_home_expands_tilde_and_disables_dev_subdir() {
        let home = Path::new(HOME);
        assert_eq!(
            resolve_base_dir(Some(home), Some("~")).unwrap(),
            PathBuf::from(HOME)
        );
        assert_eq!(
            resolve_base_dir(Some(home), Some("~/custom")).unwrap(),
            dir(&["custom"])
        );
        assert_eq!(
            resolve_base_dir(Some(home), Some("/var/t3")).unwrap(),
            PathBuf::from("/var/t3")
        );
        assert_eq!(
            resolve_state_dir_from(None, Some(home), Some("~/custom"), true).unwrap(),
            dir(&["custom", "userdata"])
        );
        assert_eq!(
            resolve_state_dir_from(None, Some(home), Some("/var/t3"), true).unwrap(),
            PathBuf::from("/var/t3/userdata")
        );
    }

    #[test]
    fn blank_t3_home_falls_back_to_default_and_direct_override_wins() {
        let home = Path::new(HOME);
        assert_eq!(
            resolve_state_dir_from(None, Some(home), Some("   "), true).unwrap(),
            dir(&[".t3", "dev"])
        );
        assert_eq!(
            resolve_state_dir_from(Some(Path::new("/tmp/state")), Some(home), Some("~/x"), true)
                .unwrap(),
            PathBuf::from("/tmp/state")
        );
        assert_eq!(resolve_state_dir_from(None, None, None, false), None);
        assert_eq!(
            resolve_state_dir_from(None, None, Some("/var/t3"), false).unwrap(),
            PathBuf::from("/var/t3/userdata")
        );
    }

    #[test]
    fn file_names_match_upstream_state_dir_layout() {
        assert_eq!(CONNECTION_CATALOG_FILE_NAME, "connection-catalog.json");
        assert_eq!(CLIENT_SETTINGS_FILE_NAME, "client-settings.json");
        assert_eq!(UI_PREFS_FILE_NAME, "ui.json");
    }
}
