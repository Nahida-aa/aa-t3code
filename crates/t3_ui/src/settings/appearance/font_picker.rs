//! Typography 字体族输入/选择的上游行为：草稿、400ms 防抖提交、blur/Enter 立即提交、
//! Escape 丢弃、外部值 generation 失效、可用性与等宽校验。
//!
//! 对照上游 `TypographySettings.tsx:388-570` 的 `FontFamilySettingsRow`：
//! 枚举成功时显示 `FontFamilyPicker` Combobox，枚举不可用或当前为自定义值时回退自由文本输入。
//! 纯状态机放在这里以便单测，Rune 视图组装在 `typography.rs`。

use std::time::Duration;

use aa_font_enum::FontCatalog;
use rune::WakeKey;

/// 各字体槽位的防抖定时器 key（0..=4 与 `FontFamilySlot` 索引一致）。
pub(crate) fn font_wake_key(slot: usize) -> WakeKey {
    WakeKey::new(0x7000_0000 + slot as u64)
}

/// 上游 `window.setTimeout(..., 400)`。
pub(crate) const COMMIT_DEBOUNCE: Duration = Duration::from_millis(400);

/// 字体族草稿与待提交定时器。
#[derive(Clone, Debug, Default)]
pub(crate) struct FontDraft {
    /// 输入框当前文本。
    pub(crate) text: String,
    /// 提交定时器对应的已保存值（上游 `commitTimerRef.value`）。
    pub(crate) pending_for: Option<String>,
    /// 外部值变更代数（上游 `adopted.generation`）：过期定时器不会落地。
    pub(crate) generation: u64,
    /// 是否处于等待防抖提交状态（上游 `draftSettled=false`）。
    pub(crate) dirty: bool,
    /// 逻辑时钟上的防抖截止时间（`poll` 用 `wake_after_key` 武装）。
    pub(crate) due: Option<f64>,
}

/// 一次校验/提交尝试的输出。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DraftCommit {
    /// 无需提交（值未变化、或可用性/等宽校验未通过）。
    None,
    /// 应把规范化后的草稿写入偏好。
    Apply,
}

impl FontDraft {
    /// 外部值（hydration / reset / picker 选择）变化时同步草稿并递增代数，使待提交定时器失效。
    pub(crate) fn adopt(&mut self, saved: &str) {
        if self.accepted_value() != saved || self.due.is_some() {
            self.generation = self.generation.wrapping_add(1);
            self.pending_for = None;
            self.due = None;
            if self.text.trim() != saved {
                self.text = saved.to_owned();
            }
            self.dirty = false;
        }
    }

    /// 当前已保存值的规范化形式。
    pub(crate) fn accepted_value(&self) -> &str {
        self.pending_for.as_deref().unwrap_or("")
    }

    /// 上游 `draftPending`：`aria-invalid` 与未提交草稿提示的条件。
    pub(crate) fn is_pending(&self, saved: &str) -> bool {
        !self.dirty && !self.text.trim().is_empty() && self.text.trim() != saved
    }

    /// 输入改变：记录草稿与定时器锚点，返回是否应重新武装 400ms 防抖定时器。
    pub(crate) fn edit(&mut self, text: String, saved: &str, now: f64) -> bool {
        self.text = text;
        self.dirty = false;
        self.pending_for = Some(saved.to_owned());
        let pending = !self.text.trim().is_empty() && self.text.trim() != saved;
        self.due = pending.then(|| now + COMMIT_DEBOUNCE.as_secs_f64());
        pending
    }

    /// 定时器到期：只有代次与锚定值都匹配时才尝试提交。
    pub(crate) fn timer_due(
        &mut self,
        saved: &str,
        generation: u64,
        catalog: Option<&FontCatalog>,
        require_monospace: bool,
    ) -> DraftCommit {
        if self.pending_for.as_deref() != Some(saved) || self.generation != generation {
            self.pending_for = None;
            self.due = None;
            return DraftCommit::None;
        }
        self.pending_for = None;
        self.due = None;
        self.commit(saved, catalog, require_monospace)
    }

