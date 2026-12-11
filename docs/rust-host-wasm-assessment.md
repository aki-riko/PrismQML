# Rust 宿主 WASM 可行性评估

> 结论先行：技术上存在可行路径，但当前 `cpp/` 没有任何 WASM 构建，`prism` 本身
> 还不能在 WebAssembly 上构建。本阶段只做评估，不实施。
> 评估依据均来自仓库源码与 cxx-qt/qt-build-utils 0.10.0 源码；本机没有 Qt WASM
> SDK，未做真实编译验证。

## 一、现状与硬阻塞

1. **`cpp/` 没有 WASM 构建**：`cpp/CMakeLists.txt` 只覆盖桌面（Win/Linux/macOS）、
   Android、iOS。没有任何 `wasm32`/emscripten 分支、toolchain 或 CI job。
2. **Qt Widgets**：`cpp/CMakeLists.txt` 把 `Widgets` 列为必需组件；
   `cpp/src/SystemAndInstance.cpp` 直接使用 `QSystemTrayIcon`/`QMenu`，
   `cpp/include/prism/App.h`、`SystemTray.h` 也暴露相关类型。Qt for WebAssembly
   **不支持 Qt Widgets**，因此托盘/SystemTray 必须在 WASM 构建中整体裁掉，
   `App.h` 的托盘接口需要条件编译或拆分。
3. **线程**：`cpp/src/ConfigManager.cpp:20,380` 使用 `QtConcurrent::run` +
   `QFutureWatcher` 做异步持久化。Qt for WebAssembly 默认单线程（无 pthreads）
   构建；若不启用 SharedArrayBuffer/COOP-COEP 线程模型，QtConcurrent 这条路径
   不可用，需要单线程回退实现。
4. **平台代码**：`PopupOwner.cpp`、`NativeWindow.cpp`、DWM/Mica 等大量代码已有
   `Q_OS_WIN` 守卫；需要逐文件确认 WASM 下是否存在未守卫的 Win32 调用。
5. **Qt 模块**：prism 公开链接 Core/Gui/Qml/Quick/Svg/Widgets/Network/Sql/
   Concurrent/QuickControls2/QuickLayouts/QuickEffects。WASM 下至少 `Widgets`
   必须去掉；`Sql`（SQLite 插件）与 `Concurrent` 在单线程 WASM 下是否可用需要
   真实 SDK 验证；`QuickEffects`/`QuickControls2`/`QuickLayouts` 在 Qt 6.10 的
   wasm 包中是否提供也需核对。

## 二、有利条件

- `qt-build-utils 0.10.0` 已显式识别 emscripten 目标并会链接 `qwasm`
  （`installation/shared.rs:195-201`、`utils.rs:53-55`），说明 cxx-qt 工具链至少
  在构建系统层面考虑过 wasm；仍需真实 crate 交叉编译验证。
- QML/Quick 是 prism 的主体，Qt for WebAssembly 支持 Quick（WebGL/WebGPU 后端）；
  PrismQML 组件本身是纯 QML，理论上可复用。
- 网络/Updater 依赖 `QNetworkAccessManager`，Qt wasm 通过 fetch/XHR 提供网络；
  但需要浏览器 CORS/同源条件，且 `QSaveFile` 下载路径要改为 MEMFS/浏览器下载。

## 三、需要的工作（按依赖顺序）

1. **Qt WASM SDK 与工具链**：安装 Qt 6.10.3 wasm（emsdk、qt-cmake wasm 工具链），
   确认所需模块（Quick、QuickControls2、QuickLayouts、QuickEffects、Svg、
   Network、Sql、Concurrent）在 wasm 包中存在。
2. **裁剪 prism**：WASM 构建关闭 SystemTray/Widgets；`App.h` 托盘接口条件编译；
   确认 DWM/Mica/NativeWindow 的 Win32 代码全部被 `Q_OS_WIN` 排除。
3. **线程模型**：二选一
   - 单线程 wasm：把 ConfigManager 的 `QtConcurrent` 持久化改为单线程/延迟写入；
   - 多线程 wasm：启用 pthreads + SharedArrayBuffer，需要 COOP/COEP 响应头，
     部署复杂度更高。
4. **Rust 侧**：`build.rs` 按目标平台条件化链接库与 CMake 参数；crate 增加
   `wasm32-unknown-emscripten` 目标验证；`cxx-qt` 的 moc/生成器在宿主与目标之间
   的路径需实测。
5. **CI**：新增 wasm job（emsdk + Qt wasm），构建 `prism` 与 Rust 宿主静态库/
   可执行产物；浏览器端运行验收仍需单独设计（本机规则禁止浏览器自动化）。
6. **验收边界**：窗口壳、Mica/DWM、托盘、单实例 IPC、SQLite 文件、更新器安装
   等 Windows/桌面能力在 WASM 下要么裁掉，要么替换实现。Rust 宿主的“同一套
   API”在 WASM 上只能是子集。

## 四、工作量与建议

- 预估：**2–4 周**（不含浏览器端运行验收），主要成本在 Qt wasm 工具链、prism
  裁剪与线程模型改造；风险最高的是 `Concurrent`/`Sql`/`QuickEffects` 的 wasm
  可用性，以及 cxx-qt 的 wasm 交叉编译。
- 建议先做一个 **spike**：用 Qt wasm SDK 只编译一个最小 Qt Quick 窗口 +
  cxx-qt 的 hello-world，验证工具链；再决定是否进入 prism 裁剪阶段。
- 不建议在 `cpp/` 接入 wasm 前先改 Rust 宿主 API；否则会重复返工。

## 五、未验证项

- Qt 6.10.3 wasm 包内各模块的实际可用性；
- cxx-qt 0.10 对 `wasm32-unknown-emscripten` 的真实构建结果；
- QtConcurrent/Sql 在单线程 wasm 下的运行行为；
- 浏览器端 QML 渲染与 PrismQML 组件兼容性。
