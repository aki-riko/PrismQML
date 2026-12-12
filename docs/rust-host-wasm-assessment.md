# Rust 宿主 WASM 可行性评估

> 结论先行：工具链可行路径已由真实 CI 探针走通——Qt 6.10.3 wasm 能编出纯 Qt Quick
> 窗口与 cxx-qt 0.10 程序，`cpp/` 能 configure，prism 的 27 个源文件全部进入编译，
> 只剩 Updater 的 `QProcess::startDetached` 一条编译错误。但 prism 尚未链接进 wasm
> 可执行文件，任何运行时行为都未验证；本阶段只做探针与评估，不实施裁剪。
> 依据：仓库源码、cxx-qt/qt-build-utils 0.10.0 源码，以及真实 CI 探针
> （run 48977019714 / 提交 26c1a253）。

## 一、现状与已知阻塞

1. **`cpp/` 没有 WASM 构建**：`cpp/CMakeLists.txt` 只覆盖桌面（Win/Linux/macOS）、
   Android、iOS；仓库里没有 wasm 构建入口或 Build All job。探针证明它用 Qt wasm
   工具链 **configure_exit=0**，但尚未提交任何 wasm 构建配置。
2. **Qt Widgets**：`cpp/CMakeLists.txt` 把 `Widgets` 列为必需组件；
   `cpp/src/SystemAndInstance.cpp` 使用 `QSystemTrayIcon`/`QMenu`。
   探针实测：Qt 6.10.3 wasm 包提供 Widgets 头与库，**相关源文件编译通过**，因此它
   不再是编译阻塞；但浏览器里托盘/Widgets 是空操作还是运行期失败**未验证**，仍应
   在裁剪阶段条件编译或替换。
3. **线程**：`cpp/src/ConfigManager.cpp:20,380` 使用 `QtConcurrent::run` +
   `QFutureWatcher` 做异步持久化。探针实测 **编译通过**；单线程 wasm 包下
   QtConcurrent/QThread 的链接与运行行为**未验证**，需要链接探针与运行时验证。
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
   已知第一处是 `cpp/src/Updater.cpp:632` 的 `QProcess::startDetached` 需 `#if`
   隔离；确认 DWM/Mica/NativeWindow 的 Win32 代码全部被 `Q_OS_WIN` 排除
   （探针中这些文件已编译通过）。
3. **线程模型**：二选一
   - 单线程 wasm：把 ConfigManager 的 `QtConcurrent` 持久化改为单线程/延迟写入；
   - 多线程 wasm：启用 pthreads + SharedArrayBuffer，需要 COOP/COEP 响应头，
     部署复杂度更高。
   两种模型下 QtConcurrent/QThread 的实际行为都未验证。
4. **Rust 侧**：cxx-qt 0.10 的交叉编译已由探针验证；剩余工作是 prism 链接进
   wasm 产物，以及 `build.rs` 按目标平台条件化链接库与 CMake 参数。
5. **CI**：探针 workflow 已存在（`.github/workflows/rust-host-wasm-probe.yml`，
   不挂 Build All）；裁剪阶段需要新增能构建 prism + Rust 宿主 wasm 产物的 job。
   浏览器端运行验收仍需单独设计（本机规则禁止浏览器自动化）。
6. **验收边界**：窗口壳、Mica/DWM、托盘、单实例 IPC、SQLite 文件、更新器安装
   等 Windows/桌面能力在 WASM 下要么裁掉，要么替换实现。Rust 宿主的“同一套
   API”在 WASM 上只能是子集。

## 四、工作量与建议

- **编译修补段**：已知仅 Updater 一处 `QProcess::startDetached`；加入 `#if` 隔离
  后可能暴露少量新的编译错误。估算 **0.5–2 天**（不含未知）。
- **链接段**：prism 静态库 + Rust 宿主 + cxx-qt 胶水链接成 `.wasm/.js`，需要处理
  未定义符号、静态 QML 插件导入、wasm 内存/栈参数与 Qt wasm 的链接要求。
  估算 **2–5 天**，风险中高。
