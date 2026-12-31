//! t3code `LoadBalancingSettings`：可折叠的负载均衡区块。
//!
//! 视觉、选项顺序、摘要与权重归一都对齐 `apps/web/src/components/settings/
//! LoadBalancingSettings.tsx`；宿主只提供环境列表与回调，并实现
//! [`LoadBalancingHost`] 保存每个环境的 `Select` 展开状态。

use rune::{El, Icon, Tx, row, text};
use rune_kit::{ControlSize, Select, SelectAppearance, SelectOption, SelectState, Switch};

use super::primitives::{environment_row_shell, folded_settings_section, selection_color};
use crate::theme::{self, Palette};

/// t3code `LoadBalancingSettings` 的 `preferences`（`value` 即持久化权重）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadPreference {
    Prefer,
    Normal,
    LessOften,
    ManualOnly,
}

impl LoadPreference {
    /// 与上游 `preferences` 数组一致的展示顺序：Prefer → Normal → Less often → Manual only。
    pub const ALL: [Self; 4] = [
        Self::Prefer,
        Self::Normal,
        Self::LessOften,
        Self::ManualOnly,
    ];

    pub const fn weight(self) -> u16 {
        match self {
            Self::Prefer => 100,
            Self::Normal => 50,
            Self::LessOften => 25,
            Self::ManualOnly => 0,
        }
    }

    pub const fn option_id(self) -> &'static str {
        match self {
            Self::Prefer => "100",
            Self::Normal => "50",
            Self::LessOften => "25",
            Self::ManualOnly => "0",
        }
    }

    pub fn from_option_id(option_id: &str) -> Option<Self> {
        option_id.parse::<u16>().ok().map(Self::from_weight)
    }

    /// 对齐上游 `loadPreferenceForWeight`：未知权重按桶归一，而不是按精确值匹配。
    /// 50（或缺失时的默认值）是 `Normal`，`0` 是 `ManualOnly`，小于 50 归 `LessOften`，其余归 `Prefer`。
    pub const fn from_weight(weight: u16) -> Self {
        match weight {
            50 => Self::Normal,
            0 => Self::ManualOnly,
            1..=49 => Self::LessOften,
            _ => Self::Prefer,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Prefer => "Prefer",
            Self::Normal => "Normal",
            Self::LessOften => "Less often",
            Self::ManualOnly => "Manual only",
        }
    }

    /// 折叠标题摘要中每个环境的片段；`Normal` 与上游一样不显示。
    pub fn summary_label(self, environment_label: &str) -> Option<String> {
        match self {
            Self::Normal => None,
            Self::Prefer => Some(format!("{environment_label} prefer")),
            Self::LessOften => Some(format!("{environment_label} less often")),
            Self::ManualOnly => Some(format!("{environment_label} manual only")),
        }
    }
}

/// 对齐上游 `summarizeLoadPreferences`：只列出非 `Normal` 的环境，用 `" · "` 拼接。
pub fn summarize_load_preferences<'a>(
    environments: impl IntoIterator<Item = (&'a str, LoadPreference)>,
) -> Option<String> {
    let parts: Vec<String> = environments
        .into_iter()
        .filter_map(|(label, preference)| preference.summary_label(label))
        .collect();
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" · "))
    }
}

/// 一行负载均衡环境所需数据（图标由宿主按当前机器类型提供）。
#[derive(Clone, Debug)]
pub struct LoadBalancingEnvironment {
    pub environment_id: String,
    pub label: String,
    pub subtitle: String,
    pub icon: &'static Icon,
    pub preference: LoadPreference,
}

impl LoadBalancingEnvironment {
    pub fn new(
        environment_id: impl Into<String>,
        label: impl Into<String>,
        subtitle: impl Into<String>,
        icon: &'static Icon,
        weight: u16,
    ) -> Self {
        Self {
            environment_id: environment_id.into(),
            label: label.into(),
            subtitle: subtitle.into(),
            icon,
            preference: LoadPreference::from_weight(weight),
        }
    }
}

/// 宿主需要为每个环境提供持久的 `SelectState`（只保存展开/关闭阶段）。
pub trait LoadBalancingHost: 'static {
    fn load_balancing_select_state(&self, environment_id: &str) -> &SelectState;
    fn load_balancing_select_state_mut(&mut self, environment_id: &str) -> &mut SelectState;
}

