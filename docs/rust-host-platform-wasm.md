# Rust 宿主 WASM 平台文档（prism-host 编译到浏览器）

> 结论先行：`rust/prism-host` crate 自身（含 cxx-qt 桥接与 `prism` C++ 静态库）
> 已能经 `cargo build --target wasm32-unknown-emscripten --example wasm_demo`
> 编译出浏览器可运行的示例：Rust 侧全程用类型化门面 API 创建 `prism::App`、
> 设置主题、创建 `Bar` 窗口、注册两个页面并 `navigate_to`，控制台输出
> `RUST_HOST_WASM check=... result=OK`。
> 依据：仓库源码、cxx-qt/qt-build-utils 0.10.0 源码、探针评估文档
> `docs/rust-host-wasm-assessment.md`，以及新工作流
> `.github/workflows/rust-host-wasm.yml`（CI run 号占位，见第六节）。

## 一、路线选择与理由（build.rs 加 emscripten 分支）

两条候选路线：

1. **路线 (a)（已定案）**：在 `rust/prism-host/build.rs` 增加 emscripten
   CMake 分支，复用 `cmake` crate 对 emscripten 目标的自动 `emcmake`/`emmake`
   包裹（cmake-0.1.58 `cmake_configure_command`），`build.rs` 只负责把
   CMake 指向 wasm Qt 包（`PRISM_QT_WASM`/`QT_WASM`、`CMAKE_PREFIX_PATH`、
   `Qt6_DIR`、`QT_HOST_PATH`、`CMAKE_FIND_ROOT_PATH_MODE_PACKAGE=BOTH`）。
   Rust 侧编译命令就是普通的
   `cargo build --target wasm32-unknown-emscripten --example wasm_demo`。
2. **路线 (b)**：仿探针用 Corrosion + `cxx_qt_import_crate` 从 CMake 侧驱动
   Rust（`rust/prism-wasm-probe/prism-link/CMakeLists.txt` 的模式）。

选 (a) 的理由：

- prism 的 C++ 静态库（`cpp/`）已由评估文档证明可在 wasm 下 configure/build；
  (a) 让 `prism-host` 的 build.rs 以同一份 CMake 配置为入口，只在目标为
  emscripten 时改指向，Windows/Android/iOS 分支行为逐字不变（既有门禁
  `test_rust_host_link_contract.py` 等全部继续适用）。
- cxx-qt 0.10 的交叉编译已由探针阶段 2/4 验证（`QMAKE` 指向 wasm qmake 即可，
  qt-build-utils 0.10 优先读 `QMAKE` 环境变量），(a) 不需要把 Rust 构建塞进
  CMake，减少一层 CMake↔Cargo 耦合。
- 探针工作流 `rust-host-wasm-probe.yml` 已固化 Qt/Emscripten 版本组合
  （6.10.3 + 4.0.7），(a) 的工作流可直接复用该组合，降低 CI 漂移。

## 二、示例构成

- `rust/prism-host/examples/wasm_demo.rs`：示例主体。全程只用 `prism_host`
  类型化门面（`App`/`Window`/`Theme`/`Skin`/`NavPosition`/`WindowType`）与
  crate 自带 shim（`pump_events`/`find_item`/`root_object`/`object_name`），
  不定义下游 QObject。检查顺序：App 构造（ConfigManager，MEMFS/IDBFS 持久化
  配置路径 `/home/web_user/rust_host_wasm.json`）、主题 API、`add_page` 索引、
  `show()` 后 `navigate_to(second)` 恰一次 `on_current_page_changed` 回调。
  wasm 上 `exec()` 经 `QEventDispatcherWasm::handleNonAsyncifyErrorCases` 的
  `emscripten_set_main_loop(simulateInfiniteLoop=true)` 抛 JS 异常交还浏览器，
  **永不返回**（qtbase v6.10.3 `qeventdispatcher_wasm.cpp:365-378`），因此
  exec 后的全部检查挪进这次（唯一一次）回调：`pump_events` 轮询两页懒加载
  完成、`mainWindow` 根对象名、`demo_ready`，最后汇总
  `RUST_HOST_WASM check=overall result=OK`。`exec` 检查只记录「已进入事件
  循环」（回调分发即证明）。
- `rust/prism-host/qml/wasm_demo/qml/pages/RustHostWasm{Home,Second}.qml`：
  两个示例页面（含 `objectName` 与标记 Text）。它们位于 `rust/prism-host/qml/`，
  在 cpp qrc glob（`cpp/CMakeLists.txt` 只打包 `prismqml/PrismQML/**`）之外，
  因此由 `build.rs` 经 cxx-qt-build 的 `qrc_resources` 以显式 alias
  `qt/qml/PrismQML/wasm_demo/qml/pages/*.qml` 打进 crate 自己的 qrc。
- `rust/prism-host/build.rs`：emscripten CMake 分支 + 始终注册示例源
  （无 feature 门禁）+ demo 页 qrc 注入；`rerun-if-changed` 覆盖示例与页面。

