# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
cmake_minimum_required(VERSION 3.24)
project(prism_host_wasm_demo LANGUAGES CXX)

# Final wasm link for the browser demo. The wasm-only staticlib crate
# (rust/prism-host/wasm) is imported by Corrosion below (`cxx_qt_import_crate`
# runs `cargo rustc --lib`; the staticlib crate-type comes from that crate's
# Cargo.toml); this project owns the final emcc link, because the Qt wasm
# packages' INTERFACE_LINK_OPTIONS (longjmp/embind/fetch symbols) only travel
# through the CMake path. Mirrors rust/prism-wasm-probe/prism-link.
# 浏览器示例的 wasm 终链工程。wasm-only staticlib crate（rust/prism-host/wasm）
# 由下方 Corrosion 导入（`cxx_qt_import_crate` 执行 `cargo rustc --lib`；
# staticlib crate-type 来自该 crate 的 Cargo.toml）；终链归本工程，因为 Qt wasm
# 包的 INTERFACE_LINK_OPTIONS（longjmp/embind/fetch 符号）只经 CMake 路径
# 传播。仿 rust/prism-wasm-probe/prism-link。
set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

# Rust always links against non-debug Windows runtime on *-msvc targets; keep
# the same guard as the cxxqt-min probe so this file also works off CI.
# MSVC 目标沿用 cxxqt-min 探针的运行时设置，便于非 CI 环境构建。
if(CMAKE_CXX_COMPILER_ID STREQUAL "MSVC")
    set(CMAKE_MSVC_RUNTIME_LIBRARY "MultiThreadedDLL")
endif()

set(Rust_CARGO_TARGET wasm32-unknown-emscripten)
set(THREADS_PREFER_PTHREAD_FLAG ON)
find_package(Threads REQUIRED)

find_package(Qt6 REQUIRED COMPONENTS
    Core Gui Qml Quick Svg Widgets Network Sql Concurrent
    QuickControls2 QuickLayouts QuickEffects)

# cxx-qt-cmake defaults QMAKE to Qt::qmake (host Qt in cross builds); the
# caller must pass the target package's qmake. Same rule as prism-link.
# cxx-qt-cmake 默认 QMAKE 指向宿主 Qt; 调用方必须传目标包的 qmake。
if(NOT PRISM_WASM_QMAKE)
    message(FATAL_ERROR
        "PRISM_WASM_QMAKE is required (pass -DPRISM_WASM_QMAKE=<qt-wasm>/bin/qmake)")
endif()
message(STATUS "WASM demo QMAKE: ${PRISM_WASM_QMAKE}")

# Build the unmodified cpp/ tree as a subproject so the demo links the real
# prism static library, not a stub.
# 以子工程构建未修改的 cpp/, 使示例链接真实 prism 静态库而非桩。
set(PRISM_BUILD_DEMO OFF CACHE BOOL "" FORCE)
set(PRISM_BUILD_GALLERY OFF CACHE BOOL "" FORCE)
set(PRISM_BUILD_TESTS OFF CACHE BOOL "" FORCE)
set(PRISM_VERIFY_MOBILE OFF CACHE BOOL "" FORCE)
add_subdirectory(
    "${CMAKE_CURRENT_SOURCE_DIR}/../../../../cpp"
    "${CMAKE_CURRENT_BINARY_DIR}/prism")

include(FetchContent)
FetchContent_Declare(
    CxxQt
    GIT_REPOSITORY https://github.com/KDAB/cxx-qt-cmake.git
    GIT_TAG 0.10.0
)
FetchContent_MakeAvailable(CxxQt)

