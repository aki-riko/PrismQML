# Rust 宿主 WASM 平台文档（prism-host 编译到浏览器）

> 结论先行：`rust/prism-host` crate（含 cxx-qt 桥接与 `prism` C++ 静态库）已能
> 编译出浏览器可运行的示例：Rust 侧全程用类型化门面 API 创建 `prism::App`、
> 设置主题、创建 `Bar` 窗口、注册两个页面并 `navigate_to`，控制台输出
> `RUST_HOST_WASM check=... result=OK`。Rust 侧是独立 wasm-only staticlib crate
> `rust/prism-host/wasm/`（`prism_host_wasm_demo`），最终链接由
> `examples/wasm-demo/` CMake 工程经 `qt-cmake` 完成（路线 (b)，见第一节）。
> 依据：仓库源码、cxx-qt/qt-build-utils 0.10.0 源码、Corrosion v0.5.2 源码、
> 探针评估文档 `docs/rust-host-wasm-assessment.md`，以及工作流
> `.github/workflows/rust-host-wasm.yml`（CI run 号见第六节）。

## 一、路线选择与理由（wasm-only crate + CMake 终链，路线 (b)）

候选路线（前两条已定案）：

1. **路线 (a)**：`rust/prism-host/build.rs` 增加 emscripten CMake 分支，
   `cargo build --target wasm32-unknown-emscripten --example wasm_demo`
   由 cargo+emcc 直接终链。
2. **路线 (b)（已定案）**：仿探针 `rust/prism-wasm-probe/prism-link/`——
   Rust 示例只编成 **staticlib**，最终链接交给
   `rust/prism-host/examples/wasm-demo/CMakeLists.txt`：`qt-cmake` 配置 +
   `add_subdirectory(cpp)` + `cxx_qt_import_crate`（Corrosion）+
   `qt_add_executable` + `qt_import_qml_plugins`/`qt_import_plugins` +
   `prism_wasm_drop_unused_controls_styles`。
3. **(b) 内的载体（已定案）**：staticlib 由独立 crate `rust/prism-host/wasm/`
   承载（`[lib] crate-type = ["staticlib"]`），不用 prism-host 的
   `[[example]]`——Corrosion v0.5.2 的 kind 筛选见下文。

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
  故示例 crate 包名与 lib 名都用下划线形式 `prism_host_wasm_demo`，
  `CRATES prism_host_wasm_demo`，链接目标同名；
- `prism` 目标的 `INTERFACE --pre-js=wasm/prism_idbfs_pre.js -lidbfs.js`
  （`cpp/CMakeLists.txt`）随 `add_subdirectory` 传播到 `wasm_demo`。

**为什么载体必须是独立 crate（Corrosion v0.5.2 源码核实，CI run 49401196068
实测互证）**：

- cxx-qt-cmake 0.10.0 锁定 Corrosion `GIT_TAG v0.5.2`
  （`/tmp/cxxqt-cmake-010/CMakeLists.txt`）；
- v0.5.2 的导入筛选（`CorrosionGenerator.cmake`/native generator 双路径一致）
  按 `cargo metadata` 的 target kind 过滤：kind 含 staticlib/cdylib → 库目标、
  含 bin → 可执行、**else 忽略**——example 与 rlib lib 都被丢弃。CI 只导入
  7 个 bin、`corrosion_set_env_vars(prism-host ...)` 报无此 TARGET，即此规则；
- `OVERRIDE_CRATE_TYPE` 是 v0.6.0+ 才有的（`git log -S` 引入于 9628947/bc5cbb2，
  v0.5.2 全仓 grep 零命中），不能靠 CMake 侧把 example 改成 staticlib；
- v0.5.2 的 `_add_cargo_build` 对 staticlib/cdylib 只跑 `cargo rustc --lib`，
  **不传 `--crate-type`**（v0.6.1 才在 Rust≥1.64 传）——crate type 完全由
  manifest 决定，所以新 crate 必须自带 `[lib] crate-type = ["staticlib"]`
  （cxxqt-min 正是如此，prism-link 才能跑通）。

prism-host 生成物进终链的机制（cxx-qt-build 0.10 依赖机制）：

- prism-host 设 `[package] links = "prism_host"`，build.rs 以
  `builder.build().export()` 导出 Interface（manifest.json 写入 Corrosion 的
  cargo target 目录 `<target>/cxxqt/crates/prism-host/`，并打印
  `CXX_QT_MANIFEST_PATH=`）；
