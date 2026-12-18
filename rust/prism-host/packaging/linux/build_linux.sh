#!/usr/bin/env bash
# coding: utf-8
# Stage a tar.gz distribution from a built Rust host example on Linux.
# 在 Linux 上从已构建的 Rust 宿主示例打 tar.gz 分发包。
# tar.gz over AppImage: no extra binary download, works without FUSE, and
# stays compatible with whatever package format the downstream uses.
# 选 tar.gz 而非 AppImage：不需下载额外二进制、不依赖 FUSE，且与下游
# 任何打包格式兼容。
set -euo pipefail

APP_NAME="${APP_NAME:-myapp}"
APP_VERSION="${APP_VERSION:-1.0.0}"
EXE_PATH="${EXE_PATH:?EXE_PATH required}"
PRISMQML_QML_SRC="${PRISMQML_QML_SRC:?PRISMQML_QML_SRC required}"
OUT_DIR="${OUT_DIR:?OUT_DIR required}"

PREFIX="$APP_NAME-$APP_VERSION"
STAGE="$OUT_DIR/$PREFIX"
rm -rf "$STAGE"
mkdir -p "$STAGE/qml" "$STAGE/lib"

# No extra tooling: copy the Qt6 libs the binary links against via ldd.
# What the distro lacks, downstream adds.
# 零额外工具：用 ldd 收集二进制链接到的 Qt6 库；发行版缺什么由下游补。
cp "$EXE_PATH" "$STAGE/"
cp -R "$PRISMQML_QML_SRC" "$STAGE/qml/PrismQML"

BIN="$(basename "$EXE_PATH")"
while read -r path; do
    case "$path" in
        *libQt6*.so*|*libicu*) cp -L "$path" "$STAGE/lib/" ;;
    esac
done < <(ldd "$STAGE/$BIN" | awk '{for (i = 1; i <= NF; i++) if ($i ~ /^\//) print $i}')

cat > "$STAGE/run.sh" <<RUNSH
#!/usr/bin/env bash
DIR="\$(cd "\$(dirname "\$0")" && pwd)"
export QT_PLUGIN_PATH="\$DIR/plugins:\${QT_PLUGIN_PATH:-}"
export LD_LIBRARY_PATH="\$DIR/lib:\${LD_LIBRARY_PATH:-}"
export PRISMQML_QML_DIR="\$DIR/qml"
exec "\$DIR/$BIN" "\$@"
RUNSH
chmod +x "$STAGE/run.sh"

tar -czf "$OUT_DIR/$PREFIX.tar.gz" -C "$OUT_DIR" "$PREFIX"
rm -rf "$STAGE"
echo "LINUX_PACKAGE_OK tarball=$OUT_DIR/$PREFIX.tar.gz"