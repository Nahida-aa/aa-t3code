# Settings 通用：单行重置按钮与继承标记

这是所有 Settings 面板共用的行机制，不是某个面板的特例。事实源在
[settingsLayout.tsx:333](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/settingsLayout.tsx:333)
（`SettingsRow`）与 [settingsLayout.tsx:707](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/settingsLayout.tsx:707)
（`SettingResetButton`），由 `SettingsPanels.tsx`、`AppearanceSettingsPanel.tsx`、
`ProviderSettingsPanel.tsx`、`SourceControlWritingSettings.tsx`、`IntegrationsSettings.tsx` 等共用。

## 1. 显示条件：显式 `resetAction`，非全局自动检测

`SettingsRow` 接受 `resetAction?: ReactNode`，渲染在标题右侧的 `h-5 w-5` 槽位
（[settingsLayout.tsx:523](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/settingsLayout.tsx:523)）；
`resetAction` 为 `null` 时没有按钮，也不占槽位。

各面板按行自行比较当前值与默认值，典型写法见
[SettingsPanels.tsx:962](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/SettingsPanels.tsx:962)：

```tsx
resetAction={
  settings.sidebarProjectGroupingMode !==
  DEFAULT_UNIFIED_SETTINGS.sidebarProjectGroupingMode ? (
    <SettingResetButton
      ariaLabel={gt`Reset project grouping to default`}
      onClick={() =>
        updateSettings({
          sidebarProjectGroupingMode:
            DEFAULT_UNIFIED_SETTINGS.sidebarProjectGroupingMode,
        })
      }
    />
  ) : null
}
```

因此「不为默认值时出现重置按钮」是逐行约定，不是 `SettingsRow` 的内置行为；
设备偏好（如 `resize-image-attachments`）、列表类配置、无默认值的行通常不显示。

## 2. 按钮样式与可访问性

[settingsLayout.tsx:707](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/settingsLayout.tsx:707)：

- `Button size="icon-micro" variant="ghost-muted"`，图标 `Undo2Icon`（`size-3`）。
- Tooltip 默认 `Reset to default`，可传 `tooltip` 覆盖；每行的 `ariaLabel` 描述具体设置项。
- 点击时 `event.stopPropagation()`，并先把焦点移到所在行最近的 `[tabindex]` 元素
  （`preventScroll: true`），避免按钮随复位卸载后焦点跳到区域默认控件并触发滚动。

## 3. 项目覆盖：重置到继承值

Project scope 下 [settingsLayout.tsx:430](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/settingsLayout.tsx:430)
优先用覆盖分支替代 `resetAction`：当 `source === "project" || source === "mixed"` 时显示
`SettingResetButton`，`tooltip` 为 `Reset to inherited value`，调用 `onResetOverride`
或 `clearOverrides(scopedKeys, settingField)` 清除项目覆盖（回到环境/仓库 `t3.json` 继承值，
而非内置默认值）。

同行的 `SettingInheritance` 来源标记（[settingsLayout.tsx:470](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/settingsLayout.tsx:470)）
显示 `Built-in default` / `Set on the environment` / `Inherited from environment` /
`Inherited from the repository's t3.json` / `Overridden for this project` / `Mixed across selected environments`；
`default` 与 `environment` 状态平时 `opacity-0`，hover/focus/弹层打开时才显形。

## 4. 整页批量重置

[SettingsPanels.tsx:488](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/SettingsPanels.tsx:488)
收集所有与 `DEFAULT_UNIFIED_SETTINGS` 不同的 `changedSettingLabels`，提供确认弹窗
（`This will reset: ${{ settings: changedSettingLabels.join(", ") }}.`），只复位脏的 theme key，
避免存储失败阻塞其他设置项。

## 5. 本客户端对齐状态

已通过共享构造器对齐：

- [primitives.rs:260](/home/aa/repos/ade_ls/aa-t3code/crates/t3_ui/src/settings/primitives.rs:260)
  `setting_reset_button`：`rune_kit::IconButton` + `icons::UNDO_2` +
  `IconButtonVariant::GhostMuted` + `ControlSize::Mini`，`.help("Reset to default")`，
  全设置页唯一构造器（对应 `982cbe7`）。
- [primitives.rs:279](/home/aa/repos/ade_ls/aa-t3code/crates/t3_ui/src/settings/primitives.rs:279)
  `settings_row_with_reset`：接受 `is_default: bool`，非默认时在右侧 `[reset] [control]` 槽位
  显示 `setting_reset_button`，回调由调用方传入并写回默认值 + `persist_ui(s)`。

`settings_row_with_reset_action` 把按钮放在标题右侧与上游一致；`settings_row_with_reset`
委托给它，保证唯一入口。`scripts/check_tree.py` 在 `--general-display` 与
`--appearance-thread-details` 中断言按钮位于行左侧标题区域（`rect[0] < row.rect[0] + 260`）。

已接入的行：

- `chat/` 全部 10 项（composer 4、follow-ups、side chats、file links、opening threads、
  activity、screen reader 2），走 `settings_row_with_reset`。
- `general/display.rs` 3 项：`display-usage-consumed`、`display-language`、
  `display-time-format`，走 `settings_row_with_reset_action`。
- `appearance/interface.rs` 5 项：`appearance-contrast-row`、`appearance-glass-row`、
  `appearance-shared-panel-row`、`appearance-chat-width-row`、
  `appearance-thread-details-items-row`。
- `appearance/typography.rs` 的字体族/字号行（由并发工作台接入，见 `docs/08` §1）。

另 `providers/advanced.rs:55` 的 `provider-health-reset`、`background-activity-reset`、
`thread-details-reset` 走各自的专用按钮。

按 t3code 分层补齐的来源解析与覆盖重置：

- `t3_shared::project_settings`（对应 `packages/shared/src/projectSettings.ts`）：
  `ProjectSettingSource`、`PROJECT_SCOPED_SERVER_SETTING_KEYS`、
  `PROJECT_FILE_BACKED_SETTINGS`、`resolve_project_settings`、
  `clear_project_settings_overrides`、`is_environment_setting_customized`。
- `t3_client::scoped_settings`（对应 `packages/client-runtime/src/scopedSettings.ts`）：
  `patch_project_overrides`、`clear_override_patch`、`write_override_patch`、
  `scoped_settings_are_mixed`。
- `t3_ui::settings::scoped_settings`（对应 `apps/web/src/components/settings/scopedSettings.ts`
  与 `SettingInheritance.tsx`）：`scoped_settings_source`、`setting_inheritance_state`、
  `setting_inheritance_badge`（`icons::LAYERS` 12pt）、`server_setting_title_actions`。
  项目覆盖存在时重置走 `Reset to inherited value` + `clear_override_patch`，否则写回内置默认值。
- 唯一已接线行：`maintenance-continue-threads`（`continueThreadsAfterServerUpdate` 是
  `PROJECT_SCOPED_SERVER_SETTING_KEYS` 成员）；`settings_row_with_title_actions` 提供标题侧
  重置按钮 + 继承标记的统一槽位。

尚未对齐：

- 整页批量重置（changedSettingLabels + 确认弹窗）。
- 其余 server 设置行接入 `server_setting_title_actions`，以及 `SettingInheritance` 的
  popover 分层详情（当前仅 12pt 标记 + tooltip 摘要）。
