# PrismQML Rust 宿主层方案

> 目标：让 **Rust 成为与 Python（PySide6）、C++（`prism`）平行的第三个一等宿主**，
> 用同一套 PrismQML QML 组件、主题 token、皮肤和 i18n，不修改现有两套宿主，
> 也不修改 QML 组件。
>
> 本文严格区分「已验证」与「计划中」：没有实际编译/运行过的结论会显式标注，
> 不把纸面推断写成既成事实。

## 一、结论与边界

### 1.1 可以做什么

- Rust 应用复用现有 C++ `prism` 静态库：`prism::App` 创建 `QApplication`（QtWidgets）与
  `QQmlApplicationEngine`，`prism::registerTypes` 注入全部 context 对象与
  image provider，并加载现有 `PrismQML` 模块。
- QML 层对宿主语言无感知：**零 `qmlRegisterType`**，只通过同名 context 属性访问后端
  （见 `cpp/README.md` 的宿主说明）。context 对象由 `prism::registerTypes` 提供，
  Rust 只注册应用自有对象。
- Rust 侧通过类型化绑定调用 `prism::App` / `prism::Window`（R1 建立），并用 cxx-qt
  定义应用自己的 QObject，注册为 context property。窗口服务、Mica/DWM、providers
  直接复用 `prism`，不在 Rust 侧重写。

### 1.2 不能做什么

- **不能把 Rust 宿主塞进 PySide6 进程。** 已核实：
  - PySide6 wheel 的 `include/QtCore` 只有 `pyside6_qtcore_python.h` 等 PySide 专用头，
    没有 `qobject.h`；
  - 包内只有 `pyside6.abi3.lib` / `pyside6qml.abi3.lib`，没有 `Qt6Core.lib`，
    也没有 `Qt6Config.cmake`；
  - 本机 PySide6 是 Qt **6.11.2**，独立 Qt SDK 是 **6.11.1**，链接会加载两份 Qt。
- Rust 宿主天然是独立原生进程/库，不走 `pip install prismqml` 的分发形态；
  它不会替换 Python 或 C++ 宿主。

### 1.3 当前状态（main ac396d44）

结论：**Windows 已可用；Linux/macOS 桌面、WASM、Android 模拟器、iOS 模拟器
均在 CI 上跑通，Android arm64-v8a 已在真机手动实跑通过；已以 crate `prismqml`
发布到 crates.io（0.10.0，随 v0.10.0.0 经 Trusted Publishing 发布，release run
50268120301），iOS 真机未验证。** 下表 CI 结论均出自 main 上 ac396d44 的 CI 原文（8 个工作流全部
success；Build All 的 iOS job 因 macOS arm64 runner 容量不足首次被取消，
重跑后 success）。

| 平台 | 验证到什么程度 | 证据（ac396d44） | 平台文档 |
|------|----------------|------------------|----------|
| Windows | 真实窗口自检（每次连续 3 次）、gallery 冒烟、Mica 像素与 Python 宿主一致、R1–R4-C 全部能力 | selfcheck run 50004136601；Build All 50004136594 | 本文 |
| Linux / macOS | 编译、全部 cargo test、真实窗口自检与 gallery 冒烟（Linux 经 xvfb）；拆解期偶发 SIGSEGV 已修复（第六节第 13 条） | run 50004136611 | `rust-host-platform-desktop.md` |
| WASM | 编译、链接、headless Chrome 真实加载，`check=overall result=OK` | run 50004136663；工具链探针 50004136789 | `rust-host-platform-wasm.md` |
| Android | x86_64 模拟器实跑 `total=4 passed=4`（CI 门禁）；arm64-v8a 真机实跑 3/3 `total=4 passed=4`（手动，非门禁） | run 50004136676 | `rust-host-platform-android.md` |
| iOS | 模拟器（x86_64 切片）实跑 `total=5 ok=5` | run 50004136655 | `rust-host-platform-ios.md` |

还不能称为正式可用的部分：

1. **iOS 真机未验证**：没有 iOS 设备，iOS 只在模拟器上实跑；Android 真机
   只验证了一台 arm64-v8a 设备（OnePlus PKG110，Android 17），且为手动验证，
   CI 无真机门禁，后续提交不会自动复验。
2. **能力面仍窄于 Python 宿主（部分补齐）**：应用自有根 QML（`load_root`）、
   值类型上下文属性（`register_context_*`）、自定义根的窗口控制
   （`window_control`）与 QApplication 级接口（`process_events` 与应用名/版本/
   组织/显示名）已于阶段 1 补齐（分支 `claude/rust-parity-1-15793c`，R5 自检
   `examples/root_probe.rs` 进 CI 门禁），自带 `main.qml` 的 PySide6 应用
   （如 Gitora）的迁移阻塞已解除。阶段 2 补齐了宿主外壳窗口的 Python 对齐
   接口（`add_overlay` / `content_item` / `set_language` / Mica 开关 / 懒加载
   / 排队建页一组 / `current_index` / `show_splash` / 壳窗口的 `window_control`）、
   托盘增补、更新器双槽安装策略与 Store 的 QML 门面（`register_qml`），差异
   逐项记在 `rust/prism-host/README.md` 的 API 表。任务池已于阶段 3 补齐
   （分支 `claude/rust-parity-3-343d6b`：C++ `prism::TaskControl`/`taskRunner` +
   Rust `run_in_pool`/`run_in_thread`/`TaskHandle`，十模式运行时探针进
   selfcheck/desktop 两条 CI 门禁）。崩溃上报与观测入口（阶段 4）已在分支
   `claude/rust-parity-4-237f12` 补齐：C++ `prism::crash` 复用仓库固定的
   sentry-native 运行时（pin 0.17.5，动态加载，逐条镜像 Python
   crash_reporter.py；运行时目录约定 `<exe 目录>/crash/`），`prism::obs`
   （Qt/QML 告警收集转发、诊断快照、`PRISM_LOG_LEVEL` 解析），Rust 侧提供
   panic hook（把报告写成附件并设 extra 键后 abort，Crashpad 于硬崩溃时读取
   附件使其随 minidump 落盘）、日志级别与 QML warning 回调，真实崩溃集成
   测试（断言转储目录出现文件）接入 selfcheck/desktop/Build All 三条 CI。
   已知边界：Android/iOS/WASM 无打包的进程外 Crashpad，install 直接返回
   false；Windows 上 abort 经 `__fastfail` 结束进程，退出码为
   0xC0000409。桌面打包模板与通用列表模型已于阶段 5 补齐（分支 `claude/rust-parity-5-31eef2`）：`rust/prism-host/packaging/` 提供 Windows（Inno Setup）/macOS（dmg）/Linux（tar.gz）三套可拷贝模板，配套 `.github/workflows/rust-host-package.yml` 在三平台构建 artifact 并做解包抓图冒烟（不发布）；`App::register_list_model` + `ListModelBackend` trait 提供通用 Rust 驱动 `QAbstractListModel`，消除"每种后端对象写一段 C++ factory"，示例 `examples/file_changes.rs` 进两条桌面门禁。crate 构建仍需自备 Qt SDK，入门文档见 `rust/prism-host/README.md`。
