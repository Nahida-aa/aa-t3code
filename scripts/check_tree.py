#!/usr/bin/env python3
"""对 Rune `--tree` 输出做结构化断言，避免仅凭截图肉眼判断。

用法: python3 scripts/check_tree.py tmp/proof/tree.json [--interacted|--collapsed|--filtered|--resized]
"""

import json
import re
import sys
from pathlib import Path


def main() -> int:
    interacted = "--interacted" in sys.argv[1:]
    collapsed = "--collapsed" in sys.argv[1:]
    filtered = "--filtered" in sys.argv[1:]
    filtered_cleared = "--filtered-cleared" in sys.argv[1:]
    resized = "--resized" in sys.argv[1:]
    settings = "--settings" in sys.argv[1:]
    settings_nav = "--settings-nav" in sys.argv[1:]
    settings_close = "--settings-close" in sys.argv[1:]
    settings_chat = "--settings-chat" in sys.argv[1:]
    min_width = "--min-width" in sys.argv[1:]
    sidebar_search = "--sidebar-search" in sys.argv[1:]
    new_thread = "--new-thread" in sys.argv[1:]
    draft_hero_project_picker = "--draft-hero-project-picker" in sys.argv[1:]
    composer_send_enabled = "--composer-send-enabled" in sys.argv[1:]
    composer_model_picker = "--composer-model-picker" in sys.argv[1:]
    composer_voice = "--composer-voice" in sys.argv[1:]
    composer_model_picker_select = "--composer-model-picker-select" in sys.argv[1:]
    composer_model_picker_filter = "--composer-model-picker-filter" in sys.argv[1:]
    composer_model_picker_add_provider = "--composer-model-picker-add-provider" in sys.argv[1:]
    composer_model_picker_effort = "--composer-model-picker-effort" in sys.argv[1:]
    composer_model_picker_opencode = "--composer-model-picker-opencode" in sys.argv[1:]
    settings_voice = "--settings-voice" in sys.argv[1:]
    projects_menu = "--projects-menu" in sys.argv[1:]
    labs = "--labs" in sys.argv[1:]
    projects = "--projects" in sys.argv[1:]
    projects_scope = "--projects-scope" in sys.argv[1:]
    right_panel = "--right-panel" in sys.argv[1:]
    thread_details_narrow = "--thread-details-narrow" in sys.argv[1:]
    thread_details = "--thread-details" in sys.argv[1:]
    thread_details_items = "--thread-details-items" in sys.argv[1:]
    thread_details_inline = "--thread-details-inline" in sys.argv[1:]
    thread_details_inline_toggle = "--thread-details-inline-toggle" in sys.argv[1:]
    thread_details_inline_reopen = "--thread-details-inline-reopen" in sys.argv[1:]
    thread_details_popover_toggle = "--thread-details-popover-toggle" in sys.argv[1:]
    thread_details_tasks = "--thread-details-tasks" in sys.argv[1:]
    environments = "--environments" in sys.argv[1:]
    environments_load_balancing = "--environments-load-balancing" in sys.argv[1:]
    environments_pr_routing = "--environments-pr-routing" in sys.argv[1:]
    environments_menu = "--environments-menu" in sys.argv[1:]
    env_view_toggle = "--env-view-toggle" in sys.argv[1:]
    env_map_help = "--env-map-help" in sys.argv[1:]
    env_map_env_details = "--env-map-env-details" in sys.argv[1:]
    env_map_client_details = "--env-map-client-details" in sys.argv[1:]
    env_map_zoom = "--env-map-zoom" in sys.argv[1:]
    if env_map_env_details or env_map_client_details or env_map_zoom:
        settings_nav = True
    sharing_access = "--sharing-access" in sys.argv[1:]
    sharing_access_machine_menu = "--sharing-access-machine-menu" in sys.argv[1:]
    sharing_access_machine_icon_menu = "--sharing-access-machine-icon-menu" in sys.argv[1:]
    selection = "--selection" in sys.argv[1:]
    selection_drag = "--selection-drag" in sys.argv[1:]
    local_env_confirm = "--local-env-confirm" in sys.argv[1:]
    local_env_toggle = "--local-env-toggle" in sys.argv[1:]
    local_env_cancel = "--local-env-cancel" in sys.argv[1:]
    appearance = "--appearance" in sys.argv[1:]
    appearance_theme = "--appearance-theme" in sys.argv[1:]
    appearance_light = "--appearance-light" in sys.argv[1:]
    appearance_thread_details = "--appearance-thread-details" in sys.argv[1:]
    appearance_font_picker = "--appearance-font-picker" in sys.argv[1:]
    appearance_advanced_fold = "--appearance-advanced-fold" in sys.argv[1:]
    appearance_font_reject_nonmono = "--appearance-font-reject-nonmono" in sys.argv[1:]
    general_display = "--general-display" in sys.argv[1:]
    general_select_open = "--general-select-open" in sys.argv[1:]
    timeline_demo = "--timeline-demo" in sys.argv[1:]
    minimap_hover = "--minimap-hover" in sys.argv[1:]
    minimap_preview = "--minimap-preview" in sys.argv[1:]
    minimap_inview = "--minimap-inview" in sys.argv[1:]
    minimap_nav_hover = "--minimap-nav-hover" in sys.argv[1:]
    minimap_narrow = "--minimap-narrow" in sys.argv[1:]
    timeline_tool_call_visibility = "--timeline-tool-call-visibility" in sys.argv[1:]
    timeline_work_toggle = "--timeline-work-toggle" in sys.argv[1:]
    timeline_attachments = "--timeline-attachments" in sys.argv[1:]
    timeline_assistant_meta = "--timeline-assistant-meta" in sys.argv[1:]
    timeline_timers = "--timeline-timers" in sys.argv[1:]
    minimap_medium = "--minimap-medium" in sys.argv[1:]
    provider_demo = "--providers-demo" in sys.argv[1:]
    providers_codex = "--providers-codex" in sys.argv[1:]
    maintenance_demo = "--maintenance-demo" in sys.argv[1:]
    maintenance_background_demo = "--maintenance-background-demo" in sys.argv[1:]
    path = next(a for a in sys.argv[1:] if not a.startswith("--"))
    data = json.loads(Path(path).read_text())
    elements = data["elements"]
    by_key = {e["key"]: e for e in elements if "key" in e}
    texts = [e.get("text", "") for e in elements if e["role"] == "text"]
    failures = []

    def check(cond: bool, msg: str) -> None:
        if not cond:
            failures.append(msg)

    # rune-kit Switch 的 root 是透明的无障碍容器，轨道在紧随其后的 `control` 子元素。
    def switch_track(key: str):
        for idx, e in enumerate(elements):
            if e.get("key") == key:
                for child in elements[idx + 1 : idx + 4]:
                    if child.get("key") == "control":
                        return child
                return None
        return None

    check(data["warnings"] == [], f"布局警告: {data['warnings']}")

    titlebar = by_key.get("titlebar")
    check(titlebar is not None, "缺少 titlebar")
    if titlebar:
        check(
            abs(titlebar["rect"][3] - 34.0) < 0.01,
            f"titlebar 高度不是 34: {titlebar['rect']}",
        )

    # 窗口三按钮由 Rune 的 own_frame 按桌面 button-layout 绘制，不在视图树内；
    # 不再断言自绘的 minimize/maximize/fullscreen（那会造成重复按钮）。
    check("aa-t3code" not in texts, "标题栏面包屑不应出现应用名前缀（对齐上游 ChatHeader）")
    check("titlebar-breadcrumb" in by_key, "缺少真实面包屑 titlebar-breadcrumb")
    check("titlebar-breadcrumb-current" in by_key, "缺少面包屑当前线程标题")
    check(
        ("titlebar-breadcrumb-project" in by_key)
        == ("titlebar-breadcrumb-separator" in by_key),
        "面包屑项目段与分隔符应成对出现",
    )
    breadcrumb_current = by_key.get("titlebar-breadcrumb-current", {}).get("text", "")
    if breadcrumb_current != "New Thread":
        check("titlebar-breadcrumb-project" in by_key, "缺少面包屑项目段")
    else:
        check("titlebar-breadcrumb-project" not in by_key, "未选中线程时不应显示面包屑项目段")
    chrome_texts = [
        e.get("text", "")
        for e in elements
        if e["role"] == "text" and "settings-dialog" not in e.get("path", "")
    ]
    check(
        not any("已连接" in t or "未连接" in t or "已同步" in t for t in chrome_texts),
        "标题栏/主区域不应显示连接或同步状态文案",
    )
    check("right-panel-toggle" in by_key, "标题栏最右侧缺少右面板切换按钮")
    for name in ("window-control-minimize", "window-control-maximize", "window-control-close"):
        btn = by_key.get(name)
        if btn:
            check(
                btn.get("fill") == "#00000000",
                f"窗口按钮 {name} 默认状态不应有背景色: {btn.get('fill')}",
            )
    if thread_details_narrow:
        check(
            "thread-details-inline-surface" not in by_key
            and "thread-details-popover-content" not in by_key,
            "窄屏下线程详情不应默认打开（上游 popoverOpen=false）",
        )
    if thread_details:
        toggle = by_key.get("titlebar-thread-details-toggle")
        content = by_key.get("thread-details-popover-content")
        check(
            toggle is not None
            and toggle.get("role") == "button"
            and abs(toggle["rect"][2] - 28.0) < 0.01
            and abs(toggle["rect"][3] - 28.0) < 0.01,
            "标题栏缺少 28×28 线程详情切换按钮",
        )
        check(content is not None, "点击线程详情切换后未显示详情弹层")
        # 上游 ThreadDetailsPanel 按 THREAD_DETAILS_BLOCKS 渲染 Run on / Workspace 等区块，
        # 没有 Thread details 标题、Title/Activity/Status 元数据行，也不常驻 Choose what to show。
        for row in [
            "thread-details-row-environment",
            "thread-details-row-workspace",
            "thread-details-row-open-in",
        ]:
            check(row in by_key, f"线程详情弹层缺少区块行 {row}")
        open_in = by_key.get("thread-details-row-open-in")
        check(
            open_in is not None and open_in.get("text") == "Open in VS Code",
            "Open in 行未使用 serverConfig.availableEditors 的默认编辑器",
        )
        for row in [
            "thread-details-row-title",
            "thread-details-row-model",
            "thread-details-row-status",
            "thread-details-row-activity",
            "thread-details-choose-items",
        ]:
            check(row not in by_key, f"线程详情弹层不应出现上游不存在的行 {row}")
        if toggle and content:
            main = by_key.get("main")
            titlebar = by_key.get("titlebar")
            if main and titlebar:
                # 上游 ThreadDetailsCard.tsx:231-238 + ChatView.tsx:4245：
                # anchor 是聊天列 header（宽 main.w、高 titlebar.h），弹层右对齐 header 并下移 gap=12。
                # Rune FloatingPlacement 默认 8pt 窗口 margin（与上游 collisionPadding=0 差 4pt），
                # 故右缘距聊天列为 8pt；关键是独立于切换按钮、随聊天列宽度变化。
                check(
                    abs(
                        (main["rect"][0] + main["rect"][2])
                        - (content["rect"][0] + content["rect"][2])
                        - 8.0
                    )
                    < 1.0,
                    "线程详情弹层右缘未距聊天列右缘 8pt（应按聊天列 header 定位，而非按钮）",
                )
                check(
                    content["rect"][0] + content["rect"][2] > toggle["rect"][0] - 296.0,
                    "线程详情弹层未定位在聊天列右上区域",
                )
                check(
                    abs(content["rect"][1] - (titlebar["rect"][1] + titlebar["rect"][3] + 12.0))
                    < 1.0,
                    "线程详情弹层顶缘未距聊天 header 下缘 12pt",
                )
            check(
                abs(content["rect"][2] - 296.0) < 1.0,
                "线程详情 popover 宽度未对齐上游 280+16=296pt",
            )
            check(
                toggle.get("fill") != "#00000000",
                "窄屏 popover 打开时切换按钮未显示 pressed 态",
            )
    if thread_details_items:
        check("thread-details-items-menu-content" in by_key, "Choose what to show 未打开显示项菜单")
        for item in [
            "thread-details-item-environment",
            "thread-details-item-branch",
            "thread-details-item-usage",
            "thread-details-item-context",
            "thread-details-reset",
        ]:
            check(item in by_key, f"显示项菜单缺少 {item}")
        check(
            "thread-details-row-environment" not in by_key,
            "关闭 Environment 显示项后线程详情仍显示 Environment 区块",
        )
    if thread_details_inline:
        check(
            "thread-details-inline-surface" in by_key,
            "宽屏下线程详情未自动以内联卡片打开",
        )
        for row in [
            "thread-details-row-environment",
            "thread-details-row-workspace",
        ]:
            check(row in by_key, f"内联线程详情缺少区块行 {row}")
        check(
            "thread-details-row-model" not in by_key,
            "上游 RunContextSelector 不渲染 Model 行，内联线程详情不应出现",
        )
        check(
            "thread-details-row-title" not in by_key
            and "thread-details-choose-items" not in by_key,
            "内联线程详情不应出现上游不存在的标题行或常驻选择入口",
        )
        # 上游 ThreadDetailsCard.tsx:209-213 相对聊天 canvas 定位：
        # right = THREAD_DETAILS_CARD_GAP(12)、top = TITLEBAR_H(34) + gap(12)、width = 280。
        surface = by_key.get("thread-details-inline-surface")
        toggle = by_key.get("titlebar-thread-details-toggle")
        main = by_key.get("main")
        titlebar = by_key.get("titlebar")
        if surface and main and titlebar:
            check(
                abs(
                    (main["rect"][0] + main["rect"][2])
                    - (surface["rect"][0] + surface["rect"][2])
                    - 12.0
                )
                < 1.0,
                "内联线程详情右缘未距聊天 canvas 右缘 12pt",
            )
            check(
                abs(surface["rect"][1] - (titlebar["rect"][1] + titlebar["rect"][3] + 12.0))
                < 1.0,
                "内联线程详情顶缘未距标题栏下缘 12pt",
            )
            check(abs(surface["rect"][2] - 280.0) < 1.0, "内联线程详情宽度不为 280pt")
            # 上游 ThreadDetailsCard：dropdown-glass（--glass-opacity 80% + blur 12px）+ rounded-2xl(16pt)
            check(
                abs(surface["radius"] - 16.0) < 0.5,
                "内联线程详情圆角未对齐上游 rounded-2xl(16pt)",
            )
            check(
                abs(surface.get("backdropBlur", 0.0) - 12.0) < 0.5,
                "内联线程详情未应用上游 dropdown-glass blur(12px)",
            )
            check(
                surface.get("fill", "").endswith("cc"),
                "内联线程详情填充未应用上游 80% 玻璃透明度",
            )
        # 上游 ThreadDetailsControl：h-8(32pt)，13pt/500；ThreadDetailsSection：2xs(11pt)/500 muted
        env_row = by_key.get("thread-details-row-environment")
        if env_row and surface:
            style = env_row.get("textStyle", {})
            check(
                abs(style.get("size", 0.0) - 13.0) < 0.1
                and abs(style.get("weight", 0.0) - 500.0) < 0.1,
                "内联线程详情行文本未对齐上游 13pt/500",
            )
            # 上游 ThreadDetailsSection px-2(8) + ThreadDetailsControl px-2.5(10)
            # + 16pt leading icon + gap-2.5(8) = 42pt（图标行文本内缩）
            check(
                abs(env_row["rect"][0] - (surface["rect"][0] + 42.0)) < 1.0,
                "内联线程详情图标行文本未对齐上游 42pt 内缩",
            )
        check(
            "thread-details-popover-content" not in by_key,
            "宽屏下不应同时显示 popover 线程详情",
        )
        if toggle:
            check(
                toggle.get("fill") != "#00000000",
                "宽屏内联打开时切换按钮未显示 pressed 态",
            )
    if thread_details_inline_toggle:
        check(
            "thread-details-inline-surface" not in by_key
            and "thread-details-popover-content" not in by_key,
            "点击切换按钮后内联线程详情未关闭",
        )
        toggle = by_key.get("titlebar-thread-details-toggle")
        if toggle:
            check(
                toggle.get("fill") == "#00000000",
                "内联详情关闭后切换按钮仍显示 pressed 态",
            )
    if thread_details_inline_reopen:
        check(
            "thread-details-inline-surface" in by_key
            and "thread-details-popover-content" not in by_key,
            "宽屏下再次点击切换按钮未重新打开内联线程详情",
        )
    if thread_details_popover_toggle:
        check(
            "thread-details-inline-surface" not in by_key
            and "thread-details-popover-content" not in by_key,
            "窄屏下再次点击切换按钮未关闭 popover 线程详情",
        )
        toggle = by_key.get("titlebar-thread-details-toggle")
        if toggle:
            check(
                toggle.get("fill") == "#00000000",
                "popover 关闭后切换按钮仍显示 pressed 态",
            )
    if thread_details_tasks:
        for row in [
            "thread-details-inline-card-header-section-tasks",
            "thread-details-tasks-summary",
            "thread-details-row-tasks-current",
            "thread-details-row-task-0",
            "thread-details-row-task-1",
        ]:
            check(row in by_key, f"Agent tasks 区块缺少 {row}")
        check(
            "1/2" in " ".join(texts),
            "Agent tasks 完成数未对齐上游 done/total",
        )
        check(
            "1.2s" in " ".join(texts),
            "Agent tasks 步骤时长未按上游 formatDuration 格式化",
        )
    if right_panel:
        check("right-panel" in by_key, "点击切换后未显示右面板")
        check("right-panel-divider" in by_key, "右面板缺少 1px 分割线")
        check("right-panel-header" in by_key, "右面板展开后缺少 header")
        toggle = by_key.get("right-panel-toggle")
        header = by_key.get("right-panel-header")
        if toggle and header:
            check(
                toggle["rect"][1] >= header["rect"][1]
                and toggle["rect"][1] + toggle["rect"][3]
                <= header["rect"][1] + header["rect"][3] + 0.01,
                f"右面板展开后切换按钮未移入右面板 header: {toggle['rect']} vs {header['rect']}",
            )
        panel = by_key.get("right-panel")
        if panel and panel.get("rect"):
            check(
                abs(panel["rect"][0] + panel["rect"][2] - 1200.0) < 0.01,
                f"右面板未贴窗口右缘: {panel['rect']}",
            )
            check(
                abs(panel["rect"][2] - 241.0) < 0.01,
                f"右面板宽度不是 1px 分割线 + 240pt: {panel['rect']}",
            )
        rp_handle = by_key.get("right-panel-resize")
        rp_divider = by_key.get("right-panel-divider")
        check(rp_handle is not None, "缺少 right-panel-resize 手柄")
        if rp_handle and rp_divider:
            rp_handle_cx = rp_handle["rect"][0] + rp_handle["rect"][2] / 2.0
            rp_divider_cx = rp_divider["rect"][0] + rp_divider["rect"][2] / 2.0
            check(
                abs(rp_handle_cx - rp_divider_cx) < 0.01,
                f"右面板拖拽手柄中心未对齐分割线中心: handle={rp_handle['rect']} divider={rp_divider['rect']}",
            )
            rp_bar = by_key.get("right-panel-resize-bar")
            check(rp_bar is not None and abs(rp_bar["rect"][2] - 3.0) < 0.01, "右面板悬停高亮条宽度不是 3px")
            if rp_bar:
                rp_bar_cx = rp_bar["rect"][0] + rp_bar["rect"][2] / 2.0
                check(
                    abs(rp_bar_cx - rp_divider_cx) < 0.01,
                    f"右面板悬停高亮条中心未对齐分割线中心: bar={rp_bar['rect']} divider={rp_divider['rect']}",
                )

    root = by_key.get("root")
    main = by_key.get("main")
    if not appearance_theme and not appearance_light:
        check(root is not None and root.get("fill") == "#000000ff", "根背景不是主画布 #000000")
        check(main is not None and main.get("fill") == "#000000ff", "主区域背景不是 #000000")

    # 对齐 t3code `data-sidebar-control`：左侧窗口按钮与 SidebarTrigger 都在
    # 侧边栏树之外的 root 顶层 overlay 中，折叠/展开只切换图标与文案。
    control = by_key.get("sidebar-control")
    check(control is not None, "缺少 root 级 sidebar-control overlay")
    if control:
        check(
            control.get("path", "").startswith("root/"),
            f"sidebar-control 不在 root 顶层: {control.get('path')}",
        )
        check("/sidebar/" not in control.get("path", ""), f"sidebar-control 位于侧边栏树内: {control.get('path')}")
    toggle = by_key.get("sidebar-toggle")
    check(toggle is not None, "缺少常驻侧边栏折叠/展开按钮")
    if toggle:
        check(
            toggle.get("path", "").startswith("root/sidebar-control/"),
            f"sidebar-toggle 不在 sidebar-control overlay 内: {toggle.get('path')}",
        )
    check("sidebar-expand" not in by_key, "不应再有独立的 sidebar-expand 按钮")
    for name in ("window-control-minimize", "window-control-maximize", "window-control-close"):
        btn = by_key.get(name)
        if btn:
            check(
                btn.get("path", "").startswith("root/sidebar-control/"),
                f"窗口按钮 {name} 不在 sidebar-control overlay 内: {btn.get('path')}",
            )

    if collapsed:
        if toggle:
            check(toggle.get("label") == "展开侧边栏", f"折叠后切换按钮文案不是展开侧边栏: {toggle.get('label')}")
        for key in ("sidebar", "sidebar-divider", "sidebar-settings", "sidebar-resize"):
            check(key not in by_key, f"折叠后仍存在 {key}")
        if main:
            check(
                main["rect"][0] == 0.0 and abs(main["rect"][2] - 1200.0) < 0.01,
                f"折叠后主区域未占满宽度: {main['rect']}",
            )
        if titlebar:
            check(
                titlebar["rect"][0] == 0.0 and abs(titlebar["rect"][2] - 1200.0) < 0.01,
                f"折叠后 titlebar 未占满宽度: {titlebar['rect']}",
            )
    else:
        if toggle:
            check(toggle.get("label") == "折叠侧边栏", f"展开时切换按钮文案不是折叠侧边栏: {toggle.get('label')}")
        check("Threads" not in texts, "侧边栏折叠按钮不应带 Threads 文字")
        check("sidebar-search" in by_key, "侧边栏缺少搜索框")
        check("sidebar-search-input" in by_key, "侧边栏缺少搜索输入框")
        check("sidebar-projects" in by_key, "侧边栏缺少 Projects 按钮")
        check("sidebar-new-thread" in by_key, "侧边栏缺少 New Thread 按钮")
        # 对齐上游 Sidebar.tsx:2607-2615：Working/Snoozed 仅 count>0 显示，Settled 始终显示。
        # 默认 live proof 的两条线程均为完成（Done）；--interacted 发出的消息可能仍处于
        # Working 或已快速完成（aimock 确定性回复），因此按是否存在活跃徽标判断。
        if not filtered and not filtered_cleared and not sidebar_search:
            active_labels = [
                e for k, e in by_key.items()
                if k.startswith("status-label-") and e.get("text") != "Done"
            ]
            if active_labels:
                check("shelf-header-Working" in by_key, "Working 有线程时缺少货架标题")
            else:
                check("shelf-header-Working" not in by_key, "Working 为 0 时不应显示货架标题")
            check("shelf-header-Snoozed" not in by_key, "Snoozed 为 0 时不应显示货架标题")
        check("shelf-header-Settled" in by_key, "侧边栏缺少 Settled 货架标题")
        hdr = by_key.get("shelf-header-Settled")
        if hdr:
            check(
                abs(hdr["rect"][3] - 32.0) < 0.01,
                f"Settled 货架标题高度非 32pt: {hdr['rect']}",
            )
        sidebar = by_key.get("sidebar")
        divider = by_key.get("sidebar-divider")
        topbar = by_key.get("sidebar-topbar")
        footer = by_key.get("sidebar-footer")
        settings_btn = by_key.get("sidebar-settings")
        handle = by_key.get("sidebar-resize")
        check(sidebar is not None, "缺少 sidebar 面板")
        if sidebar:
            if not appearance_theme and not appearance_light:
                check(sidebar.get("fill") == "#000000ff", f"侧边栏背景不是纯黑: {sidebar.get('fill')}")
            check(
                sidebar["rect"][0] == 0.0
                and sidebar["rect"][1] == 0.0
                and abs(sidebar["rect"][3] - 760.0) < 0.01,
                f"侧边栏不是全高: {sidebar['rect']}",
            )
        check(divider is not None, "缺少 sidebar-divider 全高分割线")
        if divider:
            check(
                abs(divider["rect"][2] - 1.0) < 0.01
                and divider["rect"][1] == 0.0
                and abs(divider["rect"][3] - 760.0) < 0.01,
                f"分割线不是 1px 全高: {divider['rect']}",
            )
            if not appearance_theme and not appearance_light:
                check(
                    divider.get("fill") == "#141414ff",
                    f"分割线颜色不是 #141414: {divider.get('fill')}",
                )
        if sidebar and divider:
            sb_right = sidebar["rect"][0] + sidebar["rect"][2]
            check(
                abs(divider["rect"][0] - sb_right) < 0.01,
                "分割线未紧贴侧边栏右缘",
            )
            if main:
                check(
                    abs(main["rect"][0] - (divider["rect"][0] + 1.0)) < 0.01,
                    f"主区域未紧接分割线: main={main['rect']} divider={divider['rect']}",
                )
            if titlebar:
                check(
                    abs(titlebar["rect"][0] - main["rect"][0]) < 0.01
                    and abs(titlebar["rect"][2] - main["rect"][2]) < 0.01,
                    f"titlebar 未从侧边栏右缘开始: {titlebar['rect']}",
                )
        if topbar:
            check(
                topbar["rect"][1] == 0.0 and abs(topbar["rect"][3] - 34.0) < 0.01,
                f"侧边栏顶部 chrome 高度不是 34: {topbar['rect']}",
            )
        check(footer is not None, "缺少 sidebar-footer")
        if footer:
            check(
                abs(footer["rect"][1] + footer["rect"][3] - 760.0) < 0.01,
                f"侧边栏底部 footer 未贴底: {footer['rect']}",
            )
        check(
            settings_btn is not None and settings_btn["role"] == "button",
            "缺少侧边栏 Settings 按钮",
        )
        if settings_btn and footer:
            fy0 = footer["rect"][1]
            check(
                settings_btn["rect"][1] >= fy0
                and settings_btn["rect"][1] + settings_btn["rect"][3]
                <= fy0 + footer["rect"][3] + 0.01,
                f"Settings 按钮不在 footer 内: {settings_btn['rect']} vs {footer['rect']}",
            )
        if settings_btn:
            check(
                abs(settings_btn["rect"][2] - 32.0) < 0.01
                and abs(settings_btn["rect"][3] - 32.0) < 0.01,
                f"侧边栏 footer 图标非 32pt（上游 SidebarMenuButton size=icon）: {settings_btn['rect']}",
            )
        # 对齐上游 SidebarThreadRow.tsx 卡片几何：px 10 / py 8 / radius 6 / 高 78pt（无第三行）。
        thread_cards = [
            e for k, e in by_key.items() if k.startswith("thread-") and ":" in k and not k.startswith("thread-details-")
        ]
        for card in thread_cards:
            check(
                abs(card["rect"][3] - 78.0) < 0.01,
                f"侧边栏线程卡片高度非 78pt: {card['rect']}",
            )
        thread_lines = [e for k, e in by_key.items() if k.startswith("sidebar-row-lines-")]
        for card, lines in zip(thread_cards, thread_lines):
            check(
                abs((lines["rect"][0] - card["rect"][0]) - 10.0) < 0.01
                and abs((lines["rect"][1] - card["rect"][1]) - 8.0) < 0.01,
                f"侧边栏线程卡片内容内边距非 10/8pt: card={card['rect']} lines={lines['rect']}",
            )
        # 上游 collapsible-section-header.tsx:38 的 h-px bg-sidebar-border/50 细线。
        shelf_rules = [
            e for k, e in by_key.items() if k.startswith("shelf-rule-") and e.get("fill") == "#14141480"
        ]
        if hdr:
            check(len(shelf_rules) >= 1, "Settled 货架标题缺少 1px 分隔细线")
        # 上游 ProjectMonogram.tsx:33-43：16pt 容器内 8.25pt / 700 等宽双字母。
        monograms = [
            e for e in elements
            if e.get("textStyle", {}).get("size") == 8.25
            and len(e.get("text", "")) == 2
        ]
        check(len(monograms) >= 1, "侧边栏缺少项目 monogram")
        for e in monograms:
            st = e["textStyle"]
            check(
                st["weight"] == 700.0 and "Mono" in st.get("family", ""),
                f"项目 monogram 非 700 等宽: {st}",
            )
        # 上游 DIMMED_PROJECT_ICON_CLASS_NAME：非 active 行 opacity-40、选中行 1.0。
        project_tiles = [
            e for e in elements
            if e.get("radius") == 4.0
            and abs(e["rect"][2] - 16.0) < 0.01
            and abs(e["rect"][3] - 16.0) < 0.01
            and e.get("label")
        ]
        check(len(project_tiles) >= 2, "侧边栏缺少项目图标 tile")
        for e in project_tiles:
            meta = [
                t for t in elements
                if t.get("text") == e.get("label")
                and t.get("color") == "#818181ff"
                and t.get("textStyle", {}).get("size") == 12.0
                and t.get("textStyle", {}).get("weight") == 400.0
            ]
            check(len(meta) >= 1, f"项目名未使用 secondary-label 12/400: {e.get('label')}")
        check(
            any(abs(e["opacity"] - 1.0) < 0.01 for e in project_tiles)
            and (
                len(thread_cards) < 2
                or any(abs(e["opacity"] - 0.4) < 0.01 for e in project_tiles)
            ),
            "项目图标未按选中/非选中切换 opacity-40",
        )
        check(handle is not None, "缺少 sidebar-resize 手柄")
        if handle:
            check(
                handle["rect"][1] == 0.0 and abs(handle["rect"][3] - 760.0) < 0.01,
                f"拖拽手柄不是全高: {handle['rect']}",
            )
            if divider:
                handle_cx = handle["rect"][0] + handle["rect"][2] / 2.0
                divider_cx = divider["rect"][0] + divider["rect"][2] / 2.0
                check(
                    abs(handle_cx - divider_cx) < 0.01,
                    f"侧边栏拖拽手柄中心未对齐分割线中心: handle={handle['rect']} divider={divider['rect']}",
                )
            bar = by_key.get("sidebar-resize-bar")
            check(bar is not None and abs(bar["rect"][2] - 3.0) < 0.01, "侧边栏悬停高亮条宽度不是 3px")
            if bar and divider:
                bar_cx = bar["rect"][0] + bar["rect"][2] / 2.0
                divider_cx = divider["rect"][0] + divider["rect"][2] / 2.0
                check(
                    abs(bar_cx - divider_cx) < 0.01,
                    f"侧边栏悬停高亮条中心未对齐分割线中心: bar={bar['rect']} divider={divider['rect']}",
                )

    # 基础 proof 使用 live dev server 快照：两条线程均为未读完成运行（pi/aimock 确定性基线），
    # 行右上角应显示成功色 Done 状态徽标（而非相对时间）。
    if len(sys.argv) == 2:
        status_slots = [e for k, e in by_key.items() if k.startswith("status-slot-")]
        status_labels = [e for k, e in by_key.items() if k.startswith("status-label-")]
        status_icons = [e for k, e in by_key.items() if k.startswith("status-icon-")]
        check(len(status_slots) == 2, f"未读完成线程缺少状态徽标槽位: {len(status_slots)}")
        check(len(status_labels) == 2, f"未读完成线程缺少状态徽标文案: {len(status_labels)}")
        check(len(status_icons) == 2, f"未读完成线程缺少状态徽标图标: {len(status_icons)}")
        for label in status_labels:
            check(label.get("text") == "Done", f"完成线程徽标文案不是 Done: {label.get('text')}")
            check(
                label.get("color") == "#00d492ff",
                f"完成线程徽标颜色不是深色主题 success-foreground #00d492: {label.get('color')}",
            )
        for icon_el in status_icons:
            rect = icon_el.get("rect", [0, 0, 0, 0])
            check(
                abs(rect[2] - 14.0) < 0.01 and abs(rect[3] - 14.0) < 0.01,
                f"状态徽标图标不是 14pt (size-3.5): {rect}",
            )
            check(
                icon_el.get("color") == "#00d492ff",
                f"状态徽标图标颜色不是 #00d492: {icon_el.get('color')}",
            )

    composer = by_key.get("composer")
    composer_surface = by_key.get("composer-surface")
    check(
        composer_surface is not None
        and composer_surface.get("role") == "group"
        and composer_surface.get("radius") == 16.0,
        "缺少圆角 composer-surface 容器（rounded-2xl）",
    )
    settings_view = by_key.get("settings-view")
    if settings or settings_nav or min_width:
        check(composer is not None and composer["role"] == "textbox", "设置模态下背景会话 composer 应仍在")
    else:
        check(composer is not None and composer["role"] == "textbox", "缺少 composer 输入框")
        check("send" in by_key and by_key["send"]["role"] == "button", "缺少 Send 按钮")
        send = by_key["send"]
        send_rect = send.get("rect", [0, 0, 0, 0])
        check(
            abs(send_rect[2] - 32.0) < 0.01
            and abs(send_rect[3] - 32.0) < 0.01
            and send.get("radius") == 999.0,
            f"Send 按钮应为 32pt 圆形（h-8 w-8 rounded-full）: {send}",
        )
        check("Send" not in texts, "composer 仍显示文字 Send 按钮，应改为箭头图标按钮")
        check("composer-footer" in by_key, "缺少 composer-footer 底部控件行")
        check(
            by_key.get("composer-attach", {}).get("label") == "Attach files",
            "Composer 缺少上游 Attach files 按钮",
        )
        check(
            "composer-model-picker" in by_key
            and by_key["composer-model-picker"].get("role") == "button",
            "Composer 缺少上游模型选择器按钮",
        )
        check(
            by_key.get("composer-voice", {}).get("label") == "Start voice input"
            and by_key["composer-voice"].get("role") == "button",
            "Composer 缺少上游 Start voice input 按钮",
        )
        check(
            "composer-model-picker" in by_key
            and "composer-voice" in by_key
            and "send" in by_key
            and by_key["composer-model-picker"]["rect"][0]
            < by_key["composer-voice"]["rect"][0]
            < by_key["send"]["rect"][0],
            "Composer 底部顺序应为 模型选择器 → voice → 发送按钮（对齐 ComposerFooterPrimaryActions）",
        )
        check(
            composer is not None
            and abs(composer["rect"][3] - 54.0) < 0.5
            and abs(composer.get("textStyle", {}).get("lineHeight", 0.0) - 22.75) < 0.1,
            "composer 输入框未对齐上游多行行高（leading-relaxed 22.75pt、min-h 2lh+8pt = 54pt）",
        )
        send_arrow = next(
            (
                e
                for e in elements
                if e.get("role") == "icon"
                and send.get("path", "") + "/" in e.get("path", "")
            ),
            None,
        )
        check(send_arrow is not None, "Send 按钮内缺少向上箭头图标")
        if send_arrow is not None:
            ar = send_arrow["rect"]
            sr = send["rect"]
            dx = (ar[0] + ar[2] / 2.0) - (sr[0] + sr[2] / 2.0)
            dy = (ar[1] + ar[3] / 2.0) - (sr[1] + sr[3] / 2.0)
            check(abs(dx) < 0.5 and abs(dy) < 0.5, f"Send 箭头图标未居中: dx={dx}, dy={dy}")

    a11y = data["accessibility"]
    a11y_nodes = {}

    def index_a11y(node):
        key = node.get("key")
        if key:
            a11y_nodes[key] = node
        for child in node.get("children", []):
            index_a11y(child)

    index_a11y(a11y)
    def walk(node, out):
        if node.get("role") == "label":
            out.append(node.get("name", ""))
        for child in node.get("children", []):
            walk(child, out)

    labels: list[str] = []
    walk(a11y, labels)
    settings_modes = (
        settings
        or settings_nav
        or min_width
        or labs
        or environments
        or environments_load_balancing
        or environments_menu
        or env_view_toggle
        or env_map_help
        or env_map_env_details
        or env_map_client_details
        or env_map_zoom
        or sharing_access
        or sharing_access_machine_menu
        or sharing_access_machine_icon_menu
        or selection
        or selection_drag
        or local_env_confirm
        or local_env_toggle
        or local_env_cancel
        or appearance
        or appearance_theme
        or appearance_light
        or appearance_thread_details
        or appearance_font_picker
        or appearance_advanced_fold
        or appearance_font_reject_nonmono
        or general_display
        or general_select_open
        or timeline_demo
        or provider_demo
        or providers_codex
        or maintenance_demo
        or maintenance_background_demo
        or settings_chat
        or settings_voice
        or composer_model_picker_add_provider
        or settings_close
        or projects
        or projects_scope
        or environments_pr_routing
        or env_map_env_details
    )
    # 设置页是 modal dialog，Rune 的 a11y modal mask 会裁剪背景会话；
    # `send` 的 submitLabel 只在非模态用例断言（与上游 aria-modal 语义一致）。
    if not settings_modes:
        check(
            a11y_nodes.get("send", {}).get("name") == "Submit message",
            "发送按钮缺少上游 submitLabel 无障碍标签（Submit message）",
        )

    stats = f"线程 {sum(1 for k in by_key if k.startswith('thread-') and not k.startswith('thread-details-'))} · 时间线 {sum(1 for k in by_key if k.startswith('turn-item-'))} 项"

    if interacted:
        check(
            any("proof from rune script" in s for s in labels),
            "脚本化输入后时间线未出现发送的消息",
        )
    if filtered:
        check("sidebar-projects-dot" in by_key, "项目筛选后 Projects 按钮缺少筛选圆点")
        check("clear-scope" not in by_key, "侧边栏不应再显示旧的项目列表清除行")
        check("projects-menu-content" not in by_key, "选中项目后 Projects 菜单未关闭")
        chip_row = by_key.get("sidebar-project-scope-row")
        chip = by_key.get("sidebar-project-scope-chip")
        check(chip_row is not None, "项目筛选后缺少范围 chip 行")
        check(chip is not None and chip.get("role") == "button", "项目筛选后缺少 Show all projects chip")
        if chip:
            check(
                abs(chip["rect"][3] - 28.0) < 0.01,
                f"项目范围 chip 高度不是 28（上游 outline size=xs）: {chip['rect']}",
            )
            check(
                chip["rect"][0] >= 8.0 - 0.01 and chip["rect"][0] <= 9.0,
                f"项目范围 chip 未对齐侧边栏 8pt 内边距: {chip['rect']}",
            )
            check(
                "Show all projects" in json.dumps(a11y_nodes.get("sidebar-project-scope-chip", {})),
                "项目范围 chip 缺少 aria-label Show all projects",
            )
        search_row = by_key.get("sidebar-search-row")
        if search_row and chip_row:
            check(
                chip_row["rect"][1] >= search_row["rect"][1] + search_row["rect"][3] - 0.01,
                "项目范围 chip 行应位于搜索行下方",
            )
        check("sidebar-project-scope-name" in by_key, "项目范围 chip 缺少项目名")
        check(
            sum(1 for k in by_key if k.startswith("thread-") and ":" in k and not k.startswith("thread-details-")) == 1,
            "项目筛选后线程数不为 1",
        )
    if filtered_cleared:
        check("sidebar-project-scope-row" not in by_key, "清除筛选后仍显示项目范围 chip 行")
        check("sidebar-project-scope-chip" not in by_key, "清除筛选后仍显示项目范围 chip")
        check("sidebar-projects-dot" not in by_key, "清除筛选后仍显示 Projects 圆点")
        check("projects-menu-content" not in by_key, "清除筛选后 Projects 菜单仍打开")
        check(
            sum(1 for k in by_key if k.startswith("thread-") and ":" in k and not k.startswith("thread-details-")) == 2,
            "清除筛选后线程数未恢复为 2",
        )
    if projects_menu:
        check("projects-menu-content" in by_key, "点击 Projects 后未弹出菜单")
        check("projects-menu-item-add" in by_key, "Projects 菜单首项缺少 Add project")
        check("projects-menu-item-all" in by_key, "Projects 菜单次项缺少 All projects")
        check("projects-menu-project-0" in by_key, "Projects 菜单缺少项目行")
        add_el = by_key.get("projects-menu-item-add")
        all_el = by_key.get("projects-menu-item-all")
        if add_el and all_el:
            check(
                add_el["rect"][1] < all_el["rect"][1],
                "Projects 菜单前两项顺序应为 Add project、All projects",
            )
        check("sidebar-projects-dot" not in by_key, "未筛选时不应显示 Projects 告警圆点")
    if resized:
        handle = by_key.get("sidebar-resize")
        divider = by_key.get("sidebar-divider")
        check(handle is not None, "缺少侧边栏宽度手柄")
        if handle:
            # 默认 256pt，脚本拖拽 +80pt → 336pt；panel 335 + divider 1。
            check(
                abs(handle["rect"][0] - 332.0) < 20.0,
                f"拖拽后侧边栏宽度未变化: {handle['rect']}",
            )
            check(
                abs(handle["rect"][3] - 760.0) < 0.01,
                f"拖拽后手柄不是全高: {handle['rect']}",
            )
        if divider:
            check(
                abs(divider["rect"][0] - 335.0) < 20.0
                and abs(divider["rect"][3] - 760.0) < 0.01,
                f"拖拽后分割线异常: {divider['rect']}",
            )
            if handle:
                handle_cx = handle["rect"][0] + handle["rect"][2] / 2.0
                divider_cx = divider["rect"][0] + divider["rect"][2] / 2.0
                check(
                    abs(handle_cx - divider_cx) < 0.01,
                    f"拖拽后侧边栏手柄中心未对齐分割线中心: handle={handle['rect']} divider={divider['rect']}",
                )
    if settings or settings_nav or min_width:
        check(settings_view is not None, "点击 Settings 按钮后未打开设置模态对话框")
        scrim = by_key.get("settings-dialog-scrim")
        dialog = by_key.get("settings-panel")
        check(scrim is not None, "设置模态缺少遮罩层")
        check(dialog is not None and dialog.get("role") == "dialog", "设置模态缺少 dialog 面板")
        if scrim:
            check(
                scrim["rect"][:2] == [0.0, 0.0]
                and abs(scrim["rect"][2] - 1200.0) < 0.01
                and abs(scrim["rect"][3] - 760.0) < 0.01,
                f"遮罩未覆盖全窗口: {scrim['rect']}",
            )
            check(
                abs(scrim.get("backdropBlur", 0.0) - 4.0) < 0.01,
                f"设置模态遮罩缺少 blur(4px): {scrim.get('backdropBlur')}",
            )
        check("settings-nav-chat" in by_key, "设置页导航缺少 Chat 入口")
        check("settings-nav-labs" in by_key, "设置页导航缺少 Labs 入口")
        check("settings-nav-access" in by_key, "设置页导航缺少 Sharing & access 入口")
        check("settings-nav-maintenance" in by_key, "设置页导航缺少 Maintenance 入口")
        check("settings-header" in by_key, "设置页缺少 48px SettingsBreadcrumb 头部")
        check("settings-search-kbd" in by_key, "设置页搜索框缺少 / 快捷键提示")
        check("settings-nav-footer" in by_key, "设置页导航底部缺少 T3 Connect 登录入口")
        check("Sign in to T3 Connect" in texts, "设置页导航底部缺少登录文案")
        if dialog:
            check(
                abs(dialog["rect"][0] - 40.0) < 0.01
                and abs(dialog["rect"][1] - 40.0) < 0.01
                and abs(dialog["rect"][2] - 1120.0) < 0.01
                and abs(dialog["rect"][3] - 680.0) < 0.01,
                f"设置模态不是 40pt 边距的 1120×680 居中面板: {dialog['rect']}",
            )
        check("settings-nav" in by_key, "设置页缺少左侧导航")
        check("settings-search" in by_key, "设置页缺少搜索框")
        check("settings-content-area" in by_key, "设置页缺少右侧内容区")
        check("settings-content" in by_key, "设置页缺少滚动内容区")
        check("settings-header" in by_key, "设置模态缺少关闭按钮所在头部")
        check("settings-close" in by_key, "设置模态缺少关闭按钮")
        check("sidebar-settings" in by_key, "设置模态打开时侧边栏被隐藏")
        panel = by_key.get("settings-panel")
        nav = by_key.get("settings-nav")
        divider = by_key.get("settings-divider")
        content = by_key.get("settings-content-area")
        header = by_key.get("settings-header")
        if panel:
            check(
                panel.get("borderColor") == "#191919ff",
                f"设置模态边框未对齐 T3 Code dark border token (#191919): {panel.get('borderColor')}",
            )
            check(
                abs(panel.get("radius", 0.0) - 16.0) < 0.01,
                f"设置模态圆角不是 rounded-2xl(16pt): {panel.get('radius')}",
            )
            check(
                panel.get("clips") is True,
                "设置模态未裁剪子元素（圆角边框可能被覆盖）",
            )
            shadows = panel.get("shadows") or []
            shadow = next((sh for sh in shadows if not sh.get("inset")), None)
            check(
                shadow is not None
                and abs(shadow.get("y", 0.0) - 25.0) < 0.01
                and abs(shadow.get("blur", 0.0) - 50.0) < 0.01
                and shadow.get("color") == "#00000066",
                f"设置模态阴影未对齐 shadow-2xl/40: {shadows}",
            )
        if settings_view and panel:
            check(
                abs(settings_view["rect"][0] - (panel["rect"][0] + 1.0)) < 0.01
                and abs(settings_view["rect"][1] - (panel["rect"][1] + 1.0)) < 0.01
                and abs(settings_view["rect"][2] - (panel["rect"][2] - 2.0)) < 0.01
                and abs(settings_view["rect"][3] - (panel["rect"][3] - 2.0)) < 0.01,
                f"设置模态内容区未内缩 1pt 边框: panel={panel['rect']} view={settings_view['rect']}",
            )
        if header and panel:
            check(
                abs(header["rect"][1] - (panel["rect"][1] + 1.0)) < 0.01
                and abs(header["rect"][3] - 48.0) < 0.01,
                f"设置页头部不是 48pt 高: {header['rect']}",
            )
        if nav and panel:
            check(
                abs(nav["rect"][2] - 240.0) < 0.01
                and abs(nav["rect"][1] - (panel["rect"][1] + 1.0)) < 0.01
                and abs(nav["rect"][3] - (panel["rect"][3] - 2.0)) < 0.01,
                f"设置导航宽度/高度不是 240×678（面板内缩 1pt 边框）: {nav['rect']}",
            )
        if settings_view and panel and divider and nav and content:
            check(
                abs(divider["rect"][2] - 1.0) < 0.01
                and abs(divider["rect"][3] - (panel["rect"][3] - 2.0)) < 0.01
                and abs(divider["rect"][0] - (nav["rect"][0] + nav["rect"][2])) < 0.01
                and abs(content["rect"][0] - (divider["rect"][0] + 1.0)) < 0.01
                and abs(content["rect"][3] - (panel["rect"][3] - 2.0)) < 0.01,
                f"设置页分割线/内容区布局异常: panel={panel['rect']} nav={nav['rect']} divider={divider['rect']} content={content['rect']}",
            )
        if settings:
            check("General" in texts, "设置页未显示 General 标题")
            check("Sidebar width" in texts, "General 设置页缺少侧边栏宽度项")
            check("general-display-section" in by_key, "General 缺少 Display 区块")
            for key in [
                "display-usage-consumed",
                "display-usage-consumed-switch",
                "display-language",
                "display-language-trigger",
                "display-time-format",
                "display-time-format-trigger",
            ]:
                check(key in by_key, f"General Display 缺少 {key}")
            for label in [
                "Display",
                "Show usage consumed",
                "Language",
                "Time format",
                "System default follows your browser or OS language.",
                "System default follows your browser or OS clock preference.",
            ]:
                check(label in texts, f"General Display 缺少文案 {label}")
    # t3code `EnvironmentsMap.tsx:1075-1109`：画布下方图例与缩放按钮组。
    if settings_nav or env_view_toggle or env_map_help:
        for key in [
            "env-map-footer",
            "env-map-legend",
            "env-map-legend-in-use",
            "env-map-legend-standby",
            "env-map-legend-offline",
            "env-map-legend-link",
            "env-map-zoom-controls",
            "env-map-zoom-out",
            "env-map-zoom-in",
            "env-map-zoom-fit",
        ]:
            check(key in by_key, f"Map 缺少图例/缩放控件 {key}")
        for label in ["In use", "Standby", "Offline", "Link"]:
            check(label in texts, f"Map 图例缺少 {label}")
        footer = by_key.get("env-map-footer")
        canvas = by_key.get("env-map-canvas")
        if footer and canvas:
            check(
                abs(footer["rect"][1] - (canvas["rect"][1] + canvas["rect"][3])) < 0.01,
                "Map 图例栏应位于画布下方而非覆盖画布",
            )
        for key, label in [
            ("env-map-zoom-out", "Zoom out"),
            ("env-map-zoom-in", "Zoom in"),
            ("env-map-zoom-fit", "Fit the map to view"),
        ]:
            node = a11y_nodes.get(key)
            check(
                node is not None and label in json.dumps(node, ensure_ascii=False),
                f"Map 缩放按钮 {key} 缺少 aria-label {label}",
            )
    if min_width:
        check("20 px" in texts, "接口字号未调到 20 px（上游 Select 格式）")
        check("260 pt" in texts, "最小侧边栏宽度未按 13×20=260pt 对齐 t3code")
    if sidebar_search:
        check("sidebar-search-clear" not in by_key, "清除搜索后仍显示清除按钮")
        check(sum(1 for k in by_key if k.startswith("thread-") and ":" in k and not k.startswith("thread-details-")) == 2, "清除搜索后线程未恢复")
    if new_thread:
        check("draft-hero" in by_key, "点击 New Thread 后未显示空会话欢迎区")
        check("draft-hero-project" in by_key, "空会话欢迎区缺少项目选择器")
        check(
            "Choose a project" in by_key.get("draft-hero-project", {}).get("text", ""),
            "空会话欢迎区缺少 Choose a project 文案",
        )
        check(
            sum(1 for k in by_key if k.startswith("turn-item-")) == 0,
            "点击 New Thread 后时间线仍有内容",
        )
        check(sum(1 for k in by_key if k.startswith("thread-") and ":" in k and not k.startswith("thread-details-")) == 2, "New Thread 不应删除线程列表")
        hero = by_key.get("draft-hero")
        surface = by_key.get("composer-surface")
        chat_width = by_key.get("chat-width")
        if hero and surface and chat_width:
            check(
                hero["rect"][1] + hero["rect"][3] <= surface["rect"][1] + 0.5,
                "空会话欢迎标题应与 Composer 上下排列而非重叠",
            )
            center = chat_width["rect"][1] + chat_width["rect"][3] / 2.0
            composer_center = surface["rect"][1] + surface["rect"][3] / 2.0
            check(
                abs(composer_center - center) < 24.0,
                f"New Thread 时 Composer 应垂直居中（上游 isDraftHeroState），偏差 {composer_center - center:.1f}pt",
            )
    if composer_model_picker:
        check("composer-model-picker-menu-content" in by_key, "模型选择器弹层未打开")
        check(
            any(k.startswith("composer-model-picker-menu-option-") for k in by_key),
            "模型选择器弹层缺少模型选项",
        )
        check(
            "composer-model-picker-menu-rail" in by_key
            and "composer-model-picker-menu-right" in by_key
            and "composer-model-picker-effort" in by_key
            and by_key["composer-model-picker-menu-rail"]["rect"][0]
            < by_key["composer-model-picker-menu-right"]["rect"][0]
            < by_key["composer-model-picker-effort"]["rect"][0],
            "上游模型选择器弹层应为左侧 provider 栏 + 右侧模型列 + 第三栏 Effort 结构",
        )
        check(
            by_key.get("composer-model-picker-menu-content", {}).get("rect", [])[2:] == [552.0, 346.0],
            "模型选择器弹层尺寸应对齐上游 w-11 + max-w-90 + w-48 / h-86.5",
        )
        check(
            by_key.get("composer-model-picker-effort-suffix", {}).get("text", "")
            and any(k.startswith("composer-model-picker-effort-check-") for k in by_key),
            "触发器应显示默认思考等级后缀，第三栏应勾选默认档位",
        )
        check(
            "composer-model-picker-effort-header" in by_key
            and any(
                k.startswith("composer-model-picker-effort-")
                for k in by_key
                if k != "composer-model-picker-effort-header"
                and k != "composer-model-picker-effort-rows"
                and k != "composer-model-picker-effort-scroll"
            ),
            "第三栏应展示 Effort 标题与选项行",
        )
        check(
            "composer-model-picker-search" in by_key
            and "Search models" in by_key["composer-model-picker-search"].get("label", ""),
            "模型选择器缺少上游 Search models... 搜索框",
        )
        check(
            "composer-model-picker-favorites" in by_key
            and any(k.startswith("composer-model-picker-provider-") for k in by_key)
            and "composer-model-picker-selected-indicator" in by_key,
            "模型选择器左侧应含 Favorites、provider 图标与选中指示条",
        )
        check(
            any(k.startswith("composer-model-picker-favorite-") for k in by_key),
            "模型行缺少上游收藏星按钮",
        )
        check(
            "composer-model-picker-add-provider" in by_key
            and by_key["composer-model-picker-add-provider"]["rect"][1]
            > by_key["composer-model-picker-rail-scroll"]["rect"][1],
            "左栏底部应钉住上游 Add provider 按钮",
        )
    if composer_model_picker_add_provider:
        check("settings-providers-page" in by_key or "providers-list" in by_key, "Add provider 应跳转到 Settings → Providers")
        check("composer-model-picker-menu-content" not in by_key, "Add provider 后应关闭模型选择器弹层")
    if composer_model_picker_filter:
        option_labels = [
            e.get("label")
            for e in elements
            if e.get("key", "").startswith("composer-model-picker-menu-option-")
        ]
        check(
            len(option_labels) == 2
            and all("5.1" in (label or "") for label in option_labels),
            "搜索 5.1 后应只显示匹配的模型",
        )
        check(
            by_key.get("composer-model-picker-search", {}).get("text") == "5.1",
            "搜索框应保留输入内容",
        )
    if composer_model_picker_select:
        check(
            "composer-trigger-provider-icon" in by_key
            and by_key["composer-trigger-provider-icon"].get("rect", [0, 0, 0, 0])[2:] == [16.0, 16.0],
            "选中模型后触发器应显示 16pt 圆形 agent 提供商图标（ProviderInstanceIcon）",
        )
        check(
            "composer-model-picker" in by_key
            and "composer-trigger-provider-icon" in by_key
            and by_key["composer-trigger-provider-icon"]["rect"][0]
            >= by_key["composer-model-picker"]["rect"][0],
            "提供商图标应在模型选择器内部",
        )
        check(
            "composer-model-picker-menu-content" in by_key
            and "composer-model-picker-effort" in by_key,
            "上游 handleInstanceModelChange 在 docked 弹层选模型后不关闭，以便继续在第三栏选择 Effort",
        )
    if composer_model_picker_effort:
        check(
            "composer-model-picker-menu-content" in by_key
            and "composer-model-picker-effort-check-1" in by_key,
            "选择 Effort 后弹层保持展开且第三栏选中勾更新",
        )
        check(
            by_key.get("composer-model-picker", {}).get("label") == "gpt-5.4",
            "选模型与 Effort 后触发器应显示所选模型",
        )
    if composer_model_picker_opencode:
        check(
            by_key.get("composer-model-picker", {}).get("label") == "Agnes 2.0 Flash",
            "在 opencode 左栏选模型后应保持该 provider 的模型，而非回退到 codex 首模型",
        )
        check(
            [
                e.get("label")
                for e in elements
                if e.get("key", "").startswith("composer-model-picker-effort-")
                and e.get("role") == "radio"
            ] == ["Default", "Low", "Medium", "High"],
            "第三栏应显示所选 opencode 模型的 Effort 档位",
        )
    if composer_voice:
        check(
            "composer-voice-notice" in by_key
            and any("invalid_command" in e.get("text", "") for e in elements),
            "转写失败时应显示上游 ComposerSpeechNotice 错误行与 missing-model 原因",
        )
        check(
            by_key.get("composer-voice", {}).get("label") == "Start voice input",
            "失败后 voice 按钮应回到可重试的 Start voice input 状态",
        )
    if settings_voice:
        check("settings-voice-page" in by_key, "缺少 Settings → Voice 页面")
        check("voice-transcription-section" in by_key, "Voice 页缺少 Transcription 区块")
        check("read-aloud-section" in by_key, "Voice 页缺少 Read aloud 区块")
        check("settings-voice-language" in by_key, "Voice 页缺少 Language 选择器")
        check("settings-voice-translate" in by_key, "Voice 页缺少 Translate to English 开关")
    if composer_send_enabled:
        check("composer" in by_key, "composer 输入框不存在")
        check("send" in by_key and by_key["send"]["role"] == "button", "缺少 Send 按钮")
        send = by_key["send"]
        check(send.get("fill") == "#346bf1ff", f"输入非空后 Send 按钮应为 message-action 底色，实际 {send.get('fill')}")
    if draft_hero_project_picker:
        check("draft-hero" in by_key, "空会话欢迎区未显示")
        check("projects-menu-content" in by_key, "点击 hero 项目选择器后未打开 Projects 菜单")
        check("projects-menu-item-all" in by_key, "Projects 菜单缺少 All projects 项")
        check("projects-menu-project-0" in by_key, "Projects 菜单缺少项目列表")
    if settings_nav:
        check("settings-nav-connections" in by_key, "设置页导航缺少 Environments 入口")
        check("Environments" in texts, "设置页未切换到 Environments 内容")
        # t3code v0.1.18 ConnectionsSettings.tsx:1623 的 This app 区块
        # （LocalEnvironmentSetting），始终显示在 Environments section 上方。
        check("this-app" in by_key, "Environments 上方缺少 This app 区块")
        check("this-app-group" in by_key, "This app 缺少 SettingsGroup")
        check("local-environment" in by_key, "This app 缺少 Local environment 设置行")
        check("Local environment" in texts, "This app 缺少 Local environment 行标题")
        check(
            "Run agents on this computer. Turn off to use T3 Code only with remote environments."
            in texts,
            "This app 缺少开启状态说明文案",
        )
        local_sw = by_key.get("local-environment-switch")
        check(
            local_sw is not None and local_sw.get("role") == "switch",
            "Local environment 缺少 switch 开关",
        )
        if local_sw:
            check(
                abs(local_sw["rect"][2] - 38.0) < 0.01
                and abs(local_sw["rect"][3] - 22.0) < 0.01,
                f"Local environment 开关不是默认尺寸 38×22: {local_sw['rect']}",
            )
            local_sw_track = switch_track("local-environment-switch")
            check(
                local_sw_track is not None and local_sw_track.get("fill") == "#346bf1ff",
                f"Local environment 默认开启时轨道应为 accent: {local_sw_track}",
            )
        local_sw_a11y = a11y_nodes.get("local-environment-switch")
        check(
            local_sw_a11y is not None
            and local_sw_a11y.get("role") == "switch"
            and "checked" in (local_sw_a11y.get("states") or []),
            f"Local environment 默认应为 checked 状态: {local_sw_a11y}",
        )
        this_app = by_key.get("this-app")
        env_section_el = by_key.get("env-section")
        if this_app and env_section_el:
            check(
                this_app["rect"][1] + this_app["rect"][3] <= env_section_el["rect"][1],
                f"This app 区块应位于 Environments section 上方: {this_app['rect']} vs {env_section_el['rect']}",
            )
            check(
                abs(
                    env_section_el["rect"][1]
                    - (this_app["rect"][1] + this_app["rect"][3])
                    - 32.0
                )
                < 0.01,
                f"This app 与 Environments section 间距不是 gap-8(32pt): this-app={this_app['rect']} env-section={env_section_el['rect']}",
            )
        # t3code v0.1.18 ConnectionsSettings 的 Environments 结构：
        # titleAction = Map/List ToggleGroup、headerAction = Add environment；
        # 默认 Map 视图（EnvironmentsMap），切到 List 才显示 Pinned / EnvironmentRow。
        check("env-section" in by_key, "Environments 缺少 SettingsSection")
        check("env-section-group" in by_key, "Environments 缺少 SettingsGroup")
        check("env-view-toggle" in by_key, "Environments 缺少 Map/List 切换")
        for key in ("env-view-map", "env-view-list"):
            check(key in by_key, f"Environments 缺少 {key} 切换按钮")
        check("environments-map" in by_key, "默认应显示 EnvironmentsMap 视图")
        check("env-map-search" in by_key, "EnvironmentsMap 缺少 Find a machine 搜索框")
        check("env-map-help" in by_key, "EnvironmentsMap 缺少 How to use the map 按钮")
        check(
            "env-map-link-several" not in by_key,
            "无 peer link 能力时不应显示 Link several… 占位按钮",
        )
        check("env-map-grid" in by_key, "EnvironmentsMap 缺少点阵背景画布")
        check(
            "env-map-node-1-status" in by_key,
            "环境节点图标缺少连接状态圆点",
        )
        check("This device" in texts, "Map 客户端节点文案应为 This device")
        check("This app" in texts, "Map 列标题缺少 This app")
        check("Environments" in texts, "Map 列标题缺少 Environments")
        check("Linked machines" not in texts, "无 target 节点时不应显示 Linked machines 列标题")
        check("env-map-columns" in by_key, "EnvironmentsMap 缺少列标题")
        client_node = by_key.get("env-map-node-0")
        env_node = by_key.get("env-map-node-1")
        check(client_node is not None, "Map 缺少 This app 客户端节点")
        check(env_node is not None, "Map 缺少 Environments 环境节点")
        if client_node and not env_map_zoom:
            check(
                abs(client_node.get("radius", 0.0) - client_node["rect"][3] / 2.0) < 0.01,
                f"This device 应为全圆角胶囊: radius={client_node.get('radius')} rect={client_node['rect']}",
            )
            check(
                abs(client_node["rect"][3] - 44.0) < 0.01,
                f"This device 节点高度应为 44: {client_node['rect']}",
            )
        if env_node:
            check(
                abs(env_node.get("radius", 0.0) - 8.0) < 0.01,
                f"环境节点应为 8px 圆角: {env_node.get('radius')}",
            )
        client_title = by_key.get("env-map-col-client")
        env_title = by_key.get("env-map-col-environments")
        check(client_title is not None, "Map 缺少 This app 列标题元素")
        check(env_title is not None, "Map 缺少 Environments 列标题元素")
        if client_title and client_node:
            check(
                abs(client_title["rect"][0] - client_node["rect"][0]) < 0.5,
                f"This app 列标题未与客户端节点左缘对齐: {client_title['rect']} vs {client_node['rect']}",
            )
            check(
                client_title["rect"][1] + client_title["rect"][3] <= client_node["rect"][1],
                f"This app 列标题应在客户端节点上方: {client_title['rect']} vs {client_node['rect']}",
            )
        if env_title and env_node:
            check(
                abs(env_title["rect"][0] - env_node["rect"][0]) < 0.5,
                f"Environments 列标题未与环境节点左缘对齐: {env_title['rect']} vs {env_node['rect']}",
            )
            check(
                env_title["rect"][1] + env_title["rect"][3] <= env_node["rect"][1],
                f"Environments 列标题应在环境节点上方: {env_title['rect']} vs {env_node['rect']}",
            )
        wires = by_key.get("env-map-wires")
        check(wires is not None, "EnvironmentsMap 缺少连线画布")
        if wires:
            check(
                wires["rect"][2] > 0.0 and wires["rect"][3] > 0.0,
                f"Map 连线画布尺寸为 0，连线不可见: {wires['rect']}",
            )
        check("env-map-details" in by_key, "EnvironmentsMap 缺少详情栏")
        if not (env_map_env_details or env_map_client_details):
            check("env-map-summary" in by_key, "EnvironmentsMap 默认应显示 FleetSummary")
        check("env-add-action" in by_key, "Environments 标题行缺少 Add environment")
        check("Add environment" in texts, "Environments 缺少 Add environment 文案")
        check("env-load-balancing" not in by_key, "环境数少于 2 时不应显示 Load balancing 折叠项")
        check("env-pr-routing" not in by_key, "环境数少于 2 时不应显示 Pull request sharing 折叠项")
        env_page = by_key.get("env-page")
        if env_page:
            check(
                abs(env_page["rect"][2] - 831.0) < 1.0,
                f"Environments 页面宽度不是 879-2×24=831pt: {env_page['rect']}",
            )
            content = by_key.get("settings-content")
            if content:
                check(
                    env_page["rect"][0] >= content["rect"][0]
                    and env_page["rect"][0] + env_page["rect"][2]
                    <= content["rect"][0] + content["rect"][2] + 0.01,
                    f"Environments 页面超出内容区: {env_page['rect']} vs {content['rect']}",
                )
    if sharing_access:
        check("Sharing & access" in texts, "Sharing & access 页面未显示面包屑标题")
        check("access-clients-section" in by_key, "Sharing & access 缺少 Clients 区块")
        check(
            "Every device and browser that can connect, and when each environment last saw it."
            in texts,
            "Sharing & access 的 Clients 区块缺少上游说明",
        )
        check("access-connections-section" in by_key, "单环境 Sharing & access 缺少机器图标环境区块")
        check("access-machine-more" in by_key, "环境区块缺少 More actions for this machine")
        check("Version" in texts, "环境区块缺少 Version 行")
        sidebar_env_icons = [
            e for e in elements
            if e.get("role") == "icon"
            and "/sidebar/" in e.get("path", "")
            and "/#2/#0" in e.get("path", "")
            and e.get("rect", [0, 0, 0, 0])[2] == 12.0
        ]
        check(
            bool(sidebar_env_icons),
            "线程侧边栏环境图标未与 Settings 共用 EnvironmentMachineIcon（应为 size-3）",
        )
        check(
            "access-settings-section" not in by_key,
            "单环境 Sharing & access 不应渲染多环境 Settings 区块",
        )
        access_page = by_key.get("access-page")
        content = by_key.get("settings-content")
        if access_page and content:
            check(
                abs(access_page["rect"][2] - 831.0) < 1.0
                and access_page["rect"][0] >= content["rect"][0]
                and access_page["rect"][0] + access_page["rect"][2]
                <= content["rect"][0] + content["rect"][2] + 0.01,
                f"Sharing & access 页面宽度/位置异常: {access_page['rect']} vs {content['rect']}",
            )
    if sharing_access_machine_menu:
        check("access-machine-menu-menu" in by_key, "Sharing & access 机器菜单未打开")
        check("access-machine-menu-option-icon" in by_key, "机器菜单缺少 Icon")
        check("access-machine-menu-option-rename" in by_key, "机器菜单缺少 Rename…")
        check("access-machine-menu-option-pin" in by_key, "机器菜单默认应显示 Pin")
        version_texts = [
            e.get("text", "")
            for e in elements
            if "access-connections-version" in e.get("path", "") and e.get("role") == "text"
        ]
        check(
            any("0.1.18 · http://" in t for t in version_texts),
            f"Version 行应显示 serverVersion · displayUrl，实际: {version_texts}",
        )
    if sharing_access_machine_icon_menu:
        check(
            "access-machine-menu-option-icon-sub-menu" in by_key,
            "Icon 子菜单未打开",
        )
        for kind in ["server", "cloud", "linux", "desktop", "laptop", "mac-mini", "mac-studio"]:
            check(
                f"access-machine-icon-menu-option-{kind}" in by_key,
                f"Icon 子菜单缺少 {kind}",
            )
        check("detected" in texts, "Icon 子菜单缺少 detected 标记")
        check(
            not any(
                e.get("role") == "menuitemradio"
                and "access-machine-icon-menu-option-" in e.get("path", "")
                for e in elements
            ),
            "Icon 子菜单选中项应为背景色，不应渲染 radio 圆点",
        )
    off_description = "Turned off. Agents only run in remote environments."
    on_description = "Run agents on this computer. Turn off to use T3 Code only with remote environments."
    confirm_title_off = "Turn off local environment?"
    confirm_desc_off = "T3 Code will restart without running a server on this computer. Any agents and terminals running here will stop, and other devices will no longer be able to connect to this computer. Your projects, history, and remote environments are unaffected."
    if local_env_confirm:
        check("local-environment-switch" in by_key, "确认弹窗打开时背景 This app 仍在")
        confirm_dialog = by_key.get("local-env-confirm-dialog")
        check(
            confirm_dialog is not None and confirm_dialog.get("role") == "alertdialog",
            "点击 Local environment 开关后未显示 AlertDialog 确认弹窗",
        )
        confirm_scrim = by_key.get("local-env-confirm-scrim")
        check(confirm_scrim is not None, "本地环境确认弹窗缺少遮罩")
        if confirm_scrim:
            check(
                confirm_scrim["rect"] == [0.0, 0.0, 1200.0, 760.0]
                and confirm_scrim.get("fill") == "#000000a3"
                and abs(confirm_scrim.get("backdropBlur", 0.0) - 4.0) < 0.01,
                f"本地环境确认弹窗遮罩未覆盖全窗口/缺少 blur(4px): {confirm_scrim.get('rect')} fill={confirm_scrim.get('fill')} blur={confirm_scrim.get('backdropBlur')}",
            )
        if confirm_dialog:
            check(
                abs(confirm_dialog["rect"][2] - 512.0) < 0.01,
                f"本地环境确认弹窗宽度不是 512pt: {confirm_dialog['rect']}",
            )
            check(
                confirm_dialog.get("fill") == "#000000ff"
                and confirm_dialog.get("borderColor") == "#191919ff"
                and abs(confirm_dialog.get("radius", 0.0) - 16.0) < 0.01,
                f"本地环境确认弹窗表面未对齐 AlertDialog: fill={confirm_dialog.get('fill')} border={confirm_dialog.get('borderColor')} radius={confirm_dialog.get('radius')}",
            )
        for key in (
            "local-env-confirm-title",
            "local-env-confirm-description",
            "local-env-confirm-footer",
            "local-env-confirm-cancel",
            "local-env-confirm-submit",
        ):
            check(key in by_key, f"本地环境确认弹窗缺少 {key}")
        check(confirm_title_off in texts, "关闭本地环境确认弹窗缺少标题")
        check(confirm_desc_off in texts, "关闭本地环境确认弹窗缺少描述文案")
        check(
            "Restart and turn off" in texts,
            "关闭本地环境确认按钮文案不是 Restart and turn off",
        )
        check("Cancel" in texts, "本地环境确认弹窗缺少 Cancel")
        confirm_submit = by_key.get("local-env-confirm-submit")
        confirm_cancel = by_key.get("local-env-confirm-cancel")
        if confirm_submit:
            check(
                confirm_submit.get("fill") == "#fb414aff"
                and confirm_submit.get("borderColor") == "#fb414aff",
                f"关闭本地环境为 destructive 操作，确认按钮应为红色: fill={confirm_submit.get('fill')} border={confirm_submit.get('borderColor')}",
            )
        if confirm_cancel:
            check(
                confirm_cancel.get("fill") == "#111111ff"
                and confirm_cancel.get("borderColor") == "#1e1e1eff",
                f"AlertDialog Cancel 按钮应为 outline 样式: fill={confirm_cancel.get('fill')} border={confirm_cancel.get('borderColor')}",
            )
        confirm_footer = by_key.get("local-env-confirm-footer")
        if confirm_footer and confirm_cancel and confirm_submit:
            check(
                confirm_cancel["rect"][0] < confirm_submit["rect"][0]
                and confirm_cancel["rect"][0] >= confirm_footer["rect"][0]
                and confirm_submit["rect"][0] + confirm_submit["rect"][2]
                <= confirm_footer["rect"][0] + confirm_footer["rect"][2] + 0.01
                and confirm_cancel["rect"][1] >= confirm_footer["rect"][1]
                and confirm_cancel["rect"][1] + confirm_cancel["rect"][3]
                <= confirm_footer["rect"][1] + confirm_footer["rect"][3] + 0.01,
                f"确认弹窗底部按钮顺序/位置异常: cancel={confirm_cancel['rect']} submit={confirm_submit['rect']} footer={confirm_footer['rect']}",
            )
            check(
                confirm_footer.get("fill") == "#111111ff"
                and confirm_footer.get("borderColor") == "#191919ff",
                f"确认弹窗 footer 样式异常: fill={confirm_footer.get('fill')} border={confirm_footer.get('borderColor')}",
            )
        confirm_a11y = a11y_nodes.get("local-env-confirm-dialog")
        check(
            confirm_a11y is not None
            and confirm_a11y.get("role") == "alert-dialog"
            and confirm_a11y.get("name") == confirm_title_off
            and confirm_a11y.get("description") == confirm_desc_off
            and "modal" in (confirm_a11y.get("states") or []),
            f"本地环境确认弹窗 a11y 语义异常: {confirm_a11y}",
        )
        confirm_submit_a11y = a11y_nodes.get("local-env-confirm-submit")
        confirm_cancel_a11y = a11y_nodes.get("local-env-confirm-cancel")
        check(
            confirm_submit_a11y is not None
            and confirm_submit_a11y.get("role") == "button"
            and confirm_submit_a11y.get("name") == "Restart and turn off"
            and confirm_cancel_a11y is not None
            and confirm_cancel_a11y.get("name") == "Cancel",
            "本地环境确认弹窗按钮 a11y 名称异常",
        )
    if local_env_toggle:
        check(off_description in texts, "关闭本地环境后说明文案未切换")
        check(on_description not in texts, "关闭本地环境后仍显示开启状态说明")
        check("local-env-confirm-dialog" not in by_key, "确认后本地环境弹窗未关闭")
        toggled_sw = by_key.get("local-environment-switch")
        if toggled_sw:
            toggled_track = switch_track("local-environment-switch")
            check(
                toggled_track is not None and toggled_track.get("fill") == "#1e1e1eff",
                f"关闭本地环境后开关轨道应为 off 颜色 (input token #1e1e1e): {toggled_track}",
            )
        toggled_sw_a11y = a11y_nodes.get("local-environment-switch")
        check(
            toggled_sw_a11y is not None
            and "unchecked" in (toggled_sw_a11y.get("states") or []),
            f"关闭本地环境后开关应为 unchecked: {toggled_sw_a11y}",
        )
    if local_env_cancel:
        check("local-env-confirm-dialog" not in by_key, "点击 Cancel 后本地环境确认弹窗未关闭")
        check(on_description in texts, "取消关闭本地环境后说明文案不应变化")
        cancelled_sw = by_key.get("local-environment-switch")
        if cancelled_sw:
            cancelled_track = switch_track("local-environment-switch")
            check(
                cancelled_track is not None and cancelled_track.get("fill") == "#346bf1ff",
                f"取消关闭本地环境后开关不应变化: {cancelled_track}",
            )
        cancelled_sw_a11y = a11y_nodes.get("local-environment-switch")
        check(
            cancelled_sw_a11y is not None
            and "checked" in (cancelled_sw_a11y.get("states") or []),
            f"取消关闭本地环境后开关应为 checked: {cancelled_sw_a11y}",
        )
    if settings_close:
        check(settings_view is None, "点击关闭后仍停留在设置模态")
        check("settings-panel" not in by_key, "点击关闭后模态面板未消失")
        check("settings-dialog-scrim" not in by_key, "点击关闭后遮罩未消失")
        check(composer is not None, "关闭设置后缺少 composer")
    if labs:
        check("Labs" in texts, "Labs 设置页未显示标题")
        check("Experimental features" in texts, "Labs 设置页缺少 Experimental features")
    if projects or projects_scope:
        check("settings-scope-sentence" in by_key, "Projects 设置页缺少 Applying settings for 范围句")
        check("Applying settings for" in texts, "Projects 设置页缺少 Applying settings for 文案")
        check("Choose a project" in texts, "Projects 设置页缺少 Choose a project 空态")
        check("Import projects and their threads" in texts, "Projects 设置页缺少导入项目区块")
    if projects_scope:
        check("projects-show-all" in by_key, "选中项目后缺少 Show all projects")
        check("projects-list-row-0" in by_key, "Projects 设置页缺少项目列表行")
    if environments:
        # 上游仅在存在 pinned 环境时显示 Pinned / Other environments 分组标题。
        check("env-pinned-heading" not in by_key, "取消 Pinned 后不应显示 Pinned 分组")
        check("env-other-heading" not in by_key, "全未 pinned 时不应显示 Other environments 分组")
        check("This machine · Connected" in texts,
              "List 行副标题应来自 connection_list_status")
        check("env-row-0-routes-toggle" in by_key, "List 行副标题缺少 Routes 按钮")
        check("env-row-0-routes-panel" in by_key and "env-row-0-route-0" in by_key,
              "点击 Routes 后未展开 EnvironmentRoutesList")
        check("In use" in texts and "Add route" in texts,
              "EnvironmentRoutesList 缺少 In use 徽标或 Add route 动作")
        check("env-row-0-permissions-toggle" in by_key, "List 行副标题缺少 Permissions 按钮")
        check("env-row-0-permissions-panel" in by_key,
              "点击 Permissions 后未展开 SessionPermissions")
        check("Checking permissions…" in texts,
              "SessionPermissions 缺少 pending 文案")
        check("env-pr-routing-header" not in by_key,
              "少于两个环境时不应显示 Pull request sharing")
        check("env-add-dialog-layer" in by_key and "env-add-panel" in by_key,
              "点击 Add environment 后未打开 Add Environment 模态")
        check("Add Environment" in texts, "点击 Add environment 后未显示 Add Environment 标题")
        check("Pair another environment to this client." in " ".join(texts),
              "Add Environment 缺少说明文案")
        check("env-add-mode-remote" in by_key, "Add Environment 缺少 Remote link 模式卡片")
        check("Remote link" in " ".join(texts), "Add Environment 缺少 Remote link 文案")
        check("env-host-input" in by_key, "Add Environment 缺少 Host 输入框")
        check("env-pairing-input" in by_key, "Add Environment 缺少 Pairing code 输入框")
        check("env-add-hint" in by_key, "Add Environment 缺少配对 URL 提示")
        check("env-add-submit" in by_key, "Add Environment 缺少提交按钮")
        check("env-add-section" not in by_key, "Add Environment 应使用模态而不是页内区块")
        check("settings-connect" not in by_key, "Add Environment 模态不应包含旧 Connect 行")
    if environments_load_balancing:
        check("env-load-balancing-body" in by_key, "Load balancing 展开后缺少内容")
        check("env-load-balancing-switch" in by_key, "Load balancing 缺少自动均衡开关")
        check("env-load-balancing-row-0" in by_key, "Load balancing 缺少环境偏好行")
        check("Prefer" in texts, "Load balancing 偏好未从 Normal 切换到 Prefer")
    if environments_pr_routing:
        check("env-pr-routing-body" in by_key, "Pull request sharing 展开后缺少内容")
        check("env-pr-row-0" in by_key and "env-pr-row-1" in by_key,
              "Pull request sharing 缺少环境行")
        check("env-pr-select-0-trigger" in by_key,
              "Pull request sharing 权限行应使用 Select 而非按钮")
        check("garuda read and act · dev read PRs" in texts,
              "Pull request sharing 摘要未按 read/read-write 分组文案渲染")
        check("Read PRs" in texts and "Read and act" in texts,
              "Pull request sharing Select 选项文案缺失")
    if environments_menu:
        check("env-rename-dialog-layer" in by_key and "env-rename-panel" in by_key,
              "More actions → Rename 后未打开重命名模态")
        check("Rename environment" in " ".join(texts), "重命名模态缺少标题")
        check("env-rename-input" in by_key, "重命名模态缺少输入框")
        check("env-rename-cancel" in by_key, "重命名模态缺少取消按钮")
        check("env-rename-save" in by_key, "重命名模态缺少保存按钮")
        check("env-rename-section" not in by_key, "重命名应使用模态而不是页内区块")
    if env_view_toggle:
        check("environments-map" in by_key, "切回 Map 后未显示 EnvironmentsMap")
        check("env-map-wires" in by_key, "EnvironmentsMap 缺少连线画布")
        check("env-map-search" in by_key, "EnvironmentsMap 缺少 Find a machine 搜索框")
        check("env-row-0" not in by_key, "Map 视图不应显示 List 行")
    if env_map_help:
        check("env-map-help-popover" in by_key, "点击问号未显示 How to use the map 说明气泡")
        check(
            "Select a machine to manage it." in texts,
            "How to use the map 说明气泡缺少首条说明",
        )
        check(
            "A link reaches one machine and stops there." in texts,
            "How to use the map 说明气泡缺少末条说明",
        )
        check(
            "Shift-click or Shift-drag to select several" not in " ".join(texts),
            "无 peer link 能力时帮助气泡不应显示 Shift 多选说明",
        )
    if env_map_env_details:
        check("env-map-details-row" in by_key, "点击环境节点后详情栏未复用 EnvironmentRow")
        check(
            "env-map-details-row-pin" in by_key
            and "env-map-details-row-switch" in by_key
            and "env-map-details-row-more" in by_key,
            "Map 环境详情行缺少 Pin / Switch / More 操作",
        )
        check(
            "This machine · Connected" in " ".join(texts),
            "Map 环境详情行副标题应为 This machine · Connected",
        )
        check("env-map-summary" not in by_key, "选中环境节点后不应继续显示 FleetSummary")
        check("env-map-client-details" not in by_key, "选中环境节点不应显示客户端详情")
        check("env-map-details-routes-panel" in by_key and "env-map-details-routes-add" in by_key,
              "Map 环境详情应默认展开 EnvironmentRoutesList")
        check("In use" in texts, "Map 详情路线列表缺少 In use 徽标")
    if env_map_client_details:
        check("env-map-client-details" in by_key, "点击客户端节点后未显示 ClientDetails")
        check(
            "This device" in " ".join(texts),
            "ClientDetails 标题应为 This device",
        )
        check(
            "1 of 1 connected" in " ".join(texts),
            "ClientDetails 缺少连接计数 1 of 1 connected",
        )
        check(
            "Each line from here is a saved route to an environment." in " ".join(texts),
            "ClientDetails 缺少路线说明文案",
        )
        check("env-map-details-row" not in by_key, "客户端详情不应显示环境行")
        check("env-map-summary" not in by_key, "选中客户端后不应继续显示 FleetSummary")
    if env_map_zoom:
        fit = a11y_nodes.get("env-map-zoom-fit")
        check(
            fit is not None and "disabled" not in (fit.get("states") or []),
            f"Zoom in 后 Fit 按钮应恢复可用: {fit}",
        )
    if selection:
        selected = [
            e.get("selected")
            for e in elements
            if isinstance(e.get("selected"), str) and e["selected"]
        ]
        check(
            any(s == "Settings" for s in selected),
            "设置面包屑双击未选中完整单词 Settings",
        )
    if selection_drag:
        selected = [
            e.get("selected")
            for e in elements
            if isinstance(e.get("selected"), str) and e["selected"]
        ]
        check(
            any(s == "Environ" for s in selected),
            "划词拖选未选中 Environments 的片段 Environ",
        )

    if general_display:
        check("general-display-section" in by_key, "General 缺少 Display 区块")
        sw = by_key.get("display-usage-consumed-switch")
        sw_track = switch_track("display-usage-consumed-switch")
        check(
            sw is not None and sw_track is not None and sw_track.get("fill") == "#346bf1ff",
            f"Show usage consumed 开关未打开: {sw_track}",
        )
        sw_a11y = a11y_nodes.get("display-usage-consumed-switch")
        check(
            sw_a11y is not None and "checked" in (sw_a11y.get("states") or []),
            "Show usage consumed 缺少 aria-checked=checked",
        )
        check("English" in texts, "Language 未切到 English")
        check("12-hour" in texts, "Time format 未切到 12-hour")
        lang_trigger = by_key.get("display-language-trigger")
        time_trigger = by_key.get("display-time-format-trigger")
        check(
            lang_trigger is not None and lang_trigger.get("label") == "Language",
            "Language 触发器 a11y 标签不正确",
        )
        check(
            time_trigger is not None and time_trigger.get("label") == "Timestamp format",
            "Timestamp format 触发器 a11y 标签不正确",
        )
        for row_key in [
            "display-usage-consumed",
            "display-language",
            "display-time-format",
        ]:
            reset_key = f"{row_key}-reset"
            check(reset_key in by_key, f"General Display 偏离默认时缺少 {reset_key}")
            node = by_key.get(reset_key)
            row_node = by_key.get(row_key)
            if node and row_node:
                check(
                    node["rect"][0] < row_node["rect"][0] + 260.0,
                    f"{reset_key} 未位于标题右侧",
                )
    if settings_chat:
        check("settings-view" in by_key, "Chat 场景未打开设置模态")
        check("settings-nav-chat" in by_key, "设置导航缺少 Chat 入口")
        check("settings-chat-page" in by_key, "Chat 设置页未渲染")
        check("settings-scope-sentence" not in by_key, "Chat 是 device-only 页面，不应显示范围句")
        for section in (
            "settings-chat-composer-section",
            "settings-chat-follow-ups-section",
            "settings-chat-side-threads-section",
            "settings-chat-file-links-section",
            "settings-chat-opening-threads-section",
            "settings-chat-activity-section",
            "settings-chat-screen-reader-section",
        ):
            check(section in by_key, f"Chat 缺少分区 {section}")
        for section_title in (
            "Composer",
            "Follow-ups",
            "Subagents and side chats",
            "File links",
            "Opening threads",
            "Activity",
            "Screen reader",
        ):
            check(section_title in texts, f"Chat 缺少分区标题 {section_title}")
        for row in (
            "settings-chat-composer-rich-text",
            "settings-chat-send-shortcut",
            "settings-chat-resize-image-attachments",
            "settings-chat-skills-in-slash-menu",
            "settings-chat-follow-up-behavior",
            "settings-chat-side-thread-open-target",
            "settings-chat-file-link-open-target",
            "settings-chat-open-threads-at-last-user-message",
            "settings-chat-tool-call-visibility",
            "settings-chat-screen-reader-announcements",
            "settings-chat-screen-reader-window-title",
        ):
            check(row in by_key, f"Chat 缺少设置行 {row}")
        check("settings-chat-composer-advanced-header" in by_key, "Chat Advanced 折叠行缺失")
        advanced_a11y = a11y_nodes.get("settings-chat-composer-advanced-header")
        check(
            advanced_a11y is not None and advanced_a11y.get("role") == "button",
            "Chat Advanced 应为可点击按钮",
        )
        check(
            by_key["settings-chat-composer-advanced-header"].get("cursor") == "pointer",
            "Chat Advanced 悬停光标应为 pointer，而非文本选择 I-beam",
        )
        composer_group = by_key.get("settings-chat-composer-section-group")
        advanced_header = by_key.get("settings-chat-composer-advanced-header")
        skills_row = by_key.get("settings-chat-skills-in-slash-menu")
        if composer_group and advanced_header and skills_row:
            cx, cy, cw, ch = composer_group["rect"]
            ax, ay, aw, ah = advanced_header["rect"]
            sx, sy, sw, sh = skills_row["rect"]
            check(
                abs(ax - cx) < 0.01
                and abs(aw - cw) < 0.01
                and ay >= cy
                and ay + ah <= cy + ch + 0.01
                and sy >= ay + ah
                and sy + sh <= cy + ch + 0.01,
                "Chat Advanced 折叠行应与 Composer 同处一张卡片，而非独立卡片",
            )
        for label, value in (
            ("settings-chat-send-shortcut", "Enter"),
            ("settings-chat-follow-up-behavior", "Steer"),
            ("settings-chat-side-thread-open-target", "Side panel"),
            ("settings-chat-file-link-open-target", "Dialog"),
            ("settings-chat-tool-call-visibility", "Show all"),
            ("settings-chat-screen-reader-announcements", "Status only"),
        ):
            trigger = a11y_nodes.get(f"{label}-trigger")
            check(
                trigger is not None and trigger.get("value") == value,
                f"Chat 下拉 {label} 默认值不正确: {trigger}",
            )
        for switch in (
            "settings-chat-composer-rich-text-switch",
            "settings-chat-resize-image-attachments-switch",
            "settings-chat-skills-in-slash-menu-switch",
        ):
            node = a11y_nodes.get(switch)
            check(
                node is not None and "checked" in (node.get("states") or []),
                f"Chat 默认开启的开关 {switch} 状态不正确: {node}",
            )
        for switch in (
            "settings-chat-open-threads-at-last-user-message-switch",
            "settings-chat-screen-reader-window-title-switch",
        ):
            node = a11y_nodes.get(switch)
            check(
                node is not None and "checked" not in (node.get("states") or []),
                f"Chat 默认关闭的开关 {switch} 状态不正确: {node}",
            )
        check("Press Ctrl + Enter to do the opposite" in " ".join(texts), "Follow-up 说明文案未随 sendShortcut 变化")
    if general_select_open:
        for key in [
            "display-language-content",
            "display-language-option-en",
            "display-language-option-zh",
        ]:
            check(key in by_key, f"Display 下拉菜单缺少 {key}")
        lang_a11y = a11y_nodes.get("display-language-trigger")
        check(
            lang_a11y is not None and "expanded" in (lang_a11y.get("states") or []),
            "Language 触发器打开后缺少 aria-expanded",
        )
    if appearance or appearance_theme or appearance_light:
        check("11 of 16 on" in texts, "Appearance 缺少 Thread details 默认启用项数文案")
    if appearance_thread_details:
        trigger = by_key.get("appearance-thread-details-items-trigger")
        check(trigger is not None, "Appearance 缺少 Thread details 触发器")
        if trigger:
            check(
                abs(trigger["rect"][2] - 160.0) < 1.0
                and abs(trigger["rect"][3] - 32.0) < 0.5,
                "Thread details 触发器未对齐上游 w-40 h-8",
            )
            check(
                trigger.get("label") == "Thread details: 10 of 16 on",
                "Thread details 触发器未随显示项开关更新已启用项数",
            )
        reset_node = by_key.get("appearance-thread-details-items-row-reset")
        row_node = by_key.get("appearance-thread-details-items-row")
        check(
            reset_node is not None,
            "切换显示项后 Thread details 设置行缺少重置按钮",
        )
        if reset_node and row_node:
            check(
                reset_node["rect"][0] < row_node["rect"][0] + 260.0,
                "重置按钮未位于标题右侧（对齐上游 SettingsRow::resetAction 槽位）",
            )
        check(
            "settings-thread-details-items-menu-content" in by_key,
            "Thread details 设置项菜单未打开",
        )
    if (
        appearance
        or appearance_theme
        or appearance_light
        or appearance_thread_details
        or appearance_font_picker
        or appearance_advanced_fold
        or appearance_font_reject_nonmono
    ):
        for key in [
            "appearance-colors-section",
            "appearance-mode-picker",
            "appearance-theme-picker",
            "appearance-interface-section",
            "appearance-typography-section",
            "appearance-contrast-row",
            "appearance-glass-row",
            "appearance-shared-panel-row",
            "typography-interface-font",
            "typography-interface-font-family-picker-value-trigger",
            "typography-interface-font-size-trigger",
            "typography-code-font",
            "typography-code-font-family-picker-value-trigger",
            "typography-code-font-size-trigger",
            "typography-advanced-header",
            "appearance-right-panel-width",
            "appearance-thread-details-items-row",
            "appearance-thread-details-items-trigger",
            "chat-width",
        ]:
            check(key in by_key, f"Appearance 缺少 {key}")
        for label in [
            "Color scheme",
            "Themes",
            "Interface",
            "Typography",
            "Contrast",
            "Glass opacity",
            "Shared panel width",
            "Wrap long lines in code blocks, diffs, and file previews by default.",
            "Advanced",
            "Interface font",
            "Everything outside code blocks and the terminal.",
            "Monospace font",
            "Code blocks, diffs, file previews, and the terminal.",
            "Right panel width",
            "Thread details",
            "Choose what the thread details card shows. On the card, right-click for this list or drag an item to move it.",
        ]:
            check(label in texts, f"Appearance 缺少文案 {label}")
        for idx, name in enumerate(["T3 Code", "T3 Chat", "Grove", "Ocean", "Ember", "Iris"]):
            check(
                f"appearance-theme-card-{idx}" in by_key and name in texts,
                f"Appearance 缺少主题卡片 {name}",
            )
        for idx, name in enumerate(["System", "Light", "Dark"]):
            check(
                f"appearance-mode-{idx}" in by_key and name in texts,
                f"Appearance 缺少外观模式 {name}",
            )
    if appearance_font_picker:
        check(
            "typography-interface-font-family-picker-content" in by_key,
            "字体枚举 Combobox 弹层未打开",
        )
        picker_options = [
            k for k in by_key if k.startswith("typography-interface-font-family-picker-option-")
        ]
        check(len(picker_options) > 1, "字体枚举 Combobox 未列出已安装字体族")
        check(
            "typography-interface-font-family-picker-option-" in by_key,
            "字体枚举 Combobox 缺少默认项（System default）",
        )
    if appearance_advanced_fold:
        check(
            "typography-separate-fonts-switch" in by_key,
            "展开 Advanced 后未显示 Separate fonts 开关",
        )
        check(
            "typography-prompt-font" not in by_key,
            "展开 Advanced 不应自动开启四行模式（Advanced 折叠与 Separate fonts 应解耦）",
        )
    if appearance_font_reject_nonmono:
        check(
            "typography-font-error" in by_key,
            "选择非等宽字体后未显示拒绝提示",
        )
        check(
            any("\"Adwaita Sans\" isn't monospace" in t for t in texts),
            "拒绝提示缺少上游错误标题",
        )
    if appearance_light:
        check("Light" in texts and "Color scheme" in texts, "切换 Light 后未显示 Appearance 页签")
        root = by_key.get("root")
        main = by_key.get("main")
        sidebar = by_key.get("sidebar")
        divider = by_key.get("sidebar-divider")
        check(
            root is not None and root.get("fill") == "#fcfcfcff",
            f"切换到 Light 后主画布未变为 #fcfcfc: {root.get('fill') if root else None}",
        )
        check(
            main is not None and main.get("fill") == "#fcfcfcff",
            f"切换到 Light 后主区域未变为 #fcfcfc: {main.get('fill') if main else None}",
        )
        check(
            sidebar is not None and sidebar.get("fill") == "#fafafaff",
            f"切换到 Light 后侧边栏未变为 #fafafa: {sidebar.get('fill') if sidebar else None}",
        )
        check(
            divider is not None and divider.get("fill") == "#e4e4e7ff",
            f"切换到 Light 后分割线未变为 #e4e4e7: {divider.get('fill') if divider else None}",
        )
        mode_light = by_key.get("appearance-mode-1")
        mode_system = by_key.get("appearance-mode-0")
        check(
            mode_light is not None
            and mode_light.get("borderColor") == "#1b4ed8ff"
            and mode_light.get("fill") == "#f4f4f5ff",
            f"Light 模式卡片未处于选中态: {mode_light}",
        )
        check(
            mode_system is not None and mode_system.get("borderColor") == "#d4d4d8ff",
            f"System 模式卡片未恢复未选中态: {mode_system}",
        )
    if maintenance_demo:
        check("settings-view" in by_key, "Maintenance 场景未打开设置模态")
        check("settings-nav-maintenance" in by_key, "设置导航缺少 Maintenance 入口")
        check("maintenance-page" in by_key, "Maintenance 页未渲染")
        for section in ("maintenance-updates-section", "maintenance-background-section", "maintenance-section"):
            check(section in by_key, f"Maintenance 缺少分区 {section}")
        check("Updates" in " ".join(texts) and "Background" in " ".join(texts)
              and "Diagnostics" in " ".join(texts), "Maintenance 分区标题未渲染")
        for row in ("maintenance-provider-update-checks", "maintenance-continue-threads",
                    "maintenance-keep-awake", "maintenance-connection-status"):
            check(row in by_key, f"Maintenance 缺少设置行 {row}")
        check("0.1.18" in " ".join(texts) and "workstation" in " ".join(texts),
              "Maintenance 诊断区未展示真实 server 信息")
        update_switch = a11y_nodes.get("maintenance-provider-update-checks-switch")
        check(update_switch is not None and "checked" not in (update_switch.get("states") or []),
              f"点击后 provider update checks 开关仍为开启: {update_switch}")
        continue_switch = a11y_nodes.get("maintenance-continue-threads-switch")
        check(continue_switch is not None and "checked" not in (continue_switch.get("states") or []),
              f"点击后 continue threads 开关应为关闭: {continue_switch}")
        check("maintenance-continue-threads-inheritance" in by_key,
              "Continue threads 行缺少继承来源标记")
        check("maintenance-continue-threads-reset" in by_key,
              "Continue threads 偏离默认时缺少重置按钮")
        check("maintenance-background-activity" in by_key, "Maintenance 缺少 Background activity 行")
        profile_trigger = a11y_nodes.get("maintenance-background-profile-trigger")
        check(profile_trigger is not None and profile_trigger.get("value") == "Balanced",
              f"Background activity 行未展示 Balanced 预设: {profile_trigger}")
        keep_awake = a11y_nodes.get("maintenance-keep-awake-switch")
        check(keep_awake is not None and "checked" in (keep_awake.get("states") or []),
              f"keep awake 默认应为开启: {keep_awake}")
    if maintenance_background_demo:
        check("maintenance-background-activity" in by_key, "Maintenance 缺少 Background activity 行")
        check("background-activity-dialog" in by_key, "Background activity 弹窗未打开")
        check("background-activity-dialog-title" in by_key, "Background activity 弹窗缺少标题")
        check("Background Activity" in " ".join(texts), "Background activity 弹窗标题文案缺失")
        for key in (
            "background-activity-policy-row",
            "background-activity-git-fetch-row",
            "background-activity-provider-health-row",
            "background-activity-host-active-row",
            "background-activity-host-idle-row",
            "background-activity-booleans",
            "background-activity-pause-host-locked-switch",
            "background-activity-pause-host-low-power-switch",
            "background-activity-pause-client-low-power-switch",
            "background-activity-pause-on-battery-switch",
            "background-activity-reset",
            "background-activity-done",
        ):
            check(key in by_key, f"Background activity 弹窗缺少 {key}")
        check("35" in " ".join(texts), "Git fetch interval 步进后未显示 35 秒")
        check("330" in " ".join(texts), "Provider health interval 步进后未显示 330 秒")
        policy_trigger = a11y_nodes.get("background-activity-policy-trigger")
        check(policy_trigger is not None and policy_trigger.get("value") == "Balanced",
              f"共享策略未显示 Balanced: {policy_trigger}")
        battery_switch = a11y_nodes.get("background-activity-pause-on-battery-switch")
        check(battery_switch is not None and "checked" in (battery_switch.get("states") or []),
              f"点击后 Pause on battery 未开启: {battery_switch}")
        check("Uses custom intervals. Shared policy: Balanced." in " ".join(texts),
              "自定义后 Background activity 行摘要未更新为 Uses custom intervals")
        for title in ("Shared policy", "Git fetch interval", "Provider health interval",
                      "Host power monitor", "Idle host monitor", "Pause on battery"):
            check(title in " ".join(texts), f"Background activity 弹窗缺少字段 {title}")

    if provider_demo:
        check("settings-view" in by_key, "Providers 场景未打开设置模态")
        check("settings-nav-providers" in by_key, "设置导航缺少 Providers 入口")
        check("settings-scope-sentence" in by_key, "Providers 页缺少 Applying settings for 范围句")
        check("Applying settings for" in " ".join(texts),
              "Providers 页缺少 Applying settings for 文案")
        check("providers-page" in by_key, "Providers 页未渲染")
        check("providers-refresh" in by_key, "Providers 页缺少刷新按钮")
        for row in ("codex", "claudeAgent", "cursor"):
            check(f"provider-row-{row}" in by_key, f"Providers 列表缺少 {row}")
        check("provider-detail-claudeAgent" in by_key, "点击后未展示 Claude 详情")
        check("provider-detail-codex" not in by_key, "切换后仍展示旧 provider 详情")
        check("provider-switch-claudeAgent" in by_key, "Claude 详情缺少启用开关")
        check("provider-appearance-section" in by_key, "Claude 详情缺少 Appearance 分组")
        check("provider-display-name-input-claudeAgent" in by_key,
              "Appearance 缺少 Display name 输入框")
        check("provider-accent-trigger-claudeAgent" in by_key,
              "Appearance 缺少 Accent color 按钮")
        check("providers-add" in by_key, "Providers 页缺少 Add provider 按钮")
        check("provider-account-section" in by_key, "详情缺少 Account 分组")
        check("provider-account-row" in by_key, "Account 分组缺少账号行")
        check("Install Claude Code to sign in." in " ".join(texts),
              "Account 行未展示未安装时的登录说明")
        check("provider-launch-settings-section" in by_key, "详情缺少 Launch settings 分组")
        check("provider-env-add" in by_key, "Launch settings 缺少 Add variable 按钮")
        check("provider-models-section" in by_key, "详情缺少 Models 分组")
        check("provider-models-add" in by_key, "Models 分组缺少 Add custom model 按钮")
        check("provider-models-body" in by_key, "Models 分组缺少列表主体")
        check("Work Codex" in " ".join(texts), "provider 列表未展示自定义 displayName")
        check("Not installed" in " ".join(texts), "Claude 详情未展示未安装状态")
        check("0 available" in " ".join(texts), "Claude 详情未展示模型数量")
        check("providers-advanced" in by_key, "Providers 页缺少 Advanced 分组")
        check("provider-auto-update" in by_key, "Providers Advanced 缺少自动更新行")
        check("Automatically update provider CLIs" in " ".join(texts),
              "Providers Advanced 缺少自动更新标题")
        check("provider-health-interval" in by_key, "Providers Advanced 缺少健康检查间隔行")
        check("provider-health-value" in by_key, "Providers Advanced 缺少间隔数值")
        check("provider-health-reset" in by_key, "自定义间隔时应显示 Reset 按钮")
        check("60" in " ".join(texts), "健康检查间隔未展示 60 秒")
        switch_a11y = a11y_nodes.get("provider-auto-update-switch")
        check(switch_a11y is not None and switch_a11y.get("role") == "switch"
              and "checked" in (switch_a11y.get("states") or []),
              f"provider 自动更新开关未反映 settings.autoUpdateProviders: {switch_a11y}")
        row_el = by_key.get("provider-row-codex")
        detail_el = by_key.get("provider-detail-claudeAgent")
        if row_el and detail_el:
            check(detail_el["rect"][0] >= row_el["rect"][0] + row_el["rect"][2] - 0.01,
                  f"provider 详情未位于列表右侧双栏: row={row_el['rect']} detail={detail_el['rect']}")
    if providers_codex:
        check("provider-detail-codex" in by_key, "未展示 Codex 详情")
        check("provider-account-sign-out" in by_key, "已登录 provider 缺少 Sign out 按钮")
        check("Signed in. dev@example.test" in " ".join(texts),
              "Account 行未展示已登录邮箱")
        check("provider-env-row-0" in by_key and "provider-env-row-1" in by_key,
              "Launch settings 未渲染 environment 变量行")
        check("provider-env-remove-0" in by_key, "environment 变量行缺少移除按钮")
        check("provider-model-row-codex-gpt-5.4" in by_key,
              "Models 分组缺少 gpt-5.4 行")
        check("provider-model-favorite-codex-gpt-5.4" in by_key,
              "Models 行缺少收藏按钮")
        check("provider-model-hidden-codex-gpt-5.4-mini" in by_key,
              "Models 行缺少显示/隐藏开关")
        check("provider-model-group-codex-Favorite" in by_key,
              "点击收藏后未出现 Favorites 分组")
        check("provider-models-bulk" in by_key, "Models 分组缺少批量隐藏按钮")
        check("provider-add-dialog-layer" in by_key, "点击 Add provider 后未打开创建对话框")
        check("provider-add-panel" in by_key, "Add provider 对话框缺少面板")
        check("provider-add-option-codex" in by_key, "Add provider 缺少 provider 选项")
        check("provider-add-name-input" in by_key, "Add provider 缺少 Display name 输入框")
        check("provider-add-id-input" in by_key, "Add provider 缺少 ID 输入框")
        check("provider-add-submit" in by_key, "Add provider 缺少提交按钮")
        check("provider-add-cancel" in by_key, "Add provider 缺少取消按钮")
    if timeline_timers:
        check(any(t.startswith("Working for ") for t in texts), "缺少 Working for 计时")
        check(any("Worked for " in t for t in texts), "缺少 Worked for 计时")
    if timeline_assistant_meta:
        check("turn-item-demo-assistant-assistant-meta" in by_key, "缺少 assistant-meta 行")
        copy_btn = by_key.get("turn-item-demo-assistant-copy")
        check(copy_btn is not None and copy_btn.get("help") in ("Copy message", "Copied"), "缺少复制按钮/标签")
        check(any("Copied" in tx for tx in texts), "点击复制后未反馈 Copied 状态")
    if timeline_attachments:
        check("turn-item-attach-user" in by_key, "附件场景缺少用户消息行")
        for label in ["Steer", "shot.png · 2 KB", "notes.md · 1.5 MB"]:
            check(any(label in tx for tx in texts), f"附件/steer 标签缺失: {label}")
    if timeline_work_toggle:
        check("work-toggle:demo-file-toggle" in by_key, "缺少工作项折叠开关")
        check("turn-item-demo-file-expanded-0" in by_key, "展开后缺少文件变更子行")
        check("turn-item-demo-file-expanded-1" in by_key, "展开后缺少命令执行子行")
    if timeline_tool_call_visibility:
        check("turn-item-demo-file" not in by_key, "hideAll 后仍显示工作项折叠开关")
        check("turn-item-demo-command" not in by_key, "hideAll 后仍显示命令执行行")
        for kept in [
            "turn-item-demo-user",
            "turn-item-demo-assistant",
            "turn-item-demo-thought",
            "turn-item-demo-plan",
            "turn-item-demo-notice",
            "turn-item-demo-system",
            "turn-item-demo-error",
        ]:
            check(kept in by_key, f"hideAll 误隐藏非工具调用行 {kept}")
    if timeline_demo:
        expected = [
            "turn-item-demo-user",
            "turn-item-demo-assistant",
            "turn-item-demo-user-2",
            "turn-item-demo-thought",
            "turn-item-demo-plan",
            "turn-item-demo-todo",
            "turn-item-demo-file",
            "turn-item-demo-notice",
            "turn-item-demo-system",
            "turn-item-demo-error",
        ]
        for key in expected:
            check(key in by_key, f"时间线缺少分类行 {key}")
        check("work-toggle:demo-file-toggle" in by_key, "时间线缺少工作项折叠开关")
        rects = [by_key[k]["rect"][1] for k in expected if k in by_key]
        check(rects == sorted(rects), "时间线行顺序与 TurnItem 顺序不一致")
        for label in ["Thought", "Plan", "Todo", "Work", "1 file changes", "Error", "Streaming…"]:
            check(any(label in tx for tx in texts), f"时间线缺少行标签 {label}")
        # 上游 MessageAuthorHeading 为 sr-only，助手作者名不出现在可见文本里。
        check(
            any(e.get("help") == "T3 Code" for e in elements),
            "助手消息缺少 sr-only T3 Code 作者名",
        )
        user_el = by_key.get("turn-item-demo-user")
        check(user_el is not None and user_el["rect"][0] >= 272.0, "用户消息气泡未占满时间线行")
        check(any("帮我检查 timeline 渲染" in tx for tx in texts), "用户消息正文未渲染")
        minimap = by_key.get("timeline-minimap")
        timeline_el = by_key.get("timeline")
        check(minimap is not None, "时间线缺少左侧 minimap")
        check("timeline-minimap-mark-0" in by_key and "timeline-minimap-mark-1" in by_key,
              "时间线 minimap 标记数量与用户轮次不一致")
        check("timeline-minimap-prev" in by_key and "timeline-minimap-next" in by_key,
              "时间线 minimap 缺少上/下轮次导航按钮")
        check(
            by_key["timeline-minimap-next"]["role"] == "button"
            and by_key["timeline-minimap-prev"]["role"] == "button",
            "时间线 minimap 导航按钮应为 button",
        )
        rail = by_key.get("timeline-minimap-rail")
        prev = by_key.get("timeline-minimap-prev")
        nxt = by_key.get("timeline-minimap-next")
        if rail and prev and nxt:
            strip_left = rail["rect"][0]
            main_left = by_key["main"]["rect"][0]
            check(
                abs(strip_left - (main_left + 32.0)) < 0.5,
                "minimap 条条左缘应距主列左缘 32pt（上游 hitStripLeft=32，painted 层不含 chat-view px(12)）",
            )
            check(
                abs(prev["rect"][0] + prev["rect"][2] / 2.0 - (strip_left + 4.0)) < 0.5
                and abs(nxt["rect"][0] + nxt["rect"][2] / 2.0 - (strip_left + 4.0)) < 0.5,
                "minimap 箭头中心应与条左侧 +4pt 对齐（上游 left-1 -translate-x-1/2）",
            )
            check(
                abs(rail["rect"][1] - (prev["rect"][1] + prev["rect"][3]) - 6.0) < 0.5
                and abs(nxt["rect"][1] - (rail["rect"][1] + rail["rect"][3]) - 6.0) < 0.5,
                "minimap 箭头与轨道两端间距应为 6pt（上游 bottom/top-[calc(100%+6px)]）",
            )
            check(
                abs(prev["rect"][2] - 20.0) < 0.5
                and abs(nxt["rect"][2] - 20.0) < 0.5,
                "minimap 箭头按钮应为 20pt（上游 size=icon-micro）",
            )
            prev_icon = next((e for e in elements if e.get("path", "").endswith("/timeline-minimap-prev/#0")), None)
            nxt_icon = next((e for e in elements if e.get("path", "").endswith("/timeline-minimap-next/#0")), None)
            check(
                prev_icon is not None and nxt_icon is not None
                and prev_icon.get("opacity") == 0.0 and nxt_icon.get("opacity") == 0.0,
                "minimap 未悬停时导航箭头图标应隐藏（上游 opacity-0）",
            )
        bars = [by_key.get(f"timeline-minimap-bar-{i}") for i in range(4)]
        widths = [b["rect"][2] for b in bars if b is not None]
        check(
            len(widths) >= 2 and all(abs(w - 7.992) < 0.1 for w in widths),
            f"minimap 未悬停时应全部为最小宽度 7.992pt（scale-x-[0.333]）: {widths}",
        )
        alphas = [b["fill"] for b in bars if b is not None]
        check(
            len(alphas) >= 2 and len(set(alphas)) == 1,
            f"minimap 未悬停时应全部 muted/25 无高亮: {alphas}",
        )
        if minimap is not None and timeline_el is not None:
            check(minimap["rect"][0] < timeline_el["rect"][0],
                  "时间线 minimap 未位于聊天 lane 左侧 gutter")
            check(minimap["rect"][0] >= 255.0, "时间线 minimap 越过侧边栏分割线")
            mark0 = by_key["timeline-minimap-mark-0"]["rect"]
            mark1 = by_key["timeline-minimap-mark-1"]["rect"]
            check(mark0[0] < timeline_el["rect"][0] and mark1[0] < timeline_el["rect"][0],
                  "minimap 标记越过聊天 lane 左缘")
            check(mark1[1] > mark0[1], "minimap 标记未按轮次从上到下排列")
    if minimap_hover:
        bars = [by_key.get(f"timeline-minimap-bar-{i}") for i in range(4)]
        widths = [b["rect"][2] for b in bars if b is not None]
        check(
            len(widths) >= 2
            and any(abs(w - 24.0) < 0.1 for w in widths)
            and all(w > 7.992 + 0.1 for w in widths),
            f"悬停 minimap 后应从最小 8pt 鱼眼展开（存在 24pt 激活条）: {widths}",
        )
        alphas = [b["fill"] for b in bars if b is not None]
        check(
            len(alphas) >= 2 and len(set(alphas)) >= 2,
            f"悬停 minimap 后高亮应随条宽递进: {alphas}",
        )
        # 上游为离散两档底色：激活条 muted/60，其余 muted/25。
        alpha_set = set(alphas)
        check(
            len(alpha_set) == 2 and "#81818199" in alpha_set and "#81818140" in alpha_set,
            f"minimap 悬停底色应为 muted/60 与 muted/25 两档: {alpha_set}",
        )
        preview = by_key.get("timeline-minimap-preview")
        check(preview is not None, "悬停 minimap 后应显示预览气泡")
        if preview is not None:
            check(
                abs(preview["rect"][2] - 320.0) < 0.5
                and abs(preview["rect"][0] - (by_key["main"]["rect"][0] + 32.0)) < 0.5
                and abs(preview["rect"][0] - by_key["timeline-minimap-rail"]["rect"][0]) < 0.5,
                "预览气泡应对齐上游 left-8 w-80（左缘距主列 32pt、与条条左缘齐平、宽 320pt）",
            )
            check(
                preview["fill"] == "#111111cc",
                f"预览气泡应为 dropdown-glass 表面: {preview['fill']}",
            )
    if minimap_preview:
        preview = by_key.get("timeline-minimap-preview")
        check(preview is not None, "悬停首轮次后应显示预览气泡")
        if preview is not None:
            preview_lines = [
                e for e in elements
                if e.get("path", "").startswith(f"{preview['path']}/#")
                and e.get("text")
            ]
            check(
                len(preview_lines) == 2
                and preview_lines[0]["rect"][1] + preview_lines[0]["rect"][3]
                    <= preview_lines[1]["rect"][1] + 0.5
                and abs(preview_lines[0]["rect"][0] - preview_lines[1]["rect"][0]) < 0.5,
                "预览气泡应垂直排列用户正文与助手正文（上游 block 布局）",
            )
            check(
                "帮我检查 timeline" in preview_lines[0]["text"]
                and "先看 timeline 的行分类" in preview_lines[1]["text"]
                and "**" not in preview_lines[1]["text"],
                f"预览气泡应显示用户提问与去 Markdown 的助手回复: {[l['text'] for l in preview_lines]}",
            )
        prev_icon = next((e for e in elements if e.get("path", "").endswith("/timeline-minimap-prev/#0")), None)
        check(
            prev_icon is not None and prev_icon.get("opacity") == 1.0,
            "悬停轨道时导航箭头图标应淡入可见",
        )
    if minimap_inview:
        bars = [by_key.get(f"timeline-minimap-bar-{i}") for i in range(4)]
        overlays = [
            next((e for e in elements if e.get("path", "").startswith(f"{b['path']}/#0")), None)
            for b in bars if b is not None
        ]
        check(
            len(overlays) >= 2
            and any(o is not None and o["rect"][2] > 0.5 and o["fill"] == "#f5f5f58c" for o in overlays),
            f"滚动到可见轮次后应叠加 foreground/55 前景高亮: {[o and (o['rect'][2], o['fill']) for o in overlays]}",
        )
    if minimap_nav_hover:
        prev = by_key.get("timeline-minimap-prev")
        check(prev is not None, "缺少上轮次导航按钮")
        if prev is not None:
            check(
                prev["fill"] == "#141414ff",
                f"悬停上轮次按钮应显示 hover 背景（data-pressed）: {prev['fill']}",
            )
        prev_icon = next((e for e in elements if e.get("path", "").endswith("/timeline-minimap-prev/#0")), None)
        nxt_icon = next((e for e in elements if e.get("path", "").endswith("/timeline-minimap-next/#0")), None)
        check(
            prev_icon is not None and nxt_icon is not None
            and prev_icon.get("opacity") == 1.0 and nxt_icon.get("opacity") == 1.0,
            "悬停导航按钮时上/下箭头均应可见",
        )
    if minimap_medium:
        # 900pt 窗口（聊天列约 644pt）仍应常驻 minimap，不因「稍微缩小」就消失。
        rail = by_key.get("timeline-minimap-rail")
        bars = [by_key.get(f"timeline-minimap-bar-{i}") for i in range(4)]
        check(rail is not None, "900pt 窄窗口下 minimap 不应消失")
        check(
            "timeline-minimap-prev" in by_key and "timeline-minimap-next" in by_key,
            "900pt 窗口下 minimap 应保留导航箭头（持久 gutter）",
        )
        if rail is not None:
            check(
                abs(rail["rect"][0] - (by_key["main"]["rect"][0] + 32.0)) < 0.5,
                "900pt 窗口下条条左缘仍应为主列 +32pt",
            )
        visible_bars = [b for b in bars if b is not None]
        check(
            len(visible_bars) >= 2 and all(b.get("opacity") == 1.0 for b in visible_bars),
            "持久 gutter 下条条无需悬停即应可见",
        )
    if minimap_narrow:
        # 手机档 chat_pad 回落到 12pt，side_gutter < 48 → 非持久悬停淡入档位。
        rail = by_key.get("timeline-minimap-rail")
        bars = [by_key.get(f"timeline-minimap-bar-{i}") for i in range(4)]
        check(rail is not None, "窄窗口下应保留 8pt 命中区而非直接卸载 minimap")
        check(
            "timeline-minimap-prev" not in by_key and "timeline-minimap-next" not in by_key,
            "非持久 gutter 的命中区不足 14pt，不应显示导航箭头",
        )
        check(
            any(b is not None and b.get("opacity") == 1.0 for b in bars),
            "悬停窄 gutter 命中区后条条应淡入可见",
        )
        check(
            "timeline-minimap-preview" in by_key,
            "悬停窄 gutter 命中区后应显示预览气泡",
        )
    if appearance_theme:
        check("T3 Chat" in texts, "切换主题后未选中 T3 Chat")
        root = by_key.get("root")
        check(
            root is not None and root.get("fill") == "#1f1a24ff",
            f"切换到 T3 Chat 后主画布未变为 #1f1a24: {root.get('fill') if root else None}",
        )
        sidebar = by_key.get("sidebar")
        check(
            sidebar is not None and sidebar.get("fill") == "#171018ff",
            f"切换到 T3 Chat 后侧边栏未变为 #171018: {sidebar.get('fill') if sidebar else None}",
        )
    if failures:
        for f in failures:
            print(f"FAIL: {f}", file=sys.stderr)
        return 1
    suffix = next(
        (label for flag, label in [
            (interacted, " + 交互确认"),
            (collapsed, " + 侧边栏折叠"),
            (filtered, " + 项目筛选"),
            (filtered_cleared, " + 清除项目筛选"),
            (resized, " + 拖拽宽度"),
            (settings, " + 设置页"),
            (settings_nav, " + 设置导航"),
            (settings_close, " + 关闭设置模态"),
            (min_width, " + 最小宽度对齐"),
            (sidebar_search, " + 侧边栏搜索"),
            (new_thread, " + 新会话草稿"),
            (draft_hero_project_picker, " + 空会话项目选择器"),
            (composer_send_enabled, " + Composer 发送态"),
            (projects_menu, " + Projects 菜单"),
            (labs, " + Labs 设置"),
            (right_panel, " + 右面板展开"),
            (thread_details, " + 线程详情弹层"),
            (thread_details_items, " + 线程详情显示项菜单"),
            (thread_details_narrow, " + 窄屏线程详情默认关闭"),
            (thread_details_inline, " + 宽屏线程详情内联自动打开/外部点击不关闭"),
            (thread_details_inline_toggle, " + 宽屏线程详情按钮关闭"),
            (thread_details_inline_reopen, " + 宽屏线程详情按钮重开"),
            (thread_details_tasks, " + Agent tasks 详情区块"),
            (thread_details_popover_toggle, " + 窄屏线程详情按钮二次关闭"),
            (environments, " + Environments 交互"),
            (environments_load_balancing, " + Load balancing 交互"),
            (environments_menu, " + Environments 菜单"),
            (env_view_toggle, " + Map/List 切换"),
            (env_map_help, " + Map 帮助气泡"),
            (sharing_access, " + Sharing & access"),
            (sharing_access_machine_menu, " + Sharing & access machine 菜单"),
            (sharing_access_machine_icon_menu, " + Sharing & access Icon 子菜单"),
            (selection, " + 双击选词"),
            (selection_drag, " + 划词拖选"),
            (local_env_confirm, " + 本地环境确认弹窗"),
            (local_env_toggle, " + 关闭本地环境"),
            (local_env_cancel, " + 取消关闭本地环境"),
            (appearance_light, " + Light 外观"),
            (appearance_thread_details, " + Appearance Thread details 设置项"),
            (appearance_font_picker, " + Typography 已安装字体枚举弹层"),
            (appearance_advanced_fold, " + Advanced 折叠与 Separate fonts 解耦"),
            (appearance_font_reject_nonmono, " + 非等宽字体拒绝提示"),
            (timeline_demo, " + 时间线分类与 minimap"),
            (minimap_hover, " + minimap 悬停鱼眼"),
            (minimap_preview, " + minimap 悬停预览内容"),
            (minimap_inview, " + minimap 视口高亮"),
            (minimap_nav_hover, " + minimap 箭头悬停"),
            (minimap_medium, " + minimap 900pt 常驻"),
            (minimap_narrow, " + minimap 窄窗口悬停淡入"),
            (provider_demo, " + Providers 设置"),
            (providers_codex, " + Providers Codex 详情/创建弹窗"),
            (maintenance_demo, " + Maintenance 设置"),
            (maintenance_background_demo, " + Background activity 弹窗"),
        ] if flag),
        "",
    )
    print(f"OK: {len(elements)} elements, warnings=0, {stats or '设置视图'}{suffix}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
