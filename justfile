# 本地开发任务。所有服务端凭据只保存在本地 tmp/，不入库。

t3code_repo := "/home/aa/repos/ade_ls/learn_ls/t3code"
token_file := justfile_directory() / "tmp/dev-auth-token"
# server/dev-runner 用到 import.meta.main，Node 23 下为 undefined 会静默退出，需要 Node 24+
node_bin := "/home/aa/.local/share/pnpm/nodejs/24.14.1/bin/node"
server_port := "13773"
# 本机正式（生产）t3code server：3773，状态目录 ~/.t3/userdata，凭据不入库。
prod_origin := "http://127.0.0.1:3773"

# 生成（或复用）本地 dev token，并打印可直接传给客户端 --token= 的值
dev-token:
    mkdir -p "{{justfile_directory()}}/tmp"
    if [ ! -s "{{token_file}}" ]; then openssl rand -hex 32 > "{{token_file}}"; fi
    @echo "token=$(cat {{token_file}})"

# 首次运行前安装 t3code 仓库依赖
t3-install:
    cd "{{t3code_repo}}" && pnpm install --frozen-lockfile --ignore-scripts

# 启动带 T3CODE_DEV_AUTH_TOKEN 的 t3code dev server（仅 backend，不含 Vite）。
# dev auth 只在 mode=web 且设置 VITE_DEV_SERVER_URL 时生效，所以这里显式给出。
# 直接跑 apps/server/src/bin.ts 绕开 dev-runner -> vp（本机 vp 会用 Node 23 拉起子进程）。
# 端口 13773，状态目录 ~/.t3/dev（不会碰正在运行的 3773 正式服务）。
dev-server: dev-token
    cd "{{t3code_repo}}/apps/server" && \
    PATH="{{t3code_repo}}/node_modules/.bin:$PATH" \
    T3CODE_DEV_AUTH_TOKEN="$(cat '{{token_file}}')" \
    T3CODE_MODE=web \
    VITE_DEV_SERVER_URL=http://127.0.0.1:5733 \
    T3CODE_PORT={{server_port}} \
    "{{node_bin}}" src/bin.ts

# 单独启动 Rune 客户端（需先在另一个终端执行 just dev-server）
# 无参数也能启动，但会显示“未提供凭据”，需 --server / --token 才能连上 dev server。
dev-client: dev-token
    cargo run -p aa-t3code-desktop -- --server=http://127.0.0.1:{{server_port}} --token="$(cat {{token_file}})"

# 热更新开发：函数体改动 live patch，结构性改动自动重建重启。
# 需先在另一个终端执行 just dev-server。
dev-hot: dev-token
    cd "{{justfile_directory()}}" && rune dev --manifest-path apps/desktop/Cargo.toml --no-interactive -- --server=http://127.0.0.1:{{server_port}} --token="$(cat {{token_file}})"

# 连接本机正式（生产）t3code server（127.0.0.1:3773）。
# 通过 `t3 auth pairing create` 每次签发一次性配对 token（消费后即失效，不能缓存复用）；
# 也可直接 `just client <token>` 传入刚从浏览器/CLI 签发的 token。
client token="":
    if [ -n "{{token}}" ]; then \
        cargo run -p aa-t3code-desktop -- --server="{{prod_origin}}" --token="{{token}}"; \
    else \
        issued="$(~/.t3/bin/t3 auth pairing create --ttl 5m --label aa-t3code-client --json \
            | python3 -c 'import json,sys; print(json.load(sys.stdin)["credential"])')"; \
        cargo run -p aa-t3code-desktop -- --server="{{prod_origin}}" --token="$issued"; \
    fi

# 用已有凭据连接指定 server（token 或 wsTicket 二选一）
connect-token token:
    cargo run -p aa-t3code-desktop -- --server=http://127.0.0.1:{{server_port}} --token="{{token}}"

connect-ticket ticket:
    cargo run -p aa-t3code-desktop -- --server=http://127.0.0.1:{{server_port}} --ws-ticket="{{ticket}}"

