# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

# PrismQML Rust 宿主 iOS 模拟器探针（独立 CMake 工程，由
# .github/workflows/rust-host-ios.yml 以 qt-cmake -G Xcode 配置构建；
# 与 wasm 探针的 prism-link/CMakeLists.txt 同一 add_subdirectory 路线）。
# PrismQML Rust host iOS simulator probe (standalone CMake project, configured
# by .github/workflows/rust-host-ios.yml with qt-cmake -G Xcode; same
# add_subdirectory route as the wasm probe's prism-link/CMakeLists.txt).
#
# 路线（详见 docs/rust-host-platform-ios.md）：
# - prism 静态库以子工程构建未修改的 cpp/（add_subdirectory，选项与
#   build.rs 一致：demo/gallery/tests/mobile-verify 全关）。CI 证据：
#   find_package(prism CONFIG) 失败——build.rs 的 prism 构建在 cargo
#   OUT_DIR，未安装，prismConfig.cmake 不存在。
# - prism-host 静态库（cargo rustc --crate-type staticlib 产物
#   libprism_host.a）由工作流传完整路径（-DPRISM_HOST_LIBRARY=）直接链接：
#   build.rs 的
#   rustc-link-lib=static=prism 只影响 rustc 自身链接（bin 路线，已废），
#   staticlib 不内联依赖，prism 符号由本工程的 prism 目标提供，无重复。
# - qt_add_executable 把 Qt 半边（ios_probe/main.cpp）+ prism + prism-host
#   打包成 .app；QML 资源与静态运行时插件都在 libprism 内。
# Route (see docs/rust-host-platform-ios.md): prism is built as a subproject
# from the unmodified cpp/ tree (add_subdirectory, options matching build.rs:
# demo/gallery/tests/mobile-verify all off; CI evidence: find_package(prism
# CONFIG) failed because build.rs's prism build lives in cargo's OUT_DIR and
# is never installed). The prism-host static library (libprism_host.a from
# cargo rustc --crate-type staticlib) is linked directly via the workflow's
# -DPRISM_HOST_LIBRARY=<full path>: build.rs's rustc-link-lib=static=prism
# only affected rustc's own
# linking (the retired bin route); a staticlib does not inline dependencies,
# so prism symbols come from this project's prism target — no duplicates.
cmake_minimum_required(VERSION 3.16)
project(prism_host_ios_probe LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)

# qt_add_executable 之前必须 find_package(Qt6 ...)：与 cpp/CMakeLists.txt、
# wasm 探针 prism-link 相同。CI 证据：缺它时
# __qt_internal_cmake_apple_support_files_path 为空，Qt finalize 阶段
# 报 "Provided launch screen file does not exist: '/LaunchScreen.storyboard'"
# （Qt6Config.cmake:91-99 依赖 find_package 时已加载的 Qt6 包前缀）。
# find_package(Qt6 ...) must precede qt_add_executable: same as
# cpp/CMakeLists.txt and the wasm probe's prism-link. CI evidence: without
# it __qt_internal_cmake_apple_support_files_path stays empty and Qt's
# finalize stage fails with "Provided launch screen file does not exist:
# '/LaunchScreen.storyboard'" (Qt6Config.cmake:91-99 relies on the Qt6
# package prefix loaded by find_package).
find_package(Qt6 REQUIRED COMPONENTS
    Core Gui Qml Quick Svg Widgets Network Sql Concurrent
    QuickControls2 QuickLayouts QuickEffects)

# ==================== 定位 cpp / Qt 半边 ====================
# Locate cpp / the Qt half.
# 目录层级（CI 证据：../../.. 只到 rust/，main.cpp 路径多一层 rust/）：
# cmake/ios -> ../.. = rust/prism-host，../../../.. = 仓库根。
# PRISM_CPP_DIR: cpp/ 源码树（add_subdirectory 构建 prism；与 build.rs 收到
# 的同一路径，保证两棵 prism 构建树一致）。
# PRISM_RUST_DIR: rust/prism-host 目录（ios_probe/main.cpp 所在）。
get_filename_component(_probe_root "${CMAKE_CURRENT_LIST_DIR}/../../../.." ABSOLUTE)
get_filename_component(_prism_host_dir "${CMAKE_CURRENT_LIST_DIR}/../.." ABSOLUTE)
if(NOT DEFINED PRISM_CPP_DIR)
    set(PRISM_CPP_DIR "${_probe_root}/cpp")