pub struct LoadBalancingSettings<'a> {
    /// 区块根 key；派生出 `-header` / `-switch` / `-body` / `-row-{idx}` / `-select-{idx}`。
    pub key: &'static str,
    pub environments: &'a [LoadBalancingEnvironment],
    pub enabled: bool,
    pub open: bool,
}

impl LoadBalancingSettings<'_> {
    /// 对齐上游 `if (environments.length < 2) return null`：少于两台环境时不渲染区块。
    pub fn is_visible(&self) -> bool {
        self.environments.len() >= 2
    }

    /// 渲染折叠区块，并把展开的偏好下拉 listbox 追加到 `overlays`（由宿主挂到窗口根 layer）。
    pub fn view<S: LoadBalancingHost>(
        &self,
        host: &S,
        p: Palette,
        overlays: &mut Vec<El>,
        on_toggle_enabled: impl Fn(&mut S, &mut Tx) + 'static,
        on_toggle_open: impl Fn(&mut S, &mut Tx) + 'static,
        on_choose: impl Fn(&mut S, &mut Tx, &str, LoadPreference) + Clone + 'static,
    ) -> El {
        if !self.is_visible() {
            return rune::el();
        }
        let summary = if self.enabled {
            summarize_load_preferences(
                self.environments
                    .iter()
                    .map(|env| (env.label.as_str(), env.preference)),
            )
            .unwrap_or_default()
        } else {
            "Off".to_owned()
        };
        let control = Switch::new(self.enabled)
            .key(format!("{}-switch", self.key))
            .label("Automatically balance load")
            .hide_label()
            .control_size(ControlSize::Small)
            .track_on_color(p.action)
            .on_toggle_tx(on_toggle_enabled)
            .build(&theme::kit(&p));
        let body = self.open.then(|| {
            let mut rows = vec![self.description_row(p)];
            for (idx, env) in self.environments.iter().enumerate() {
                rows.push(self.environment_row(idx, env, host, p, &on_choose, overlays));
            }
            rows.into_iter().fold(
                rune::col().key(format!("{}-body", self.key)).w_full(),
                |c, r| c.child(r),
            )
        });
        folded_settings_section(
            self.key,
            "Load balancing",
            &summary,
            p,
            on_toggle_open,
            Some(control),
            body,
        )
    }

    fn description_row(&self, p: Palette) -> El {
        row()
            .key(format!("{}-description", self.key))
            .w_full()
            .px(16.0)
            .py(10.0)
            .child(
                text(
                    "New threads in shared projects start on the machine with the most free CPU and memory, weighted by each machine's preference."
                        .to_owned(),
                )
                .font(theme::ui_font(super::primitives::ROW_DESC, false))
                .color(p.muted)
                .grow(1.0)
                .min_w(0.0)
                .wrap()
                .selectable(true)
                .selection_color(selection_color(p)),
            )
    }

    fn environment_row<S: LoadBalancingHost>(
        &self,
        idx: usize,
        env: &LoadBalancingEnvironment,
        host: &S,
        p: Palette,
        on_choose: &(impl Fn(&mut S, &mut Tx, &str, LoadPreference) + Clone + 'static),
        overlays: &mut Vec<El>,
    ) -> El {
        let select_key = format!("{}-select-{idx}", self.key);
        let kit = theme::kit(&p);
        let trigger =
            select_for(&select_key, env, host, self.enabled, on_choose).build_trigger(&kit);
        select_for(&select_key, env, host, self.enabled, on_choose).build_overlay(&kit, overlays);
        environment_row_shell(
            format!("{}-row-{idx}", self.key),
            env.icon,
            &env.label,
            &env.subtitle,
            true,
            p,
        )
        .child(trigger)
    }
}