3. **移动端只有探针**：Android/iOS 运行的是验证用探针（启动、窗口、QML、页面、首帧），
   不是可分发应用模板；签名、图标、包配置均未产品化。
4. **平台差异**：WASM 单线程、托盘 `isAvailable()==false`、Controls 样式仅 Basic，
   且回调内 panic 会中止页面（wasm 构建 `panic = "abort"`）；macOS 上字体链按 QML
   整串族名解析为 `.AppleSystemUIFont`，自检对该条告警做了 macOS 专属豁免（维护者决定）。
5. **Gallery 已接 Rust（部分）**：C++ 宿主有 `prism_gallery`（`cpp/gallery/main.cpp`），
   Rust 宿主构建 `prism` 时一律 `PRISM_BUILD_GALLERY=OFF`。对应示例为
   `rust/prism-host/examples/gallery.rs`（CI 冒烟 `PRISM_GALLERY_SMOKE=1`），
   13 个页面、标题/图标/标题栏动作/启动画面/底部功能项/goBack 序列逐项对应
   C++ 版；窗口类型经新增的 `ConfigManager::window_type()` Rust 访问器选择，
   `examples/resources/gallery.rcc` 经新增的 `selfcheck::register_gallery_resources`
   注册（与 Python 宿主一致）。已知差异：① `PRISM_GRAB` 抓图（已实现）：
   Rust 门面新增 `Window::grab_save`（bridge + `shim_window_events.cpp` 的
   `QQuickWindow::grabWindow` + `QImage::save`），`examples/gallery.rs` 交互
   模式在 `PRISM_GRAB=<path>` 时泵送 1200ms 后抓图存盘，打印
   `GALLERY_GRAB saved <path> <size>` 后退出，与 `cpp/gallery/main.cpp` 分支
   行为一致（Rust 侧此时无事件循环，用泵送替代 C++ 的 1200ms 定时器等待）；
   CI Windows 自检 workflow 增加抓图冒烟步骤（断言退出码 0、标记行、png 非零
   尺寸、非纯色采样）；② goBack 冒烟序列在每步导航后泵送事件并把历史弹到
   栈底再重建 0→2→5——外壳页面历史由事件循环异步记录，C++ 版在同一回调内
   连续调用时历史含遍历残留、第三次 goBack 仍弹栈成功（本机实测），Rust 版
   以"两次弹栈落点 + 第三次返回 false"为断言。
   （验收结果与 run 号见文末验收清单。）

## 二、已验证：R0 探针

### 2.1 位置与内容

探针位于 `rust/prism-host-spike/`：

| 文件 | 作用 |
|------|------|
| `Cargo.toml` | cxx-qt 0.10、cxx-qt-lib（`qt_qml` / `qt_gui`） |
| `build.rs` | 生成 cxx-qt 桥接代码，编译 C++ shim（cc，含 `/utf-8`） |
| `src/lib.rs` | Rust 版最小 `ThemeManager`：10 个属性 + 3 个 invokable |
| `src/prism_context_shim.cpp` | `setContextProperty` 注入与 `QML_XHR_ALLOW_FILE_READ` 配置 |
| `src/main.rs` | 引擎装配、import path、加载 `Probe.qml` |
| `qml/Probe.qml` | 真实窗口、`Fluent.Button`、主题色绑定与自关闭 |

### 2.2 真实运行结果

```text
qml: [probe] loaded, accent = #0e5a9c
qml: [probe] accent = #22cc88
EXIT=0
```

已验证的完整链路：

1. Rust 创建 `QGuiApplication` 与 `QQmlApplicationEngine`；
2. `setContextProperty("ThemeManager", ...)` 注入成功；
3. `import PrismQML as Fluent` 可解析，`Fluent.Button` 随 QML 树完成实例化；
4. QML 读取 Rust 属性（`ThemeManager.accentColor = #0e5a9c`）；
5. QML 调用 Rust invokable，属性通知把颜色改为 `#22cc88`；
6. 窗口运行 3.5 秒后自关闭，退出码 0，无 QML 错误、无 Translator/XHR 警告。

**未验证**：没有做像素级截图；窗口可见性由 QML 完整实例化、无加载错误、
D3D11 运行路径和退出码推断。

### 2.3 构建期踩到的坑（已固化）