endif()
if(NOT DEFINED PRISM_RUST_DIR)
    set(PRISM_RUST_DIR "${_prism_host_dir}")
endif()
message(STATUS "prism cpp dir: ${PRISM_CPP_DIR}")
message(STATUS "prism rust dir: ${PRISM_RUST_DIR}")

# ==================== prism 子工程 ====================
# 选项与 build.rs 的 cmake crate 一致（wasm 探针同款 FORCE 写法）。
# Options match build.rs's cmake crate (same FORCE style as the wasm probe).
set(PRISM_BUILD_DEMO OFF CACHE BOOL "" FORCE)
set(PRISM_BUILD_GALLERY OFF CACHE BOOL "" FORCE)
set(PRISM_BUILD_TESTS OFF CACHE BOOL "" FORCE)
set(PRISM_VERIFY_MOBILE OFF CACHE BOOL "" FORCE)
add_subdirectory(
    "${PRISM_CPP_DIR}"
    "${CMAKE_CURRENT_BINARY_DIR}/prism")

# ==================== prism-host 静态库 ====================
# cargo rustc --crate-type staticlib 产物，完整路径由工作流传入
# （-DPRISM_HOST_LIBRARY=...）。不用 find_library：库在 .artifacts 下，
# 且 iOS 工具链的 CMAKE_FIND_ROOT_PATH_MODE_LIBRARY 常为 ONLY，会被重定位
# 到 sysroot。prism 只经上方子工程目标链接一份。
# Produced by cargo rustc --crate-type staticlib; the full path comes from
# the workflow (-DPRISM_HOST_LIBRARY=...). No find_library: the library
# lives under .artifacts, and the iOS toolchain's
# CMAKE_FIND_ROOT_PATH_MODE_LIBRARY is usually ONLY, which would relocate
# the search into the sysroot. prism is linked once, through the subproject
# target above.
if(NOT DEFINED PRISM_HOST_LIBRARY)
    message(FATAL_ERROR "PRISM_HOST_LIBRARY is required (pass the full path to libprism_host.a)")
endif()
if(NOT EXISTS "${PRISM_HOST_LIBRARY}")
    message(FATAL_ERROR "PRISM_HOST_LIBRARY does not exist: ${PRISM_HOST_LIBRARY}")
endif()
message(STATUS "prism-host static library: ${PRISM_HOST_LIBRARY}")

# ==================== iOS .app ====================
# forensics.cpp 与 main.cpp 同属探针 Qt 半边（700 行硬上限拆分，见
# forensics.cpp 文件头注释）。
# forensics.cpp belongs to the probe's Qt half together with main.cpp (the
# 700-line hard-limit split; see forensics.cpp's header comment).
qt_add_executable(prism_ios_probe
    "${PRISM_RUST_DIR}/ios_probe/main.cpp"
    "${PRISM_RUST_DIR}/ios_probe/forensics.cpp")
target_link_libraries(prism_ios_probe PRIVATE prism "${PRISM_HOST_LIBRARY}")

# 探针页资源直接挂到最终可执行目标：build.rs 的 cmake crate 自己构建的 prism
# 与本工程的 add_subdirectory(cpp/) prism 目标是两份产物（default-lib 语义下
# Rust staticlib 里的 prism 符号未定义，不打包 cargo 那条线的 prism qrc），
# 页面若只进前者就落不进最终 .app（CI 证据 run 49774462351：
# qrc:/qt/qml/IosProbePage.qml: No such file or directory）。
# PREFIX "/qt/qml" + BASE ${PRISM_RUST_DIR}/qml 使 alias 恰为
# qt/qml/IosProbePage.qml（Qt6CoreMacros.cmake:2412-2422 的 BASE →
# QT_RESOURCE_ALIAS 相对路径 + :2367 起的 prefix 拼接，Qt 6.10.3 源码原文）。
# Ship the probe page resource on the final executable target: build.rs's
# cmake crate and this project's add_subdirectory(cpp/) build two separate
# prism targets (under default-lib semantics the Rust staticlib's prism
# symbols stay undefined, so the cargo-line prism qrc is never packaged),
# and a page that only entered the former never reaches the final .app
# (CI evidence run 49774462351: qrc:/qt/qml/IosProbePage.qml: No such file
# or directory). PREFIX "/qt/qml" + BASE ${PRISM_RUST_DIR}/qml make the
# alias exactly qt/qml/IosProbePage.qml (Qt6CoreMacros.cmake:2412-2422's
# BASE -> QT_RESOURCE_ALIAS relative path + the prefix concatenation from
# :2367 on; Qt 6.10.3 source).
qt_add_resources(prism_ios_probe "ios_probe_page"
    PREFIX "/qt/qml"
    BASE "${PRISM_RUST_DIR}/qml"
    FILES "${PRISM_RUST_DIR}/qml/IosProbePage.qml")
