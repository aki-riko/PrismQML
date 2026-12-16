# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

# PrismRustAndroid.cmake - the Rust host APK for Android.
# PrismRustAndroid.cmake - Android 上的 Rust 宿主 APK。
#
# Route: cxx-qt's bin/test link names carry no Android ABI suffix
# (qt-build-utils links `Qt6Core`, not `Qt6Core_arm64-v8a`), so the final link
# cannot be driven from build.rs. The Rust host is built as a staticlib
# (`cargo rustc --lib --crate-type staticlib`, exactly what the android job of
# build-all.yml already produces); this module links that archive into a real
# executable with Qt's CMake Android packaging flow (the same one
# prism_demo_make_apk uses), which drives androiddeployqt and produces the APK.
# 路线：cxx-qt 的 bin/测试链接名不带 Android ABI 后缀（qt-build-utils 链
# `Qt6Core` 而非 `Qt6Core_arm64-v8a`），最终链接无法由 build.rs 驱动。Rust
# 宿主因此编为 staticlib（`cargo rustc --lib --crate-type staticlib`，与
# build-all.yml android job 已有产物一致），本模块把该归档链进真实可执行
# 文件，由 Qt 的 CMake Android 打包流程（与 prism_demo_make_apk 同一流程）
# 驱动 androiddeployqt 产出 APK。
#
# Contracts with build.rs / android_probe.rs / prism_host_android_main.cpp:
# - build.rs links the prism archive with plain default-lib semantics
#   (`rustc-link-lib=static=prism`); the final link here re-adds the prism
#   archive explicitly below;
# - the executable exports `main(int, char**)` - the literal symbol Qt's
#   Android plugin dlsym's (qtbase v6.10.3 androidjnimain.cpp:411/414); the
#   Rust staticlib exports `prism_app_main`;
# - the probe page ships inside prism's generated qrc
#   (`qrc:/qt/qml/AndroidProbePage.qml`), so no second resource bundle exists.
# 与 build.rs / android_probe.rs / prism_host_android_main.cpp 的契约：
# - build.rs 以普通 default-lib 语义链接 prism 归档
#   （`rustc-link-lib=static=prism`）；此处最终链接显式补回 prism 归档；
# - 可执行文件导出 `main(int, char**)`——Qt Android 插件 dlsym 的字面符号
#   （qtbase v6.10.3 androidjnimain.cpp:411/414）；Rust staticlib 导出
#   `prism_app_main`；
# - 探针页随 prism 生成的 qrc 打包（`qrc:/qt/qml/AndroidProbePage.qml`），
#   不存在第二份资源包。

# The Cargo project root is one level up from this module (the entry lives in
# cmake/android/CMakeLists.txt; this module lives in cmake/).
# Cargo 工程根在本模块上一级（入口在 cmake/android/CMakeLists.txt；本模块在
# cmake/）。
# This module is included at top level (not inside a function), so the list
# directory variable is CMAKE_CURRENT_LIST_DIR; CMAKE_CURRENT_FUNCTION_LIST_DIR
# is only set inside a function body and expands to empty here.
# 本模块在顶层被 include（不在函数体内），list 目录变量必须用
# CMAKE_CURRENT_LIST_DIR；CMAKE_CURRENT_FUNCTION_LIST_DIR 只在函数内有值，
# 顶层展开为空。
get_filename_component(_prism_rust_host_cmake_dir
    "${CMAKE_CURRENT_LIST_DIR}/.." ABSOLUTE)

# PRISM_ANDROID_ABI parameterizes the whole flow: arm64-v8a (real device)
# or x86_64 (emulator; the API 34 default image has no ARM translation -
# CI run 49535064130: ro.product.cpu.abilist=x86_64,
# ro.dalvik.vm.native.bridge=0). The rust triple, the NDK clang prefix and
# the archive path all derive from it; there is no second copy of this
# module.
# PRISM_ANDROID_ABI 参数化整条流程：arm64-v8a（真机）或 x86_64（模拟器；
# API 34 default 镜像无 ARM 翻译——CI run 49535064130：
# ro.product.cpu.abilist=x86_64、ro.dalvik.vm.native.bridge=0）。rust
# triple、NDK clang 前缀与归档路径全部由它推出；本模块没有第二份拷贝。
if(NOT DEFINED PRISM_ANDROID_ABI)
    set(PRISM_ANDROID_ABI "arm64-v8a")
