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

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
ARTIFACT_ROOT="${PRISM_ARTIFACT_ROOT:-$REPO_ROOT/.artifacts}"
STAGE_DIR="$ARTIFACT_ROOT/rust/package/$APP_NAME"

# Stage the platform-independent payload into "$STAGE_DIR/app".
# $1 = directory holding the built release executable. Ships:
# - the release executable,
# - the PrismQML QML module (windeployqt/macdeployqt do not know about it;
#   ship it whole - qmldir and i18n/*.json live inside),
# - gallery page QML and the compiled gallery resource.
# 把平台无关的内容暂存进 "$STAGE_DIR/app"。$1 = release 可执行文件所在目录。
# 装入：release 可执行文件、PrismQML QML 模块（windeployqt/macdeployqt 不认识
# 它，必须整目录随包——qmldir 与 i18n/*.json 都在里面）、gallery 页面 QML 与
# 编译后的 gallery 资源。运行时 PRISMQML_QML_DIR 指向模块的父目录。
stage_payload() {
    local exe_dir="$1"
    rm -rf "$STAGE_DIR"
    mkdir -p "$STAGE_DIR/app/pages"
    if [ -f "$exe_dir/$APP_EXECUTABLE.exe" ]; then
        cp "$exe_dir/$APP_EXECUTABLE.exe" "$STAGE_DIR/app/"
    else
        cp "$exe_dir/$APP_EXECUTABLE" "$STAGE_DIR/app/$APP_EXECUTABLE"
        chmod +x "$STAGE_DIR/app/$APP_EXECUTABLE"
    fi
    cp -R "$REPO_ROOT/prismqml/PrismQML" "$STAGE_DIR/app/PrismQML"
    cp -R "$REPO_ROOT/examples/pages/." "$STAGE_DIR/app/pages/"
    cp "$REPO_ROOT/examples/resources/gallery.rcc" "$STAGE_DIR/app/"
}