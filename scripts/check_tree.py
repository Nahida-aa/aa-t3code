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
    check("● 已连接" in texts, "titlebar 未显示已连接状态")

    if collapsed:
        check("sidebar-toggle" not in by_key, "折叠后仍显示侧边栏折叠按钮")
        check("sidebar-expand" in by_key, "折叠后缺少标题栏展开按钮")
    else:
        check("sidebar-toggle" in by_key, "缺少侧边栏折叠按钮")
        check("sidebar-expand" not in by_key, "展开时不应显示标题栏展开按钮")

    composer = by_key.get("composer")
    check(composer is not None and composer["role"] == "textbox", "缺少 composer 输入框")
    check("send" in by_key and by_key["send"]["role"] == "button", "缺少 Send 按钮")

    a11y = data["accessibility"]
    labels = [c.get("name", "") for c in a11y["children"] if c.get("role") == "label"]
    stats = next((s for s in labels if "项目" in s and "线程" in s), None)
    check(stats is not None, "缺少状态统计行")
    if stats:
        m = re.search(r"线程 (\d+) · 时间线 (\d+) 项", stats)
        check(m is not None, f"状态统计格式异常: {stats}")
        if m:
            check(int(m.group(1)) >= 1, f"线程列表为空: {stats}")
            check(int(m.group(2)) >= 1, f"时间线为空: {stats}")

    if interacted:
        check(
            any("命令已接受" in s for s in labels),
            "脚本化输入后没有收到 dispatchCommand 确认",
        )
    if filtered:
        check("clear-scope" in by_key, "项目筛选后缺少清除筛选按钮")
        check(
            sum(1 for k in by_key if k.startswith("thread-")) == 1,
            "项目筛选后线程数不为 1",
        )
    if resized:
        handle = by_key.get("sidebar-resize")
        check(handle is not None, "缺少侧边栏宽度手柄")
        if handle:
            # 默认 256pt，脚本拖拽 +80pt → 336pt（含 4pt 手柄）。
            check(
                abs(handle["rect"][0] - 344.0) < 20.0,
                f"拖拽后侧边栏宽度未变化: {handle['rect']}",
            )

    if failures:
        for f in failures:
            print(f"FAIL: {f}", file=sys.stderr)
        return 1
    suffix = (
        " + 交互确认" if interacted
        else (" + 侧边栏折叠" if collapsed else (" + 项目筛选" if filtered else (" + 拖拽宽度" if resized else "")))
    )
    print(f"OK: {len(elements)} elements, warnings=0, {stats}{suffix}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
