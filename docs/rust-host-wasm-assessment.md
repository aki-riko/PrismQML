# Rust 宿主 WASM 可行性评估

> 结论先行：工具链与链接路径已由真实 CI 探针走通——Qt 6.10.3 wasm 能编出纯 Qt
> Quick 窗口与 cxx-qt 0.10 程序，`cpp/` 在 wasm 下完整编译（`build_exit=0`），
> prism + cxx-qt + Qt 也能静态链接成 wasm 可执行文件（`.wasm` 约 26.7 MiB）。
> 但任何运行时行为都未验证；本阶段只做探针与评估，不实施裁剪。
> 依据：仓库源码、cxx-qt/qt-build-utils 0.10.0 源码，以及真实 CI 探针
> （编译探针 run 48977019714 / 26c1a253；链接探针 run 48979193985 / e860c1ee）。

## 一、现状与已知阻塞

1. **`cpp/` 没有 WASM 构建**：`cpp/CMakeLists.txt` 只覆盖桌面（Win/Linux/macOS）、
   Android、iOS；仓库里没有 wasm 构建入口或 Build All job。探针证明它用 Qt wasm
   工具链 **configure_exit=0、build_exit=0**，并且 prism 已能链接进 wasm 可执行
   文件（阶段 4），但尚未提交任何 wasm 构建配置。
2. **Qt Widgets**：`cpp/CMakeLists.txt` 把 `Widgets` 列为必需组件；
   `cpp/src/SystemAndInstance.cpp` 使用 `QSystemTrayIcon`/`QMenu`。
   探针实测：Qt 6.10.3 wasm 包提供 Widgets 头与库，**编译通过且最终链接成功**，
   因此它不再是编译/链接阻塞；但浏览器里托盘/Widgets 是空操作还是运行期失败
   **未验证**，仍应在裁剪阶段条件编译或替换。
3. **线程**：`cpp/src/ConfigManager.cpp:20,380` 使用 `QtConcurrent::run` +
   `QFutureWatcher` 做异步持久化。探针实测 **编译与链接均通过**（`Qt::Concurrent`
   作为 prism 的 PRIVATE 依赖以 LINK_ONLY 传播到最终链接）；但单线程 wasm 包下
   `QtConcurrent::run` 是同步执行、正常工作还是卡住，**运行行为未验证**。
4. **平台代码**：`PopupOwner.cpp`、`NativeWindow.cpp`、DWM/Mica 等大量代码已有
   `Q_OS_WIN` 守卫；探针中这些文件在 wasm 目标下也编译通过。
5. **Qt 模块**：探针逐项确认 wasm 包内 **8 个模块与 sqlite 插件（共 9 项）全部 PRESENT**：Quick、
   QuickControls2、QuickLayouts、QuickEffects、Svg、Network、Sql（含
   `plugins/sqldrivers/libqsqlite.a`）、Concurrent。包内存在性已排除，运行可用性
   仍未验证。

## 二、有利条件

- `qt-build-utils 0.10.0` 已显式识别 emscripten 目标并会链接 `qwasm`
  （`installation/shared.rs:195-201`、`utils.rs:53-55`）；探针已用真实 crate 验证
  这条路径可用。
- QML/Quick 是 prism 的主体，Qt for WebAssembly 支持 Quick（WebGL/WebGPU 后端）；
  PrismQML 组件本身是纯 QML，理论上可复用（未做浏览器运行验证）。
- 网络/Updater 依赖 `QNetworkAccessManager`，Qt wasm 通过 fetch/XHR 提供网络；
  但需要浏览器 CORS/同源条件，且 `QSaveFile` 下载路径要改为 MEMFS/浏览器下载
  （未验证）。

## 三、需要的工作（按依赖顺序）

1. ~~**Qt WASM SDK 与工具链**~~：已完成探针（第六节）；固定 Qt 6.10.3
   wasm_singlethread + Emscripten 4.0.7 + rustc `wasm32-unknown-emscripten`。
2. **裁剪 prism**：WASM 构建关闭 SystemTray/Widgets；`App.h` 托盘接口条件编译；
   `cpp/src/Updater.cpp` 的 `QProcess::startDetached` 已用 `Q_OS_WASM` 并入移动
   沙箱分支（提交 f58dba6e，桌面/移动行为不变）；确认 DWM/Mica/NativeWindow 的
   Win32 代码全部被 `Q_OS_WIN` 排除（探针中这些文件已编译并通过链接）。