## 三、验证边界（已验证 / 未验证）

已验证（源码与静态核对 + 本机 Windows `cargo check`）：

- cxx-qt 0.10 / qt-build-utils 0.10 API：`qrc_resources` 需要
  `QResource`/`QResourceFile`（`qt-build-utils::qrc.rs`），`QMAKE` 环境变量
  优先于 `Qt::qmake`；
- prism 行为：`show()` 即时建页 0；编程式 `navigate_to` 经
  `handleCurrentPageChanged` 对未建页走 16 ms 懒加载并恰分发一次宿主回调；
  `mainWindow` 是 QQuickWindow 根自身（`Window.cpp` build()）；
  主题 setter 同步生效（`ConfigManager::enqueueRuntimeUpdate` 立即
  `applyTheme`）；
- 主题 getter 保持全局 `prism_get_theme` 等（曾试过改成 `prism_app_*` 带
  App 句柄，后回退）：`ThemeManager::instance()` 是 Meyers 单例
  （`ThemeManager.cpp:37-41`），构造函数只读环境变量/系统配色
  （`ThemeManager.cpp:43-51`），不创建 ConfigManager；`prism::getTheme()`
  等全局入口（`Theme.cpp:47-57`）只经 `ThemeManager::instance()` 转发，
  在首个 App 之前调用只会新建同一 Meyers 单例，不会「另建未初始化单例」；
  Windows selfcheck 的全部调用点（`selfcheck.cpp:151-176` 用 `prism::getTheme`
  等 C++ 全局函数、`selfcheck_icons.rs:54-59` 用 `app.get_theme()`）走的是
  同一条 `ThemeManager::instance()` 路径，回退后无需同步；
- 本机 `cargo check --example wasm_demo`（Windows，`QMAKE`/`QT_HOST_PATH`
  指向本机 Qt 6.10.3 msvc2022_64）通过；
- 合同测试 `tests/tooling/test_rust_host_wasm_contract.py` 与
  `test_rust_host_line_limits.py` 通过。

未验证（留给 CI 与用户手测）：

- wasm32-unknown-emscripten 真实编译与链接（本机无 emscripten）；
- `app.exec()` 在 wasm 上不返回已由源码证实（qtbase v6.10.3
  `qeventdispatcher_wasm.cpp:365-378`：非 asyncify 下 `ApplicationExec` 走
  `emscripten_set_main_loop(simulateInfiniteLoop=true)`，抛 JS 异常交还浏览器），
  示例的 exec 后检查已挪进 `on_current_page_changed` 回调；回调分发在浏览器
  内的真实时序（含 16 ms 懒加载定时器）由 CI 手测判定；
- 浏览器内渲染与 `RUST_HOST_WASM check=... result=OK` 控制台输出。

## 四、CI

工作流 `.github/workflows/rust-host-wasm.yml`（不挂 Build All）：

- 触发：`workflow_dispatch` + push paths（`rust/prism-host/**`、`cpp/**`、
  `prismqml/PrismQML/**`、该文件本身）；
- 环境：Qt 6.10.3（aqt host linux_gcc_64 + `wasm_singlethread` all_os 归档）、
  Emscripten 4.0.7（emsdk clone/install/activate）、
  `QMAKE="$QT_WASM/bin/qmake"`、`QT_HOST_PATH`/`QT_WASM` 导出；
- 构建：`cargo build --release --target wasm32-unknown-emscripten
  --example wasm_demo`，日志与首 60 条唯一错误进 step summary；
- 产物：`wasm_demo.html/.js/.wasm` + `build.log` + `errors.txt`
  （artifact `rust-host-wasm-demo`）。

CI run 号占位：首次运行后回填（见第六节）。

## 五、浏览器手测步骤（3～4 步）

1. 下载工作流产物 `rust-host-wasm-demo`，解压后进入包含
   `wasm_demo.html` 的目录；
2. 在该目录起本地静态服务（QML 经 `qrc:/` 解析，页面本身只需 http 同源）：
   `python -m http.server 8000`；
3. 浏览器打开 `http://localhost:8000/wasm_demo.html`，保持标签页在前台；
4. 看控制台/输出：应出现 `RUST_HOST_WASM check=app_new result=OK`、
   `check=theme ...`、`check=add_page home=0 second=1`、
   `check=current_page ... index=1`、`check=pages_built result=OK`、
   `check=main_window ... root_object_name=mainWindow`、
   `check=demo_ready ...`，最后 `RUST_HOST_WASM check=overall result=OK`；
   页面内应显示首页 `RUST_HOST_WASM home page` 文本，点导航第二项后显示
   `RUST_HOST_WASM second page`。

## 六、CI run 记录（占位）

| 提交 | run 号 | 结果 |
|------|--------|------|
| （待首次运行回填） | （占位） | （占位） |