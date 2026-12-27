#!/usr/bin/env python3
"""对 Rune `--tree` 输出做结构化断言，避免仅凭截图肉眼判断。

用法: python3 scripts/check_tree.py tmp/proof/tree.json
"""

import json
import re
import sys
from pathlib import Path


def main() -> int:
    data = json.loads(Path(sys.argv[1]).read_text())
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
            abs(titlebar["rect"][3] - 44.0) < 0.01,
            f"titlebar 高度不是 44: {titlebar['rect']}",
        )

    for key in ("minimize", "maximize", "fullscreen"):
        check(key in by_key, f"缺少窗口按钮 {key}")
        if key in by_key:
            check(by_key[key]["role"] == "button", f"{key} 不是 button")

    check("aa-t3code" in texts, "titlebar 缺少应用名")
    check("● 已连接" in texts, "titlebar 未显示已连接状态")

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

    if failures:
        for f in failures:
            print(f"FAIL: {f}", file=sys.stderr)
        return 1
    print(f"OK: {len(elements)} elements, warnings=0, {stats}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
