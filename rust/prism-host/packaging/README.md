# PrismQML Rust 宿主桌面打包模板 / Rust host desktop packaging templates

下游拷贝本目录后**只需改应用名、图标、版本号**即可产出三平台安装包。
Copy this directory into your app and change only the app name, icon and
version to produce installers on all three desktop platforms.

## Windows

`windows/build_win.ps1` 收集可执行文件、Qt 运行时（windeployqt）与 PrismQML
QML 模块（含 qmldir，运行期经 `PRISMQML_QML_DIR` 解析）到暂存目录；
`windows/installer.iss` 是 Inno Setup 模板（选 Inno Setup 而非 WiX：单文件
setup.exe、脚本可读性远好于 XML，且无需 .NET SDK 工具链）。

```powershell
pwsh -File windows\build_win.ps1 -ExePath .artifacts\rust\target\release\examples\gallery.exe `
    -QtBinDir "$env:QT_ROOT_DIR\bin" -QmlSrcDir ..\..\..\prismqml\PrismQML `
    -AppDir ..\..\..\.artifacts\rust\package\win\app
iscc installer.iss   # 输出 setup.exe 到同目录
```

## macOS

`macos/build_mac.sh`：手工组 .app（Contents/MacOS + Info.plist，
`LSEnvironment` 写入 `PRISMQML_QML_DIR`）→ macdeployqt → hdiutil 打 dmg
（无需 create-dmg 等第三方工具）。

```bash
EXE_PATH=... QT_ROOT_DIR=... PRISMQML_QML_SRC=... OUT_DIR=... bash macos/build_mac.sh
```

## Linux

`linux/build_linux.sh` 选 **tar.gz** 而非 AppImage：不需下载 appimagetool、
运行不依赖 FUSE，且与下游任何分发格式兼容。脚本用 ldd 收集 Qt6 库并生成
`run.sh`（设 `QT_PLUGIN_PATH` / `LD_LIBRARY_PATH` / `PRISMQML_QML_DIR`）。

```bash
EXE_PATH=... PRISMQML_QML_SRC=... OUT_DIR=... bash linux/build_linux.sh
```

## CI 参考实现

`.github/workflows/rust-host-package.yml` 以本仓库 gallery 为样例应用在三平台
跑通上述脚本并上传 artifact（不发布）。

## 签名

三个平台的产物都**不签名**。下游发布前自行签名：Windows 对 setup.exe、
macOS 对 .app/.dmg 做 codesign + notarize、Linux 按需。
None of the artifacts are signed; downstream signs before release.