fn select_for<S: LoadBalancingHost>(
    key: &str,
    env: &LoadBalancingEnvironment,
    host: &S,
    enabled: bool,
    on_choose: &(impl Fn(&mut S, &mut Tx, &str, LoadPreference) + Clone + 'static),
) -> Select {
    let state = host.load_balancing_select_state(&env.environment_id);
    let state_id = env.environment_id.clone();
    let choose_env_id = env.environment_id.clone();
    let choose = on_choose.clone();
    Select::options(
        key.to_owned(),
        LoadPreference::ALL
            .iter()
            .map(|preference| SelectOption::new(preference.option_id(), preference.label())),
    )
    .current(Some(env.preference.option_id()))
    .label(format!("{} load preference", env.label))
    .appearance(SelectAppearance::Field)
    .width(128.0)
    .control_size(ControlSize::Regular)
    .disabled(!enabled)
    .open_state(state, move |s: &mut S| {
        s.load_balancing_select_state_mut(&state_id)
    })
    .on_choose(move |s: &mut S, option_id: &str, tx: &mut Tx| {
        if let Some(preference) = LoadPreference::from_option_id(option_id) {
            choose(s, tx, &choose_env_id, preference);
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_match_upstream_order_and_weights() {
        let labels: Vec<&str> = LoadPreference::ALL.iter().map(|p| p.label()).collect();
        assert_eq!(labels, ["Prefer", "Normal", "Less often", "Manual only"]);
        let weights: Vec<u16> = LoadPreference::ALL.iter().map(|p| p.weight()).collect();
        assert_eq!(weights, [100, 50, 25, 0]);
        let ids: Vec<&str> = LoadPreference::ALL.iter().map(|p| p.option_id()).collect();
        assert_eq!(ids, ["100", "50", "25", "0"]);
        for preference in LoadPreference::ALL {
            assert_eq!(
                LoadPreference::from_option_id(preference.option_id()),
                Some(preference)
            );
        }
    }

    #[test]
    fn weights_are_normalized_into_buckets() {
        assert_eq!(LoadPreference::from_weight(50), LoadPreference::Normal);
        assert_eq!(LoadPreference::from_weight(0), LoadPreference::ManualOnly);
        assert_eq!(LoadPreference::from_weight(25), LoadPreference::LessOften);
        assert_eq!(LoadPreference::from_weight(49), LoadPreference::LessOften);
        assert_eq!(LoadPreference::from_weight(51), LoadPreference::Prefer);
        assert_eq!(LoadPreference::from_weight(75), LoadPreference::Prefer);
        assert_eq!(LoadPreference::from_weight(100), LoadPreference::Prefer);
        assert_eq!(
            LoadPreference::from_option_id("75"),
            Some(LoadPreference::Prefer)
        );
        assert_eq!(
            LoadPreference::from_option_id("30"),
            Some(LoadPreference::LessOften)
        );
        assert_eq!(LoadPreference::from_option_id("bogus"), None);
    }

    #[test]
    fn hidden_until_at_least_two_environments() {
        let one = [LoadBalancingEnvironment::new(
            "dev",
            "dev",
            "This machine",
            &aa_ui_rune::icons::MONITOR,
            50,
        )];
        let two = [
            LoadBalancingEnvironment::new(
                "dev",
                "dev",
                "This machine",
                &aa_ui_rune::icons::MONITOR,
                50,
            ),
            LoadBalancingEnvironment::new(
                "prod",
                "prod",
                "Remote link",
                &aa_ui_rune::icons::SERVER,
                50,
            ),
        ];
        assert!(
            !LoadBalancingSettings {
                key: "lb",
                environments: &[],
                enabled: true,
                open: false
            }
            .is_visible()
        );
        assert!(
            !LoadBalancingSettings {
                key: "lb",
                environments: &one,
                enabled: true,
                open: false
            }
            .is_visible()
        );
        assert!(
            LoadBalancingSettings {
                key: "lb",
                environments: &two,
                enabled: true,
                open: false
            }
            .is_visible()
        );
    }

    #[test]
    fn summary_omits_normal_and_joins_non_default_preferences() {
        assert_eq!(summarize_load_preferences([]), None);
        assert_eq!(
            summarize_load_preferences([("dev", LoadPreference::Normal)]),
            None
        );
        assert_eq!(
            summarize_load_preferences([
                ("dev", LoadPreference::Prefer),
                ("staging", LoadPreference::Normal),
                ("prod", LoadPreference::LessOften),
                ("edge", LoadPreference::ManualOnly),
            ])
            .as_deref(),
            Some("dev prefer · prod less often · edge manual only")
        );
    }
}
