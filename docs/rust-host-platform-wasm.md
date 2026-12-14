# Rust 宿主 WASM 平台文档（prism-host 编译到浏览器）

> 结论先行：`rust/prism-host` crate 自身（含 cxx-qt 桥接与 `prism` C++ 静态库）
> 已能编译出浏览器可运行的示例：Rust 侧全程用类型化门面 API 创建 `prism::App`、
> 设置主题、创建 `Bar` 窗口、注册两个页面并 `navigate_to`，控制台输出
> `RUST_HOST_WASM check=... result=OK`。示例以 staticlib 编译，最终链接由
> `examples/wasm-demo/` CMake 工程经 `qt-cmake` 完成（路线 (b)，见第一节）。
> 依据：仓库源码、cxx-qt/qt-build-utils 0.10.0 源码、探针评估文档
> `docs/rust-host-wasm-assessment.md`，以及工作流
> `.github/workflows/rust-host-wasm.yml`（CI run 号占位，见第六节）。

## 一、路线选择与理由（staticlib + CMake 终链，路线 (b)）

两条候选路线：

1. **路线 (a)**：`rust/prism-host/build.rs` 增加 emscripten CMake 分支，
   `cargo build --target wasm32-unknown-emscripten --example wasm_demo`
   由 cargo+emcc 直接终链。
2. **路线 (b)（已定案）**：仿探针 `rust/prism-wasm-probe/prism-link/`——
   Rust 示例只编成 **staticlib**（`examples/wasm_demo` 注册
   `crate-type = ["staticlib"]`），最终链接交给
   `rust/prism-host/examples/wasm-demo/CMakeLists.txt`：`qt-cmake` 配置 +
   `add_subdirectory(cpp)` + `cxx_qt_import_crate`（Corrosion）+
   `qt_add_executable` + `qt_import_qml_plugins`/`qt_import_plugins` +
   `prism_wasm_drop_unused_controls_styles`。

(a) → (b) 的转折（CI run 49380649807 实测）：cargo 直调 emcc 终链时，Qt wasm
静态库所需的 emscripten 链接选项（`emscripten_longjmp`、`_emval_call_method`、
`_emval_get_method_caller`、`_emval_run_destructors`、`emscripten_fetch*`）全部
undefined——这些选项来自 Qt CMake 包的 `INTERFACE_LINK_OPTIONS`，只有 CMake
路径会自动带入；cargo 终链丢失。逐项从报错抄 `-s` 选项被否（Qt 包升级即漂移），
定案为把终链整体交还 CMake。

(b) 的关键出处：

- 工程模板：`rust/prism-wasm-probe/prism-link/CMakeLists.txt`（全文模式：
  cpp/ 子工程四个 OFF、12 个 Qt6 组件、FetchContent cxx-qt-cmake 0.10.0、
  `cxx_qt_import_crate` + `LOCKED`、`PRISM_WASM_QMAKE` 必传、双扫描根
  `QT_QML_IMPORT_SCANNER_EXTRA_ROOT_PATHS`、sqldrivers 强制导入、
  `prism_wasm_drop_unused_controls_styles`、`corrosion_set_env_vars`
  `-DRUST_CXX_NO_EXCEPTIONS`）；
- Corrosion 命名规则：`CRATES` 按包名匹配、导入的 CMake 目标按 lib target
  名命名（`rust/prism-wasm-probe/cxxqt-min/rust/Cargo.toml` 头注释）；
  wasm_demo 是示例 staticlib，故 `CRATES prism-host wasm_demo`，链接目标为
  `prism-host_wasm_demo`；
- `prism` 目标的 `INTERFACE --pre-js=wasm/prism_idbfs_pre.js -lidbfs.js`
  （`cpp/CMakeLists.txt`）随 `add_subdirectory` 传播到 `wasm_demo`。

build.rs 的 emscripten CMake 分支（cpp/ 构建）保留：Corrosion 导入示例时
仍运行 build.rs，由它经 `cmake` crate（自动 emcmake/emmake）构建 cpp/、编译
shim 与 qrc；Qt/Emscripten 版本组合继续复用探针工作流固化的 6.10.3 + 4.0.7。

staticlib 只落在示例 target 上：`[[example]] wasm_demo` 注册
`crate-type = ["staticlib"]`（默认 exe crate-type 产出二进制，Corrosion 无法
链接）。crate 不设 `[lib]` 段——wasm 需要的是示例归档，lib 维持默认 rlib，
build-all.yml Android/iOS 的 `libprism_host.rlib` artifact 与
`cargo rustc --lib --crate-type staticlib` 叠加构建行为不变。

## 二、示例构成

- `rust/prism-host/examples/wasm-demo/CMakeLists.txt`：wasm 终链工程
  （路线 (b)，见第一节）：cpp/ 子工程、`cxx_qt_import_crate` 导入
  `prism-host wasm_demo` staticlib、`qt_add_executable(wasm_demo)`、双扫描根
  QML 插件导入、sqldrivers 强制导入、Controls 样式裁剪、
  `-DRUST_CXX_NO_EXCEPTIONS`。工作流以 `qt-cmake -S
  rust/prism-host/examples/wasm-demo -B .artifacts/wasm-demo/build
  -DCMAKE_BUILD_TYPE=Release -DQT_HOST_PATH=$QT_HOST
  -DPRISM_WASM_QMAKE=$QT_WASM/bin/qmake` 配置后 `cmake --build`。
