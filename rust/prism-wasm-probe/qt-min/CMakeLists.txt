# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
cmake_minimum_required(VERSION 3.21)
project(prism_wasm_qt_min LANGUAGES CXX)

# Stage 1: pure Qt Quick window built with Qt for WebAssembly.
# 阶段 1: 用 Qt for WebAssembly 构建的纯 Qt Quick 最小窗口。
find_package(Qt6 6.9 REQUIRED COMPONENTS Quick)

qt_standard_project_setup(REQUIRES 6.5)

qt_add_executable(prism_wasm_qt_min main.cpp)

qt_add_qml_module(prism_wasm_qt_min
    URI PrismWasmQtMin
    VERSION 1.0
    QML_FILES Main.qml
)

target_link_libraries(prism_wasm_qt_min PRIVATE Qt6::Quick)

set_target_properties(prism_wasm_qt_min PROPERTIES
    WIN32_EXECUTABLE FALSE
    MACOSX_BUNDLE FALSE
)
