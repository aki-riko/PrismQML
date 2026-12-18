# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

#!/usr/bin/env bash
# build_linux.sh - Linux packaging template for a prismqml Rust host app.
# Produces a plain tar.gz (see README.md for why not AppImage). Collects Qt
# runtime with linuxdeployqt when available (it ships as an AppImage itself);
# falls back to copying nothing extra and documenting LD_LIBRARY_PATH/
# QT_PLUGIN_PATH requirements.
# build_linux.sh —— prismqml Rust 宿主应用的 Linux 打包模板。产出普通
# tar.gz（为什么不用 AppImage 见 README.md）。有 linuxdeployqt 时用它收集
# Qt 运行时；否则退化为不额外拷贝、在 README 里说明 LD_LIBRARY_PATH /
# QT_PLUGIN_PATH 的要求。

set -euo pipefail
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=../package_common.sh
source "$SCRIPT_DIR/../package_common.sh"

# Cargo resolves .cargo/config.toml relative to the CWD (the CI runners
# invoke this script from the repo root); example binaries additionally land
# under $EXE_DIR/examples/. APP_EXE_DIR overrides for other layouts.
# Cargo 按 CWD 相对解析 .cargo/config.toml（CI runner 从仓库根调用本脚本）；
# example 产物另在 $EXE_DIR/examples/ 下。其他布局由 APP_EXE_DIR 覆盖。
# Ask Cargo itself where the release binaries live (its target-dir setting
# resolves relative to the CWD, and downstream may override CARGO_TARGET_DIR).
# 直接问 Cargo 可执行文件在哪：其 target-dir 配置相对 CWD 解析，下游还可能覆盖
# CARGO_TARGET_DIR，脚本侧不猜布局。
TARGET_DIR="$(cargo metadata --manifest-path "$REPO_ROOT/rust/prism-host/Cargo.toml" --no-deps --format-version 1 | tr ',' '\n' | sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p')"
EXE_DIR="${APP_EXE_DIR:-$TARGET_DIR/release}"
[ -f "$EXE_DIR/$APP_EXECUTABLE" ] || [ -f "$EXE_DIR/examples/$APP_EXECUTABLE" ] || { echo "release executable not found: $EXE_DIR/$APP_EXECUTABLE (or examples/)" >&2; exit 1; }

stage_payload "$EXE_DIR"

# Best-effort Qt collection. linuxdeployqt is optional; downstream may prefer
# distro packages instead - the tarball then documents its own prerequisites.
# 尽力收集 Qt。linuxdeployqt 可选；下游也可以改用发行版包——那样 tar 包里
# 只需自带前提说明。
if [ -n "${QT_HOST_PATH:-}" ] && [ -x "$QT_HOST_PATH/bin/linuxdeployqt" ]; then
    "$QT_HOST_PATH/bin/linuxdeployqt" "$STAGE_DIR/app/$APP_EXECUTABLE" -qmldir "$REPO_ROOT/prismqml/PrismQML" || true
fi

cat > "$STAGE_DIR/app/README-RUNTIME.txt" <<NOTE
Runtime environment for $APP_NAME $APP_VERSION:
- No environment variables are required: the app derives its QML import path
  from <exe dir>/qml (shipped under app/qml/PrismQML). PRISMQML_QML_DIR still
  overrides it when set.
- Qt plugins: QT_PLUGIN_PATH=<qt>/plugins if the system Qt lacks them.
运行环境：
- 无需环境变量：应用自行从 <exe 目录>/qml 推算 QML import 路径（随包于
  app/qml/PrismQML）。设置 PRISMQML_QML_DIR 时仍可覆盖。
- 系统 Qt 缺插件时设 QT_PLUGIN_PATH=<qt>/plugins
NOTE

TARBALL="$STAGE_DIR/$APP_NAME-$APP_VERSION-linux-$(uname -m).tar.gz"
tar -czf "$TARBALL" -C "$STAGE_DIR" app
echo "PACKAGE_OK $APP_NAME $APP_VERSION -> $TARBALL"