| 现象 | 根因 | 处理 |
|------|------|------|
| `prism::QString` 不存在（C2039） | `#[cxx_qt::bridge(namespace = "prism")]` 把桥内 Qt 类型也套进了命名空间 | 桥不加命名空间 |
| `install_prism_context` 声明从预处理结果消失 | MSVC 默认按 ANSI 代码页读 UTF-8 中文注释，吞掉下一行 | cc 构建加 `/utf-8` |
| `ThemeManager(&engine)` 无匹配构造 | `impl cxx_qt::Constructor<()>` 只生成 `T()`，没有 `T(QObject*)` 重载 | `new T()` + `setParent(&engine)` |
| `ThemeManager: Initialize` 未满足 | `Constructor<()>` 依赖 `Initialize` | 补 `impl cxx_qt::Initialize` |

## 二·五、已验证：R0.5 链接探针（复用 C++ `prism`）

探针位于 `rust/prism-host-link-spike/`，验证另一条路线：Rust 不重写框架服务，
而是由 `build.rs` 经 `cmake` crate 构建现有 `prism` 静态库（只构建 `prism` 目标），
再链接进 CXX-Qt 程序；Rust 只定义应用自己的 QObject（`ProbeBackend`）。

宿主入口是 `prism::App` + `prism::Window`（`WindowType::Bar`，根为 `WindowsCore`
派生的 `WindowsBar`）。2026-12-10 在 Windows + Qt 6.11.1 MSVC + Rust 1.96 上
真实可见窗口连续运行 3 次，21 项检查全部通过，退出码 0：

| 检查 | 结果 |
|------|------|
| 11 个 context 对象（`Registry.cpp` 全集） | 均为 `prism::*` 实例 |
| 静态库内嵌 qrc（`:/qt/qml/PrismQML/qmldir`） | 存在，未被链接器丢弃 |
| `PrismQmlAsynchronousPageLoaderEnabled` | `false`，与 C++/Python 在 Win + 6.11.1 下一致 |
| 实际图形后端（`rendererInterface()`） | `Direct3D11` |
| QML 读 Rust 属性 / `Fluent.Button` → Rust invokable → 通知 | 通过 |
| `prism::Window::navigateTo` 懒加载第二页 | 通过 |
| D3D11 场景回读、屏幕抓图（确认窗口中心归探针所有） | 非空白，可见 Mica 底色 |
| Qt/QML 告警数 | 0 |

构建要点（均已固化在代码里）：

- 必须用 Release：`prism` 与 Qt 发布版库都是 `/MD`，Debug 下 CMake 切到 `/MDd`；
- Qt 模块清单要和 `prism` 的公开链接接口一致（12 个模块），外加 `dwmapi`/`user32`/`shell32`；
- `prism` 首次构建约 2 分钟，之后增量构建约 10 秒；
- `.ps1` 含中文注释时必须带 UTF-8 BOM：Windows PowerShell 5.1 按 ANSI 读无 BOM 文件，
  会把中文注释后面的一行吞掉（首版构建脚本因此静默跳过了 `cargo build` 且退出码为 0）。

**结论**：复用路线在本机可行。R2（窗口服务）、R3（providers）在该路线下不需要
重写，Rust 宿主自动与 C++ 宿主保持一致。

**未验证**：Mica/DWM 阴影的像素级对比、首次弹层交互、`device lost` 日志；
Debug 构建；Android/iOS/WASM 交叉编译；Rust 侧对 `prism::App`/`Window` 的类型化绑定
（R0.5 用一个 C++ 函数包住了全部调用）。

## 三、QML 宿主契约

以下清单来自 `cpp/src/Registry.cpp` 与
`prismqml/python/runtime/context_composition.py` 的对照，引用数为 QML/JS 文件数。

| 契约 | 引用数 | R0 | 说明 |
|------|--------|----|------|
| `ThemeManager` | 4 | ✅ | `Enums.qml` 强依赖 |
| `ConfigManager` | 5 | — | QML 用 `typeof` 守卫，可后补 |
| `NativeWindow` | 4 | — | 开 `WindowsCore` 窗口必需 |
| `WindowHelper` | 11 | — | 同上 |
| `ShadowManager` | 4 | — | 窗口阴影 |
| `MicaManager` | 4 | — | Mica |
| `PlatformInfo` | 4 | — | 防御式读取，建议一并给 |
| `ClipboardHelper` | 2 | — | 可后补 |
| `AcrylicHelper` | 2 | — | 可后补 |
| `QRCodeGenerator` | 1 | — | 可后补 |
| `ScreenEyedropperManager` | 1 | — | 可后补 |
| `PrismQmlAsynchronousPageLoaderEnabled` | 2 | ✅ | 启动开关 |
| `PrismQmlStartupProfileVerbose` | 4 | ✅ | QML 有 `typeof` 守卫 |
| image provider `svg` | 1 | — | `WindowIcon` 使用 |
| image provider `qrcode` / `acrylic` | 0 直接引用 | — | 按需 |

`ThemeManager` 的最小 QML 契约：

- 属性：`theme`、`isDark`、`skin`、`reduceMotion`、`highContrast`、
  `fontFamily`、`fontMonospace`、`accentColor`、`accentColorLight`、`accentColorDark`；
- 方法：`setThemeFromQml`、`setSkinFromQml`、`setAccentColor`。

`accentScale`：`Enums.qml:146` 直接读取 `ThemeManager.accentScale`；在 R0 自写
`ThemeManager` 下该属性为 `undefined`，Enums 不会回退到 `_constants.accentScale`
（因为 `ThemeManager` 存在）。复用 `prism` 路线下由 prism 的 `ThemeManager` 正常提供。

## 四、架构