# Corrosion imports the wasm demo crate. Corrosion 0.5.x (pinned by
# cxx-qt-cmake 0.10.0) only imports targets whose cargo metadata kind is
# staticlib/cdylib/bin, and `cxx_qt_import_crate`'s CRATES matches the package
# name; that is why prism-host's example staticlib was never imported
# (run 49401196068) and why this crate carries `[lib] crate-type =
# ["staticlib"]` itself. The wasm Qt packages must be on CMAKE_PREFIX_PATH
# (qt-cmake does this) so the archive's Qt references resolve at final link.
# Corrosion 导入 wasm 示例 crate。Corrosion 0.5.x（cxx-qt-cmake 0.10.0 锁定）
# 只导入 cargo metadata kind 为 staticlib/cdylib/bin 的 target，且
# `cxx_qt_import_crate` 的 CRATES 按包名匹配；prism-host 的示例 staticlib
# 因此从未被导入（run 49401196068），本 crate 必须自带
# `[lib] crate-type = ["staticlib"]`。wasm Qt 包必须在 CMAKE_PREFIX_PATH
# （qt-cmake 已设置），归档内的 Qt 引用才能在终链时解析。
cxx_qt_import_crate(
    MANIFEST_PATH "${CMAKE_CURRENT_SOURCE_DIR}/../../wasm/Cargo.toml"
    CRATES prism_host_wasm_demo
    QMAKE "${PRISM_WASM_QMAKE}"
    LOCKED
    QT_MODULES
        Qt::Core Qt::Gui Qt::Qml Qt::Quick Qt::Svg Qt::Widgets
        Qt::Network Qt::Sql Qt::Concurrent Qt::QuickControls2
        Qt::QuickLayouts Qt::QuickEffects
)

# Entry lives in C++ (staticlibs have no main); everything else runs from the
# typed Rust facade inside `wasm_demo_main`.
# 入口在 C++（staticlib 无 main）; 其余全部经 staticlib 内 `wasm_demo_main`
# 的类型化 Rust 门面运行。
qt_add_executable(wasm_demo cpp/main.cpp)

# The demo staticlib carries the entry and the demo qrc. Its prism-host
# dependency compiles the shim/moc C++ through cc and links the `prism`
# archive, but cc emits those as bare `rustc-link-lib=static=<name>` lines:
# neither the CMake `prism` target's INTERFACE (emscripten `--pre-js`
# prism_idbfs_pre.js, `-lidbfs.js`) nor the emcc C++ stdlib travels with
# them, and the C++ main's references do too (run 49414192538: undefined
# `__cpp_exception`). Link the `prism` target explicitly and add the emcc
# C++ stdlib, like prism-link's final link does (prism target + Qt/cxx-qt
# staticlib; emcc provides the stdlib to its own links by default).
# 示例 staticlib 承载入口与 demo qrc。其 prism-host 依赖经 cc 编译 shim/moc
# C++ 并链接 `prism` 归档，但 cc 把它们发成裸 `rustc-link-lib=static=<name>`：
# CMake `prism` 目标的 INTERFACE（emscripten `--pre-js` prism_idbfs_pre.js、
# `-lidbfs.js`）与 emcc C++ 标准库都不随它们传播，C++ main 的引用同理
# （run 49414192538：undefined `__cpp_exception`）。显式链接 `prism` 目标并
# 补上 emcc C++ 标准库，与 prism-link 的终链做法一致（prism 目标 +
# Qt/cxx-qt staticlib；emcc 给自己的链接默认带标准库）。
target_link_libraries(wasm_demo PRIVATE
    prism
    prism_host_wasm_demo
)

