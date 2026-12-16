# Rust 宿主桌面平台（Linux/macOS）验证记录

> 平台矩阵中 Linux/macOS 的 Rust 宿主门禁记录。Windows 的记录仍看
> `rust-host-selfcheck.yml` 与 `build-all.yml` 的 `rust_host` job；
> 总体计划见 `docs/rust-host-plan.md`。

## 工作流

- `.github/workflows/rust-host-desktop.yml`：矩阵 `ubuntu-latest` / `macos-26`，
  覆盖编译（release 零警告）、默认 `cargo test`、四个 selfcheck 探针测试
  （models/router/config/updater_runtime）、自检示例编译，以及真实窗口自检。
- 触发：`workflow_dispatch` + push paths（`rust/**`、`cpp/**`、
  `prismqml/PrismQML/**`、本文件）。
- 工具链与 `build-all.yml` 桌面 job 一致：jurplel/install-qt-action 6.10.3 +
  qtshadertools，`QT_HOST_PATH`/`QMAKE` 指向套件根，产物走 `.artifacts/rust/`。

## build.rs 非 Windows 分支

- Linux/macOS 的 `QT_HOST_PATH` 直接用 CI 套件根目录（不存在 MSVC SDK 根目录）。
- rcc 查找（cpp/CMakeLists.txt:127）先查 `${QT_HOST_PATH}/bin|libexec`，Linux 6 把
  moc/uic/rcc 放在 `libexec`；workflow 把 `$QT_ROOT_DIR/libexec` 追加进 `$GITHUB_PATH`，
  不改 build.rs 的桌面 else 分支（Windows 也会走）。
- `/utf-8` 继续走 `flag_if_supported`。
- Windows 路径（`QT_HOST_PATH` MSVC SDK、`PRISM_SYSTEM_LIBS` 链接、
  `/utf-8`）一字未动。

## 自检的平台跳过项（非 Windows，显式输出，不静默）

| 检查 | 非 Windows 输出 | 原因 |
|------|-----------------|------|
| 图形后端 | `CHECK graphics backend (informational) INFO api=… <名> (platform default)` | `QQuickWindow::setGraphicsApi(Direct3D11)` 仅 Windows（cpp/src/App.cpp），其他平台用 Qt 默认后端，只作信息输出 |
| 异步页面加载标志 | detail 追加 `platform=…` | 期望值公式本就按平台分支（Windows+6.11.1 才异步），日志写明平台便于归因 |
| window on top at center / screen grab non-blank | `SKIP hit test requires Win32`（仅当未设 `PRISM_HOST_SELFCHECK_SKIP_PIXELS` 时才会走到） | WindowFromPoint 命中测试与前台语义仅 Win32；Linux 自检同时设 `PRISM_HOST_SELFCHECK_SKIP_PIXELS=1`，此两项实际由 env 跳过 |
| window outside notification on right edge / reservation reattach / release | `SKIP Win32 only` | GetWindowRect 原生矩形几何，仅 Win32 |
| MICA_HWND / MICA_ATTR ×4 | `SKIPPED platform=non_windows` | DWM 属性仅 Win32 |

与 Windows 门禁相同的跳过项（非平台原因）：`PRISM_HOST_SELFCHECK_SKIP=tray,models`
（runner 可能缺失托盘/模型服务）、`PRISM_HOST_SELFCHECK_SKIP_PIXELS=1`（无可靠前台桌面）。

## macOS 说明

- Qt 6.10.3 的 qyieldcpu.h 在 macOS 26.x SDK 触发 QTBUG-145239（cc-rs/cmake 为
  cxx-qt 编 Qt 头按 -Werror 失败）；workflow 应用 build-all.yml iOS job 同款
  上游补丁（守卫只判断第一个分支）。
- macOS runner 没有任何显示；Qt Quick 默认后端会回退到 offscreen 平台插件，
  它同样是真实窗口表面，自检其余检查照常运行。
- `updater_runtime` 的安装包用例在 macOS 走 `Updater.cpp` 的
  `Q_OS_MACOS` 分支（`/usr/bin/open`），与 Windows 的直启路径不同。

## updater 探针的平台差异

- `cpp/src/Updater.cpp` 的 `installerSuffixes()`（约 228-236 行）按平台挑安装包
  后缀：Windows `.exe`、macOS `.dmg`/`.pkg`、Linux `.appimage`/`.run`/`.deb`；
  `pickDownloadUrl`（约 256 行）取第一个后缀命中的 asset。mock 只给 `.exe` 时
  Linux/macOS 返回空下载 URL，已补 `.dmg`/`.deb`。C++ 选择逻辑未动。