endif()
if(PRISM_ANDROID_ABI STREQUAL "arm64-v8a")
    set(_prism_android_rust_triple "aarch64-linux-android")
    set(_prism_android_ndk_clang_prefix "aarch64-linux-android28")
elseif(PRISM_ANDROID_ABI STREQUAL "x86_64")
    set(_prism_android_rust_triple "x86_64-linux-android")
    set(_prism_android_ndk_clang_prefix "x86_64-linux-android28")
else()
    message(FATAL_ERROR
        "PrismRustAndroid: unsupported PRISM_ANDROID_ABI '${PRISM_ANDROID_ABI}'")
endif()

# Build the Rust host staticlib with cargo. The NDK clang is provided by the
# CMake Android toolchain. CARGO_TARGET_DIR pins OUT_DIR to a stable directory
# so the archive path is known to the final link.
# 用 cargo 编出 Rust 宿主 staticlib。NDK clang 由 CMake Android 工具链提供。
# CARGO_TARGET_DIR 把 OUT_DIR 钉到固定目录，使最终链接知道归档路径。
set(_prism_rust_target_dir
    "${CMAKE_CURRENT_BINARY_DIR}/prism-host-android-target")
file(MAKE_DIRECTORY "${_prism_rust_target_dir}")

# Dependency crates (link-cplusplus via cc-rs) must find the NDK compiler:
# give cargo the same CC/CXX/AR the build-all.yml android job uses.
# 依赖 crate（经 cc-rs 的 link-cplusplus）必须找到 NDK 编译器：给 cargo 与
# build-all.yml android job 相同的 CC/CXX/AR。
set(_prism_ndk_llvm_bin
    "${ANDROID_NDK_ROOT}/toolchains/llvm/prebuilt/linux-x86_64/bin")

# Every env::var(...).expect in build.rs must be present in the cargo
# environment: QT_HOST_PATH (common), PRISM_QT_ANDROID/QT_ANDROID and
# ANDROID_NDK_ROOT (android branch), ANDROID_SDK_ROOT (optional, defaults to
# empty). Values come from the CMake-side Qt6/NDK knowledge: QT6_INSTALL_PREFIX
# is the Android kit root (qt-cmake resolves it), ANDROID_NDK/ANDROID_SDK_ROOT
# come from the NDK toolchain file.
# build.rs 的每个 env::var(...).expect 都必须在 cargo 环境里：QT_HOST_PATH
# （通用）、PRISM_QT_ANDROID/QT_ANDROID 与 ANDROID_NDK_ROOT（android 分支）、
# ANDROID_SDK_ROOT（可选，空默认）。取值用 CMake 侧的 Qt6/NDK 知识：
# QT6_INSTALL_PREFIX 是 Android kit 根（qt-cmake 解析），ANDROID_NDK/
# ANDROID_SDK_ROOT 来自 NDK 工具链文件。
if(NOT QT6_INSTALL_PREFIX)
    message(FATAL_ERROR "PrismRustAndroid: QT6_INSTALL_PREFIX is empty")
endif()
if(NOT ANDROID_NDK)
    message(FATAL_ERROR "PrismRustAndroid: ANDROID_NDK is empty")
endif()

# The cargo invocation is assembled from plain variables first: a literal
# [[...]] template would reach the build edge verbatim (cmake -E has no
# bracket quoting), verified locally with cmake -G Ninja.
# cargo 调用先用普通变量拼装：字面 [[...]] 模板会原样进入 build edge
# （cmake -E 无括号引号），已用本机 cmake -G Ninja 验证。
set(_prism_rust_cargo_cmd
    "${CMAKE_COMMAND}" -E env
    "CARGO_TARGET_DIR=${_prism_rust_target_dir}"
    "QT_HOST_PATH=${QT_HOST_PATH}"
    "PRISM_QT_ANDROID=${QT6_INSTALL_PREFIX}"
    "ANDROID_NDK_ROOT=${ANDROID_NDK}"
    "ANDROID_SDK_ROOT=${ANDROID_SDK_ROOT}"
    "CC_${_prism_android_rust_triple}=${_prism_ndk_llvm_bin}/${_prism_android_ndk_clang_prefix}-clang"
    "CXX_${_prism_android_rust_triple}=${_prism_ndk_llvm_bin}/${_prism_android_ndk_clang_prefix}-clang++"
    "AR_${_prism_android_rust_triple}=${_prism_ndk_llvm_bin}/llvm-ar"
    cargo rustc --manifest-path "${_prism_rust_host_cmake_dir}/Cargo.toml"
    --release --target ${_prism_android_rust_triple} --lib --crate-type staticlib)