# 快速静态检查：格式、clippy、编译与单测（不依赖服务端）
check:
    cargo fmt --all --check
    cargo clippy --workspace --offline --all-targets -- -D warnings
    cargo test --workspace --offline

test:
    cargo test --workspace --offline

# 端到端换票/订阅/命令验证（需先在另一个终端执行 just dev-server）
e2e:
    # 串行避免多个测试同时向同一个 dev server 争用连接与线程状态。
    cargo test -p t3_client --offline -- --ignored --test-threads=1

# 生成 proof：Rune 官方 --tree / --script / --snap 三件套。
# --tree 结构化断言是主要正确性依据；--script 驱动真实交互；--snap 仅作外观证据。
# 每条 --script 首事件 wait `shell-ready`，脚本同步跑完后才退出，无需额外 sleep。
# 可传 base=HEAD~1 做前后对比。
proof_cases := " \
    interaction:interact:--interacted \
    sidebar_collapse:collapsed:--collapsed \
    project_filter:filtered:--filtered \
    project_filter_clear:project_filter_clear:--filtered-cleared \
    sidebar_resize:resized:--resized \
    sidebar_settings:settings:--settings \
    settings_nav:settings_nav:--settings-nav \
    settings_close:settings_close:--settings-close \
    settings_min_width:min_width:--min-width \
    sidebar_search:sidebar_search:--sidebar-search \
    sidebar_new_thread:new_thread:--new-thread \
    draft_hero_project_picker:draft_hero_project_picker:--draft-hero-project-picker \
    composer_send_enabled:composer_send_enabled:--composer-send-enabled \
    composer_model_picker:composer_model_picker:--composer-model-picker \
    composer_model_picker_filter:composer_model_picker_filter:--composer-model-picker-filter \
    composer_model_picker_add_provider:composer_model_picker_add_provider:--composer-model-picker-add-provider \
    composer_model_picker_select:composer_model_picker_select:--composer-model-picker-select \
    composer_model_picker_effort:composer_model_picker_effort:--composer-model-picker-effort \
    composer_model_picker_opencode:composer_model_picker_opencode:--composer-model-picker-opencode \
    composer_voice:composer_voice:--composer-voice \
    settings_voice:settings_voice:--settings-voice \
    projects_menu:projects_menu:--projects-menu \
    settings_labs:settings_labs:--labs \
    settings_projects:settings_projects:--projects \
    settings_projects_scope:settings_projects_scope:--projects-scope \
    right_panel:right_panel:--right-panel \
    thread_details_narrow:thread_details_narrow:--thread-details-narrow \
    thread_details:thread_details:--thread-details \
    thread_details_items:thread_details_items:--thread-details-items \
    thread_details_inline:thread_details_inline:--thread-details-inline:1400x760 \
    thread_details_inline_toggle:thread_details_inline_toggle:--thread-details-inline-toggle:1400x760 \
    thread_details_inline_reopen:thread_details_inline_reopen:--thread-details-inline-reopen:1400x760 \
    thread_details_popover_toggle:thread_details_popover_toggle:--thread-details-popover-toggle \
    environments:environments:--environments \
    environments_menu:environments_menu:--environments-menu \
    env_view_toggle:env_view_toggle:--env-view-toggle \
    env_map_help:env_map_help:--env-map-help \
    env_map_env_details:env_map_env_details:--env-map-env-details \
    env_map_client_details:env_map_client_details:--env-map-client-details \
    env_map_zoom:env_map_zoom:--env-map-zoom \
    local_env_confirm:local_env_confirm:--local-env-confirm \
    local_env_toggle:local_env_toggle:--local-env-toggle \
    local_env_cancel:local_env_cancel:--local-env-cancel \
    sharing_access:sharing_access:--sharing-access \
    sharing_access_machine_menu:sharing_access_machine_menu:--sharing-access-machine-menu \
    sharing_access_machine_icon_menu:sharing_access_machine_icon_menu:--sharing-access-machine-icon-menu \
    selection:selection:--selection \
    selection_drag:selection_drag:--selection-drag \
    appearance:appearance:--appearance \
    appearance_theme:appearance_theme:--appearance-theme \
    appearance_light:appearance_light:--appearance-light \
    appearance_thread_details:appearance_thread_details:--appearance-thread-details \
    appearance_font_picker:appearance_font_picker:--appearance-font-picker \
    appearance_advanced_fold:appearance_advanced_fold:--appearance-advanced-fold \
    appearance_font_reject_nonmono:appearance_font_reject_nonmono:--appearance-font-reject-nonmono \
    general_display:general_display:--general-display \
    general_select:general_select:--general-select-open \
    settings_chat:settings_chat:--settings-chat \
"

