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

if(EMSCRIPTEN OR CMAKE_SYSTEM_NAME STREQUAL "Emscripten")
    # Emit a symbol map next to the wasm output for size attribution
    # (emcc option --emit-symbol-map, read by emscripten 4.0.7 tools/link.py).
    # 生成符号映射用于体积归因 (emcc 选项 --emit-symbol-map, emscripten
    # 4.0.7 tools/link.py 读取)。
    target_link_options(prism_wasm_link_probe PRIVATE "--emit-symbol-map")

    # Variant experiments only: extra emcc link flags (e.g. -Oz, -flto).
    # 仅变体实验: 额外的 emcc 链接参数。
    set(PRISM_WASM_LINK_OPTIONS "" CACHE STRING
        "Extra wasm link options for size experiments")
    if(PRISM_WASM_LINK_OPTIONS)
        separate_arguments(_prism_wasm_link_options UNIX_COMMAND
                           "${PRISM_WASM_LINK_OPTIONS}")
        target_link_options(prism_wasm_link_probe PRIVATE
                            ${_prism_wasm_link_options})
    endif()

    # Variant experiment only: drop the imageformats plugin family from the
    # static import list. 仅变体实验: 从静态插件导入中排除 imageformats。
    option(PRISM_WASM_EXCLUDE_IMAGEFORMATS
           "Exclude Qt imageformats static plugins (probe experiment)" OFF)
    if(PRISM_WASM_EXCLUDE_IMAGEFORMATS)
        qt_import_plugins(prism_wasm_link_probe EXCLUDE_BY_TYPE imageformats)
    endif()
endif()

target_link_libraries(prism_wasm_link_probe PRIVATE
    prism
    prism_wasm_probe_qml_module
)

# Static Qt: import QML plugins from the QML files, and force the SQL driver
# plugin into the link so sqlite coverage is real rather than assumed.
# Static Qt: 按 QML 文件导入 QML 插件, 并强制把 SQL 驱动插件拉进链接。
#
# qt_import_qml_plugins only scans the target's SOURCE_DIR by default. Both the
# probe entry QML and the PrismQML components live outside this directory (the
# latter is shipped as a qrc, not as a qt_add_qml_module), so add both roots;
# otherwise QtQuick.Layouts/Effects/Shapes plugins are never imported.
# qt_import_qml_plugins 默认只扫描目标 SOURCE_DIR; 探针入口 QML 与 PrismQML
# 组件都在本目录之外(后者以 qrc 形式打包, 不是 qt_add_qml_module), 因此两个
# 根都要加, 否则 QtQuick.Layouts/Effects/Shapes 插件不会被导入。
set_target_properties(prism_wasm_link_probe PROPERTIES
    QT_QML_IMPORT_SCANNER_EXTRA_ROOT_PATHS
    "${CMAKE_CURRENT_SOURCE_DIR}/../cxxqt-min/qml;${CMAKE_CURRENT_SOURCE_DIR}/../../../prismqml/PrismQML"
)
qt_import_qml_plugins(prism_wasm_link_probe)
qt_import_plugins(prism_wasm_link_probe INCLUDE_BY_TYPE sqldrivers)

# Variant experiment: drop non-Basic Controls style plugins after import.
# Qt 6.10 documents runtime style selection through QtQuick.Controls, so all
# style plugins are imported by the scanner; this probe removes their static
# libraries from the link and relies on the Basic fallback.
# 变体实验: 导入后移除 Basic 之外的 Controls 样式插件。Qt 6.10 文档说明
# QtQuick.Controls 走运行时样式选择, 扫描器因此导入全部样式; 本探针把非
# Basic 样式的静态库从链接中移除, 依赖 Basic 回退。
option(PRISM_WASM_EXCLUDE_STYLES
       "Exclude non-Basic QtQuick.Controls style plugins (probe experiment)" OFF)
if(PRISM_WASM_EXCLUDE_STYLES)
    get_target_property(_prism_link_libs prism_wasm_link_probe LINK_LIBRARIES)
    set(_prism_kept_libs "")
    foreach(_lib IN LISTS _prism_link_libs)
        string(TOLOWER "${_lib}" _lib_lower)
        if(_lib_lower MATCHES "qtquickcontrols2(material|universal|fusion|imagine|fluentwinui3)styleplugin"
           OR _lib_lower MATCHES "particlesplugin")
            message(STATUS "nostyles: dropping ${_lib}")
        else()
            list(APPEND _prism_kept_libs "${_lib}")
        endif()
    endforeach()
    set_property(TARGET prism_wasm_link_probe PROPERTY LINK_LIBRARIES
                 "${_prism_kept_libs}")
endif()

set(EMSCRIPTEN_CXX_FLAGS "${CMAKE_CXX_FLAGS}")
list(APPEND EMSCRIPTEN_CXX_FLAGS "-DRUST_CXX_NO_EXCEPTIONS")
corrosion_set_env_vars(prism_wasm_cxxqt "CXXFLAGS=${EMSCRIPTEN_CXX_FLAGS}")
