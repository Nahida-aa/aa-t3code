# 本地开发任务。所有服务端凭据只保存在本地 tmp/，不入库。

t3code_repo := "/home/aa/repos/ade_ls/learn_ls/t3code"
token_file := justfile_directory() / "tmp/dev-auth-token"
# server/dev-runner 用到 import.meta.main，Node 23 下为 undefined 会静默退出，需要 Node 24+
node_bin := "/home/aa/.local/share/pnpm/nodejs/24.14.1/bin/node"
server_port := "13773"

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
    cargo run -p aa-t3code -- --server=http://127.0.0.1:{{server_port}} --token="$(cat {{token_file}})"

# 热更新开发：函数体改动 live patch，结构性改动自动重建重启。
# 需先在另一个终端执行 just dev-server。
dev-hot: dev-token
    cd "{{justfile_directory()}}" && rune dev --manifest-path apps/t3code/Cargo.toml --no-interactive -- --server=http://127.0.0.1:{{server_port}} --token="$(cat {{token_file}})"

# 用已有凭据连接指定 server（token 或 wsTicket 二选一）
connect-token token:
    cargo run -p aa-t3code -- --server=http://127.0.0.1:{{server_port}} --token="{{token}}"

connect-ticket ticket:
    cargo run -p aa-t3code -- --server=http://127.0.0.1:{{server_port}} --ws-ticket="{{ticket}}"

# 快速静态检查：格式、clippy、编译与单测（不依赖服务端）
check:
    cargo fmt --all --check
    cargo clippy --workspace --offline --all-targets -- -D warnings
    cargo test -p t3_protocol -p t3_contracts -p t3_client -p aa-t3code --offline

test:
    cargo test -p t3_protocol -p t3_contracts -p t3_client -p aa-t3code --offline

# 端到端换票/订阅/命令验证（需先在另一个终端执行 just dev-server）
e2e:
    # 串行避免多个测试同时向同一个 dev server 争用连接与线程状态。
    cargo test -p t3_client --offline -- --ignored --test-threads=1

