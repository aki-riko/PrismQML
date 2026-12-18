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

# Write a minimal Info.plist *before* macdeployqt: it reads the bundle to work
# out what to deploy, and without this file it deploys nothing.
# 在 macdeployqt **之前**写一份最小 Info.plist：它靠读取 bundle 决定部署什么，
# 没有这个文件就什么都不部署。
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleExecutable</key><string>$APP_NAME</string>
  <key>CFBundleIdentifier</key><string>com.example.$APP_NAME</string>
  <key>CFBundleName</key><string>$APP_NAME</string>
  <key>CFBundleShortVersionString</key><string>$APP_VERSION</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST

# Ship the PrismQML QML module inside the bundle; resolve it with the
# PRISMQML_QML_DIR environment variable added below.
# 把 PrismQML QML 模块放进包内；由下面追加的 PRISMQML_QML_DIR 环境变量解析。
mkdir -p "$APP/Contents/Resources/qml"
cp -R "$PRISMQML_QML_SRC" "$APP/Contents/Resources/qml/PrismQML"

"$QT_ROOT_DIR/bin/macdeployqt" "$APP" -qmldir="$(dirname "$PRISMQML_QML_SRC")"

# Add the QML dir to the Info.plist that macdeployqt just wrote. Rewriting the
# file from scratch would drop the keys macdeployqt inserted (bundle
# identifier, high-DPI flag), so patch the existing plist instead. The value
# is baked as an absolute bundle path because plist values are not expanded
# at run time.
# 给 macdeployqt 刚写出的 Info.plist **追加** QML 目录。整文件重写会丢掉
# macdeployqt 插入的键（bundle identifier、高 DPI 标志），因此改为就地修补。
# 值烘成包内绝对路径，因为 plist 的值在运行期不会被展开。
/usr/libexec/PlistBuddy -c "Add :LSEnvironment dict" \
    -c "Add :LSEnvironment:PRISMQML_QML_DIR string $APP/Contents/Resources/qml" \
    "$APP/Contents/Info.plist" 2>/dev/null \
  || {
    # PlistBuddy refuses to add an existing key; overwrite that one entry.
    # PlistBuddy 拒绝添加已存在的键；改为覆写该条目。
    /usr/libexec/PlistBuddy -c "Set :LSEnvironment:PRISMQML_QML_DIR $APP/Contents/Resources/qml" \
        "$APP/Contents/Info.plist"
  }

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