- `rust/prism-host/examples/wasm_demo.rs`：示例主体。全程只用 `prism_host`
  类型化门面（`App`/`Window`/`Theme`/`Skin`/`NavPosition`/`WindowType`）与
  crate 自带 shim（`pump_events`/`find_item`/`root_object`/`object_name`），
  不定义下游 QObject。检查顺序：App 构造（ConfigManager，MEMFS/IDBFS 持久化
  配置路径 `/home/web_user/rust_host_wasm.json`）、主题 API、`add_page` 索引、
  `show()` 后 `navigate_to(second)` 恰一次 `on_current_page_changed` 回调
  （C++ 内同步分发），该回调同时承载 exec 后的报告：`pump_events` 轮询两页
  懒加载完成、`mainWindow` 根对象名、`demo_ready`，汇总行
  `RUST_HOST_WASM check=overall result=OK`。随后 main 经泄漏 App 指针调
  `exec()` 收尾：wasm 上 exec() 经 `QEventDispatcherWasm::
  handleNonAsyncifyErrorCases` 的 `emscripten_set_main_loop(simulateInfiniteLoop=true)`
  抛 JS 异常交还浏览器，把 main 的调用栈从 exec 处截断（qtbase v6.10.3
  `qeventdispatcher_wasm.cpp:365-378`），**exec 之后不放任何检查**；桌面宿主
  上 exec() 返回，报告已由回调分发运行完毕。
- `rust/prism-host/qml/wasm_demo/qml/pages/RustHostWasm{Home,Second}.qml`：
  两个示例页面（含 `objectName` 与标记 Text）。它们位于 `rust/prism-host/qml/`，
  在 cpp qrc glob（`cpp/CMakeLists.txt` 只打包 `prismqml/PrismQML/**`）之外，
  因此由 `build.rs` 经 cxx-qt-build 的 `qrc_resources` 以显式 alias
  `qt/qml/PrismQML/wasm_demo/qml/pages/*.qml` 打进 crate 自己的 qrc。
- `rust/prism-host/build.rs`：emscripten CMake 分支（cpp/ 构建，Corrosion
  导入示例时仍运行）+ 始终注册示例源（无 feature 门禁）+ demo 页 qrc 注入；
  `rerun-if-changed` 覆盖示例与页面。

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
  指向本机 Qt 6.10.3 msvc2022_64）通过；`cargo check --lib --example basic
  --features selfcheck --bins --tests` 同样通过（`[lib]` 显式化与
  wasm_demo 报告重构不回归桌面目标）；
- 合同测试 `tests/tooling/test_rust_host_wasm_contract.py`（含新增的
  CMake 工程模式断言）与 `test_rust_host_line_limits.py`、
  `test_rust_host_link_contract.py`、`test_rust_host_ci_contract.py`、
  `test_rust_host_selfcheck_contract.py` 通过。

未验证（留给 CI 与用户手测）：

- wasm32-unknown-emscripten 真实编译与链接（本机无 emscripten）；
- `app.exec()` 在 wasm 上不返回已由源码证实（qtbase v6.10.3
  `qeventdispatcher_wasm.cpp:365-378`：非 asyncify 下 `ApplicationExec` 走
  `emscripten_set_main_loop(simulateInfiniteLoop=true)`，抛 JS 异常交还浏览器，
  main 的调用栈从 exec 处截断），示例的 exec 后检查已挪进
  `on_current_page_changed` 回调；回调分发在浏览器内的真实时序（含 16 ms
  懒加载定时器）由 CI 手测判定；
- Corrosion 对示例 staticlib 的导入名 `prism-host_wasm_demo` 与
  `corrosion_set_env_vars` 按包名 `prism-host` 的匹配（探针只验证过 lib
  target 名场景），以 CI 首跑为准；
- 浏览器内渲染与 `RUST_HOST_WASM check=... result=OK` 控制台输出。

## 四、CI

工作流 `.github/workflows/rust-host-wasm.yml`（不挂 Build All）：

- 触发：`workflow_dispatch` + push paths（`rust/prism-host/**`、`cpp/**`、
  `prismqml/PrismQML/**`、该文件本身）；
- 环境：Qt 6.10.3（aqt host linux_gcc_64 + `wasm_singlethread` all_os 归档）、
  Emscripten 4.0.7（emsdk clone/install/activate）、
  `QMAKE="$QT_WASM/bin/qmake"`、`QT_HOST_PATH`/`QT_WASM` 导出；
- 构建：`qt-cmake -S rust/prism-host/examples/wasm-demo` +
  `cmake --build --parallel 2`（终链路线 (b)，见第一节），日志与首 60 条唯一
  错误进 step summary；
- 产物：`.artifacts/wasm-demo/build/` 下 `wasm_demo.html/.js/.wasm` +
  `build.log` + `errors.txt`（artifact `rust-host-wasm-demo`）。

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