```text
Rust 应用
 ├── 类型化 Rust API（cxx / cxx-qt）──▶ C++ prism 静态库
 │      ├── prism::App（QApplication + QQmlApplicationEngine）
 │      ├── prism::Window（WindowsCore / WindowsBar / 导航 / 懒加载）
 │      └── prism::registerTypes（11 个 context + 3 个 image provider）
 └── Rust QObject（cxx-qt）── setContextProperty ── 应用自有后端
```

- **QML 组件零改动**；`prism` 的 C++ 源码也一行不改。
- **不链接 PySide6**；Qt SDK 是构建期依赖，`prism` 静态库由 `cmake` crate 在
  `build.rs` 中按 Release 构建，再链接进 Rust 程序。
- 构建产物统一进入 `.artifacts/rust/target`（仓库根 `.cargo/config.toml`）。

### 4.1 cxx-qt 0.10 能力边界（已查源码）

- 可用：QObject 属性/信号/invokable、`#[qml_element]`、`QColor/QString/QVariant`。
- 复用路线下不再需要自写 `setContextProperty`、`QQuickImageProvider`、
  `QAbstractListModel` shim：这些由 `prism` 的 `Registry` 与 providers 提供。
- Rust 侧仍需要一个极薄 C++ shim（或 cxx 绑定）来桥接 `prism::App` / `Window`
  的 C++ API；R1 将它做成类型化的 Rust API。

## 五、阶段计划

| 阶段 | 内容 | 周期 | 验收 |
|------|------|------|------|
| **R0 探针** | 引擎 + ThemeManager + import path + 真实窗口（自写服务） | 2–4 天 | ✅ 已完成，见第二节 |
| **R0.5 链接探针** | 链接 C++ `prism` 静态库，`WindowsCore` 窗口壳 + Rust 后端对象 | 1–2 天 | ✅ 已完成，见第二·五节；路线已定为复用 `prism` |
| **R1-A 文档与小修** | 文档改为复用路线；构建脚本编码修正 | 约 0.5 天 | ✅ 已完成：1005c2b5、3ebb7ee8 |
| **R1-B 正式 crate** | `rust/prism-host`：类型化 `App` / `Window` API、示例、自检 | 3–5 天 | ✅ 已完成：d22a70b3、9263df2c、3d228ec6 |
| **R1-C 防漂移门禁** | 比对 `cpp/CMakeLists.txt` 链接接口与 `build.rs` 声明 | 0.5–1 天 | ✅ 已完成：05a8d5f5 |
| **R2 窗口服务** | **由 `prism` 提供，不重写**；Rust 侧只做 API 暴露与真实验收 | 3–5 天 | ✅ 已完成：2aa74423（同步 API）、c2a7b0fa（回调）、4dfa7f47（弹层/device lost）、39fe5128（DWM 属性）、0c497244（探针目录） |
| **R3 providers** | **由 `prism` 提供，不重写**；Rust 侧只做暴露与验收 | 1–2 天 | ✅ 已完成：`svg` / `qrcode` / `acrylic` 均 Ready、sourceSize 非零、场景像素非纯色 |
| **R4-A Logger / Store / SingleInstance** | 类型化绑定与真实进程验收 | 2–4 天 | ✅ 已完成：4b6935ce（Logger/Store 自检 + 双进程单实例验收） |
| **R4-B SystemTray / Updater** | Updater 用本地 mock HTTP 服务验收 | 2–4 天 | ✅ 已完成：a69d8e25（真实托盘验收；127.0.0.1 mock 覆盖六类场景） |
| **R4-C SqlListModel / TableListModel** | 绑定 `prism::SqlListModel` / `TableListModel` 并以 context 对象暴露 | 2–4 周 | ✅ 已完成：ab7c8de1（Rust 侧 1000 行/分页/游标；真实 QML 委托与滚动；退出后可删库） |

R2/R3 的周期是 Rust 侧 API 暴露与验收，不是服务实现。R1–R4-C 已完成，
R 系列计划收尾；后续以真实窗口与真实进程验收为准。

跨平台阶段（R 系列之后）：Linux/macOS、WASM、Android、iOS 四个平台分支已于
f87f8b2d 合入 main，当前状态与剩余缺口见 1.3 节。

## 六、风险与未验证项

1. **cxx-qt 0.10 的组合已在 Windows 覆盖 R1–R4-C**：复用路线下的绑定风险已在
   `prism::SqlListModel` 等类型上逐阶段实测。其余平台的现状见 1.3 节：Android
   经 Rust staticlib + CMake/androiddeployqt 出 APK 并在 x86_64 模拟器实跑（Rust 侧
   bin/测试仍受 cxx-qt 无 ABI 后缀的 `-lQt6*` 限制，探针因此放在 lib 内），iOS 模拟器
   探针实跑通过，WASM 示例在 headless Chrome 实跑通过。各平台接入细节与踩坑见
   `docs/rust-host-platform-*.md`。
2. **Windows 原生部分**（Mica/DWM/`WM_NCCALCSIZE`/托盘/单实例）由 `prism` 直接提供；
   Rust 侧只做 API 暴露，但仍必须真实窗口验收，不能只靠单元测试。
3. **Android / iOS / WASM**：Android（x86_64 模拟器实跑，arm64-v8a 仅构建）与 iOS
   模拟器均已由 CI 实跑验证（1.3 节），真机未验证。WASM 探针已走通编译、链接与浏览器运行：stage1/2 OK，prism 链接探针可
   显示，PrismQML 组件与 SQLite 会话内读写可用，ConfigManager/IDBFS 持久化
   已验证，体积优化已产品化（brotli 约 8.75 MB，含 f2d824f0 移除非 Basic 样式
   impl 插件）；托盘在 wasm 下 `isAvailable=0`，调用方据此判断；`showMenu()`
   打开的菜单已由用户真实输入验证：Esc 关闭、鼠标移动后点击外部关闭；点击
   菜单项后文本左移 28px 已修复（556f46d5，勾选槽常驻，用户 wasm 手测确认）；
   首载异常态两轮 20 次未能复现；点在透明阴影边距上不关闭已修复（64a989db，
   边距关闭区域外扩 1px，仅 wasm 生效，用户 wasm 手测 5/5）；Particles 已取证
   确认未链入。