add_custom_target(prism_host_android_rust ALL
    COMMAND ${_prism_rust_cargo_cmd}
    WORKING_DIRECTORY "${_prism_rust_host_cmake_dir}"
    BYPRODUCTS
        "${_prism_rust_target_dir}/${_prism_android_rust_triple}/release/libprism_host.a"
    DEPENDS "${_prism_rust_host_cmake_dir}/build.rs"
            "${_prism_rust_host_cmake_dir}/src/bridge.rs"
            "${_prism_rust_host_cmake_dir}/examples/basic.rs"
            "${_prism_rust_host_cmake_dir}/qml/AndroidProbePage.qml"
    VERBATIM)

# The executable: the probe wrapper plus both static archives, packaged by
# androiddeployqt through qt_add_executable's standard Android flow.
# 可执行文件：探针包装器 + 两个静态归档，经 qt_add_executable 的标准 Android
# 流程由 androiddeployqt 打包。
qt_add_executable(prism_host_android
    "${_prism_rust_host_cmake_dir}/src/prism_host_android_main.cpp")
add_dependencies(prism_host_android prism_host_android_rust)

# prism must be a REAL CMake target: a bare `prism` library name becomes
# -lprism, and the archive build.rs produces lives in cargo's OUT_DIR, which
# this project does not know (CI: ld.lld unable to find library -lprism).
# Build cpp/ under the Android toolchain instead - the iOS probe route - so
# link order and prism's transitive Qt dependencies are handled by CMake.
# Options match build.rs's cmake crate (same FORCE style as the wasm probe).
# prism 必须是真实 CMake 目标：裸库名 `prism` 变成 -lprism，而 build.rs 编出
# 的归档在 cargo 的 OUT_DIR 里，本工程不知道路径（CI：ld.lld unable to find
# library -lprism）。改为在 Android 工具链下 add_subdirectory cpp/（iOS 探针
# 同款路线），链接顺序与 prism 的传递 Qt 依赖交给 CMake。选项与 build.rs 的
# cmake crate 一致（wasm 探针同款 FORCE 写法）。
get_filename_component(_prism_cpp_dir
    "${_prism_rust_host_cmake_dir}/../../cpp" ABSOLUTE)
message(STATUS "prism cpp dir: ${_prism_cpp_dir}")
set(PRISM_BUILD_DEMO OFF CACHE BOOL "" FORCE)
set(PRISM_BUILD_GALLERY OFF CACHE BOOL "" FORCE)
set(PRISM_BUILD_TESTS OFF CACHE BOOL "" FORCE)
set(PRISM_VERIFY_MOBILE OFF CACHE BOOL "" FORCE)
add_subdirectory(
    "${_prism_cpp_dir}"
    "${CMAKE_CURRENT_BINARY_DIR}/prism")

# Link order matters: the Rust cxx-qt archive references prism with
# default-lib semantics (verified with llvm-nm on the local Android rlib:
# prism symbols stay UNDEFINED inside the archive, prism_app_main is
# defined), so the staticlib comes first and the subproject prism target -
# which also carries prism's transitive Qt modules - resolves it. Linking
# only prism left prism_app_main undefined (CI run 49517197470).
# 链接顺序重要：Rust cxx-qt 归档以 default-lib 语义引用 prism（本机 Android
# rlib 经 llvm-nm 验证：prism 符号在归档内保持未定义，prism_app_main 在归档
# 内已定义），故 staticlib 在前、子工程 prism 目标（同时携带 prism 的传递
# Qt 模块）在后解析。只链 prism 会让 prism_app_main 未定义（CI
# run 49517197470）。
# log: the probe's __android_log_write lives in liblog (android/log.h);
# the local Windows configure shows no -llog in build.ninja, and Qt's
# Android deployment normally adds it - verify on the CI Linux runner
# instead of assuming (CI run 49521972076 surfaced the missing symbol).
# log：探针的 __android_log_write 在 liblog（android/log.h）；本机 Windows
# configure 的 build.ninja 里没有 -llog，Qt 的 Android 部署通常会自动加上
# ——在 CI Linux runner 上核实而不是假设（CI run 49521972076 暴露了缺符号）。
target_link_libraries(prism_host_android PRIVATE
    "${_prism_rust_target_dir}/${_prism_android_rust_triple}/release/libprism_host.a"
    prism
    log)