3. **线程模型**：二选一
   - 单线程 wasm：把 ConfigManager 的 `QtConcurrent` 持久化改为单线程/延迟写入；
   - 多线程 wasm：启用 pthreads + SharedArrayBuffer，需要 COOP/COEP 响应头，
     部署复杂度更高。
   两种模型下 QtConcurrent/QThread 的实际行为都未验证。
4. **Rust 侧**：cxx-qt 0.10 的交叉编译已由探针验证；剩余工作是 prism 链接进
   wasm 产物，以及 `build.rs` 按目标平台条件化链接库与 CMake 参数。
5. **CI**：探针 workflow 已存在（`.github/workflows/rust-host-wasm-probe.yml`，
   不挂 Build All），阶段 4 已把 prism + cxx-qt + Qt 链接成 wasm 可执行文件；
   裁剪阶段仍需一个构建 **Rust 宿主自身** wasm 产物的 job。浏览器端运行验收
   仍需单独设计（本机规则禁止浏览器自动化）。
6. **验收边界**：窗口壳、Mica/DWM、托盘、单实例 IPC、SQLite 文件、更新器安装
   等 Windows/桌面能力在 WASM 下要么裁掉，要么替换实现。Rust 宿主的“同一套
   API”在 WASM 上只能是子集。

## 四、工作量与建议

- **编译修补段**：已完成探针验证——Updater 的 `QProcess::startDetached` 用
  `Q_OS_WASM` 并入移动沙箱分支（f58dba6e），prism 在 wasm 下 `build_exit=0`；
  Build All 通过，桌面/移动无回归。
- **链接段**：**已在探针中链接通过**——prism + cxx-qt + Qt 静态链接出
  `prism_wasm_link_probe.js/.wasm`，`configure_exit=0 build_exit=0`，日志无
  `undefined symbol` / `wasm-ld` / `error:`；正式裁剪后仍需重跑。
- **运行时适配段**：窗口/QML 加载、SQLite 持久化、网络 CORS、Widgets 托盘的
  实际行为、压缩后体积与加载时间。**无法估算**：本机规则禁止浏览器自动化，
  验证方式需要另行授权。
- 建议：编译与链接探针均已通过，是否继续投入运行时适配，由维护者在确定可用
  验证方式后决定。
- 不建议在 `cpp/` 接入 wasm 前先改 Rust 宿主 API；否则会重复返工。

## 五、未验证项

已验证（到“能编译 + 能链接”）：

- 工具链与固定版本在 CI 上可安装、可编译；
- 纯 Qt Quick 窗口可编出 `.html/.js/.wasm`；
- cxx-qt 0.10（属性 + invokable）可交叉编译并链接出 `.html/.js/.wasm`；
- `cpp/` 可用 wasm 工具链 configure，且 27 个 `src/*.cpp`、moc、qrc 与
  qrcodegen 全部编译通过（Updater 修复后 `build_exit=0`）；
- wasm 包内 8 个模块与 sqlite 插件（共 9 项）均存在；
- prism + cxx-qt + Qt 静态链接成 wasm 可执行文件，`Qt::Concurrent` 在
  `wasm_singlethread` 下可链接（`WASM_PROBE stage=4 result=OK`，日志无
  `undefined symbol` / `wasm-ld` / `error:`）。

未验证：

- sqlite 与 QML 静态插件是否真的进了产物：链接日志不是 verbose，没有逐个符号
  或插件目标进入产物的证据；
- `QtConcurrent` 在单线程下的运行行为：链接通过不代表 `QtConcurrent::run` 能
  工作，可能同步执行，也可能卡住；
- 任何运行时行为：窗口创建、QML 加载、SQLite 持久化、网络请求、Widgets 托盘
  在浏览器里是空操作还是崩溃；
- 压缩（gzip/brotli）后的体积、加载时间与首帧时间；当前只有未压缩 Release
  产物体积；
- 运行时验证需要使用浏览器，按项目规则本机禁止，属于“需要另行授权的验证方式”。

## 六、探针结果

