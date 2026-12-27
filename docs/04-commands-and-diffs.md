# 4. 命令、Diff 与终端协议

## 4.1 `orchestration.dispatchCommand`

唯一的 domain 写入口，输入输出见 [orchestrationV2.ts:5414](/home/aa/repos/ade_ls/learn_ls/t3code/packages/contracts/src/orchestrationV2.ts:5414)：
- input：`OrchestrationV2Command`（[orchestrationV2.ts:3669](/home/aa/repos/ade_ls/learn_ls/t3code/packages/contracts/src/orchestrationV2.ts:3669) 起的大 union）
- output：`OrchestrationV2DispatchCommandResult = { sequence: NonNegativeInt }`
- error：`OrchestrationV2DispatchCommandError`（含 `commandId`、`commandType`、`message`、`detail`、`code`）

每个 command 都带 `commandId`，用于 command receipt 幂等（重连不自动重放 mutation，由调用方决定重试）。

命令形态示例（源码同处）：

```ts
{ type: "thread.stop", commandId, threadId, reason?, stoppedBy?, stopDelegatedTasks? }
{ type: "thread.create", commandId, threadId, projectId, title, modelSelection,
  runtimeMode, interactionMode, branch, worktreePath, ...initialMessage? }
{ type: "thread.archive", commandId, threadId }
{ type: "thread.unarchive", commandId, threadId }
```

其余命令涵盖：消息发送、steer、排队、权限响应、checkpoint 回滚/恢复、worktree、fork、重命名、
标签、triage、snooze、工作流、subagent 等。客户端发命令后通过 `subscribeThread` / `subscribeShell`
的流接收结果投影，而不是靠 command 返回值。

注意 `thread.create` 里 `initialMessage` 字段**仅 server 设置**（保证 thread 与首个 run 同事务提交），
客户端创建并发送首条消息时走对应的 launch / send 命令，不能伪造 `initialMessage`。

## 4.2 Diff 如何获取

**重要**：diff 不是从 `subscribeThread` 的 event 流推过来的，而是按需 RPC：

- `orchestration.getTurnDiff`：`{ threadId, fromTurnCount, toTurnCount, ignoreWhitespace? }`
- `orchestration.getFullThreadDiff`：`{ threadId, toTurnCount, ignoreWhitespace? }`

契约在 [checkpointDiff.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/contracts/src/checkpointDiff.ts)。
返回 `ThreadTurnDiff`：

```ts
{
  threadId: ThreadId,
  fromTurnCount, toTurnCount,
  /** 线程目录自身的 unified git patch；非 git 目录时为空串 */
  diff: string,
  /** 涉及多个 tracked repository 时，每个仓库一条 */
  repositories?: Array<{
    name: string,
    repositoryPath: string,   // 匹配 checkpoint scope 的 repositoryPath
    relativePath: string,     // 相对线程 cwd，`/` 分隔，可能以 ../ 开头
    diff: string,             // 路径相对 repository，与 git 输出一致
  }>
}
```

超限时 server 在 patch 末尾追加 `CHECKPOINT_DIFF_TRUNCATED_MARKER = "\n\n[truncated]"`。

另有 PR review 相关：`review.getDiffPreview`、`review.getDiffFileContents`、`review.getBranchCommits`，
以及 VCS 状态：`vcs.refreshStatus`、`vcs.listRefs`、`vcs.switchRef` 等。

**对我们的意义**：server 直接给 unified git patch 字符串，不需要我们做 git diff 计算
（之前在 aa-stack 里做的 `aa_buffer_diff_core` / `aa_streaming_diff_core` 在这里不是必需路径）。
Rune 的 `rune_kit::diff::parse` 能直接消费 git diff patch，配合 `DiffView` 得到统一/分屏、
词级高亮、语法色、折叠与批注。

## 4.3 Terminal RPC

契约在 [packages/contracts/src/terminal.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/contracts/src/terminal.ts)，
RPC 定义见 [rpc.ts:2209](/home/aa/repos/ade_ls/learn_ls/t3code/packages/contracts/src/rpc.ts:2209)。

- `terminal.open`：`{ threadId, terminalId?, cwd, worktreePath?, cols?, rows?, env?, providerInstanceId?, stopOnSettle? }`
  → `TerminalSessionSnapshot`。默认 ID `term-1`，历史缓冲上限 `512 * 1024` 字节。
- `terminal.attach`（stream）：打开或复用会话并持续推送 `TerminalAttachStreamEvent`。
  支持 `resume`、`restartIfNotRunning`、`afterSequence`、`sessionGeneration`。
- `terminal.observe`（stream）：只读观察已有会话。
- `terminal.write`：`data` 最长 `65_536` UTF-16 码元；支持 `bracketedPaste` / `plainWrite` 阶段与
  `supportsConditionalWrites`；注释说明 `data` 可按「一个字节一个 UTF-16 码元」传二进制（旧 server 当 UTF-8 文本）。
- `terminal.resize` / `clear` / `close`、`subscribeTerminalMetadata`。

`TerminalSessionSnapshot` 关键字段：

```ts
{ threadId, terminalId, cwd, worktreePath, status: "starting"|"running"|"exited"|"error",
  pid, history: string, historySequenceState?, exitCode, exitSignal, label, updatedAt,
  sequence?, sessionGeneration?, incremental?, cols?, rows?, error? }
```

`TerminalAttachStreamEvent` 是 `snapshot` / `output` / `exited` / `closed` / `error` /
`cleared` / `restarted` / `activity` 的 union。

**增量重连的关键**：`historySequenceState` 是 libghostty-vt 解析器在未完成前缀处的状态
（[terminal.ts:15](/home/aa/repos/ade_ls/learn_ls/t3code/packages/contracts/src/terminal.ts:15) 有纯 TS 状态机实现，
`TERMINAL_SEQUENCE_GROUND = 0`，`SEQUENCE_ESCAPE..OSC = 1..6`）；`sessionGeneration` 在重启或 clear 时轮换，
使过期的 `afterSequence` 游标自动回退到全量快照。

`subscribeCommandOutput`（[orchestrationV2.ts:4607](/home/aa/repos/ade_ls/learn_ls/t3code/packages/contracts/src/orchestrationV2.ts:4607)）
负责展开行中的 tool 输出：`{ kind: "replace" | "append", text, savedOutputPath?, truncated, running }`。
注释明确要求把 replace/append 都送进 `appendTerminalOutput`，因为转义序列或行重绘可能跨帧。

## 4.4 文件与项目浏览

只读文件树所需：`projects.listEntries`、`projects.readFile`、`projects.searchContents`、
`filesystem.browse`、`filesystem.getMetadata`、`workspace.listFolders`。
写文件：`projects.writeFile`、`projects.mutate`。
附件上传走 `assets.createUrl` / `attachments.createUploadUrl` 等 HTTP 通道，独立于 WS。