- 示例 crate 的 build.rs 经 `Dependency::find_all()` 收集
  `DEP_PRISM_HOST_CXX_QT_MANIFEST_PATH`，把 prism-host 的 qrc/moc/bridge
  初始化器编进**自己的**归档并以 `+whole-archive` 链接
  （`cxx-qt-call-init-crate_prism_host`）；
- prism-host build.rs 的 `rustc-link-lib=static=prism` 指令随
  `DEP_PRISM_HOST` 传播给示例 crate 的 cxx-qt-build cc_builder，终链由此
  拉入 libprism.a；`--pre-js`/`-lidbfs.js` 走 CMake `prism` 目标
  INTERFACE（cpp/ 子工程）。
- 「下游依赖的 build-script 静态库不进本 crate 归档」是本设计的核心事实：
  示例 crate 的 staticlib 只包含**它自己** build.rs 编译的对象，因此 demo 页
  qrc 必须放在示例 crate 的 build.rs 里（原先放 prism-host 时 Corrosion 根本没
  导入 prism-host，qrc 无人消费）。

Qt/Emscripten 版本组合继续复用探针工作流固化的 6.10.3 + 4.0.7。

wasm 异常模型证据链（run 49414192538 `undefined symbol: __cpp_exception` 的
定性，rustc 1.96 / LLVM 21.x / emscripten 4.0.7 源码核实）：

- rustc 1.96.0 的 `wasm32-unknown-emscripten`：target spec
  `panic_strategy: PanicStrategy::Unwind`（`spec/targets/wasm32_unknown_emscripten.rs`），
  `rustc --print cfg` 输出 `panic="unwind"`；选项 `emscripten_wasm_eh` 默认
  **true**（`rustc_session/src/options.rs:2356`）→ `wants_wasm_eh()` 为真 →
  codegen 用 native wasm EH：personality `__gxx_wasm_personality_v0`
  （`rustc_codegen_llvm/src/context.rs:866-871`）、`-wasm-enable-eh=false`、
  feature `+exception-handling`（`rustc_codegen_llvm/src/llvm_util.rs:105-113,628`）；
- emscripten 4.0.7 默认：`WASM_EXCEPTIONS = false`（`src/settings_internal.js:193`）、
  `DISABLE_EXCEPTION_CATCHING = 1`（`src/settings.js:708`）→ 默认走 JS-based
  EH，`-fwasm-exceptions` 才切到 wasm EH（`tools/building.py:284-291` 的
  `-mllvm -wasm-enable-eh -exception-model=wasm`）；`__cpp_exception` tag 在
  JS 侧 `libcore.js:2201` 定义（动态链接）、静态链接时由 LLVM
  `WasmException::endModule` 在模块内定义（LLVM `WebAssemblyAsmPrinter.cpp:253-258`
  注释）；
- LLVM 21.x `WebAssemblyTargetMachine.cpp:162-167`：ExceptionModel 只在
  `-wasm-enable-eh`/`-enable-emscripten-cxx-exceptions` 开启时升级为 Wasm，
  否则 None（landing pad 被 LowerInvoke 降级，不产生 tag 引用）。
  Rust CGU 引用 `__cpp_exception` 说明该 CGU 编译时 wasm EH 已开启
  （`-Cpanic=unwind` 下 `catch_unwind` 的 landing pad 需要它）；
- Qt 6.10.3 wasm 包与 prism-link 探针的 C++ 编译/链接都经 emcc（qt-cmake），
  emcc 给自己的链接默认带 C++ 标准库（libc++.a，含 `__cxa_throw`/personality/
  tag 定义），而本示例终链由 rustc 驱动 emcc：cc 只发裸
  `rustc-link-lib=static=<name>`，标准库与 prism 目标的 INTERFACE 都不随
  `rustc-link-lib=static=prism` 传播 → 显式链 `prism` 目标并补 `-lc++`
  （`examples/wasm-demo/CMakeLists.txt`，同 prism-link 终链模式）。