4. **三宿主并行维护期**：迁移期间 Python / C++ / Rust 三套都在；维护者已委托决定
   采用 **B+C**（不冻结 `cpp/`，以 C++/Python/QML 合同门禁强制执行三宿主同步），
   见 `docs/host-drift-freeze-decision.md` 第五节。
5. **分发形态**：Rust 宿主是原生二进制/库，C++ 宿主与 Rust 宿主都不进入 pip 包，
   Python 用户不受影响；因此本轮不升 pip 版本号。下次发版时按 `RELEASING.md` 在变更
   说明中列出“C++ 新增 `Window::onCurrentPageChanged`、WindowHelper 新增 attachment
   系列方法”。
6. **关闭路径 1400 / detach（已修复，2452a2eb）**：放行关闭时，
   `QWindow::event(Close)` 被接受后会调用 `destroy()`，HWND 随即被销毁；
   `WindowsCore` 要到退出阶段才析构，这时它的 `onDestruction` 再去 detach 一个
   已经不存在的 HWND，就报了 1400。修复：NativeWindow 析构期执行 detach 时，
   如果 HWND 已经被销毁，视为已清理。数字：prism_demo 放行关闭 5 次，
   `error 1400` 与 `detach failed` 都从 5/5 降到 0/5。
7. **弹层 `External WM_DESTROY`（已修复，b2f3bfc3）**：C++ 的 `WindowHelper` 缺少
   `clearPopupWindowOwner`；`PopupWindowCore._clearQtPopupOwner` 检测到没有该函数
   就静默 return，弹层原生 owner 一直指向主窗口。主窗口 HWND 被销毁时，Windows
   连带销毁它拥有的弹层，Qt 就报了外部销毁。Python 宿主有这个 slot，所以不复现。
   修复：C++ 侧补上该 slot，逻辑逐条对应 Python 的 `_clear_popup_owner_with_api`，
   QML 不改。数字：demo 从 3/3 降到 0/5。
   覆盖边界：demo 复现脚本里菜单并没有真正弹出（`PROBE_MENU_OPENED false`），只能
   证明预热时创建的弹层窗口不再报错；“关闭时弹层正可见”的情况由
   `prism_test_window_close` 的新增用例覆盖。另：hide-on-close 也会清除 owner
   （`PopupWindowCore` 第 215–222 行），再次打开时由 ensure 重新设置，与 Python
   宿主一致。
8. **Mica 像素对比（已按窗内区域验证）**：Rust `basic.exe` 与 Python
   `scripts/mica_probe.py` 在 (120,120)、1200×800、DPR 1.5 下捕获（1944×1344），
   DWM 属性一致（`backdrop=2` / `dark=0` / `corner=2` / `border=-1`）。
   **主证据：窗内 Mica 区域逐像素 0 差异**——标题栏中段（x 700–1600、y 80–138）与
   导航栏空白区（x 85–165、y 540–1150），差异像素 0、最大通道差 0，中心色均为
   `#f3f3f3`。次要信息：窗外 48px 边距带差异像素 23.4%、最大通道差 20、
   平均 0.88；两次截图相隔约 3.5 分钟，期间背景窗口内容变化，该带差异不能归因于
   Mica。整图因两宿主页面内容不同，不做逐像素比较。
9. **SHUTDOWN 告警数（已关闭）**：fc5a2785 让自检把告警原文写入 warnings.log。
   2452a2eb 之后从 3 条降到 1 条，剩下的那条就是第 7 条的弹层告警；b2f3bfc3
   之后为 0，`SHUTDOWN warnings=0`，warnings.log 也不再生成。R4-C 时那 7 条的
   原文未保留，无法回溯其构成。
10. **`model sql scrolled row` 的可见性边界**：该检查用
    `contentItem.childItems()` 是否包含 `row_0500` 判断滚动结果；`first=row_0000`
    说明 childItems 不按位置排序。它足以证明第 10 页委托已创建、分页加载在
    QML 侧生效，但**不能证明该委托位于可见区域**。若需要可见区域证据，应按
    委托的 y 坐标与视口求交后再断言。
11. **Rust 画廊冒烟的拆解崩溃（已修复，3b21a2e7）**：0bb425e5 的首轮 CI 里，
    Linux/macOS 两台 runner 的 gallery 冒烟都打印 `GALLERY_SMOKE_PASS`
    之后在进程退出阶段崩溃（139，SIGSEGV；Windows 不复现）。归因：当时
    `run_smoke` 在 App 仍存活时直接 `std::process::exit`，跳过 Rust 析构，
    Qt 全局对象先于 QML 引擎被拆（`basic.rs` 的先 `drop(app)` 再 exit 在同样
    runner 上是绿的）。修复：冒烟返回退出码 → 调用方 `drop(app)` → 打印
    `GALLERY_SHUTDOWN ok` → exit；CI 门禁要求退出码 0 且 PASS 与 SHUTDOWN
    两行标记都在，不留信号崩溃白名单（标记之后的崩溃仍会失败）；Linux 失败
    时另有 gdb 取栈步骤。验证：3b21a2e7 的 Windows（run 49961205624）与
    Linux/macOS（run 49961205549）冒烟均输出 PASS + SHUTDOWN 且退出码 0，
    三平台全绿。残留边界：修复后未再出现崩溃，故 C++ `prism_gallery` 同环境
    对照实验与崩溃栈归属未做；若未来该步骤再报 139，先跑 Linux 的 gdb 取栈
    步骤看栈落在哪一侧。
