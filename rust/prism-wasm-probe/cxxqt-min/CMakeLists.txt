# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
cmake_minimum_required(VERSION 3.24)
project(prism_wasm_cxxqt_min LANGUAGES CXX)

# Stage 2: cxx-qt 0.10 QObject (property + invokable) linked into a Qt wasm app.
# Follows the upstream cxx-qt BUILD_WASM example: Corrosion + cxx-qt-cmake.
# 阶段 2: cxx-qt 0.10 QObject(属性 + invokable)链接进 Qt wasm 应用,
# 沿用 cxx-qt 上游 BUILD_WASM 示例 (Corrosion + cxx-qt-cmake)。
set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

# Rust always links against non-debug Windows runtime on *-msvc targets; keep the
# same guard as the upstream example so this file also works off CI.
# MSVC 目标沿用上游示例的运行时设置。
if(CMAKE_CXX_COMPILER_ID STREQUAL "MSVC")
    set(CMAKE_MSVC_RUNTIME_LIBRARY "MultiThreadedDLL")
endif()

set(Rust_CARGO_TARGET wasm32-unknown-emscripten)
set(THREADS_PREFER_PTHREAD_FLAG ON)
find_package(Threads REQUIRED)

find_package(Qt6 REQUIRED COMPONENTS Core Gui Qml Quick)

# cxx-qt-cmake defaults QMAKE to Qt::qmake. In a cross build that target points
# at the host Qt (gcc_64), so qt-build-utils would read x86 headers while emcc
# compiles wasm. The caller must pass the target package's qmake.
# cxx-qt-cmake 默认把 QMAKE 设为 Qt::qmake; 交叉编译时它指向宿主 Qt (gcc_64),
# 导致 qt-build-utils 读到 x86 头而 emcc 在编译 wasm。调用方必须传入目标包的 qmake。
if(NOT PRISM_WASM_QMAKE)
    message(FATAL_ERROR
        "PRISM_WASM_QMAKE is required for the wasm probe (pass -DPRISM_WASM_QMAKE=<qt-wasm>/bin/qmake)")
endif()
message(STATUS "WASM probe QMAKE: ${PRISM_WASM_QMAKE}")

include(FetchContent)
FetchContent_Declare(
    CxxQt
    GIT_REPOSITORY https://github.com/KDAB/cxx-qt-cmake.git
    GIT_TAG 0.10.0
)
FetchContent_MakeAvailable(CxxQt)

cxx_qt_import_crate(
    MANIFEST_PATH rust/Cargo.toml
    CRATES prism_wasm_cxxqt
    QMAKE "${PRISM_WASM_QMAKE}"
    LOCKED
    QT_MODULES Qt::Core Qt::Gui Qt::Qml Qt::Quick
)

cxx_qt_import_qml_module(prism_wasm_probe_qml_module
    URI "com.prismqml.wasm_probe"
    SOURCE_CRATE prism_wasm_cxxqt
)

qt_add_executable(prism_wasm_cxxqt_min cpp/main.cpp)

target_link_libraries(prism_wasm_cxxqt_min PRIVATE prism_wasm_probe_qml_module)

# Static Qt needs the QML plugins imported; wasm packages are static.
# 静态 Qt 需要显式导入 QML 插件; wasm 包是静态链接。
qt_import_qml_plugins(prism_wasm_cxxqt_min)

# WASM does not support exceptions; upstream disables them for Rust-generated C++.
# WASM 不支持异常; 上游对 Rust 生成的 C++ 关闭异常。
set(EMSCRIPTEN_CXX_FLAGS "${CMAKE_CXX_FLAGS}")
list(APPEND EMSCRIPTEN_CXX_FLAGS "-DRUST_CXX_NO_EXCEPTIONS")
corrosion_set_env_vars(prism_wasm_cxxqt "CXXFLAGS=${EMSCRIPTEN_CXX_FLAGS}")