# 生成 proof：Rune 官方 --tree / --script / --snap 三件套。
# --tree 结构化断言是主要正确性依据；--script 驱动真实交互；--snap 仅作外观证据。
# 可传 base=HEAD~1 做前后对比。
prove base="":
    mkdir -p "{{justfile_directory()}}/tmp/proof"
    cargo build -p aa-t3code --offline
    ./target/debug/aa-t3code \
        --snap "{{justfile_directory()}}/tmp/proof/head.png" \
        --tree "{{justfile_directory()}}/tmp/proof/tree.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    sleep 3.0
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/tree.json"
    ./target/debug/aa-t3code \
        --script "{{justfile_directory()}}/scripts/proof/interaction.json" \
        --tree "{{justfile_directory()}}/tmp/proof/interact.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    sleep 3.0
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/interact.json" --interacted
    ./target/debug/aa-t3code \
        --script "{{justfile_directory()}}/scripts/proof/sidebar_collapse.json" \
        --tree "{{justfile_directory()}}/tmp/proof/collapsed.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    sleep 3.0
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/collapsed.json" --collapsed
    ./target/debug/aa-t3code \
        --script "{{justfile_directory()}}/scripts/proof/project_filter.json" \
        --tree "{{justfile_directory()}}/tmp/proof/filtered.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    sleep 3.0
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/filtered.json" --filtered
    ./target/debug/aa-t3code \
        --script "{{justfile_directory()}}/scripts/proof/sidebar_resize.json" \
        --tree "{{justfile_directory()}}/tmp/proof/resized.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    sleep 3.0
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/resized.json" --resized
    ./target/debug/aa-t3code \
        --script "{{justfile_directory()}}/scripts/proof/sidebar_settings.json" \
        --tree "{{justfile_directory()}}/tmp/proof/settings.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    sleep 3.0
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/settings.json" --settings
    ./target/debug/aa-t3code \
        --script "{{justfile_directory()}}/scripts/proof/settings_nav.json" \
        --tree "{{justfile_directory()}}/tmp/proof/settings_nav.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    sleep 3.0
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/settings_nav.json" --settings-nav
    ./target/debug/aa-t3code \
        --script "{{justfile_directory()}}/scripts/proof/settings_close.json" \
        --tree "{{justfile_directory()}}/tmp/proof/settings_close.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    sleep 3.0
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/settings_close.json" --settings-close
    ./target/debug/aa-t3code \
        --script "{{justfile_directory()}}/scripts/proof/settings_min_width.json" \
        --tree "{{justfile_directory()}}/tmp/proof/min_width.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    sleep 3.0
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/min_width.json" --min-width
    ./target/debug/aa-t3code \
        --script "{{justfile_directory()}}/scripts/proof/sidebar_search.json" \
        --tree "{{justfile_directory()}}/tmp/proof/sidebar_search.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    sleep 3.0
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/sidebar_search.json" --sidebar-search
    ./target/debug/aa-t3code \
        --script "{{justfile_directory()}}/scripts/proof/sidebar_new_thread.json" \
        --tree "{{justfile_directory()}}/tmp/proof/new_thread.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    sleep 3.0
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/new_thread.json" --new-thread
    ./target/debug/aa-t3code \
        --script "{{justfile_directory()}}/scripts/proof/projects_menu.json" \
        --tree "{{justfile_directory()}}/tmp/proof/projects_menu.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    sleep 3.0
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/projects_menu.json" --projects-menu
    ./target/debug/aa-t3code \
        --script "{{justfile_directory()}}/scripts/proof/settings_labs.json" \
        --tree "{{justfile_directory()}}/tmp/proof/settings_labs.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    sleep 3.0
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/settings_labs.json" --labs
    ./target/debug/aa-t3code \
        --script "{{justfile_directory()}}/scripts/proof/right_panel.json" \
        --tree "{{justfile_directory()}}/tmp/proof/right_panel.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    sleep 3.0
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/right_panel.json" --right-panel
    ./target/debug/aa-t3code \
        --script "{{justfile_directory()}}/scripts/proof/environments.json" \
        --tree "{{justfile_directory()}}/tmp/proof/environments.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    sleep 3.0
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/environments.json" --environments
    ./target/debug/aa-t3code \
        --script "{{justfile_directory()}}/scripts/proof/environments_menu.json" \
        --tree "{{justfile_directory()}}/tmp/proof/environments_menu.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    sleep 3.0
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/environments_menu.json" --environments-menu
    ./target/debug/aa-t3code \
        --script "{{justfile_directory()}}/scripts/proof/env_view_toggle.json" \
        --tree "{{justfile_directory()}}/tmp/proof/env_view_toggle.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    sleep 3.0
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/env_view_toggle.json" --env-view-toggle
    ./target/debug/aa-t3code \
        --script "{{justfile_directory()}}/scripts/proof/env_map_help.json" \
        --tree "{{justfile_directory()}}/tmp/proof/env_map_help.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    sleep 3.0
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/env_map_help.json" --env-map-help
    ./target/debug/aa-t3code \
        --script "{{justfile_directory()}}/scripts/proof/local_env_confirm.json" \
        --tree "{{justfile_directory()}}/tmp/proof/local_env_confirm.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    sleep 3.0
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/local_env_confirm.json" --local-env-confirm
    ./target/debug/aa-t3code \
        --script "{{justfile_directory()}}/scripts/proof/local_env_toggle.json" \
        --tree "{{justfile_directory()}}/tmp/proof/local_env_toggle.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    sleep 3.0
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/local_env_toggle.json" --local-env-toggle
    ./target/debug/aa-t3code \
        --script "{{justfile_directory()}}/scripts/proof/local_env_cancel.json" \
        --tree "{{justfile_directory()}}/tmp/proof/local_env_cancel.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    sleep 3.0
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/local_env_cancel.json" --local-env-cancel
    ./target/debug/aa-t3code \
        --script "{{justfile_directory()}}/scripts/proof/sharing_access.json" \
        --tree "{{justfile_directory()}}/tmp/proof/sharing_access.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    sleep 3.0
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/sharing_access.json" --sharing-access
    ./target/debug/aa-t3code \
        --script "{{justfile_directory()}}/scripts/proof/selection.json" \
        --tree "{{justfile_directory()}}/tmp/proof/selection.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    sleep 3.0
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/selection.json" --selection
    ./target/debug/aa-t3code \
        --script "{{justfile_directory()}}/scripts/proof/selection_drag.json" \
        --tree "{{justfile_directory()}}/tmp/proof/selection_drag.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    sleep 3.0
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/selection_drag.json" --selection-drag
    ./target/debug/aa-t3code \
        --script "{{justfile_directory()}}/scripts/proof/appearance.json" \
        --tree "{{justfile_directory()}}/tmp/proof/appearance.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    sleep 3.0
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/appearance.json" --appearance
    ./target/debug/aa-t3code \
        --script "{{justfile_directory()}}/scripts/proof/appearance_theme.json" \
        --tree "{{justfile_directory()}}/tmp/proof/appearance_theme.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    sleep 3.0
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/appearance_theme.json" --appearance-theme
    ./target/debug/aa-t3code \
        --script "{{justfile_directory()}}/scripts/proof/general_display.json" \
        --tree "{{justfile_directory()}}/tmp/proof/general_display.json" \
        --at 30.0 \
        --server="http://127.0.0.1:{{server_port}}" \
        --token="$(cat {{token_file}})"
    sleep 3.0
    python3 "{{justfile_directory()}}/scripts/check_tree.py" "{{justfile_directory()}}/tmp/proof/general_display.json" --general-display
    @echo "proof: general_display.json + appearance.json + appearance_theme.json + head.png + tree.json + interact.json + collapsed.json + filtered.json + resized.json + settings.json + settings_nav.json + settings_close.json + min_width.json + sidebar_search.json + new_thread.json + projects_menu.json + settings_labs.json + right_panel.json + environments.json + environments_menu.json + env_view_toggle.json + env_map_help.json + local_env_confirm.json + local_env_toggle.json + local_env_cancel.json + general_display.json + appearance.json + appearance_theme.json + sharing_access.json + selection.json + selection_drag.json"
    if [ -n "{{base}}" ]; then \
        git show "{{base}}:apps/t3code/src/main.rs" > /dev/null; \
        echo "base={{base}} (compare manually with head.png)"; \
    fi