**审查修正（run 49414192538 失败行复核）**：最终链接是 CMake 的
`qt_add_executable(wasm_demo)` 经 **em++** 驱动的（失败行
`em++: error: '.../wasm-ld @...rsp' failed`），不是 rustc；em++ 链接 C++
程序时默认就带 libc++/libc++abi，「终链方不同导致没带 C++ 标准库」不成立，
`-lc++` 很可能不起作用。更合理的推断（未验证）：Rust CGU 用 native wasm EH
引用 `__cpp_exception` tag，而 emcc 在默认 `WASM_EXCEPTIONS=false` 下选的
libc++abi 变体不带 wasm EH、没有定义这个 tag——问题仍是 EH 模型没对齐。
prism-link 当时能链过去：它的 Rust 侧（cxxqt-min）只有一个 `#[cxx_qt::bridge]`
模块、无 `catch_unwind`/无显式 panic 设置（cxx/cxx-qt/cxx-qt-gen 源码均无
`catch_unwind`），landing pad 来源与 prism-host 的 `callbacks.rs:153` 不同。
诊断提交（99afb875）加 `-v` + `-Wl,--trace-symbol=__cpp_exception` +
`EMCC_DEBUG=1`，让同一轮 CI 直接给出证据。

**诊断结果与定案（run 49419741969 → 49424890891）**：链接参数原文末尾是
`'-lc++-noexcept', '-lc++abi-noexcept'`——emcc 按默认 `DISABLE_EXCEPTION_CATCHING`
选了 noexcept 版本的 libc++ 与 libc++abi，两者都不定义 tag；trace 显示
`__cpp_exception` 有两处引用：`prism_host-...-cgu.2.rcgu.o` 与
**`std-...-cgu.0.rcgu.o`**。先定案给 wasm_demo 终链加 `-fwasm-exceptions`
（run 49424890891 证实：链接改选 `-lc++-legacyexcept`/`-lc++abi-legacyexcept`，
trace 出现 `libc++-legacyexcept.a(directory_entry.o): definition of
__cpp_exception`，tag 已定义）。但随即暴露第二层：
`wasm-ld: error: libQt6BundledFreetype.a/libQt6Gui.a/libqjpeg.a: undefined
symbol: emscripten_longjmp`——Qt wasm binary 包的 C 库按 Emscripten JS-SjLj
编，引用 JS SjLj 的 `emscripten_longjmp`，而 `-fwasm-exceptions` 让 emcc 把
`SUPPORT_LONGJMP` 归一到 'wasm' 变体（`emcc.py:892-898`）、丢掉 JS SjLj 运行时。

**(a)/(b)/(c) 排查**（emscripten 4.0.7 / Qt 6.10 / rustc 1.96 源码与文档）：
- (a) `-sSUPPORT_LONGJMP=emscripten`：被 `emcc.py:866-867`
  `exit_with_error('SUPPORT_LONGJMP=emscripten is not compatible with
  -fwasm-exceptions')` 直接拦下，排除。
- (b) Qt wasm EH 变体：Qt 6.10/6.12 官方文档「Wasm exceptions are not
  supported by the binary builds」，源码构建才有 `-feature-wasm-exceptions`；
  aqt 装的 wasm_singlethread/multithread 都是 binary 包、不带 EH；且开 EH 时
  `QApplication::exec()` 不支持，与本示例以 `exec()` 收尾冲突。排除。
- (c) rustc stable 改 JS EH / panic=abort：`-Zemscripten-wasm-eh=false` 是
  unstable（需 nightly，排除）；整体 `-Cpanic=abort`（RUSTFLAGS，stable 可用）
  让 Rust CGU 不引用 tag——std 与 prism-host 都 abort、SjLj 保持 emscripten
  变体供 Qt C 库。

**最终方案（run 49428256708 通过）**：**去掉 `-fwasm-exceptions`，Rust 侧在
wasm 上改用 panic=abort**。在 `rust/prism-host/wasm/Cargo.toml` 写
`[profile.dev]`/`[profile.release] panic = "abort"`（本 crate 是独立 workspace
根、有自己的 Cargo.lock，profile 只对它生效，prism-host 的
Windows/Linux/Android/iOS 构建仍 panic=unwind）；不用 RUSTFLAGS（会作用整个
依赖图与构建脚本）。`catch_unwind` 在 wasm 上不再拦截 panic——回调 panic 直接
中止页面、不再被 `callbacks.rs` 截住记日志；其他平台行为不变。
C++ 侧继续用 emcc 默认选的 **noexcept 版 libc++/libc++abi**：Qt 的 C 库
（freetype/libpng/libjpeg）依赖 Emscripten JS-SjLj 的 `emscripten_longjmp`，
而 `-fwasm-exceptions` 会强制 `SUPPORT_LONGJMP=wasm`（`emcc.py:892-898`），
`emcc.py:866-867` 又拒绝 `-sSUPPORT_LONGJMP=emscripten` 与
`-fwasm-exceptions` 组合，故只能让 Rust 侧退让（panic=abort 不引用 wasm EH
tag）、链接保持 JS-SjLj 模型。run 49428256708：链接改用
`-lc++-noexcept`/`-lc++abi-noexcept`、`emscripten_longjmp` 不再报错、
`RUST_HOST_WASM result=OK`、wasm 原始大小 37805392 字节。

