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
    resized = "--resized" in sys.argv[1:]
    settings = "--settings" in sys.argv[1:]
    settings_nav = "--settings-nav" in sys.argv[1:]
    settings_close = "--settings-close" in sys.argv[1:]
    min_width = "--min-width" in sys.argv[1:]
    sidebar_search = "--sidebar-search" in sys.argv[1:]
    new_thread = "--new-thread" in sys.argv[1:]
    projects_menu = "--projects-menu" in sys.argv[1:]
    labs = "--labs" in sys.argv[1:]
    right_panel = "--right-panel" in sys.argv[1:]
    environments = "--environments" in sys.argv[1:]
    environments_menu = "--environments-menu" in sys.argv[1:]
    env_view_toggle = "--env-view-toggle" in sys.argv[1:]
    env_map_help = "--env-map-help" in sys.argv[1:]
    sharing_access = "--sharing-access" in sys.argv[1:]
    selection = "--selection" in sys.argv[1:]
    selection_drag = "--selection-drag" in sys.argv[1:]
    path = next(a for a in sys.argv[1:] if not a.startswith("--"))
    data = json.loads(Path(path).read_text())
    elements = data["elements"]
    by_key = {e["key"]: e for e in elements if "key" in e}
    texts = [e.get("text", "") for e in elements if e["role"] == "text"]
    failures = []

    def check(cond: bool, msg: str) -> None:
        if not cond:
            failures.append(msg)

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
    check("aa-t3code" in texts, "titlebar 缺少应用名")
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

    root = by_key.get("root")
    main = by_key.get("main")
    check(root is not None and root.get("fill") == "#0a0a0aff", "根背景不是主画布 #0a0a0a")
    check(main is not None and main.get("fill") == "#0a0a0aff", "主区域背景不是 #0a0a0a")

    if collapsed:
        check("sidebar-toggle" not in by_key, "折叠后仍显示侧边栏折叠按钮")
        check("sidebar-expand" in by_key, "折叠后缺少标题栏展开按钮")
        for name in ("window-control-minimize", "window-control-maximize", "window-control-close"):
            check(name in by_key, f"折叠侧边栏后窗口按钮 {name} 消失")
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
        check("sidebar-toggle" in by_key, "缺少侧边栏折叠按钮")
        check("Threads" not in texts, "侧边栏折叠按钮不应带 Threads 文字")
        check("sidebar-search" in by_key, "侧边栏缺少搜索框")
        check("sidebar-search-input" in by_key, "侧边栏缺少搜索输入框")
        check("sidebar-projects" in by_key, "侧边栏缺少 Projects 按钮")
        check("sidebar-new-thread" in by_key, "侧边栏缺少 New Thread 按钮")
        check("sidebar-expand" not in by_key, "展开时不应显示标题栏展开按钮")
        sidebar = by_key.get("sidebar")
        divider = by_key.get("sidebar-divider")
        topbar = by_key.get("sidebar-topbar")
        footer = by_key.get("sidebar-footer")
        settings_btn = by_key.get("sidebar-settings")
        handle = by_key.get("sidebar-resize")
        check(sidebar is not None, "缺少 sidebar 面板")
        if sidebar:
            check(sidebar.get("fill") == "#000000ff", f"侧边栏背景不是纯黑: {sidebar.get('fill')}")
            check(
                sidebar["rect"][0] == 0.0
                and sidebar["rect"][1] == 0.0
                and abs(sidebar["rect"][3] - 760.0) < 0.01,
                f"侧边栏不是全高: {sidebar['rect']}",
            )
            check(
                sidebar.get("fill") != (root or {}).get("fill"),
                "侧边栏与主区域背景色相同",
            )
        check(divider is not None, "缺少 sidebar-divider 全高分割线")
        if divider:
            check(
                abs(divider["rect"][2] - 1.0) < 0.01
                and divider["rect"][1] == 0.0
                and abs(divider["rect"][3] - 760.0) < 0.01,
                f"分割线不是 1px 全高: {divider['rect']}",
            )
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
        check(handle is not None, "缺少 sidebar-resize 手柄")
        if handle:
            check(
                handle["rect"][1] == 0.0 and abs(handle["rect"][3] - 760.0) < 0.01,
                f"拖拽手柄不是全高: {handle['rect']}",
            )

    composer = by_key.get("composer")
    settings_view = by_key.get("settings-view")
    if settings or settings_nav or min_width:
        check(composer is not None and composer["role"] == "textbox", "设置模态下背景会话 composer 应仍在")
    else:
        check(composer is not None and composer["role"] == "textbox", "缺少 composer 输入框")
        check("send" in by_key and by_key["send"]["role"] == "button", "缺少 Send 按钮")

    a11y = data["accessibility"]

    def walk(node, out):
        if node.get("role") == "label":
            out.append(node.get("name", ""))
        for child in node.get("children", []):
            walk(child, out)

    labels: list[str] = []
    walk(a11y, labels)
    stats = next((s for s in labels if "项目" in s and "线程" in s), None)
    settings_modes = (
        settings
        or settings_nav
        or min_width
        or labs
        or environments
        or environments_menu
        or env_view_toggle
        or env_map_help
        or sharing_access
        or selection
        or selection_drag
    )
    if not settings_modes:
        check(stats is not None, "缺少状态统计行")
    if stats and not new_thread and not settings_modes:
        m = re.search(r"线程 (\d+) · 时间线 (\d+) 项", stats)
        check(m is not None, f"状态统计格式异常: {stats}")
        if m:
            check(int(m.group(1)) >= 1, f"线程列表为空: {stats}")
            check(int(m.group(2)) >= 1, f"时间线为空: {stats}")

    if interacted:
        check(
            any("proof from rune script" in s for s in labels),
            "脚本化输入后时间线未出现发送的消息",
        )
    if filtered:
        check("sidebar-projects-dot" in by_key, "项目筛选后 Projects 按钮缺少筛选圆点")
        check("clear-scope" not in by_key, "侧边栏不应再显示旧的项目列表清除行")
        check("projects-menu-content" not in by_key, "选中项目后 Projects 菜单未关闭")
        check(
            sum(1 for k in by_key if k.startswith("thread-")) == 1,
            "项目筛选后线程数不为 1",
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
        nav = by_key.get("settings-nav")
        divider = by_key.get("settings-divider")
        content = by_key.get("settings-content-area")
        header = by_key.get("settings-header")
        if header:
            check(
                abs(header["rect"][1] - 40.0) < 0.01
                and abs(header["rect"][3] - 48.0) < 0.01,
                f"设置页头部不是 48pt 高: {header['rect']}",
            )
        if nav:
            check(
                abs(nav["rect"][2] - 240.0) < 0.01
                and abs(nav["rect"][1] - 40.0) < 0.01
                and abs(nav["rect"][3] - 680.0) < 0.01,
                f"设置导航宽度/高度不是 240×680: {nav['rect']}",
            )
        if settings_view and divider and nav and content:
            check(
                abs(divider["rect"][2] - 1.0) < 0.01
                and abs(divider["rect"][3] - 680.0) < 0.01
                and abs(divider["rect"][0] - (nav["rect"][0] + nav["rect"][2])) < 0.01
                and abs(content["rect"][0] - (divider["rect"][0] + 1.0)) < 0.01,
                f"设置页分割线/内容区布局异常: nav={nav['rect']} divider={divider['rect']} content={content['rect']}",
            )
        if settings:
            check("General" in texts, "设置页未显示 General 标题")
            check("Sidebar width" in texts, "General 设置页缺少侧边栏宽度项")
            panel = by_key.get("settings-panel")
            if panel:
                check(
                    panel.get("borderColor") == "#1b1b1bff",
                    f"设置模态边框未对齐 sm:border (rgb(255 255 255 / 8%)): {panel.get('borderColor')}",
                )
    if min_width:
        check("20 px" in texts, "接口字号未调到 20px")
        check("260 pt" in texts, "最小侧边栏宽度未按 13×20=260pt 对齐 t3code")
    if sidebar_search:
        check("sidebar-search-clear" not in by_key, "清除搜索后仍显示清除按钮")
        check(sum(1 for k in by_key if k.startswith("thread-")) == 2, "清除搜索后线程未恢复")
    if new_thread:
        check(any("选择一个线程" in s for s in labels), "点击 New Thread 后未清空时间线")
        check(
            sum(1 for k in by_key if k.startswith("turn-item-")) == 0,
            "点击 New Thread 后时间线仍有内容",
        )
        check(sum(1 for k in by_key if k.startswith("thread-")) == 2, "New Thread 不应删除线程列表")
    if settings_nav:
        check("settings-nav-connections" in by_key, "设置页导航缺少 Environments 入口")
        check("Environments" in texts, "设置页未切换到 Environments 内容")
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
            "env-map-link-several" in by_key,
            "EnvironmentsMap 问号左侧缺少 Link several… 按钮",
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
        if client_node:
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
        check("env-map-summary" in by_key, "EnvironmentsMap 默认应显示 FleetSummary")
        check("env-add-action" in by_key, "Environments 标题行缺少 Add environment")
        check("Add environment" in texts, "Environments 缺少 Add environment 文案")
        check("env-load-balancing" in by_key, "Environments 缺少 Load balancing 折叠项")
        check("env-pr-routing" in by_key, "Environments 缺少 Pull request sharing 折叠项")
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
        check("access-settings-section" in by_key, "Sharing & access 缺少 Settings 区块")
        check("access-create-link" in by_key, "Clients 标题行缺少 Create link 操作")
        check("Require device approval" in texts, "Sharing & access 缺少设备审批设置")
        check("Preview tunnel" in texts, "Sharing & access 缺少预览隧道设置")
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
    if settings_close:
        check(settings_view is None, "点击关闭后仍停留在设置模态")
        check("settings-panel" not in by_key, "点击关闭后模态面板未消失")
        check("settings-dialog-scrim" not in by_key, "点击关闭后遮罩未消失")
        check(composer is not None, "关闭设置后缺少 composer")
    if labs:
        check("Labs" in texts, "Labs 设置页未显示标题")
        check("Experimental features" in texts, "Labs 设置页缺少 Experimental features")
    if environments:
        # 上游仅在存在 pinned 环境时显示 Pinned / Other environments 分组标题。
        check("env-pinned-heading" not in by_key, "取消 Pinned 后不应显示 Pinned 分组")
        check("env-other-heading" not in by_key, "全未 pinned 时不应显示 Other environments 分组")
        check("env-load-balancing-body" in by_key, "Load balancing 展开后缺少内容")
        check("env-load-balancing-switch" in by_key, "Load balancing 缺少自动均衡开关")
        check("env-lb-row-0" in by_key, "Load balancing 缺少环境偏好行")
        check("Prefer" in texts, "Load balancing 偏好未从 Normal 切换到 Prefer")
        check("env-pr-routing-body" in by_key, "Pull request sharing 展开后缺少内容")
        check("env-pr-row-0" in by_key, "Pull request sharing 缺少环境行")
        check("Read PRs" in texts, "Pull request sharing 权限未从 Off 切换到 Read PRs")
        check("Add Environment" in texts, "点击 Add environment 后未显示 Add Environment 对话框内容")
        check("env-host-input" in by_key, "Add Environment 缺少 Host 输入框")
        check("env-pairing-input" in by_key, "Add Environment 缺少 Pairing code 输入框")
        check("env-add-submit" in by_key, "Add Environment 缺少提交按钮")
        check("settings-connect" in by_key, "Add Environment 对话框缺少 Connect 操作")
    if environments_menu:
        check("env-rename-section" in by_key, "More actions → Rename 后未显示重命名区域")
        check("env-rename-input" in by_key, "重命名区域缺少输入框")
        check("env-rename-save" in by_key, "重命名区域缺少保存按钮")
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

    if failures:
        for f in failures:
            print(f"FAIL: {f}", file=sys.stderr)
        return 1
    suffix = next(
        (label for flag, label in [
            (interacted, " + 交互确认"),
            (collapsed, " + 侧边栏折叠"),
            (filtered, " + 项目筛选"),
            (resized, " + 拖拽宽度"),
            (settings, " + 设置页"),
            (settings_nav, " + 设置导航"),
            (settings_close, " + 关闭设置模态"),
            (min_width, " + 最小宽度对齐"),
            (sidebar_search, " + 侧边栏搜索"),
            (new_thread, " + 新会话草稿"),
            (projects_menu, " + Projects 菜单"),
            (labs, " + Labs 设置"),
            (right_panel, " + 右面板展开"),
            (environments, " + Environments 交互"),
            (environments_menu, " + Environments 菜单"),
            (env_view_toggle, " + Map/List 切换"),
            (env_map_help, " + Map 帮助气泡"),
            (sharing_access, " + Sharing & access"),
            (selection, " + 双击选词"),
            (selection_drag, " + 划词拖选"),
        ] if flag),
        "",
    )
    print(f"OK: {len(elements)} elements, warnings=0, {stats or '设置视图'}{suffix}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
