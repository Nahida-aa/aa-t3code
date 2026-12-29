# 约定与反模式

每条都对应本仓库已经出现过或清理过的真实问题。

## 唯一实现与复用

- **禁止第二份同类构造**：设置按钮走 `styled_action_button`（`action_button` / `env_action_button`），设置行走 `settings_row` / `setting_row`，字体族输入走 `font_family_row`，侧边栏线程过滤走 `thread_visible`，项目图标走 `project_tile_named` / `project_tile_for`，面板切换按钮走 `sidebar_icon_button`，窗口按钮走 `caption_buttons`。
- **常量只定义一次**：`LANGUAGE_OPTIONS` / `TIME_FORMAT_OPTIONS` 放在唯一使用方 `crates/t3_ui/src/settings/general.rs`，菜单与展示标签共用。
- **按 key 字符串分发字段是反模式**：`env_text_field` 曾用 `if key == "env-host-input"` 决定 `on_edit` 写哪个字段（同函数渲染 `env-rename-input` 时还会写错字段）。字段选择器应显式传入（如 `fn(&mut AppState) -> &mut TextEdit`）。
- **不要把 key 泄漏到静态内存**：`setting_row` 曾用 `Box::leak(format!(...))` 生成 key；`El::key` 接受 `&str`/`String`，直接传临时 `format!` 即可。
- **过滤逻辑只算一次**：先收集可见行再渲染与判空，不要在两处重复写同一个闭包。

## 状态与持久化

- **跨客户端纯逻辑**（数据模型、校验、主题色板、几何/时间/算法等，不依赖 Rune/文件系统）放 `crates/t3_shared`；宿主文件原子写/JSON 读写也在 `t3_shared::atomic_write`，但位于可选 `fs` feature 之后（默认不编译，仅桌面/CLI 等有文件系统的 app 开启，web/WASM 不得开启）；`t3_ui` 只保留 Rune 渲染/视图/状态，且不直接读写平台存储。
- `AppState`（共享在 `t3_ui::app`）由 `state_from_prefs(UiPrefs, UiHost, ...)` 构造；平台存储只能通过 `UiHost` 注入，不要在 `t3_ui` 直接读写文件/路径。测试用 `UiPrefs::default()` + 内存 `UiHost`，并显式重置依赖环境的字段（`window_control_layout`、`env_catalog` 等），不要手抄 50 个字段。
- 本地状态 JSON 落盘统一走 `t3_shared::atomic_write::{save_json, load_json}`（需 app 侧启用 `t3_shared` 的 `fs` feature；临时文件 + `sync_all` + rename；保留原权限与 symlink；读取/解码错误 `JsonFileError` 显式返回并由调用方打印警告），不要直接 `std::fs::write` 或 `let _ =` 吞错误；`crate::app::state_paths` 只负责目录解析。
- 状态目录统一通过 `crate::app::state_paths::state_dir()` / `state_path(file)` 解析（默认 `~/.t3/{dev,userdata}`，`T3CODE_HOME` 支持 `~`，`AA_T3CODE_STATE` 仅作测试整目录覆盖）；不要在别处再猜扩展名或自己读 `HOME`。这是当前桌面客户端的平台适配，web/mobile/CLI 各自提供平台存储适配，不假定复用本地目录规则。
- 一个偏好只能有一个字段承载；`UiPrefs` 曾同时存在 `interface_font_size` 与 `font_size_interface`（后者只写不读）。删除重复字段比保留兼容别名更符合当前阶段（未发布标准版，不做向后兼容 shim）。
- 有设置 UI 但暂无渲染消费者的项：在字段上写明「显式占位 + 待哪个视图接入」，并在 `docs/07` 记载；不要假装接线。
- 读取窗口尺寸：`view`/组件里从 `cx.window_size()` 取实际视口并捕获到闭包，不要写死常量 `WINDOW_W`（拖拽限幅同理）。

## 测试