# iOS: 可执行需为 app bundle + bundle identifier(否则 Xcode 无法生成 .app)，
# 与 cpp/CMakeLists.txt 的 prism_demo 同一约定。
# iOS: the executable must be an app bundle with a bundle identifier (or
# Xcode cannot produce a .app), same convention as prism_demo in
# cpp/CMakeLists.txt.
# QML 插件导入：iOS 静态 Qt 下 qt_import_qml_plugins 靠 qmlimportscanner 扫
# 目标源码目录里的 .qml 决定链接哪些插件；探针源码目录（ios_probe/）没有
# .qml，窗口 QML 又是运行时拼的字符串，scanner 扫不到 → 运行时
# "module QtQuick plugin qtquick2plugin not found"（CI 证据 run
# 49755235870）。Qt6QmlMacros.cmake:4584-4594（Qt 6.10.3 原文）：扫描根
# 由目标 SOURCE_DIR（:4537）加 QT_QML_IMPORT_SCANNER_EXTRA_ROOT_PATHS
# 属性（或同名目录变量）决定；审查建议的 QT_QML_ROOT_PATH 属性在
# 6.10.3 源码中不存在（grep 无结果），故用 EXTRA_ROOT_PATHS 指向
# cpp/demo，复用同一份 _imports.qml（QtQuick/Window/Effects/Layouts/
# Controls/Shapes/Dialogs 全集合），不复制第二份。
# QML plugin imports: under static Qt on iOS, qt_import_qml_plugins relies
# on qmlimportscanner scanning the target's source directory for .qml files
# to decide which plugins to link; the probe's source directory
# (ios_probe/) has no .qml and the window QML is assembled at runtime, so
# the scanner finds nothing and the app fails with "module QtQuick plugin
# qtquick2plugin not found" (CI evidence run 49755235870).
# Qt6QmlMacros.cmake:4584-4594 (Qt 6.10.3 source): the scan roots are the
# target's SOURCE_DIR (:4537) plus QT_QML_IMPORT_SCANNER_EXTRA_ROOT_PATHS
# (the target property or the same-named directory variable); the
# QT_QML_ROOT_PATH property suggested in review does not exist in 6.10.3
# (grep finds nothing), so use EXTRA_ROOT_PATHS pointing at cpp/demo and
# reuse its single _imports.qml (the full QtQuick/Window/Effects/Layouts/
# Controls/Shapes/Dialogs set) instead of copying a second one.
set_target_properties(prism_ios_probe PROPERTIES
    QT_QML_IMPORT_SCANNER_EXTRA_ROOT_PATHS "${PRISM_CPP_DIR}/demo"
)
if(IOS)
    set_target_properties(prism_ios_probe PROPERTIES
        MACOSX_BUNDLE TRUE
        MACOSX_BUNDLE_GUI_IDENTIFIER "life.9li.prism.host.ios.probe"
        MACOSX_BUNDLE_BUNDLE_NAME "PrismHostIosProbe"
        MACOSX_BUNDLE_SHORT_VERSION_STRING "1.0"
        MACOSX_BUNDLE_BUNDLE_VERSION "1"
        XCODE_ATTRIBUTE_TARGETED_DEVICE_FAMILY "1,2"  # iPhone+iPad
        # 取证 run 49521970954 的 otool 输出 minos 17.0 / sdk 17.4：
        # Qt 对象按最低 iOS 17.0 编，统一取 17.0 消除版本警告。
        # The evidence run's (49521970954) otool output shows minos 17.0 /
        # sdk 17.4: Qt objects were built for iOS 17.0 at minimum, so use
        # 17.0 to remove the version warnings.
        XCODE_ATTRIBUTE_IPHONEOS_DEPLOYMENT_TARGET "17.0"
    )
endif()