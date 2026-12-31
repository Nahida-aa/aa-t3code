//! 全应用唯一的机器图标入口，对齐 t3code `EnvironmentMachineIcon`
//! （`apps/web/src/components/EnvironmentMachineIcon.tsx`）与 `ENVIRONMENT_MACHINE_KINDS`
//! （`packages/contracts/src/environment.ts:38`）。
//!
//! 侧边栏线程行、Settings 区块标题、Icon 菜单等所有显示环境机器类型的位置，
//! 都由 `EnvironmentKind` 与 `environment_machine_icon` 派生，不各自写死图标。

use aa_ui_rune::icons;
use rune::{Color, El, Icon, icon};

/// 对齐上游 `ENVIRONMENT_MACHINE_KINDS`；`Client` 用于 Map 上的客户端节点
/// （`AppWindowIcon`），不出现在 `environmentIcon` 设置选项中。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EnvironmentKind {
    Client,
    Server,
    Cloud,
    Linux,
    #[default]
    Desktop,
    Laptop,
    MacMini,
    MacStudio,
}

/// 渲染机器图标，对齐 `EnvironmentMachineIcon` 的 `kind` + `className` 用法：
/// 图标来源唯一，尺寸与颜色由调用方按所在位置传入。
pub fn environment_machine_icon(kind: EnvironmentKind, size: f32, color: Color) -> El {
    icon(kind.icon(), size).color(color)
}

impl EnvironmentKind {
    /// 上游 `ENVIRONMENT_MACHINE_KINDS` 的顺序与集合（`environmentIcon` 选项）。
    pub const ALL: &'static [Self] = &[
        Self::Server,
        Self::Cloud,
        Self::Linux,
        Self::Desktop,
        Self::Laptop,
        Self::MacMini,
        Self::MacStudio,
    ];

    pub fn icon(self) -> &'static Icon {
        match self {
            Self::Client => &icons::APP_WINDOW,
            Self::Server => &icons::SERVER,
            Self::Cloud => &icons::CLOUD,
            Self::Linux => &icons::LINUX,
            Self::Desktop => &icons::MONITOR,
            Self::Laptop => &icons::LAPTOP,
            Self::MacMini => &icons::MACHINE_MAC_MINI,
            Self::MacStudio => &icons::MACHINE_MAC_STUDIO,
        }
    }

    /// 上游 `ENVIRONMENT_MACHINE_KIND_LABELS`（`environmentIdentity.ts:9`）。
    pub fn label(self) -> &'static str {
        match self {
            Self::Client => "Client",
            Self::Server => "Server",
            Self::Cloud => "Cloud VM",
            Self::Linux => "Linux/WSL",
            Self::Desktop => "Desktop",
            Self::Laptop => "Laptop",
            Self::MacMini => "Mini PC",
            Self::MacStudio => "Workstation",
        }
    }

    pub fn as_setting_str(self) -> Option<&'static str> {
        match self {
            Self::Client => None,
            Self::Server => Some("server"),
            Self::Cloud => Some("cloud"),
            Self::Linux => Some("linux"),
            Self::Desktop => Some("desktop"),
            Self::Laptop => Some("laptop"),
            Self::MacMini => Some("mac-mini"),
            Self::MacStudio => Some("mac-studio"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::EnvironmentKind;

    #[test]
    fn machine_kinds_match_upstream_order_labels_and_icons() {
        assert_eq!(
            EnvironmentKind::ALL
                .iter()
                .map(|kind| kind.as_setting_str())
                .collect::<Vec<_>>(),
            vec![
                Some("server"),
                Some("cloud"),
                Some("linux"),
                Some("desktop"),
                Some("laptop"),
                Some("mac-mini"),
                Some("mac-studio"),
            ]
        );
        assert_eq!(
            EnvironmentKind::ALL
                .iter()
                .map(|kind| (kind.label(), kind.icon().name))
                .collect::<Vec<_>>(),
            vec![
                ("Server", "server"),
                ("Cloud VM", "cloud"),
                ("Linux/WSL", "linux"),
                ("Desktop", "monitor"),
                ("Laptop", "laptop"),
                ("Mini PC", "machine_mac_mini"),
                ("Workstation", "machine_mac_studio"),
            ]
        );
        assert_eq!(EnvironmentKind::Client.icon().name, "app-window");
    }
}
