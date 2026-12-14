# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

# Prism wasm build helpers. Prism wasm 构建辅助函数。
#
# Contract: call prism_wasm_drop_unused_controls_styles(<target>) AFTER
# qt_import_qml_plugins(<target>). Qt registers qt_import_qml_plugins as an
# executable finalizer (Qt6QmlMacros.cmake:4807 in v6.10.3), which runs later
# via qt6_finalize_target (Qt6CoreMacros.cmake:937-942). That later call is a
# no-op once _QT_QML_PLUGINS_IMPORTED is set by the explicit call
# (Qt6QmlMacros.cmake:4683-4701), so styles removed here are not re-added.
# The function warns if no style or style impl plugin is present, which means it
# was called before the explicit import.
# 契约: 必须在 qt_import_qml_plugins(<target>) 之后调用。Qt 把
# qt_import_qml_plugins 注册为可执行文件 finalizer(Qt6QmlMacros.cmake:4807,
# v6.10.3), 之后经 qt6_finalize_target(Qt6CoreMacros.cmake:937-942) 再执行一次;
# 显式调用已设置 _QT_QML_PLUGINS_IMPORTED(Qt6QmlMacros.cmake:4683-4701),
# finalizer 会直接返回, 不会把移掉的样式再加回来。若目标上没有样式插件
# (含 impl 插件, 调用过早), 函数会给出 WARNING。
#
# Prism 运行时本来就强制 Basic 样式: C++ Accessors.h init_style() 与 Python
# utils.py init_style() 都设置 QT_QUICK_CONTROLS_STYLE=Basic, 仓内也没有
# QtQuick.Controls.<style> 的显式 import, 因此移除其它样式与现有行为一致。
# 该函数只在 wasm 目标生效, 桌面/Android/iOS 直接返回。
#
# 非 Basic 样式在链接里有两套插件, 必须一起移除:
#   * `qtquickcontrols2<style>styleplugin`      QStyle 侧实现
#   * `qtquickcontrols2<style>styleimplplugin`  QML 侧实现(QML 模块
#     `QtQuick.Controls.<style>.impl`)
# 来源是 Qt 的静态插件导入链路: QtQuick.Controls 模块 qmldir 由
# OPTIONAL_IMPORTS 生成 `optional import QtQuick.Controls.<style> auto`
# (qtdeclarative v6.10.3 src/quickcontrols/CMakeLists.txt), qmlimportscanner
# 解析 qmldir imports 时把 optional import 也计入依赖
# (tools/qmlimportscanner/main.cpp:214-225), 于是 `_conf.cmake` 里每个样式与
# 它自己的 `.impl` 模块各占一条 LINKTARGET; qt6_import_qml_plugins 对每条
# LINKTARGET 直接 target_link_libraries (Qt6QmlMacros.cmake:4730-4787)。
# 样式插件另有指向 impl 插件的静态依赖
# (src/quickcontrols/material/CMakeLists.txt 的
# _qt_internal_add_qml_static_plugin_dependency), 但 impl 同时被扫描器直接
# 链入, 所以只移除 styleplugin 时 impl 资源仍留在 wasm 里。
function(prism_wasm_drop_unused_controls_styles target)
    if(NOT (EMSCRIPTEN OR CMAKE_SYSTEM_NAME STREQUAL "Emscripten"))
        return()
    endif()
    if(NOT TARGET "${target}")
        message(WARNING
            "prism_wasm_drop_unused_controls_styles: unknown target '${target}'")
        return()
    endif()
    get_target_property(_prism_libs "${target}" LINK_LIBRARIES)
    if(NOT _prism_libs)
        message(WARNING
            "prism_wasm_drop_unused_controls_styles(${target}): target has no "
            "LINK_LIBRARIES; call qt_import_qml_plugins(${target}) first")
        return()
    endif()

    set(_prism_kept_libs "")
    set(_prism_dropped 0)
    foreach(_prism_lib IN LISTS _prism_libs)
        string(TOLOWER "${_prism_lib}" _prism_lib_lower)
        if(_prism_lib_lower MATCHES
           "qtquickcontrols2(material|universal|fusion|imagine|fluentwinui3)style(impl)?plugin")
            message(STATUS "prism: dropping unused Controls style plugin ${_prism_lib}")
            math(EXPR _prism_dropped "${_prism_dropped} + 1")
        else()
            list(APPEND _prism_kept_libs "${_prism_lib}")
        endif()
    endforeach()

    if(_prism_dropped EQUAL 0)
        message(WARNING
            "prism_wasm_drop_unused_controls_styles(${target}): no "
            "qtquickcontrols2*styleplugin / *styleimplplugin found; call "
            "qt_import_qml_plugins(${target}) "
            "before this function (the Qt finalizer runs later and will not help)")
        return()
    endif()
    set_property(TARGET "${target}" PROPERTY LINK_LIBRARIES "${_prism_kept_libs}")
endfunction()