prove base="":
    mkdir -p "{{justfile_directory()}}/tmp/proof"
    cargo build -p aa-t3code-desktop --offline
    ./target/debug/aa-t3code-desktop \
        --snap "{{justfile_directory()}}/tmp/proof/head.png" \
        --tree "{{justfile_directory()}}/tmp/proof/tree.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/tree.json"
    set -e; for entry in {{proof_cases}}; do \
        script=${entry%%:*}; rest=${entry#*:}; tree=${rest%%:*}; rest=${rest#*:}; \
        check=${rest%%:*}; extra=${rest#*:}; \
        if [ "$extra" = "$rest" ]; then extra=""; else extra="--size=$extra"; fi; \
        ./target/debug/aa-t3code-desktop \
            $extra \
            --script "{{justfile_directory()}}/scripts/proof/$script.json" \
            --tree "{{justfile_directory()}}/tmp/proof/$tree.json" \
            --at 30.0 \
            --server="http://127.0.0.1:{{server_port}}" \
            --token="$(cat {{token_file}})"; \
        python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/$tree.json" "$check"; \
    done
    ./target/debug/aa-t3code-desktop \
        --scene two-environments \
        --script "{{justfile_directory()}}/scripts/proof/environments_load_balancing.json" \
        --tree "{{justfile_directory()}}/tmp/proof/environments_load_balancing.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/environments_load_balancing.json" "--environments-load-balancing"
    ./target/debug/aa-t3code-desktop \
        --scene two-environments \
        --script "{{justfile_directory()}}/scripts/proof/environments_pr_routing.json" \
        --tree "{{justfile_directory()}}/tmp/proof/environments_pr_routing.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/environments_pr_routing.json" "--environments-pr-routing"
    ./target/debug/aa-t3code-desktop \
        --scene timeline-demo \
        --script "{{justfile_directory()}}/scripts/proof/timeline_demo.json" \
        --tree "{{justfile_directory()}}/tmp/proof/timeline_demo.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/timeline_demo.json" "--timeline-demo"
    ./target/debug/aa-t3code-desktop \
        --scene timeline-demo \
        --script "{{justfile_directory()}}/scripts/proof/minimap_hover.json" \
        --tree "{{justfile_directory()}}/tmp/proof/minimap_hover.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/minimap_hover.json" "--minimap-hover"
    ./target/debug/aa-t3code-desktop \
        --scene timeline-demo \
        --script "{{justfile_directory()}}/scripts/proof/minimap_preview.json" \
        --tree "{{justfile_directory()}}/tmp/proof/minimap_preview.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/minimap_preview.json" "--minimap-preview"
    ./target/debug/aa-t3code-desktop \
        --scene timeline-demo \
        --script "{{justfile_directory()}}/scripts/proof/timeline_tool_call_visibility.json" \
        --tree "{{justfile_directory()}}/tmp/proof/timeline_tool_call_visibility.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/timeline_tool_call_visibility.json" "--timeline-tool-call-visibility"
    ./target/debug/aa-t3code-desktop \
        --scene timeline-demo \
        --script "{{justfile_directory()}}/scripts/proof/timeline_work_toggle.json" \
        --tree "{{justfile_directory()}}/tmp/proof/timeline_work_toggle.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/timeline_work_toggle.json" "--timeline-work-toggle"
    ./target/debug/aa-t3code-desktop \
        --scene timeline-attachments \
        --script "{{justfile_directory()}}/scripts/proof/timeline_attachments.json" \
        --tree "{{justfile_directory()}}/tmp/proof/timeline_attachments.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/timeline_attachments.json" "--timeline-attachments"
    ./target/debug/aa-t3code-desktop \
        --scene timeline-demo \
        --script "{{justfile_directory()}}/scripts/proof/timeline_assistant_meta.json" \
        --tree "{{justfile_directory()}}/tmp/proof/timeline_assistant_meta.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/timeline_assistant_meta.json" "--timeline-assistant-meta"
    ./target/debug/aa-t3code-desktop \
        --scene timeline-timers \
        --script "{{justfile_directory()}}/scripts/proof/timeline_timers.json" \
        --tree "{{justfile_directory()}}/tmp/proof/timeline_timers.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/timeline_timers.json" "--timeline-timers"
    ./target/debug/aa-t3code-desktop \
        --scene timeline-demo \
        --script "{{justfile_directory()}}/scripts/proof/minimap_inview.json" \
        --tree "{{justfile_directory()}}/tmp/proof/minimap_inview.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/minimap_inview.json" "--minimap-inview"
    ./target/debug/aa-t3code-desktop \
        --scene timeline-demo \
        --script "{{justfile_directory()}}/scripts/proof/minimap_nav_hover.json" \
        --tree "{{justfile_directory()}}/tmp/proof/minimap_nav_hover.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/minimap_nav_hover.json" "--minimap-nav-hover"
    ./target/debug/aa-t3code-desktop \
        --scene timeline-demo \
        --size=900x760 \
        --script "{{justfile_directory()}}/scripts/proof/minimap_hover.json" \
        --tree "{{justfile_directory()}}/tmp/proof/minimap_medium.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/minimap_medium.json" "--minimap-medium"
    ./target/debug/aa-t3code-desktop \
        --scene timeline-demo \
        --size=600x760 \
        --script "{{justfile_directory()}}/scripts/proof/minimap_hover.json" \
        --tree "{{justfile_directory()}}/tmp/proof/minimap_narrow.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/minimap_narrow.json" "--minimap-narrow"
    ./target/debug/aa-t3code-desktop \
        --scene timeline-demo \
        --size=1400x760 \
        --script "{{justfile_directory()}}/scripts/proof/thread_details_tasks.json" \
        --tree "{{justfile_directory()}}/tmp/proof/thread_details_tasks.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/thread_details_tasks.json" "--thread-details-tasks"
    ./target/debug/aa-t3code-desktop \
        --scene provider-demo \
        --script "{{justfile_directory()}}/scripts/proof/providers_demo.json" \
        --tree "{{justfile_directory()}}/tmp/proof/providers_demo.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/providers_demo.json" "--providers-demo"
    ./target/debug/aa-t3code-desktop \
        --scene provider-demo \
        --script "{{justfile_directory()}}/scripts/proof/providers_codex.json" \
        --tree "{{justfile_directory()}}/tmp/proof/providers_codex.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/providers_codex.json" "--providers-codex"
    ./target/debug/aa-t3code-desktop \
        --scene maintenance-demo \
        --script "{{justfile_directory()}}/scripts/proof/maintenance_demo.json" \
        --tree "{{justfile_directory()}}/tmp/proof/maintenance_demo.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/maintenance_demo.json" "--maintenance-demo"
    ./target/debug/aa-t3code-desktop \
        --scene maintenance-demo \
        --script "{{justfile_directory()}}/scripts/proof/maintenance_background_dialog.json" \
        --tree "{{justfile_directory()}}/tmp/proof/maintenance_background_dialog.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/maintenance_background_dialog.json" "--maintenance-background-demo"
    @echo "proof: head.png + tree.json + 53 条 --script 断言全部通过"
    if [ -n "{{base}}" ]; then \
        git show "{{base}}:apps/desktop/src/main.rs" > /dev/null; \
        echo "base={{base}} (compare manually with head.png)"; \
    fi
