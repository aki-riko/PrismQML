# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
cmake_minimum_required(VERSION 3.24)
project(prism_host_wasm_demo LANGUAGES CXX)

# Final wasm link for the browser demo. The Rust example is imported as a
# staticlib by Corrosion below (`cxx_qt_import_crate` runs
# `cargo rustc --lib --crate-type=staticlib`); this project owns the final
# emcc link, because the Qt wasm packages' INTERFACE_LINK_OPTIONS
# (longjmp/embind/fetch symbols) only travel through the CMake path. Mirrors
# rust/prism-wasm-probe/prism-link/CMakeLists.txt.
# 浏览器示例的 wasm 终链工程。Rust 示例由下方 Corrosion 以 staticlib 导入
# （`cxx_qt_import_crate` 执行
# `cargo rustc --lib --crate-type=staticlib`）；终链归本工程，因为 Qt wasm
# 包的 INTERFACE_LINK_OPTIONS（longjmp/embind/fetch 符号）只经 CMake 路径
# 传播。仿 rust/prism-wasm-probe/prism-link/CMakeLists.txt。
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

# Corrosion imports the example crate; the staticlib crate-type comes from
# Cargo.toml ([[example]] crate-type = ["staticlib"]), so Corrosion runs
# `cargo rustc --lib --crate-type=staticlib` itself and the crate's build.rs
# produces the cxx-qt glue objects and the shim inside that step. The wasm Qt
# packages must be on CMAKE_PREFIX_PATH (qt-cmake does this) so the archive's
# Qt references resolve at final link.
# Corrosion 导入示例 crate；staticlib crate-type 来自 Cargo.toml
# （[[example]] crate-type = ["staticlib"]），Corrosion 自行执行
# `cargo rustc --lib --crate-type=staticlib`，crate 的 build.rs 在该步内产出
# cxx-qt 胶水对象与 shim。wasm Qt 包必须在 CMAKE_PREFIX_PATH（qt-cmake 已
# 设置），归档内的 Qt 引用才能在终链时解析。
cxx_qt_import_crate(
    MANIFEST_PATH "${CMAKE_CURRENT_SOURCE_DIR}/../../Cargo.toml"
    CRATES prism-host wasm_demo
    QMAKE "${PRISM_WASM_QMAKE}"
    LOCKED
    QT_MODULES
        Qt::Core Qt::Gui Qt::Qml Qt::Quick Qt::Svg Qt::Widgets
        Qt::Network Qt::Sql Qt::Concurrent Qt::QuickControls2
        Qt::QuickLayouts Qt::QuickEffects
)

qt_add_executable(wasm_demo)

# The example staticlib carries the demo entry (setup/exec/report) and links
# the cxx-qt glue plus the generated shim C++ through its own build.rs.
# 示例 staticlib 承载示例入口（setup/exec/报告），并经自身 build.rs 链接
# cxx-qt 胶水与生成的 shim C++。
target_link_libraries(wasm_demo PRIVATE prism-host_wasm_demo)

# WASM does not support exceptions; upstream disables them for Rust-generated
# C++ (same as the cxxqt-min probe).
# WASM 不支持异常; 上游对 Rust 生成的 C++ 关闭异常（同 cxxqt-min 探针）。
set(EMSCRIPTEN_CXX_FLAGS "${CMAKE_CXX_FLAGS}")
list(APPEND EMSCRIPTEN_CXX_FLAGS "-DRUST_CXX_NO_EXCEPTIONS")
corrosion_set_env_vars(prism-host "CXXFLAGS=${EMSCRIPTEN_CXX_FLAGS}")

# Static Qt: import QML plugins from the QML files, and force the SQL driver
# plugin into the link (same coverage rule as prism-link).
# Static Qt: 按 QML 文件导入 QML 插件, 并强制把 SQL 驱动插件拉进链接
# （与 prism-link 相同的覆盖规则）。
#
# qt_import_qml_plugins only scans the target's SOURCE_DIR by default. The
# demo pages ship as a qrc (build.rs qrc_resources), so add the demo QML root
# plus the PrismQML component root; otherwise the QtQuick plugin set is never
# imported.
# qt_import_qml_plugins 默认只扫描目标 SOURCE_DIR; demo 页面经 qrc 打包
# （build.rs qrc_resources），因此加上 demo QML 根与 PrismQML 组件根，否则
# QtQuick 插件集不会被导入。
set_target_properties(wasm_demo PROPERTIES
    QT_QML_IMPORT_SCANNER_EXTRA_ROOT_PATHS
    "${CMAKE_CURRENT_SOURCE_DIR}/../qml;${CMAKE_CURRENT_SOURCE_DIR}/../../../../prismqml/PrismQML"
)
qt_import_qml_plugins(wasm_demo)
qt_import_plugins(wasm_demo INCLUDE_BY_TYPE sqldrivers)

# Productized wasm helper: drop non-Basic Controls style plugins after the
# explicit qt_import_qml_plugins call (the Qt finalizer then skips import).
# 产品化的 wasm 辅助函数: 在显式 qt_import_qml_plugins 之后移除 Basic 之外
# 的 Controls 样式插件(Qt finalizer 随后会跳过重复导入)。
prism_wasm_drop_unused_controls_styles(wasm_demo)