- **CI**：`Rust host WASM toolchain probe`，编译探针 run **48977019714** / 提交
  **26c1a253**，链接探针 run **48979193985** / 提交 **e860c1ee**；Ubuntu + Qt
  **6.10.3**（`wasm_singlethread`，aqt `all_os` 归档）+ Emscripten **4.0.7**（按
  Qt 6.10 文档固定：<https://doc.qt.io/qt-6.10/wasm.html>，“Emscripten for
  6.10.3 is Emscripten 4.0.7”）+ rustc `wasm32-unknown-emscripten`；编译器
  Clang 21（em++）。
- **阶段 1（纯 Qt Quick，`rust/prism-wasm-probe/qt-min/`）**：
  `WASM_PROBE stage=1 result=OK`，产出 `prism_wasm_qt_min.html/.js/.wasm` 与
  `qtloader.js`。
- **阶段 2（cxx-qt 0.10，`rust/prism-wasm-probe/cxxqt-min/`）**：
  `WASM_PROBE stage=2 result=OK`，cxx-qt QObject（两个属性 + invokable）经
  Corrosion + cxx-qt-cmake 0.10.0 编出
  `prism_wasm_cxxqt_min.html/.js/.wasm` + `qtloader.js`；rustc + emcc 链接全部走通。
  cxx-qt-build 的 “GNU ld.bfd 可能失败” 警告未造成失败。
- **阶段 3（只报告，不门禁）**：最终一轮 `WASM_PROBE stage=3 result=REPORTED
  configure_exit=0 build_exit=0`。prism 的 27 个 `src/*.cpp`、moc、qrc、
  qrcodegen 全部编译通过。此前唯一错误
  （`cpp/src/Updater.cpp:632 QProcess::startDetached`）已由 f58dba6e 的
  `Q_OS_WASM` 沙箱分支修复；Build All（48979193972）与真实窗口自检
  （48979194065）同轮通过，桌面/移动无回归。Widgets
  （SystemAndInstance/SystemTrayIcon/QMenu）、QtConcurrent（ConfigManager）、
  Sql、Svg、Network、WindowHelper、ScreenEyedropper 均编译通过。
- **阶段 4（prism 链接探针，`rust/prism-wasm-probe/prism-link/`）**：
  `WASM_PROBE stage=4 result=OK configure_exit=0 build_exit=0`。顶层 CMake 以
  `add_subdirectory` 构建未修改的 `cpp/`，C++ main 构造 `prism::App` 并加载
  cxx-qt QML 模块；`[100%] Linking CXX executable prism_wasm_link_probe.js`
  成功，日志无 `undefined symbol`、`wasm-ld` 或 `error:`，唯一的 cxx-qt-build
  GNU ld.bfd 提示未造成失败。产物 `prism_wasm_link_probe.wasm` 为
  **27,974,677 字节（约 26.7 MiB，Release、未压缩，未经 wasm-opt/gzip/brotli）**。
  该阶段只做链接，不运行产物（无浏览器、无 node）。
- **包内模块清单**：Quick、QuickControls2、QuickLayouts、QuickEffects、Svg、
  Network、Sql（`plugins/sqldrivers/libqsqlite.a`）、Concurrent 全部 PRESENT。
- **踩过的坑**（已固定在探针里）：
  1. aqt `all_os` 的 wasm 归档解压后 `qt-cmake`/`qmake` 缺执行位，需 `chmod +x`；
  2. Corrosion 的 `CRATES` 按 **Cargo 包名** 匹配，CMake 目标按 **lib target 名**
     命名，二者必须都统一成下划线形式；
  3. cxx-qt-cmake 0.10.0 默认把 `QMAKE` 设为 `Qt::qmake`（交叉构建时是宿主 Qt）
     并用 `corrosion_set_env_vars` 覆盖环境变量；必须通过 `cxx_qt_import_crate`
     的 `QMAKE` 参数显式传目标包的 qmake，否则 qt-build-utils 读到 x86 头；
  4. cxx-qt invokable 的 `self: Pin<&mut Self>` 在连续 setter 前需
     `mut self` + `self.as_mut()`。
- **判断**：编译与链接两段均已完成；剩余工作只有运行时验证，而它需要浏览器，
  按项目规则必须由维护者另行授权一种验证方式。在运行时验证完成前，不应对外宣称
  “Rust 宿主支持 WASM”；链接通过只说明符号能解析，不证明任何行为可用。
