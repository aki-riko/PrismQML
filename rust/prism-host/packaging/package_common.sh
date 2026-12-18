# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

# package_common.sh - shared staging helpers for the desktop packaging
# templates. Downstream apps copy this directory and edit only the values
# marked below.
# package_common.sh —— 桌面打包模板共用的暂存辅助函数。下游拷贝本目录后只需
# 修改下方标注的值。
set -euo pipefail

# ---- Edit these / 需要修改的值 --------------------------------------------
APP_NAME="${APP_NAME:-PrismApp}"            # 应用名（安装包与可执行文件名）
APP_VERSION="${APP_VERSION:-0.1.0}"         # 版本号（写进安装包元数据）
APP_EXECUTABLE="${APP_EXECUTABLE:-my-app}"  # cargo 目标名（release 可执行文件名）
# ---------------------------------------------------------------------------

# This file lives at <repo>/rust/prism-host/packaging/, so the repo root is
# three levels up from here.
# 本文件位于 <仓库根>/rust/prism-host/packaging/，故仓库根在此上三级。
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
ARTIFACT_ROOT="${PRISM_ARTIFACT_ROOT:-$REPO_ROOT/.artifacts}"
STAGE_DIR="$ARTIFACT_ROOT/rust/package/$APP_NAME"

# Layout shipped under "$STAGE_DIR/app" (all paths relative to the exe):
#   qml/PrismQML/   - the QML module; the app derives its import path from
#                     <exe dir>/qml (macOS: Contents/Resources/qml), which is
#                     what resolveImportPath appends "/PrismQML" to.
#   pages/          - gallery page QML
#   gallery.rcc     - compiled gallery image resource
#   crash/          - OPTIONAL sentry-native runtime, copied only when
#                     PRISM_CRASH_RUNTIME_DIR points at an existing directory
#                     (stage-4 convention; macOS moves it to
#                     Contents/Frameworks/crash when wrapping the bundle)
# 随包布局（均相对 exe）：qml/PrismQML/ —— QML 模块，应用从 <exe 目录>/qml
# 推算 import 路径（macOS 为 Contents/Resources/qml），resolveImportPath 会在
# 其后拼 "/PrismQML"；pages/ —— gallery 页面；gallery.rcc —— 编译后的图片资源；
# crash/ —— 可选的 sentry-native 运行时，仅当 PRISM_CRASH_RUNTIME_DIR 指向
# 存在 的目录时复制（阶段 4 定稿约定；macOS 打 .app 时移入
# Contents/Frameworks/crash）。
stage_payload() {
    local exe_dir="$1"
    rm -rf "$STAGE_DIR"
    mkdir -p "$STAGE_DIR/app/qml" "$STAGE_DIR/app/pages"
    if [ -f "$exe_dir/$APP_EXECUTABLE.exe" ]; then
        cp "$exe_dir/$APP_EXECUTABLE.exe" "$STAGE_DIR/app/"
    else
        cp "$exe_dir/$APP_EXECUTABLE" "$STAGE_DIR/app/$APP_EXECUTABLE"
        chmod +x "$STAGE_DIR/app/$APP_EXECUTABLE"
    fi
    cp -R "$REPO_ROOT/prismqml/PrismQML" "$STAGE_DIR/app/qml/PrismQML"
    cp -R "$REPO_ROOT/examples/pages/." "$STAGE_DIR/app/pages/"
    cp "$REPO_ROOT/examples/resources/gallery.rcc" "$STAGE_DIR/app/"
    # Optional crash-runtime step (stage-4 convention).
    # 可选的崩溃运行时步骤（阶段 4 定稿约定）。
    if [ -n "${PRISM_CRASH_RUNTIME_DIR:-}" ] && [ -d "${PRISM_CRASH_RUNTIME_DIR:-}" ]; then
        cp -R "${PRISM_CRASH_RUNTIME_DIR%/}" "$STAGE_DIR/app/crash"
        echo "crash runtime copied from $PRISM_CRASH_RUNTIME_DIR"
    else
        echo "PRISM_CRASH_RUNTIME_DIR unset or missing; skipping crash/ (optional)"
    fi
}