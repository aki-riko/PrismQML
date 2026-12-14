# PrismQML Rust 宿主 iOS 模拟器探针（独立工程，由 .github/workflows/rust-host-ios.yml
# 配置构建；rust/prism-host/build.rs 的 iOS 分支只构建 C++ prism 库，不进入本工程）。
# PrismQML Rust host iOS simulator probe (standalone project, configured and
# built by .github/workflows/rust-host-ios.yml; rust/prism-host/build.rs's iOS
# branch only builds the C++ prism library and stays out of this project).
#
# 路线（详见 docs/rust-host-platform-ios.md）：
# - prism 静态库经 rust/prism-host/build.rs（cmake crate）以 iOS Qt 工具链构建，
#   产物在 $<TARGET_FILE_DIR:prism>（即 build.rs 传给 rustc 的 link-search 目录）。
# - 本工程用 find_package(prism CONFIG) 找到该库并复用其 QML import 约定
#   （prism_QML_DIR），在 iOS 上解析为 qrc:/qt/qml。
# - qt_add_executable 把 Rust 探针可执行体（ios_probe/main.cpp）+ prism-host
#   静态库打包成 .app；QML 资源与静态运行时插件都在 libprism 内。
# Route (see docs/rust-host-platform-ios.md): the prism static library is built
# by rust/prism-host/build.rs (cmake crate) with the iOS Qt toolchain into
# $<TARGET_FILE_DIR:prism>; this project finds it via find_package(prism CONFIG)
# and bundles the Rust probe executable (ios_probe/main.cpp) plus the
# prism-host static library into a .app via qt_add_executable. All QML
# resources and the static runtime plugin live inside libprism.
cmake_minimum_required(VERSION 3.16)
project(prism_host_ios_probe LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)

# ==================== 定位 prism / prism-host ====================
# Locate prism / prism-host.
# PRISM_CPP_DIR: cpp/ 源码树（build.rs 已构建 prism 目标）。
# PRISM_RUST_DIR: rust/prism-host 目录（libprism_host.a 与 CMake 导出所在）。
get_filename_component(_probe_root "${CMAKE_CURRENT_LIST_DIR}/../.." ABSOLUTE)
if(NOT DEFINED PRISM_CPP_DIR)
    set(PRISM_CPP_DIR "${_probe_root}/cpp")
endif()
if(NOT DEFINED PRISM_RUST_DIR)
    set(PRISM_RUST_DIR "${CMAKE_CURRENT_LIST_DIR}")
endif()
message(STATUS "prism cpp dir: ${PRISM_CPP_DIR}")
message(STATUS "prism rust dir: ${PRISM_RUST_DIR}")

# iOS 模拟器：prism 由 build.rs 用 iOS Qt 工具链编好；这里只做 find_package。
# iOS simulator: prism was built by build.rs with the iOS Qt toolchain; this
# project only runs find_package.
list(APPEND CMAKE_PREFIX_PATH "${PRISM_RUST_DIR}")
find_package(prism CONFIG REQUIRED)
find_library(PRISM_HOST_LIBRARY NAMES prism_host REQUIRED
    HINTS "${PRISM_RUST_DIR}")
message(STATUS "prism-host static library: ${PRISM_HOST_LIBRARY}")

# ==================== iOS .app ====================
qt_add_executable(prism_ios_probe ios_probe/main.cpp)
target_link_libraries(prism_ios_probe PRIVATE prism "${PRISM_HOST_LIBRARY}")
# iOS: 可执行需为 app bundle + bundle identifier(否则 Xcode 无法生成 .app)，
# 与 cpp/CMakeLists.txt 的 prism_demo 同一约定。
# iOS: the executable must be an app bundle with a bundle identifier (or
# Xcode cannot produce a .app), same convention as prism_demo in
# cpp/CMakeLists.txt.
if(IOS)
    set_target_properties(prism_ios_probe PROPERTIES
        MACOSX_BUNDLE TRUE
        MACOSX_BUNDLE_GUI_IDENTIFIER "life.9li.prism.host.ios.probe"
        MACOSX_BUNDLE_BUNDLE_NAME "PrismHostIosProbe"
        MACOSX_BUNDLE_SHORT_VERSION_STRING "1.0"
        MACOSX_BUNDLE_BUNDLE_VERSION "1"
        XCODE_ATTRIBUTE_TARGETED_DEVICE_FAMILY "1,2"  # iPhone+iPad
        # 与 rustc iOS target 最低版本（14.0）及 Qt 6.10.3 iOS 包要求一致，
        # 消除 26.5 vs 14.0 的 deployment target 警告。
        # Matches the rustc iOS target minimum (14.0) and Qt 6.10.3's iOS
        # package requirement, removing the 26.5-vs-14.0 warnings.
        XCODE_ATTRIBUTE_IPHONEOS_DEPLOYMENT_TARGET "14.0"
    )
endif()