if(EMSCRIPTEN)
    # The final link is driven by em++ (qt_add_executable). Qt's wasm binary
    # packages' C libraries (freetype/libpng/libjpeg) reference
    # `emscripten_longjmp` from the Emscripten JS-SjLj variant, and Qt is
    # built without exception support by default (doc.qt.io/qt-6.10/wasm.html:
    # Wasm exceptions are not in the binary builds; QApplication::exec() is
    # unsupported with EH enabled, which this demo's exec()-terminated entry
    # needs). So the link stays on the default JS-SjLj Emscripten EH model —
    # no `-fwasm-exceptions`, which would switch emcc to the wasm-SjLj variant
    # (SUPPORT_LONGJMP=wasm) and drop `emscripten_longjmp` (run 49424890891);
    # emcc.py also rejects `-sSUPPORT_LONGJMP=emscripten` together with
    # `-fwasm-exceptions` (emcc.py:866-867). The Rust side uses panic=abort
    # (wasm/Cargo.toml profiles) so its CGUs do not reference the wasm EH
    # `__cpp_exception` tag either; the C++ side keeps the noexcept libc++
    # variant that emcc picks by default.
    # 终链由 em++（qt_add_executable）驱动。Qt wasm binary 包的 C 库
    # （freetype/libpng/libjpeg）引用 Emscripten JS-SjLj 变体的
    # `emscripten_longjmp`，且 Qt 默认无异常支持（doc.qt.io/qt-6.10/wasm.html：
    # binary 包不含 Wasm exceptions；开 EH 时 QApplication::exec() 不支持，而
    # 本示例入口以 exec() 收尾）。故链接保持默认 JS-SjLj Emscripten EH 模型——
    # 不加 `-fwasm-exceptions`（它会让 emcc 把 SUPPORT_LONGJMP 归一到 wasm
    # 变体、丢掉 `emscripten_longjmp`，run 49424890891；emcc.py:866-867 也拒绝
    # `-sSUPPORT_LONGJMP=emscripten` 与 `-fwasm-exceptions` 组合）。Rust 侧用
    # panic=abort（wasm/Cargo.toml profiles）让 CGU 也不引用 wasm EH 的
    # `__cpp_exception` tag；C++ 侧继续用 emcc 默认选的 noexcept 版 libc++。

    # Diagnostic-only: named symbols in Aborted() backtraces. Remove once the
    # WaitForMoreEvents/Aborted path is pinned down (coordinator issue 2).
    # 仅诊断用：Aborted() 回溯带函数名。定位 WaitForMoreEvents/Aborted 路径
    # 后删除（协调者问题 2）。
    target_link_options(wasm_demo PRIVATE "--profiling-funcs")
endif()

# WASM does not support exceptions; upstream disables them for Rust-generated
# C++ (same as the cxxqt-min probe).
# WASM 不支持异常; 上游对 Rust 生成的 C++ 关闭异常（同 cxxqt-min 探针）。
set(EMSCRIPTEN_CXX_FLAGS "${CMAKE_CXX_FLAGS}")
list(APPEND EMSCRIPTEN_CXX_FLAGS "-DRUST_CXX_NO_EXCEPTIONS")
corrosion_set_env_vars(prism_host_wasm_demo "CXXFLAGS=${EMSCRIPTEN_CXX_FLAGS}")

# Static Qt: import QML plugins from the QML files, and force the SQL driver
# plugin into the link (same coverage rule as prism-link).
# Static Qt: 按 QML 文件导入 QML 插件, 并强制把 SQL 驱动插件拉进链接
# （与 prism-link 相同的覆盖规则）。
#
# qt_import_qml_plugins only scans the target's SOURCE_DIR by default. The
# demo pages ship as a qrc (wasm/build.rs qrc_resources), so add the demo QML
# root plus the PrismQML component root; otherwise the QtQuick plugin set is
# never imported.
# qt_import_qml_plugins 默认只扫描目标 SOURCE_DIR; demo 页面经 qrc 打包
# （wasm/build.rs qrc_resources），因此加上 demo QML 根与 PrismQML 组件根，
# 否则 QtQuick 插件集不会被导入。
set_target_properties(wasm_demo PROPERTIES
    QT_QML_IMPORT_SCANNER_EXTRA_ROOT_PATHS
    "${CMAKE_CURRENT_SOURCE_DIR}/../../qml/wasm_demo/qml;${CMAKE_CURRENT_SOURCE_DIR}/../../../../prismqml/PrismQML"
)
qt_import_qml_plugins(wasm_demo)
qt_import_plugins(wasm_demo INCLUDE_BY_TYPE sqldrivers)

# Productized wasm helper: drop non-Basic Controls style plugins after the
# explicit qt_import_qml_plugins call (the Qt finalizer then skips import).
# 产品化的 wasm 辅助函数: 在显式 qt_import_qml_plugins 之后移除 Basic 之外
# 的 Controls 样式插件(Qt finalizer 随后会跳过重复导入)。
prism_wasm_drop_unused_controls_styles(wasm_demo)