- 探针 download 模式所有终态信号都退出事件循环（含非预期 `upToDate`）。
- macOS 的 `runInstallerAndQuit` 走 `/usr/bin/open`（`Updater.cpp:598-607`），
  不转发参数也不直接执行安装包，`installerMarker`/`Cleanup` 在 macOS 为
  `SKIP reason=macos_open_handler_forwards_no_args`；Linux/Windows 断言不变。

## macOS 字体告警取证（本轮只取证，不改产品）

- 告警原文（`qt.qpa.fonts`，macOS 冷启动约 200ms）来自产品字体 fallback 链
  `cpp/src/ThemeManager.cpp:25-31` 的 `kFontFamily`（Python 侧 theme.py、QML 侧
  Enums.qml:121 镜像同一条链）。本轮**不改产品代码、不进白名单**：改字体列表
  属产品行为改动，需维护者同意。
- 取证输出（只打印，不参与判定）：
  - `FONT_FAMILY_QML_PATH` / `FONT_FAMILY_QML_RESOLVED`：QML 实际路径
    （`QFont::setFamily` 整串当族名）解析到的字体；
  - `FONT_FAMILY_SPLIT_PATH` / `FONT_FAMILY_SPLIT_RESOLVED`：仅对照的拆分路径；
  - `WARNING_LOG len=N …` 带整条记录字节长度，runner 侧截断可见。
- 源码证据链（qtbase/qtdeclarative v6.10.3 GitHub 原文；**各平台视觉未实机验证**）：
  - `qquickvaluetypes.cpp:1080-1083` `QQuickFontValueType::setFamily`
    → `qfont.cpp:848-851` `QFont::setFamily` → `setFamilies(QStringList(family))`：
    整串按**一个**字体族名处理，不按逗号拆分；
  - `qfont.cpp:745` 只有 `QFont(const QString&, …)` 构造函数走
    `splitIntoFamilies` 拆分；
  - `qfontdatabase.cpp:2700-2707`：首次 match 且 `score > 0`（无精确命中）时
    调用平台 `populateFamilyAliases(family_name)`；
  - `qcoretextfontdatabase.mm:232-278`：仅 `Q_OS_MACOS` 有实现，枚举全部字体
    并反查本地化名称，每进程一次（`m_hasPopulatedAliases`），随后发出该
    warning；Linux 无此实现，故不报。
- qrcode provider 的"非纯色"阈值单独降为 `colors >= 2`：QR 码只有黑白两色，
  整数设备像素比（macOS）下缩放不产生灰色边缘像素；svg/acrylic 仍为 4。
  这是测试判据修正，不涉及产品行为。

### macOS 字体告警豁免（维护者决定）

- **豁免了什么**：仅 `Q_OS_MACOS` + category `qt.qpa.fonts` + 消息以
  `Populating font family aliases took` 开头且含 `Replace uses of missing font
  family` 的那一条。实现在 `rust/prism-host/src/selfcheck_state.cpp` 的
  `isExemptFontAliasWarning`；同 category 的其他消息、以及 Windows/Linux 上
  的同一消息照常判失败。
- **为什么豁免**：QML 的 `font.family` 把整条字体链当成一个族名
  （`qquickvaluetypes.cpp:1080-1083` → `qfont.cpp:848-851` `setFamilies`），
  该族名必然不存在；macOS 的 `qcoretextfontdatabase.mm:232-278` 为此枚举全部
  字体并告警（Linux 无此实现）。证据链见上一节。
- **代价**：macOS 上实际生效的是 `.AppleSystemUIFont`，不是链里的
  `PingFang SC`；产品代码（`cpp/src/ThemeManager.cpp` 的 `kFontFamily`）保持
  原样，所有平台的字体选择不变。豁免是维护者的决定。
- **可见性**：被豁免的告警不计入计数，但打印
  `CHECK font alias warning EXEMPT reason=macos_qml_font_family_whole_string`
  与原文 `EXEMPT_WARNING …`；`no Qt/QML warnings` 与
  `closing phase warnings` 两处检查共用同一计数，因而都覆盖。

## CI run

| 提交 | 工作流 | run | 结论 |
|------|--------|-----|------|
| 98f5d8af | Rust host desktop (Linux/macOS) | 49751528599 | success |
| 98f5d8af | Rust host real-window selfcheck (Windows) | 49751528639 | success |
| 98f5d8af | Build All Platforms (C++ host) | 49751528605 | success |

三个工作流在 98f5d8af 上全绿：Linux/macOS 桌面门禁、Windows 真实窗口自检、
Build All 均通过。