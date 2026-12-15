# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

# Minimal CMake entry for the Rust host Android APK flow:
# Rust 宿主 Android APK 流程的最小 CMake 入口：
#   qt-cmake -S rust/prism-host/cmake/android -B <build-dir> ...
#   cmake --build <build-dir> --target prism_host_android_make_apk
#
# It lives in its own subdirectory so neither cargo/rustc (which only reads
# Cargo.toml and build.rs) nor the Windows build path ever picks it up.
# 放在独立子目录，cargo/rustc（只读 Cargo.toml 与 build.rs）与 Windows 构建
# 路径都不会误用。
#
# Contracts: cmake/PrismRustAndroid.cmake (cargo staticlib + the executable),
# src/prism_host_android_main.cpp (prism_host_android_main),
# src/bin/android_probe.rs (prism_app_main).
# 契约：cmake/PrismRustAndroid.cmake（cargo staticlib + 可执行）、
# src/prism_host_android_main.cpp（prism_host_android_main）、
# src/bin/android_probe.rs（prism_app_main）。
cmake_minimum_required(VERSION 3.16)
project(prism_host_android LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

# The Android kit ships its own Qt 6; the host Qt only provides moc/rcc etc.
# Android kit 自带 Qt 6；宿主 Qt 只提供 moc/rcc 等主机工具。
#
# find_package(Qt6 ...) must precede add_subdirectory(cpp/) and
# qt_add_executable: cpp/'s find_package imports directory-scoped targets, so
# the top-level executable's deferred finalize cannot see the Sql/QuickControls2/
# QuickLayouts plugin targets (CI: "$<TARGET_FILE:Qt6::QAndroidStylePlugin>
# No target"). Component list matches cpp/CMakeLists.txt:12-13 and the iOS
# probe fix 6dba8b7f.
# find_package(Qt6 ...) 必须先于 add_subdirectory(cpp/) 与 qt_add_executable：
# cpp/ 的 find_package 导入目录作用域 target，顶层可执行的 DEFERRED finalize
# 看不到 Sql/QuickControls2/QuickLayouts 插件 target（CI：
# "$<TARGET_FILE:Qt6::QAndroidStylePlugin> No target"）。组件清单与
# cpp/CMakeLists.txt:12-13 及 iOS 探针修复 6dba8b7f 一致。
find_package(Qt6 REQUIRED COMPONENTS
    Core Gui Qml Quick Svg Widgets Network Sql Concurrent
    QuickControls2 QuickLayouts QuickEffects)
qt_standard_project_setup()

include("${CMAKE_CURRENT_LIST_DIR}/../PrismRustAndroid.cmake")