    /// Enter / blur 的立即提交（上游 `flushDraft`）。
    pub(crate) fn flush(
        &mut self,
        saved: &str,
        catalog: Option<&FontCatalog>,
        require_monospace: bool,
    ) -> DraftCommit {
        let pending_matches = self.pending_for.as_deref() == Some(saved);
        self.pending_for = None;
        self.due = None;
        let result = if pending_matches {
            self.commit(saved, catalog, require_monospace)
        } else {
            DraftCommit::None
        };
        if result == DraftCommit::Apply || self.text.trim() == saved {
            self.text = self.text.trim().to_owned();
        }
        self.dirty = true;
        result
    }

    /// Escape 丢弃草稿，不关闭设置页。
    pub(crate) fn discard(&mut self, saved: &str) {
        self.pending_for = None;
        self.due = None;
        self.text = saved.to_owned();
        self.dirty = true;
    }

    /// 通用校验：空值表示恢复默认；非空值须已安装，Code/Terminal 还须等宽。
    pub(crate) fn commit(
        &mut self,
        saved: &str,
        catalog: Option<&FontCatalog>,
        require_monospace: bool,
    ) -> DraftCommit {
        let normalized = self.text.trim();
        if !normalized.is_empty() && !is_valid_font(normalized, catalog, require_monospace) {
            self.dirty = true;
            return DraftCommit::None;
        }
        self.dirty = true;
        if normalized == saved {
            DraftCommit::None
        } else {
            DraftCommit::Apply
        }
    }
}

/// 可用性与等宽判断；枚举尚未就绪时不做阻断（与上游枚举 unavailable 回退 Input 一致）。
pub(crate) fn is_valid_font(
    family: &str,
    catalog: Option<&FontCatalog>,
    require_monospace: bool,
) -> bool {
    let Some(catalog) = catalog else { return true };
    catalog.is_available(family) && (!require_monospace || catalog.is_monospace(family))
}

/// 上游 `DEFAULT_SANS_FONT_STACK` 中的具体字体名（`appearanceFonts.ts:17`）。
pub(crate) const SANS_DEFAULT_CANDIDATES: &[&str] = &[
    "Inter Variable",
    "Inter",
    "Segoe UI",
    "Roboto",
    "Noto Sans",
    "DejaVu Sans",
    "Liberation Sans",
    "Helvetica Neue",
    "Arial",
];

/// 上游 `DEFAULT_CODE_FONT_STACK` 中的具体字体名（`appearanceFonts.ts:21`）。
pub(crate) const CODE_DEFAULT_CANDIDATES: &[&str] = &[
    "SF Mono",
    "SFMono-Regular",
    "Menlo",
    "Consolas",
    "Cascadia Mono",
    "DejaVu Sans Mono",
    "Liberation Mono",
    "Noto Sans Mono",
    "Roboto Mono",
];

/// 解析上游 `resolveFontDefaultFamilies`：取第一个已安装的具体默认字体名，
/// 找不到时返回 `None`，界面显示 `System default` / `System monospace`。
pub(crate) fn resolve_default_family(
    catalog: Option<&FontCatalog>,
    monospace: bool,
) -> Option<&'static str> {
    let catalog = catalog?;
    let candidates = if monospace {
        CODE_DEFAULT_CANDIDATES
    } else {
        SANS_DEFAULT_CANDIDATES
    };
    candidates
        .iter()
        .copied()
        .find(|name| catalog.is_available(name))
}

/// 上游 `FontFamilyPicker` 的选项清单：默认项 + 已安装字体族。
/// `requireMonospace` 时非等宽字体仍然列出但置灰（上游是在选择时弹 toast 拒绝，
/// 这里用 disabled 表达相同的不可选语义，同时保留可见性）。
pub(crate) fn picker_options(
    catalog: &FontCatalog,
    default_family: &str,
    require_monospace: bool,
) -> Vec<(String, String, bool)> {
    let mut out = Vec::new();
    if !default_family.is_empty() {
        out.push((String::new(), default_family.to_owned(), true));
    }
    for font in catalog.families() {
        let disabled = require_monospace && !font.monospaced;
        out.push((font.family.clone(), font.family.clone(), !disabled));
    }
    out
}

