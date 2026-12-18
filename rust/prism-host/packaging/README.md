# Rust 宿主桌面打包模板 / Desktop packaging templates

> 下游拷贝本目录后，只改 `package_common.sh` 顶部标注的三个值（应用名、版本号、
> cargo 目标名）即可生成三平台的可分发产物。签名不在模板范围内——Windows 的
> Inno Setup `[Code]` 段、macOS 的 codesign/notarize 都需要下游按自己的证书补，
> 模板产物一律未签名（见文末「签名」）。

## 前置条件

| 依赖 | 平台 | 用途 |
|---|---|---|
| Rust + MSVC 2022 | Windows | `cargo build --release` |
| Qt SDK ≥ 6.9（含 qtshadertools） | 全部 | prism 静态库编译期依赖；`windeployqt`/`macdeployqt` 运行时收集 |
| Inno Setup 6 | Windows | 生成安装包（`ISCC.exe`） |
| `create-dmg`（或手动 hdiutil） | macOS | 打 dmg |
| 无额外工具 | Linux | tar.gz 零依赖 |

工具安装示例（CI 同款）：

```powershell
choco install innosetup --no-progress   # Windows
```

```bash
brew create --write-only https://raw.githubusercontent.com/create-dmg/create-dmg/main/create-dmg.rb && brew install create-dmg   # macOS
```

## 用法

三个脚本都先读 `package_common.sh`（共享暂存逻辑），再调用平台专属的收集器：

```bash
# Windows（在 vcvars64 环境里跑，Qt 的 bin 在 PATH 上）
powershell -ExecutionPolicy Bypass -File packaging/windows/build_win.ps1

# macOS / Linux
bash packaging/macos/build_mac.sh
bash packaging/linux/build_linux.sh
```

环境变量：

| 变量 | 说明 |
|---|---|
| `APP_NAME` / `APP_VERSION` / `APP_EXECUTABLE` | 覆盖 `package_common.sh` 里的默认值 |
| `QT_HOST_PATH` | Qt SDK 根；`windeployqt`/`macdeployqt` 从这里找 |
| `PRISM_ARTIFACT_ROOT` | 产物根，默认仓库 `.artifacts/`；产物固定落 `<root>/rust/package/<APP_NAME>/` |
| `PRISM_CRASH_RUNTIME_DIR` | 可选（开发与测试覆盖用）：sentry-native 崩溃运行时的源目录。指向存在的目录时把其内容拷入包内：Windows/Linux 为 `<exe 目录>/crash/`，macOS 为 `Contents/Frameworks/crash/`（阶段 4 定稿约定）；未设置或目录不存在时跳过并打印提示 |

## 各平台产物与取舍说明

### Windows — Inno Setup（不用 WiX 的理由）

- Inno Setup 的 `.iss` 是单文件脚本，下游拷走后改应用名/图标/版本三处即可；
  WiX v3/v4 需要 XML 工程加编译链，学习成本高一个量级。
- 本仓库 Python 发布链路（cibuildwheel wheel+sdist）没有用过任何安装包工具，
  两侧无既有约定可继承，故选 Windows GUI 安装包的事实标准。
- 产物：`<artifact>/rust/package/<app>/<app>-setup.exe`。

### macOS — macdeployqt + dmg

- `macdeployqt` 收集 Qt framework 并修正 rpath；`.app` 外壳的 Info.plist 由
  `build_mac.sh` 内联生成（不再需要单独的 `Info.plist.in`，也不注入环境变量）。
- dmg 用 `create-dmg`（有 brew 包），失败时脚本回退提示手动 `hdiutil`。
- 产物：`<artifact>/rust/package/<app>/<app>-<version>.dmg`。

### Linux — tar.gz（不用 AppImage 的理由）

- AppImage 需要下载 appimagetool 且运行依赖 FUSE（多数最小化容器/服务器没有），
  tar.gz 零额外二进制、任何分发器都能解包重排。
- 产物：`<artifact>/rust/package/<app>/<app>-<version>-linux-x86_64.tar.gz`。

## PrismQML QML 模块为什么必须手工拷（以及为什么不需要环境变量）

`App::new(import_path = None)` 解析顺序是
`PRISMQML_QML_DIR` 环境变量 → 显式传入的 fallback → 编译期注入的源码树路径
（`cpp/src/Registry.cpp` 的 `resolveImportPath`）。分发包里没有源码树，所以：

1. 打包脚本把 `prismqml/PrismQML/`（含 qmldir、i18n/*.json）整目录拷进包内
   `qml/PrismQML/`（macOS 为 `Contents/Resources/qml/PrismQML/`）；
2. `windeployqt`/`macdeployqt` **不会**带它——它们只认 Qt 模块；
3. 应用侧不依赖环境变量：示例（`examples/gallery.rs` 的 `resolved_import_path`）
   从 `current_exe()` 推导 `<exe 目录>/qml`（macOS 为 `Contents/Resources/qml`）
   并显式传给 `App::new(Some(path), …)`；`resolveImportPath` 会在其后拼
   `/PrismQML`。`PRISMQML_QML_DIR` 仍生效，仅作调试覆盖用。
4. 包是自包含的：CI 冒烟会把包拷到 `RUNNER_TEMP` 并把 checkout 的
   `prismqml/PrismQML` 改名后运行，证明不靠源码树也能加载。

## 冒烟验证

每个平台的脚本结尾都可以接现成的 gallery 抓图冒烟（与
`rust-host-selfcheck.yml` 相同判据）：

```bash
PRISM_GRAB=/tmp/grab.png "$STAGE/app/$APP_EXECUTABLE"; test -s /tmp/grab.png
```

CI workflow `.github/workflows/rust-host-package.yml` 在三个平台上自动做这件事
（含上面的自包含隔离验证）并上传 artifact（不发布）。

## 签名

模板不签名。下游需要：

- Windows：Inno Setup `[Code]` 段调 `signtool`（或装好后置 `SignedUninstaller`）；
- macOS：`codesign --deep --options runtime` + `xcrun notarytool submit`；
- Linux：tar.gz 无签名惯例，可选 `minisign`/`cosign` 附校样。