12. **拆解期间的 QML TypeError（待查，仅观测不进门禁）**：run 49961205549
    （3b21a2e7）的 Linux 与 macOS job 在 `GALLERY_SMOKE_PASS` 与
    `GALLERY_SHUTDOWN ok` 之间（即 `drop(app)` 拆解期间）各输出约 142 行
    QML TypeError，主要来自 `DrawerOutsideShadow.qml`（读 null 的
    `offset/color/blur/rampWidth`）、`effects/GlowHalo.qml`
    （`pulseMin/pulseMax/breatheDuration/restAlpha`）与 `ButtonGlow.qml`
    （`spreadRatio`）。Windows 同一阶段最初被报为 0 行，但那是 b95faea1
    在 `drop(app)` 之前读计数器的假象——e982119d 改为 drop 后读差值后，
    本机 Windows 实测 124 行、CI Windows run 49963615407 实测 142 行、
    CI Linux/macOS run 49963615373 实测均为 142 行（e982119d）。三平台
    数量一致，全部来自拆解阶段。这是产品 QML 在引擎拆解时读到已销毁的
    对象，gallery 只是把它暴露出来；不在 Rust 宿主任务范围内修，
    `prismqml/` 未动。观测行口径：N 为 `drop(app)` 调用期间新增的告警数
    （drop 后与 drop 前 `warning_count()` 的差值）；计数器是进程级
    `std::atomic`（`g_warningCount`），drop 后读取安全。观测行不参与判定。
13. **Linux xvfb 下画廊拆解阶段的 SIGSEGV（偶发，已修复，Linux 专属）**：
    run 49963615373（e982119d）的 ubuntu job 在 `GALLERY_SMOKE_PASS` 之后
    崩溃（139，core dumped）。日志顺序：PASS 行 → 拆解期 TypeError →
    `Segmentation fault`；**主步骤没有打印** `GALLERY_SHUTDOWN warnings=N`
    与 `GALLERY_SHUTDOWN ok`——计数行在 `drop(app)` 返回后才打印，所以
    崩溃发生在 `drop(app)` 内部。同一 run 的 macOS job 与 Windows job
    （run 49963615407）都打印了两行且退出码 0。gdb 复跑（同 xvfb 环境）
    正常退出并打印了 `GALLERY_SHUTDOWN warnings=142`（142 是那次复跑的
    计数，不是主步骤的），未复现崩溃、无栈可贴。**未归因**：确切崩溃点
    未验证；"QPluginLoader/线程收尾"曾作为疑似方向记录，无证据，撤回。
    **观测记录（不下结论）**：`basic` 示例在同样 xvfb 上是绿的，与 gallery
    的差异之一是加载的页面量——gallery 有 13 页、含 Drawer/GlowHalo 等
    组件，basic 只有 3 页。
    **取证结果（run 49966447612 与 49967181351，af9e92e9/5f0fd3b4）**：
    两轮 Linux 主步骤都干净通过（PASS + SHUTDOWN warnings=142 + ok，
    退出码 0），原崩溃未再出现；49967181351 的 always() 对照步骤产出
    30 次干净样本——gdb 重跑循环 10/10 clean、Rust GOBACK_ONLY（0→2→5
    对称模式）10/10 clean、C++ prism_gallery（PRISM_GALLERY_TEST_GOBACK
    真实退出路径）10/10 clean（timeouts=0）。core_pattern 已指到
    `/tmp/core.%p`（日志可见），但两轮主步骤都没崩、没有 core 可读，
    **栈仍未取得**。按"10 次不崩不等于已修复"的口径：原崩溃约两次中
    一次，30 次干净样本与"已修复"不矛盾也不相等价，复现率的新估计
    样本仍少。**未验证**：崩溃点、修复与否、C++/Rust 归属（本轮 C++
    与 Rust 对称模式都干净，无法区分）。当前 Linux 门禁：PASS 标记 +
    退出码 0，保持严格；取证步骤结构（core 读取 failure() 门控、三组
    对照 always() 只报告）保留，后续 run 崩时自动产出栈与对照数据。
    **根因与修复（2026-12-17，dca4285a，已关闭）**：两份 core + gdb 栈完全
    一致：`QQmlApplicationEngine::~QQmlApplicationEngine` → `QJSEngine::~QJSEngine`
    → `QV4::ExecutionEngine::~ExecutionEngine` → `QV4::MemoryManager::~MemoryManager`
    （`sweep(true)`）→ `QObjectWrapper::destroyObject` →
    `QQuickShaderEffect::~QQuickShaderEffect` → `QQuickItem::~QQuickItem` →
    `setParentItem(nullptr)` → `removeChild` → `QQmlNotifier::emitNotify` →
    `QQmlBinding::evaluate` → libQt6Qml 内空指针 SIGSEGV。根因是
    `App::~App` 先析构 `m_engine`，而 `Window::~Window` 只对根窗口
    `deleteLater()`，引擎终结时根窗口与 QML 对象树仍存活；QV4 终结 sweep 按
    `!o->parent()` 删除无 QObject 父对象的 `QQuickShaderEffect`（来自
    `LazyPageCircleTransition.qml:491-499` 的 `pageLayerEffect` 经 `:176`
    `sourceItem.layer.effect` 动态实例化，`QQuickItemLayer::activateEffect()`
    只设 `parentItem`），其析构移除父子项发出属性通知并重入某个 QML 绑定。
    同 CI 对照：修复前 `prism_gallery` 6/120 崩（round 2 4/60），`qtminimal`
    0/120、`prismminimal` 0/60 干净；栈与数据见 run 49976042430。修复：
    `App::~App` 保留持久化等待与托盘清理后，在 `m_engine` 析构前
    `m_windows.clear(); QCoreApplication::sendPostedEvents(nullptr,
    QEvent::DeferredDelete);` 同步销毁 QML 窗口（与 Python 宿主
    `_shutdown_app_runtime` 顺序一致；不改 `~Window` 延迟删除语义、QML、视觉与
    API；Rust 宿主经 `prism::App` 析构一并生效）。验证：run 49990910713 修复后
    `prism_gallery` 60/60、`qtminimal` 60/60、`prismminimal` 60/60 全部干净、
    0 crash、0 core；Windows 自检 run 49990910613、Rust host desktop run
    49990910749、Build All run 49990910617 均全绿。临时取证工作流已删除。
    `rust-host-desktop.yml` 自身取证脚本同步修正（2e06c418）：`core_pattern`
    改 `/tmp/core.%e.%p`，按 `/tmp/core.gallery.*`（Rust gallery）与
    `/tmp/core.prism_gallery.*`（C++ 对照）匹配并选对应二进制跑 gdb；core
    读取移到 always() 对照实验之后并改 always()（仍 exit 0 只报告，门禁不变）；
    对照/C++ 对照步骤补 `ulimit -c unlimited`；C++ 对照循环改 `if` 包裹避免
    `bash -e` 在崩溃时提前退出；合同测试同步锁定。验证：run 49997531837
    （ubuntu/macos 均 success，Linux 日志 `CORE_PATTERN=/tmp/core.%e.%p`、
    `CORE_MISSING` 两标签、`CORE_PRESENT size=0`，10 次 gdb/10 次 Rust
    GOBACK_ONLY/10 次 C++ 对照均 clean）、Build All run 49997531890 九 job
    success。


