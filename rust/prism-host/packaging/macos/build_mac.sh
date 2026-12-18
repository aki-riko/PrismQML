# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

#!/usr/bin/env bash
# build_mac.sh - macOS packaging template for a prismqml Rust host app.
# Builds a minimal .app bundle around the release executable, runs macdeployqt
# to collect Qt frameworks and fix rpaths, then packs a dmg with create-dmg.
# Requires: QT_HOST_PATH pointing at a Qt SDK with macdeployqt; optionally
# create-dmg on PATH (falls back to a plain hdiutil hint on failure).
# build_mac.sh —— prismqml Rust 宿主应用的 macOS 打包模板。围绕 release
# 可执行文件搭一个最小 .app，跑 macdeployqt 收集 Qt framework 并修正 rpath，
# 再用 create-dmg 打 dmg。前置：QT_HOST_PATH 指向含 macdeployqt 的 Qt SDK；
# PATH 上可选 create-dmg（失败时回退提示手动 hdiutil）。

set -euo pipefail
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=../package_common.sh
source "$SCRIPT_DIR/../package_common.sh"

[ -n "${QT_HOST_PATH:-}" ] || { echo "QT_HOST_PATH is required (Qt SDK root)" >&2; exit 1; }
MACDEPLOYQT="$QT_HOST_PATH/bin/macdeployqt"
[ -x "$MACDEPLOYQT" ] || { echo "macdeployqt not found at $MACDEPLOYQT" >&2; exit 1; }

# Locate the release executable. Cargo resolves .cargo/config.toml relative
# to the CWD (the CI runners invoke this script from the repo root); example
# binaries additionally land under $EXE_DIR/examples/. APP_EXE_DIR overrides
# for other layouts.
# 定位 release 可执行文件。Cargo 按 CWD 相对解析 .cargo/config.toml（CI runner
# 从仓库根调用本脚本）；example 产物另在 $EXE_DIR/examples/ 下。其他布局由
# APP_EXE_DIR 覆盖。
# Ask Cargo itself where the release binaries live (its target-dir setting
# resolves relative to the CWD, and downstream may override CARGO_TARGET_DIR).
# 直接问 Cargo 可执行文件在哪：其 target-dir 配置相对 CWD 解析，下游还可能覆盖
# CARGO_TARGET_DIR，脚本侧不猜布局。
TARGET_DIR="$(cargo metadata --manifest-path "$REPO_ROOT/rust/prism-host/Cargo.toml" --no-deps --format-version 1 | tr ',' '\n' | sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p')"
EXE_DIR="${APP_EXE_DIR:-$TARGET_DIR/release}"
[ -f "$EXE_DIR/$APP_EXECUTABLE" ] || [ -f "$EXE_DIR/examples/$APP_EXECUTABLE" ] || { echo "release executable not found: $EXE_DIR/$APP_EXECUTABLE (or examples/)" >&2; exit 1; }

# ---- Stage payload + wrap into a .app bundle -------------------------------
# Bundle layout: the exe goes to Contents/MacOS; qml/, pages/ and gallery.rcc
# go to Contents/Resources, because the app derives its QML import path from
# <exe dir>/../Resources/qml (see resolved_import_path in examples/gallery.rs).
# The optional crash/ follows the stage-4 convention: Contents/Frameworks/crash
# (Windows/Linux keep <exe dir>/crash). No LSEnvironment injection is needed.
# .app 布局：exe 放 Contents/MacOS；qml/、pages/ 与 gallery.rcc 放
# Contents/Resources——应用从 <exe 目录>/../Resources/qml 推算 QML import
# 路径（见 examples/gallery.rs 的 resolved_import_path）。可选 crash/ 按阶段 4
# 约定放 Contents/Frameworks/crash（Windows/Linux 保持 <exe 目录>/crash）。
# 无需 LSEnvironment 注入。
stage_payload "$EXE_DIR"
APP_BUNDLE="$STAGE_DIR/$APP_NAME.app"
mkdir -p "$APP_BUNDLE/Contents/MacOS" "$APP_BUNDLE/Contents/Resources"
mv "$STAGE_DIR/app/$APP_EXECUTABLE" "$APP_BUNDLE/Contents/MacOS/$APP_NAME"
for item in qml pages gallery.rcc; do
    if [ -e "$STAGE_DIR/app/$item" ]; then
        cp -R "$STAGE_DIR/app/$item" "$APP_BUNDLE/Contents/Resources/"
    fi
done
if [ -e "$STAGE_DIR/app/crash" ]; then
    mkdir -p "$APP_BUNDLE/Contents/Frameworks"
    cp -R "$STAGE_DIR/app/crash" "$APP_BUNDLE/Contents/Frameworks/"
fi

cat > "$APP_BUNDLE/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleExecutable</key><string>$APP_NAME</string>
    <key>CFBundleIdentifier</key><string>life.9li.$APP_NAME</string>
    <key>CFBundleName</key><string>$APP_NAME</string>
    <key>CFBundleShortVersionString</key><string>$APP_VERSION</string>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

"$MACDEPLOYQT" "$APP_BUNDLE" -always-overwrite

# ---- Pack the dmg ----------------------------------------------------------
# 打 dmg
DMG="$STAGE_DIR/$APP_NAME-$APP_VERSION.dmg"
if command -v create-dmg >/dev/null 2>&1; then
    create-dmg --volname "$APP_NAME" --window-pos 200 120 --window-size 600 400 \
        --icon-size 100 --app-drop-link 450 185 "$DMG" "$APP_BUNDLE" || {
        echo "create-dmg failed; pack manually:" >&2
        echo "  hdiutil create -volname $APP_NAME -srcfolder $APP_BUNDLE -ov $DMG" >&2
        exit 1
    }
else
    echo "create-dmg not on PATH; using hdiutil (unsigned, no layout)" >&2
    hdiutil create -volname "$APP_NAME" -srcfolder "$APP_BUNDLE" -ov "$DMG"
fi

echo "PACKAGE_OK $APP_NAME $APP_VERSION -> $DMG"