# androiddeployqt decides which QML modules to package by scanning the
# target's source directory (plus QT_QML_IMPORT_SCANNER_EXTRA_ROOT_PATHS)
# for .qml imports; cmake/android has none, so WindowsBar's QtQuick.Window
# etc. were never packaged (CI run 49774462507: module "QtQuick.Window" is
# not installed). cpp/demo/_imports.qml declares the full set; reuse it
# instead of copying. The QT_QML_ROOT_PATH property from review does not
# exist in Qt 6.10.3 (same finding as the iOS probe); the property below
# is the one Qt6QmlMacros.cmake:4584-4594 reads.
# androiddeployqt 靠扫描目标源码目录（加 QT_QML_IMPORT_SCANNER_EXTRA_ROOT_PATHS）
# 里的 .qml import 决定打包哪些 QML 模块；cmake/android 一个都没有，WindowsBar
# 的 QtQuick.Window 等因此从未被打包（CI run 49774462507：module "QtQuick.Window"
# is not installed）。cpp/demo/_imports.qml 声明了全集合，复用不复制。审查建议
# 的 QT_QML_ROOT_PATH 属性在 Qt 6.10.3 不存在（与 iOS 探针同一结论）；下面这个
# 属性才是 Qt6QmlMacros.cmake:4584-4594 读取的。
set_property(TARGET prism_host_android PROPERTY
    QT_QML_IMPORT_SCANNER_EXTRA_ROOT_PATHS "${_prism_cpp_dir}/demo")

# The probe page must ship inside the FINAL product: the prism archive that
# build.rs links into the cargo staticlib never reaches the executable (the
# final link uses the add_subdirectory(cpp/) prism target instead), so the
# page attached there is dead code on Android (iOS proved the same for its
# qrc). Attach it to the executable target directly; the alias keeps the
# qt/qml/ prefix so the probe loads qrc:/qt/qml/AndroidProbePage.qml.
# 探针页必须进最终产物：build.rs 链接进 cargo staticlib 的那份 prism 归档
# 到不了可执行文件（最终链接用的是 add_subdirectory(cpp/) 的 prism 目标），
# 挂在那里的页面在 Android 上是死代码（iOS 已对 qrc 证实同一点）。直接挂到
# 可执行目标；alias 保留 qt/qml/ 前缀，探针加载
# qrc:/qt/qml/AndroidProbePage.qml。
# iOS-proven form (cmake/ios/CMakeLists.txt:127-130 on
# claude/rust-host-ios-7054ab): PREFIX "/qt/qml" + absolute BASE + absolute
# FILES, no QT_RESOURCE_ALIAS - Qt6CoreMacros.cmake:2412-2422 derives the
# alias from BASE and concatenates the prefix (Qt 6.10.3 source), so the
# resource lands at exactly :/qt/qml/AndroidProbePage.qml. The previous
# attempt (PREFIX "/" + relative BASE/FILES + set_source_files_properties
# with an absolute path) missed the alias because the property was set on
# the absolute path while FILES carried a relative one (CI run
# 49789353995: qrc exists=false, /qt/qml held only PrismQML).
# iOS 已验证写法（claude/rust-host-ios-7054ab 的 cmake/ios/CMakeLists.txt:127-130）：
# PREFIX "/qt/qml" + 绝对 BASE + 绝对 FILES，无 QT_RESOURCE_ALIAS——
# Qt6CoreMacros.cmake:2412-2422 由 BASE 推 alias 并拼接前缀（Qt 6.10.3
# 源码），资源恰落在 :/qt/qml/AndroidProbePage.qml。上一轮写法
# （PREFIX "/" + 相对 BASE/FILES + 绝对路径的 set_source_files_properties）
# alias 没对上：属性设在绝对路径上而 FILES 是相对路径（CI run
# 49789353995：qrc exists=false，/qt/qml 下只有 PrismQML）。
qt_add_resources(prism_host_android "android_probe_page"
    PREFIX "/qt/qml"
    BASE "${_prism_rust_host_cmake_dir}/qml"
    FILES "${_prism_rust_host_cmake_dir}/qml/AndroidProbePage.qml")