## 七、构建与运行

```powershell
$env:PRISM_VCVARS64 = "<VS 2022>\VC\Auxiliary\Build\vcvars64.bat"
$env:QT_HOST_PATH = "<Qt MSVC SDK>"
powershell -ExecutionPolicy Bypass -File rust\prism-host\build.ps1
```

运行（需要 Qt bin 与插件路径）：

```powershell
$env:PATH = "$env:QT_HOST_PATH\bin;$env:PATH"
$env:QT_PLUGIN_PATH = "$env:QT_HOST_PATH\plugins"
.\.artifacts\rust\target\release\examples\basic.exe
```

脚本和代码只读取环境变量，不保存个人机器路径。

## 八、验收清单

- [x] Rust 能创建 Qt QML 引擎并加载现有 PrismQML 组件；
- [x] `ThemeManager` context 注入生效；
- [x] QML 属性绑定读取 Rust 状态；
- [x] QML 调用 Rust invokable 并触发属性通知；
- [x] Translator 本地 i18n 无 XHR 警告；
- [x] 干净退出（退出码 0）；
- [x] 其余 context 对象与 `WindowsCore` 窗口壳（R0.5，见第二·五节）；
- [x] `App` / `Window` 类型化 API、导航、主题、皮肤、强调色（R1）；
- [x] 窗口回调、弹层独立 QWindow、首击、Escape、关闭 ignore/allow（R2）；
- [x] DWM 属性一致：`backdrop=2` / `dark=0` / `corner=2` / `border=-1`（R2）；
- [x] device lost 为 0（R2）；
- [x] C++ demo 同时复现关闭 1400/detach 与弹层 `External WM_DESTROY`（R2 定性）；
- [x] 关闭期告警清零：1400/detach（2452a2eb）、弹层 External WM_DESTROY（b2f3bfc3）；
- [x] cpp/ 冻结决策：不冻结，采用 B+C（接口合同门禁 + 三宿主同步规则），2026-12-11 维护者委托决定；门禁 tests/tooling/test_window_helper_contract.py（22908e90）；
- [x] 多分库路由：Rust `DbRouter` trait + C++ 桥接，2 shard fan-out、单 shard、panic 隔离与退库验证；
- [x] ConfigManager / 当前页回调 / Icon 绑定（含 **C++ 新增** `prism::Window::onCurrentPageChanged` 公共 API，未升版本，待维护者决定）；编程式 `navigateTo` 与 Python `setCurrentIndex` 一致地分发一次，历史弹栈同样分发，Rust 自检逐项校验；
- [x] Updater `open_in_browser` / `run_installer_and_quit` 运行时验证（https 拦截器 + 假安装包，未打开真实浏览器）；
- [x] Android arm64 交叉编译（库）：rlib 31.8MB / staticlib 68.7MB，CI android job 已接入；
- [x] iOS 模拟器交叉编译：CI run 48799203909 通过，产出 `libprism_host.rlib`（CI Qt 6.10.3 的 `qyieldcpu.h` 在 macOS 26.4+ SDK 上触发 QTBUG-145239，iOS job 就地应用 Qt 上游修复 a76004f；CI Qt 升到 6.11.1 后移除）；
- [x] WASM 工具链探针：run 48977019714（提交 26c1a253）三阶段结论——Qt Quick OK、cxx-qt 0.10 OK、`cpp/` configure OK 且仅 Updater 一处编译错误；详见 `docs/rust-host-wasm-assessment.md` 第六节；
- [x] WASM 实际支持：编译、链接与浏览器运行、ConfigManager 与 IDBFS 持久化已验证（5ab1e24f、96557a31 + 6fd2efbb），体积优化已产品化（217aa128，brotli 8.82 MB）；支持范围：单线程 wasm、IDBFS 持久化、Controls 样式仅 Basic、托盘 `isAvailable()==false`（调用方据此判断）、`showMenu()` 打开的菜单可被 Esc 关闭且鼠标移动后点击外部可关闭（用户真实输入实测）；已修复：点击菜单项后关闭期间文本左移 28px（556f46d5：探针托盘项可勾选，点击取消勾选后勾选槽收起；改为可勾选行常驻勾选槽，用户 wasm 手测确认，非 wasm 专属）、非 Basic `*styleimplplugin` 已移除（f2d824f0，符号门禁 OK，brotli 约 −80 KB）；首载偶发 `isOpen=0` 但窗口 focused/active 经两轮 20 次受控取证未能复现（探针分支 `claude/wasm-first-load-abd1f4` 已删除、未合入 main，见评估文档）；点在弹层透明阴影边距上不关闭已修复（64a989db：菜单在指针处打开、指针压在窗口边缘时按下的局部坐标落在 item 矩形外，没有任何 item 收到按下；边距关闭区域外扩 1px，仅 wasm 生效，用户 wasm 手测 5/5）；Particles 已确认未链入；
- [x] 真实窗口自检进入 CI 门禁（`rust-host-selfcheck.yml` 推送命中 `rust/**`、`cpp/**`、`prismqml/PrismQML/**` 时自动运行，每次连续 3 次；3 轮 9 次全部通过后启用）；
- [x] Mica 窗内区域逐像素 0 差异：标题栏 x700–1600/y80–138、导航栏 x85–165/y540–1150，中心色 #f3f3f3（窗外边距带受背景变化影响，仅作次要信息）；
- [x] `svg` / `acrylic` / `qrcode` provider 真实验收（R3）；
- [x] Logger / Store / SingleInstance（R4-A）：类型读写、watch/watchAll、batch、reset、panic 拦截；双进程 `is_running` 与通知回调，两进程均退出；
- [x] SystemTray / Updater（R4-B）：真实托盘信号/菜单回调与状态读回，结束 hide；本机 mock 覆盖 updateAvailable / upToDate / checkFailed / 下载进度与完成 / 错误摘要；
- [x] SqlListModel / TableListModel（R4-C）：模型由 Rust 创建并按值注册给 QML；1000 行、OFFSET/keyset 跨页、真实窗口委托与滚动；退出后数据库可删除；
- [x] 跨平台构建（Android）：arm64-v8a 宿主库与 APK 由 CI 验证；arm64-v8a 真机（OnePlus PKG110，Android 17）手动冷启动 3 次均 `total=4 passed=4`、0 crash（2026-12-17，APK 来自 run 50004136676）；
- [x] Android 运行：x86_64 模拟器实跑 APK，`check=summary result=OK total=4 passed=4`（f87f8b2d，run 49851709469）；arm64-v8a 只构建；
- [x] 跨平台构建（iOS）：模拟器宿主静态库由 CI 验证；
- [x] iOS 运行：模拟器实跑探针，`summary total=5 ok=5 result=OK`（f87f8b2d，run 49851709684）；首帧后 QML Timer 与动画约 0.7–1.9 秒才起步，保持 Qt 默认渲染循环；
- [x] Linux / macOS 桌面：编译、cargo test 与真实窗口自检（f87f8b2d，run 49851709373）；
- [x] WASM Rust 示例：headless Chrome 实跑 `check=overall result=OK`（f87f8b2d，run 49851709285）；
- [ ] Android / iOS 真机运行；
- [x] Rust Gallery 示例（对应 `cpp/gallery/main.cpp`）：`rust/prism-host/examples/gallery.rs`，
      Windows / Linux / macOS 三平台 CI 冒烟 `GALLERY_SMOKE_PASS` +
      `GALLERY_SHUTDOWN ok`、退出码 0（3b21a2e7，run 49961205624 与
      49961205549；拆解崩溃修复见第六节第 11 条）；`PRISM_GRAB` 抓图未实现
      （见 1.3 节第 5 条）；