- **运行时适配段**：窗口/QML 加载、SQLite 持久化、网络 CORS、Widgets 托盘的实际
  行为、体积与加载时间。**无法估算**：本机规则禁止浏览器自动化，验证方式需要
  另行授权。
- 建议：探针结果支持进入 **prism 裁剪阶段的第一步**（只做编译与链接探针，不改
  Rust 宿主 API）；是否继续投入运行时适配，应在链接结果出来后由维护者决定。
- 不建议在 `cpp/` 接入 wasm 前先改 Rust 宿主 API；否则会重复返工。

## 五、未验证项

已验证（仅到“能编译”）：

- 工具链与固定版本在 CI 上可安装、可编译；
- 纯 Qt Quick 窗口可编出 `.html/.js/.wasm`；
- cxx-qt 0.10（属性 + invokable）可交叉编译并链接出 `.html/.js/.wasm`；
- `cpp/` 可用 wasm 工具链 configure，且 27 个 `src/*.cpp`、moc、qrc 与
  qrcodegen 均进入编译，仅 Updater 一处编译错误；
- wasm 包内 8 个模块与 sqlite 插件（共 9 项）均存在。

未验证：

- prism 链接进 wasm 可执行文件（未定义符号、静态插件导入、内存参数）；
- 单线程包下 QtConcurrent/QThread 的链接与运行行为；
- 任何运行时行为：窗口创建、QML 加载、SQLite 持久化、网络请求、Widgets 托盘
  在浏览器里是空操作还是崩溃；
- wasm 体积与加载时间；
- 运行时验证需要使用浏览器，按项目规则本机禁止，属于“需要另行授权的验证方式”。

## 六、探针结果

- **CI**：`Rust host WASM toolchain probe`，run **48977019714**，提交
  **26c1a253**；Ubuntu + Qt **6.10.3**（`wasm_singlethread`，aqt `all_os` 归档）+
  Emscripten **4.0.7**（按 Qt 6.10 文档固定：
  <https://doc.qt.io/qt-6.10/wasm.html>，“Emscripten for 6.10.3 is Emscripten
  4.0.7”）+ rustc `wasm32-unknown-emscripten`；编译器 Clang 21（em++）。
- **阶段 1（纯 Qt Quick，`rust/prism-wasm-probe/qt-min/`）**：
  `WASM_PROBE stage=1 result=OK`，产出 `prism_wasm_qt_min.html/.js/.wasm` 与
  `qtloader.js`。
- **阶段 2（cxx-qt 0.10，`rust/prism-wasm-probe/cxxqt-min/`）**：
  `WASM_PROBE stage=2 result=OK`，cxx-qt QObject（两个属性 + invokable）经
  Corrosion + cxx-qt-cmake 0.10.0 编出
  `prism_wasm_cxxqt_min.html/.js/.wasm` + `qtloader.js`；rustc + emcc 链接全部走通。
  cxx-qt-build 的 “GNU ld.bfd 可能失败” 警告未造成失败。
- **阶段 3（只报告，不门禁）**：`WASM_PROBE stage=3 result=REPORTED
  configure_exit=0 build_exit=2`。configure 整体通过；`make -k` 下 prism 的
  27 个 `src/*.cpp`、moc、qrc、qrcodegen 全部进入编译，**仅 1 条编译错误**：
  ```
  cpp/src/Updater.cpp:632:31: error: no member named 'startDetached' in 'QProcess'
     632 |     const bool ok = QProcess::startDetached(installerPath, args);
  ```
  Widgets（SystemAndInstance/SystemTrayIcon/QMenu）、QtConcurrent（ConfigManager）、
  Sql、Svg、Network、WindowHelper、ScreenEyedropper 均编译通过。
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
- **判断**：探针证明了“编译可行”，且 prism 的 wasm 编译缺口只剩 Updater 一处，
  因此值得进入 **prism 裁剪阶段的编译/链接探针**；但链接与运行时完全未验证，
  在拿到链接结果与运行时验证授权前，不应对外宣称“Rust 宿主支持 WASM”。