/// 判断已保存值是否属于枚举清单（默认或已安装字体）；否则回退自由文本输入。
pub(crate) fn is_in_catalog(saved: &str, catalog: &FontCatalog, default_family: &str) -> bool {
    saved.trim().is_empty()
        || default_family.eq_ignore_ascii_case(saved.trim())
        || catalog.is_available(saved.trim())
}

/// 供测试使用的排序/去重校验辅助：同一族名不应重复出现。
#[cfg(test)]
pub(crate) fn unique_option_ids(options: &[(String, String, bool)]) -> bool {
    let mut ids: Vec<&str> = options.iter().map(|(id, _, _)| id.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    ids.len() == options.len()
}

/// 供测试使用的等宽过滤检查。
#[cfg(test)]
pub(crate) fn pickable_monospaced(options: &[(String, String, bool)]) -> Vec<&str> {
    options
        .iter()
        .filter(|(_, _, ok)| *ok)
        .map(|(id, _, _)| id.as_str())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use aa_font_enum::InstalledFont;

    fn catalog() -> FontCatalog {
        FontCatalog::from_families(vec![
            InstalledFont {
                family: "DejaVu Sans Mono".into(),
                monospaced: true,
            },
            InstalledFont {
                family: "Liberation Sans".into(),
                monospaced: false,
            },
        ])
    }

    #[test]
    fn debounce_and_generation_invalidation() {
        let c = catalog();
        let mono = c
            .families()
            .iter()
            .find(|f| f.monospaced)
            .map(|f| f.family.as_str())
            .unwrap_or("");
        let mut draft = FontDraft::default();
        assert!(draft.edit(mono.to_owned(), "", 0.0));
        assert_eq!(draft.pending_for.as_deref(), Some(""));
        // 外部 reset 后旧定时器失效。
        draft.adopt("");
        assert_eq!(draft.generation, 1);
        assert_eq!(draft.timer_due("", 0, Some(&c), true), DraftCommit::None);
    }

    #[test]
    fn escape_discards_draft() {
        let mut draft = FontDraft {
            text: "half-typed".into(),
            pending_for: Some(String::new()),
            ..Default::default()
        };
        draft.discard("");
        assert_eq!(draft.text, "");
        assert!(draft.pending_for.is_none());
        assert!(draft.dirty);
    }

    #[test]
    fn commit_rejects_unavailable_and_non_monospace() {
        let c = catalog();
        let mut draft = FontDraft {
            text: "aa-font-enum-not-installed".into(),
            ..Default::default()
        };
        // 输入未提交时（dirty=false）标记 pending / aria-invalid；
        // 校验失败后 settled=true，草稿被拒绝但不标 pending。
        assert!(draft.is_pending(""));
        assert_eq!(draft.commit("", Some(&c), false), DraftCommit::None);
        assert!(!draft.is_pending(""));
        let proportional = c
            .families()
            .iter()
            .find(|f| !f.monospaced)
            .map(|f| f.family.as_str());
        if let Some(name) = proportional {
            draft.text = name.to_owned();
            assert_eq!(draft.commit("", Some(&c), true), DraftCommit::None);
            assert_eq!(draft.commit("", Some(&c), false), DraftCommit::Apply);
        }
    }

    #[test]
    fn picker_options_include_default_and_mark_non_mono_disabled() {
        let c = catalog();
        let options = picker_options(&c, "System Mono", true);
        assert!(unique_option_ids(&options));
        assert_eq!(options[0], (String::new(), "System Mono".into(), true));
        assert!(
            pickable_monospaced(&options)
                .iter()
                .all(|id| id.is_empty() || c.is_monospace(id))
        );
        assert!(is_in_catalog("", &c, "System Mono"));
        assert!(!is_in_catalog(
            "aa-font-enum-not-installed",
            &c,
            "System Mono"
        ));
    }
}