- [ ] 页面预热调度下沉 C++：Rust 宿主的 `queue_page_creation` 把索引排进队列，实际建页由 C++
      `prism::Window::ensurePageVisible` 完成，触发点是 `pump_events` 开头的一次冲刷——Rust 宿主没有
      自己的定时器，调用方驱动的事件循环就是唯一的调度器。因此缺少 Python `_page_prewarm.py` 的帧预算
      调度（QTimer 排程、`perf_counter` 预算核算、在途索引与超时计数）。统一两者需把该调度搬进
      `prism::Window`，届时 Python 侧改为转发才不算分裂；阶段 2 按裁决保留 Rust 侧薄实现并改名如实
      描述（`queue_page_creation` / `create_queued_page_now` / `flush_queued_page_creation` /
      `has_page_created` / `cancel_queued_page_creation` / `queued_page_creation_state`），
      差异见 `rust/prism-host/README.md`。
- [ ] 原生快速启动画面：Python `fast_splash.py` 在 QML 引擎加载前弹出原生启动画面，Rust/C++ 宿主均无对应
      实现（`show_splash` / `set_splash_enabled` 走的是 `prism::Window::setSplash`，属另一子系统）。
- [ ] 发布形态（crate 发布、入门文档、移动端应用模板）；
- [x] 跨平台构建（WASM）：编译、链接与浏览器运行已复验，ConfigManager 与 IDBFS 持久化已修复，体积优化已产品化（217aa128）；托盘菜单已由用户真实输入验证 Esc 关闭与鼠标移动后外部点击关闭；点击菜单项后文本左移已修复（556f46d5），非 Basic `*styleimplplugin` 已移除（f2d824f0），首载异常态 20 次未能复现，点击透明阴影边距关闭已修复（64a989db，5/5 实测）；Particles 已确认未链入。
