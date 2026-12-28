# Agent 开发工作流

固定顺序：**定位 → 核实事实 → 复用检查 → 最小改动 + 测试 → 验证 → 文档同步 → 提交**。

## 1. 理解与定位

- 用 `Glob`/`Grep`/`Read` 精确读文件，不凭文件名猜内容。
- 先判断改动属于哪一层（见 `repo-map.md` 的分层表）：
  - 协议/类型 → `crates/t3_protocol` / `crates/t3_contracts`
  - 连接、订阅、游标、调度 → `crates/t3_client`
  - 渲染/交互/本地偏好 → `apps/t3code`
- 涉及 UI 时先读 `docs/08-ui-parity-review-checklist.md`；涉及已有能力时读 `docs/README.md` 找到对应主题文档。

## 2. 核实事实（不要靠记忆/文档）

按需阅读的权威位置：

| 问题 | 先读哪里 |
| --- | --- |
| t3code 线协议 / 订阅语义 | `learn_ls/t3code/docs/internals/09_connection-runtime.md`、`10_web-ui.md`，以及 `packages/contracts` / `packages/client-runtime` 源码 |
| 设置页/侧边栏/组件对齐 | `learn_ls/t3code/apps/web/src/components/**` 与 `index.css`（具体路径见 docs/07 日志中的链接） |
| Rune 组件/布局/输入语义 | `rune` 克隆的 `REACT.md` 与 `crates/rune-el` 源码（例如 `Drag`、`El::key`、`Markdown`） |
| 项目既有约定与踩坑 | `docs/07`、`docs/08`、`.agents/conventions.md` |

规则：
- 文档与源码冲突时，以当前源码与实际调用点为准，并在文档里记录被推翻的判断。
- 不采信「文档说有」「别人说没有」之类断言，先自己核实。

## 3. 复用检查

写新组件/解析逻辑前 `grep` 同类实现（关键词：key 前缀、函数名、`on_edit`、`setting_row`、`action_button`、`path`、`filter`）。
发现第二份构造代码时先抽唯一入口再改样式；抽完在 docs/08 的表格登记唯一入口与使用点。

## 4. 最小改动 + 同步测试

- 只改任务需要的部分；不顺手重构无关模块，不做「看起来更通用」的抽象。
- 每个行为改动配一个能复现该场景的测试：
  - 纯逻辑：单元测试放同文件 `#[cfg(test)]`，用真实数据/真实路径，不用同义反复断言。
  - 状态机/协议：在 `crates/t3_client` 的确定性 story 测试里推演（不 sleep、不轮询、不依赖网络）。
  - 真实 server 端到端：`#[ignore]` 测试，共用 `crate::test_support`（不要重复写 token 读取/换票/配置构造）。
  - UI/交互：优先补 `scripts/proof/<case>.json` + `check_tree.py` 断言，并在 `justfile` 的 `proof_cases` 登记。
- 测试放 `tmp/` 下的临时目录并用进程 id 区分，测试结束清理。
- 若引入「有 UI、暂无消费者」的设置项：在字段注释和 docs/07 写明显式占位与待接入视图，不要静默假接线。

## 5. 验证矩阵

| 改动范围 | 必须跑 | 说明 |
| --- | --- | --- |
| 任何代码 | `just check` | fmt + clippy `-D warnings` + 全部单测 |
| UI / 设置 / 交互 / key | `just prove` | 需要另一个终端 `just dev-server`；检查 `tmp/proof/head.png` 与各 `--tree` 断言 warnings=0 |
| 真实协议 / 订阅 / 命令 | `just e2e` | 需要 `just dev-server`，串行执行 |
| 文档 / 纯注释 | 可只跑相关检查 | 仍建议 `just check` 兜底 |

`just prove` 失败时：
- 先区分是 flaky dev server（冷启动慢、连接还没收到 `shell-ready`）还是真实回归：重启 `just dev-server` 再跑一次；仍失败就按断言排查实现。
- **禁止**通过放宽断言、加 sleep、跳过 case 让 proof 变绿。
- 无法启动 dev server 时，如实报告 `just check` 结果与未验证项，不要把未跑说成通过。

探查 UI 时可用 headless 三件套手动跑单个 case：
```sh
./target/debug/aa-t3code --script scripts/proof/<case>.json \
  --tree tmp/proof/<case>.json --at 30.0 \
  --server=http://127.0.0.1:13773 --token="$(cat tmp/dev-auth-token)"
python3 scripts/check_tree.py tmp/proof/<case>.json --<flag>
```

## 6. 文档与收尾

- `docs/07-official-client-development.md`：在末尾追加一条 `- [x] ...` 记录本次决策、修复与验证门槛变化（不要改写历史条目，除非事实确实错误）。
- `docs/08-ui-parity-review-checklist.md`：新增复用入口、踩坑或同步检查点。
- `justfile` / `scripts/` / `docs/` 中引用的 key、文案、场景数量如有改动一并同步。
- 最后检查 `git status` / `git diff --stat`，确认没有临时文件、凭据或无关改动混入，然后本地提交。

## 7. 协作边界

- 遇到两个都合理的方案、需要改公开类型/协议、或要删除有疑点的「死代码」时先问用户。判断死代码前先找需求痕迹（设置页 UI、默认配置、文档条目）：有需求痕迹但缺消费者 = 显式占位，不是死代码。
- 用户说「不动某个文件/不推送/先别提交」时严格遵守。
- 不修改参考仓库（`learn_ls/*`、`aa-stack` 等）；只在当前仓库改。