**tag 导入检查（workflow 步骤）**：链接通过只说明 `__cpp_exception` 被 GC 掉
或解析成导入项，不证明页面能实例化。构建步骤后用 emsdk 自带 node 读产物：
`WebAssembly.Module.imports/exports`，打印 kind 为 tag 的导入、名字含
`cpp_exception` 的导入、以及 tag 导出；有 tag/cpp_exception 导入就让该步失败
（`RUST_HOST_WASM tag_imports=fail`），没有则打印 `tag_imports=0`。一次性诊断
（CMake `-v`/`--trace-symbol`、workflow `EMCC_DEBUG=1`）随本方案删除。

prism-host 自身不设 `[lib]` 段：wasm 归档由独立 crate 产出，prism-host 的
lib 维持默认 rlib，build-all.yml Android/iOS 的 `libprism_host.rlib` artifact
与 `cargo rustc --lib --crate-type staticlib` 叠加构建行为不变
（`links` 键只作 cxx-qt-build 导出用，不改变其他平台行为）。

## 二、示例构成

- `rust/prism-host/wasm/`：wasm-only staticlib crate（`prism_host_wasm_demo`）。
  - `Cargo.toml`：包名=lib 名=下划线形式、`[lib] crate-type = ["staticlib"]`、
    path 依赖 `prism-host = { path = ".." }`、build-deps
    cxx-qt-build 0.10 + qt-build-utils 0.10；
  - `build.rs`：把 demo 页经 cxx-qt-build 的 `qrc_resources` 以显式 alias
    `qt/qml/PrismQML/wasm_demo/qml/pages/*.qml` 打进本 crate 的 qrc，再
    `CxxQtBuilder::new().qrc_resources(qrc).build()`（无自有 bridge，prism-host
    初始化器经依赖机制并入）；
  - `src/lib.rs`：示例主体。全程只用 `prism_host` 类型化门面
    （`App`/`Window`/`Theme`/`Skin`/`NavPosition`/`WindowType`）与 prism-host
    自带 shim（`pump_events`/`find_item`/`root_object`/`object_name`），不定义
    下游 QObject。检查顺序：App 构造（ConfigManager，MEMFS/IDBFS 持久化配置
    路径 `/home/web_user/rust_host_wasm.json`）、主题 API、`add_page` 索引、
    `show()` 后 `navigate_to(second)` 恰一次 `on_current_page_changed` 回调
    （C++ 内同步分发），该回调同时承载 exec 后的报告：`pump_events` 轮询两页
    懒加载完成、`mainWindow` 根对象名、`demo_ready`，汇总行
    `RUST_HOST_WASM check=overall result=OK`。入口是
    `#[no_mangle] pub extern "C" fn wasm_demo_main()`：setup 后经泄漏 App 指针
    调 `exec()` 收尾——wasm 上 exec() 经 `QEventDispatcherWasm::
    handleNonAsyncifyErrorCases` 的 `emscripten_set_main_loop(simulateInfiniteLoop=true)`
    抛 JS 异常交还浏览器，把 main 的调用栈从 exec 处截断（qtbase v6.10.3
    `qeventdispatcher_wasm.cpp:365-378`），**exec 之后不放任何检查**；桌面宿主
    上 exec() 返回，报告已由回调分发运行完毕。
- `rust/prism-host/examples/wasm-demo/`：wasm 终链工程（路线 (b)，见第一节）：
  - `cpp/main.cpp`：C++ 入口（staticlib 无 main），只调
    `extern "C" void wasm_demo_main()`；
  - `CMakeLists.txt`：cpp/ 子工程、`cxx_qt_import_crate` 导入
    `../../wasm/Cargo.toml`（`CRATES prism_host_wasm_demo`）、
    `qt_add_executable(wasm_demo cpp/main.cpp)`、
    `target_link_libraries(wasm_demo PRIVATE prism prism_host_wasm_demo)` +
    emscripten 下诊断 `target_link_options(wasm_demo PRIVATE "-v"
    "-Wl,--trace-symbol=__cpp_exception")`（run 49424890891 后定案：链接保持
    默认 Emscripten JS-SjLj EH 模型供 Qt C 库的 `emscripten_longjmp`，Rust 侧
    用 panic=abort 不引用 wasm EH tag，故终链不加 `-fwasm-exceptions`；
    诊断参数保留到确认 JS-SjLj 链接干净后再删）、双扫描根（demo QML 根明确
    拼写为 `../../qml/wasm_demo/qml`，曾用 `../qml` 解析到 examples/qml）、
    sqldrivers 强制导入、Controls 样式裁剪、
    `-DRUST_CXX_NO_EXCEPTIONS`。工作流以 `qt-cmake -S
    rust/prism-host/examples/wasm-demo -B .artifacts/wasm-demo/build
    -DCMAKE_BUILD_TYPE=Release -DQT_HOST_PATH=$QT_HOST
    -DPRISM_WASM_QMAKE=$QT_WASM/bin/qmake` 配置后 `cmake --build`。
