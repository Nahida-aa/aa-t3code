# T3 Code 源码研究

研究对象：`/home/aa/repos/ade_ls/learn_ls/t3code`，本次核对的 HEAD 为 `71a0e00402c`（main）；
其内嵌 effect 克隆 `/home/aa/repos/ade_ls/learn_ls/t3code/.repos/effect` HEAD 为 `fb3857f198b`。
所有结论均直接读源码核实，不直接采信其文档中的表述；每项都标出源码位置。

本目录是「我们要写一个直连 t3code server 的原生 GUI 客户端」所需的协议与语义研究笔记，按主题拆分：

| 文档 | 内容 |
| --- | --- |
| [01-architecture.md](./01-architecture.md) | 仓库分层、server 事件溯源/投影架构、进程边界、客户端一致性要求 |
| [02-wire-protocol.md](./02-wire-protocol.md) | WS 握手与认证、effect/rpc JSON 帧、分块与心跳、完整方法清单 |
| [03-core-subscriptions.md](./03-core-subscriptions.md) | `subscribeServerConfig` / `subscribeShell` / `subscribeThread` 的快照、游标、delta 语义 |
| [04-commands-and-diffs.md](./04-commands-and-diffs.md) | `dispatchCommand` 命令模型、幂等、diff RPC、terminal RPC |
| [05-client-implementation-notes.md](./05-client-implementation-notes.md) | 对 Rust/Rune 客户端的落地建议、最小可用方法集、风险点 |
| [06-auth-and-discovery.md](./06-auth-and-discovery.md) | 本地 server 发现（`server-runtime.json`）、bootstrap 凭据、换票与 WS upgrade |
| [07-official-client-development.md](./07-official-client-development.md) | 官方客户端分层、日常开发循环、测试留存门槛与可借鉴做法清单 |
| [08-ui-parity-review-checklist.md](./08-ui-parity-review-checklist.md) | UI 对齐评审清单：复用、上游 SVG、同步改动与验证门槛（按真实返工提炼） |

各页面的上游组件拆解与对齐清单在 [t3code/](./t3code/)（如
[titlebar/](./t3code/titlebar/components.md)、[sidebar/todo.md](./t3code/sidebar/todo.md)、
[chat/](./t3code/chat/components.md)、
[settings/sharing_access/](./t3code/settings/sharing_access/components.md)、
[settings/environments/](./t3code/settings/environments/components.md)、
[settings/providers/](./t3code/settings/providers/components.md)、
[settings/general/](./t3code/settings/general/components.md)、
[settings/appearance/](./t3code/settings/appearance/components.md)）。
未解决的对齐差异记在 [issues/](./issues/) 目录。

## 一句话结论

t3code server 是**唯一权威**：一个 Node/Effect 服务，通过 `GET /ws?orchestrationProtocol=2` 上的
`effect/rpc` JSON 协议暴露 261 个 `WS_METHODS`（`WsRpcGroup` 约 284 个 Rpc 定义，另有 22 个 orchestration 方法）。
客户端不需要理解 provider / git / 文件系统细节，
核心只需要三类订阅（`subscribeServerConfig`、`subscribeShell`、`subscribeThread`）、
一个命令入口（`orchestration.dispatchCommand`）、以及若干按需 RPC（diff、terminal、文件浏览）。
连接监管、游标（`(sequence, eventLogId)` 二元组）、部分快照与认证刷新是客户端最容易踩坑的地方。
