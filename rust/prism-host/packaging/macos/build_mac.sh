#!/usr/bin/env bash
# coding: utf-8
# Build a .app bundle + dmg from a built Rust host example on macOS.
# 在 macOS 上从已构建的 Rust 宿主示例生成 .app 与 dmg。
set -euo pipefail

APP_NAME="${APP_NAME:-MyApp}"
APP_VERSION="${APP_VERSION:-1.0.0}"
EXE_PATH="${EXE_PATH:?EXE_PATH required}"
QT_ROOT_DIR="${QT_ROOT_DIR:?QT_ROOT_DIR required}"
PRISMQML_QML_SRC="${PRISMQML_QML_SRC:?PRISMQML_QML_SRC required}"
OUT_DIR="${OUT_DIR:?OUT_DIR required}"

APP="$OUT_DIR/$APP_NAME.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

cp "$EXE_PATH" "$APP/Contents/MacOS/$APP_NAME"
# Ship the PrismQML QML module inside the bundle; resolve it with the
# PRISMQML_QML_DIR environment variable set in Info.plist below.
# 把 PrismQML QML 模块放进包内；由下面 Info.plist 设置的
# PRISMQML_QML_DIR 环境变量解析。
mkdir -p "$APP/Contents/Resources/qml"
cp -R "$PRISMQML_QML_SRC" "$APP/Contents/Resources/qml/PrismQML"

"$QT_ROOT_DIR/bin/macdeployqt" "$APP" -qmldir="$(dirname "$PRISMQML_QML_SRC")"

# plist keys are expanded by the shell here (quoted heredoc would keep
# the literal); the QML dir is baked as an absolute bundle path because
# plist values are not shell-expanded at runtime.
# plist 的键在 shell 层展开（不能用引号 heredoc 保留字面量）；QML 目录
# 烘成包内绝对路径，plist 值在运行期不会被 shell 展开。
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleExecutable</key><string>$APP_NAME</string>
  <key>CFBundleIdentifier</key><string>com.example.$APP_NAME</string>
  <key>CFBundleName</key><string>$APP_NAME</string>
  <key>CFBundleShortVersionString</key><string>$APP_VERSION</string>
  <key>LSEnvironment</key><dict>
    <key>PRISMQML_QML_DIR</key><string>$APP/Contents/Resources/qml</string>
  </dict>
</dict></plist>
PLIST

# hdiutil produces the dmg without third-party tools; unsigned.
# 用 hdiutil 打 dmg，无需第三方工具；不签名。
STAGE="$OUT_DIR/dmg-stage"
rm -rf "$STAGE"; mkdir -p "$STAGE"
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
hdiutil create -volname "$APP_NAME" -srcfolder "$STAGE" -ov -format UDZO \
    "$OUT_DIR/$APP_NAME-$APP_VERSION.dmg"
rm -rf "$STAGE"
echo "MAC_PACKAGE_OK dmg=$OUT_DIR/$APP_NAME-$APP_VERSION.dmg"