- `rust/prism-host/qml/wasm_demo/qml/pages/RustHostWasm{Home,Second}.qml`：
  两个示例页面（含 `objectName` 与标记 Text）。它们位于 `rust/prism-host/qml/`，
  在 cpp qrc glob（`cpp/CMakeLists.txt` 只打包 `prismqml/PrismQML/**`）之外，
  由示例 crate 的 `build.rs` 打进它的 qrc。
- `rust/prism-host/build.rs`：emscripten CMake 分支（cpp/ 构建，Corrosion
  导入示例 crate 时随 path 依赖运行）+ shim/moc 编译 +
  `builder.build().export()`（配合 `[package] links` 导出 Interface）；
  demo 页 qrc 与 `[[example]] wasm_demo` 注册已随迁移移除。

## 三、验证边界（已验证 / 未验证）

已验证（源码与静态核对 + 本机 Windows `cargo check`）：

- cxx-qt 0.10 / qt-build-utils 0.10 API：`qrc_resources` 需要
  `QResource`/`QResourceFile`（`qt-build-utils::qrc.rs`），`QMAKE` 环境变量
  优先于 `Qt::qmake`；
- Corrosion v0.5.2（锁定版本）导入规则全链路核实：kind 筛选（staticlib/
  cdylib/bin 导入，example/rlib 忽略）、`CRATES` 按包名匹配、staticlib 构建
  只跑 `cargo rustc --lib`（crate type 来自 manifest）、`OVERRIDE_CRATE_TYPE`
  不存在（0.6.0+ 才有）；cxx-qt-build 0.10 依赖机制（`[package] links` +
  `Interface::export()` + `DEP_*_CXX_QT_MANIFEST_PATH` + `+whole-archive`）
  与 CxxQt.cmake 0.10 的导出目录/透传规则逐条核源码；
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
- 本机 `cargo check`（Windows，`QMAKE`/`QT_HOST_PATH` 指向本机 Qt 6.10.3
  msvc2022_64）：`rust/prism-host/wasm/`（含 prism-host path 依赖与 build.rs
  的 qrc/依赖发现）通过；`rust/prism-host` 回退后 `--lib --features selfcheck`
  通过（`links` 键与 export 不回归桌面目标）；
- 合同测试 `tests/tooling/test_rust_host_wasm_contract.py`（9 项，含新增的
  示例 crate staticlib/入口断言）与 `test_rust_host_line_limits.py`、
  `test_rust_host_link_contract.py`、`test_rust_host_ci_contract.py`、
  `test_rust_host_selfcheck_contract.py`、长函数清单四文件通过。

未验证（留给 CI 与用户手测）：

- wasm32-unknown-emscripten 真实编译与链接（本机无 emscripten）；
- `app.exec()` 在 wasm 上不返回已由源码证实（qtbase v6.10.3
  `qeventdispatcher_wasm.cpp:365-378`：非 asyncify 下 `ApplicationExec` 走
  `emscripten_set_main_loop(simulateInfiniteLoop=true)`，抛 JS 异常交还浏览器，
  main 的调用栈从 exec 处截断），示例的 exec 后检查已挪进
  `on_current_page_changed` 回调；回调分发在浏览器内的真实时序（含 16 ms
  懒加载定时器）由 CI 手测判定；
- Corrosion 对示例 crate 的导入名 `prism_host_wasm_demo` 与
  `corrosion_set_env_vars(prism_host_wasm_demo ...)` 的匹配（同 cxxqt-min
  已验证形态，但 prism-host 作为其依赖的导出/重编链路未经 Corrosion 实测），
  以 CI 首跑为准；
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
  `qtloader.js`/`qtlogo.svg`（Qt 6.6+ 在构建时写入 build 目录；缺失时页面
  因 qtlogo.svg 404 卡死——协调者问题 2）+ `build.log` + `errors.txt`
  （artifact `rust-host-wasm-demo`）。

