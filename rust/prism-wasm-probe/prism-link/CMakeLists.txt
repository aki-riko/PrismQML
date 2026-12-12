# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
cmake_minimum_required(VERSION 3.24)
project(prism_wasm_link_probe LANGUAGES CXX)

# Stage 4: link the real prism static library into a wasm executable.
# 阶段 4: 把真实的 prism 静态库链接进 wasm 可执行文件。
set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

set(Rust_CARGO_TARGET wasm32-unknown-emscripten)
set(THREADS_PREFER_PTHREAD_FLAG ON)
find_package(Threads REQUIRED)

find_package(Qt6 REQUIRED COMPONENTS
    Core Gui Qml Quick Svg Widgets Network Sql Concurrent
    QuickControls2 QuickLayouts QuickEffects)

# cxx-qt-cmake defaults QMAKE to Qt::qmake (host Qt in cross builds); the
# caller must pass the target package's qmake. Same rule as cxxqt-min.
# cxx-qt-cmake 默认 QMAKE 指向宿主 Qt; 调用方必须传目标包的 qmake。
if(NOT PRISM_WASM_QMAKE)
    message(FATAL_ERROR
        "PRISM_WASM_QMAKE is required (pass -DPRISM_WASM_QMAKE=<qt-wasm>/bin/qmake)")
endif()
message(STATUS "WASM link probe QMAKE: ${PRISM_WASM_QMAKE}")

# Build the unmodified cpp/ tree as a subproject so the probe links the real
# prism static library, not a stub.
# 以子工程构建未修改的 cpp/, 链接真实 prism 静态库而非桩。
set(PRISM_BUILD_DEMO OFF CACHE BOOL "" FORCE)
set(PRISM_BUILD_GALLERY OFF CACHE BOOL "" FORCE)
set(PRISM_BUILD_TESTS OFF CACHE BOOL "" FORCE)
set(PRISM_VERIFY_MOBILE OFF CACHE BOOL "" FORCE)
add_subdirectory(
    "${CMAKE_CURRENT_SOURCE_DIR}/../../../cpp"
    "${CMAKE_CURRENT_BINARY_DIR}/prism")

include(FetchContent)
FetchContent_Declare(
    CxxQt
    GIT_REPOSITORY https://github.com/KDAB/cxx-qt-cmake.git
    GIT_TAG 0.10.0
)
FetchContent_MakeAvailable(CxxQt)

# Reuse the validated cxx-qt crate so the link covers cxx-qt glue as well.
# 复用已验证的 cxx-qt crate, 使链接同时覆盖 cxx-qt 胶水。
cxx_qt_import_crate(
    MANIFEST_PATH "${CMAKE_CURRENT_SOURCE_DIR}/../cxxqt-min/rust/Cargo.toml"
    CRATES prism_wasm_cxxqt
    QMAKE "${PRISM_WASM_QMAKE}"
    LOCKED
    QT_MODULES Qt::Core Qt::Gui Qt::Qml Qt::Quick
)

cxx_qt_import_qml_module(prism_wasm_probe_qml_module
    URI "com.prismqml.wasm_probe"
    SOURCE_CRATE prism_wasm_cxxqt
)

qt_add_executable(prism_wasm_link_probe cpp/main.cpp)

target_link_libraries(prism_wasm_link_probe PRIVATE
    prism
    prism_wasm_probe_qml_module
)

# Static Qt: import QML plugins from the QML files, and force the SQL driver
# plugin into the link so sqlite coverage is real rather than assumed.
# 静态 Qt: 按 QML 文件导入 QML 插件, 并强制把 SQL 驱动插件拉进链接。
qt_import_qml_plugins(prism_wasm_link_probe)
qt_import_plugins(prism_wasm_link_probe INCLUDE_BY_TYPE sqldrivers)

set(EMSCRIPTEN_CXX_FLAGS "${CMAKE_CXX_FLAGS}")
list(APPEND EMSCRIPTEN_CXX_FLAGS "-DRUST_CXX_NO_EXCEPTIONS")
corrosion_set_env_vars(prism_wasm_cxxqt "CXXFLAGS=${EMSCRIPTEN_CXX_FLAGS}")