- 每个行为改动都有针对场景的新测试。
- 避免同义反复：`assert_eq!(f(x), f(x))` 无效；测真实性质（大小写归一、范围、边界、不同视口、12/24 小时、UI 过滤命中/不命中）。
- 协议/状态机测试使用确定性事件序列，不用 sleep/轮询/网络；真实 server 集成测试标 `#[ignore]` 并共用 `crate::test_support`。
- 测试用 `tmp/` 下带 pid 的临时目录，结束清理；不依赖用户真实配置。
- proof 是行为测试的一部分：新增/修改交互时同步 `scripts/proof/*.json`、`check_tree.py` 与 `justfile` 的 `proof_cases`。

## Rune / UI

- **先查 rune-kit，再决定是否手写控件**：`Select`、`Combobox`、`Menu`、`PopupList`、`Dialog`、`Switch` 等已在 rune-kit 提供；不要再手写「触发器 + PopupList」或复制到 `t3_ui` / `aa_ui_rune`（清单与规则见 `.agents/rune-kit-components.md`）。
- **禁止在应用内硬编码 `Kit::neutral(...)`**：rune-kit 组件统一通过 `t3_ui::theme::kit(&palette)` 得到与当前 t3code 主题一致的 `Kit`（浅色主题/自定义主题才不会错色）。
- 共享状态/视图在 `crates/t3_ui`（`AppState` / `view` / `sidebar` / `chat` / `settings` / `chrome`）；平台入口与存储适配在各端薄 app（`apps/desktop` 通过 `UiHost`）。状态放 `AppState`，`view` 只读；交互通过 `on_press`/`on_drag`/`on_edit` 改 `&mut S`。
- `.key(..)` 是身份，保持稳定；不要为了好看改 key 名而忘记同步 proof 脚本。
- 长文本默认不折行：需要 `.wrap()` 且有宽度约束（例如 `word_wrap` 驱动的标签）。
- `.grow(1.0)` 滚动容器要有有界高度祖先 + `.min_h(0.0)`。
- 模态焦点：在面板上 `.autofocus()`，避免焦点落到 `TextEdit` 导致同模态静态文本无法选择。
- `tok::theme(dark)` 参数是「是否深色」；主题明暗按画布亮度（`is_dark`）判断，不要拿某个具体 hex 比较。

## t3_client

- 多客户端共享边界：`t3_client` / `t3_contracts` / `t3_protocol` 不得依赖 Rune、GUI 或桌面文件路径；平台差异留在各端 app 包（每端一个薄包，入口/打包与 target-specific 依赖放包内）或共享库里的 `cfg(target_arch/os)`/feature。共享层新增依赖时先问「web/WASM、mobile、CLI 能否用」，当前原生 `ureq`/`tungstenite` 是待抽象/feature 化的已知缺口；Rune GUI 端可共享 `t3_ui` 与视图库，CLI 不引入 Rune。
- 视图不做网络/状态机；所有连接/订阅/游标逻辑在 `crates/t3_client`。
- 游标 `(sequence, event_log_id)` 成对维护；`thread_cursor` 在 `synchronized` 事件里记录自己的 `eventLogId`，切线程重置、重连保留。
- 导出/字段必须有消费者或明确的未来职责；清理无用的 `Connection` 访问器与 `supervisor::run`，不要留着「以后可能用」的包装函数。
- 注释/文档只写核实过的事实。

## 提交前自检

- [ ] 没有新增第二份同类构造 / 常量 / 路径解析
- [ ] 新增交互控件前查过 rune-kit；没有手写重复的 select / 菜单 / 开关，也没有硬编码 `Kit::neutral`
- [ ] 每个行为改动有对应测试，且测试不是同义反复
- [ ] `just check` 通过
- [ ] UI 改动跑了 `just prove`（或如实说明未跑原因）；看过 `tmp/proof/head.png`
- [ ] `docs/07` 已追加日志；`docs/08` / proof / `justfile` 已同步
- [ ] 无凭据、无 `tmp/` 产物、无参考仓库改动