### 浏览器实测三问题（协调者审查 97a93e1f 产物，2026-12-15）

协调者在浏览器打开 97a93e1f 的产物：页面不起、只显示 "Application exit
()"；控制台到 `check=report result=FAIL detail=report state missing`，随后
`QEventLoop::WaitForMoreEvents is not supported on the main thread without
asyncify` → `Aborted()`。

**问题 1（report state missing，已修）**：时序链——
`window.navigate_to(second)`（lib.rs）→ C++ `Window::navigateTo`
（cpp/src/WindowNavigation.cpp）末尾 `dispatchCurrentPageChanged(index)`
**同步**分发 → Rust 回调内 `run_report()` → `REPORT` take 为 None →
`report state missing`；而 `leak_report_app` 旧顺序在 `navigate_to` 之后才
执行。修法选 (A)「leak 提前到 navigate_to 之前」而非 (B)「标志位推迟到事件
循环」：wasm 上 `App::exec` 经 `emscripten_set_main_loop` 的 JS 异常截断
main 栈、exec 之后无载体运行报告；且回调内 `run_report` 自带
`pump_until_pages_found` 泵循环（`QCoreApplication::processEvents`），能驱动
页 1 的 16ms 懒加载定时器，无死锁。回调注册在 `show()` 之后、
`navigate_to` 之前不变。

**问题 2（WaitForMoreEvents/Aborted，取证中）**：
- `qFatal` 出处已核实：qtbase v6.10.3
  `src/corelib/kernel/qeventdispatcher_wasm.cpp` `processEventsWait()` 内
  `else if (flags & QEventLoop::WaitForMoreEvents) { qFatal("QEventLoop::WaitForMoreEvents is not supported on the main thread without asyncify"); }`
  （`qFatal` 即 abort → `Aborted()`）。`QCoreApplication::processEvents(AllEvents)`
  自身不含该 flag；实际触发者（`App::exec` 的 `m_app->exec()` 路径、
  `ConfigManager::waitForPersistence` 的 `QEventLoop::exec`、或 SqlListModel
  的 `q.exec()`）**未定位**——CMakeLists EMSCRIPTEN 块加了
  `target_link_options(wasm_demo PRIVATE "--profiling-funcs")` 诊断（注释
  标注定位后删），Aborted 回溯即可给出触发帧。
- artifact 补 `qtloader.js`/`qtlogo.svg`（上节）。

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

## 六、CI run 记录

| 提交 | run 号 | 结果 |
|------|--------|------|
| f919f49b 起系列 | 49380649807 | FAIL：cargo 直链丢 emscripten 符号（→ 路线 (b)） |
| a5b1910c / fbba8150 | 49401196068 | FAIL：Corrosion 只导入 bin（example 被忽略）+ QML 扫描根 `../qml` 解析错 |
| db9d93cc | 49414192538 | FAIL（末段链接）：qt-cmake 配置过、Corrosion 导入新 crate；`undefined symbol: __cpp_exception`（→ 显式链 prism + `-lc++`） |
| b97f61de / 99afb875 | 49419741969 | FAIL（同链接）：诊断证实 em++ 选 `-lc++-noexcept`/`-lc++abi-noexcept`（无 tag 定义），`__cpp_exception` 被 prism-host 与 std CGU 引用（→ `-fwasm-exceptions`） |
| effa3cb8 | 49424890891 | FAIL（第二层链接）：`-fwasm-exceptions` 生效（tag 已定义），但 Qt wasm C 库的 `emscripten_longjmp` undefined（SjLj 切 wasm 变体）；Build All/Windows 自检过（→ 去 `-fwasm-exceptions` + wasm panic=abort） |
| d65719a2 | 49428256708 | PASS：链接用 `-lc++-noexcept`/`-lc++abi-noexcept`、`emscripten_longjmp` 不报错、`RUST_HOST_WASM result=OK`、wasm 37805392 字节；但 `--trace-symbol` 显示 std CGU 仍 reference `__cpp_exception`（→ 加 tag 导入检查步 + 删诊断） |
| 97a93e1f | 49430786868 | PASS：tag_imports=0；但浏览器实测页面不起——`report state missing` + `WaitForMoreEvents`/`Aborted()`（→ 本轮三问题修复） |
| （本次） | （待回填） | （待回填） |