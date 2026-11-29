// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import "../../../.."

// LineEditSizeHelper - Content size rules for LineEdit 输入框内容尺寸规则
//
// Owns the per-inputType sizing switch so LineEditCore stays a thin entry that only
// wires public properties and children.
// 承载按 inputType 分支的尺寸计算，使 LineEditCore 只保留公开属性与子元素装配。
//
// Note: this file imports the PrismQML root module, so ``Enums`` is available here.
// 注意：本文件导入了 PrismQML 根模块，因此此处可以使用 ``Enums``。
QtObject {
    id: helper

    // ==================== Required Props 必需属性 ====================
    required property var host
    // The loaded variant item; tag mode measures it 已加载的变体项; 标签模式据此测高
    required property var loaderItem

    // ==================== Readonly State 只读状态 ====================
    // Search inputs may collapse, so their width depends on expansion state.
    // 搜索输入可折叠，宽度随展开状态变化。
    readonly property int contentWidth: {
        switch (host.inputType) {
            case Enums.input.type_label:
                return Enums.controlSize.lineEditLabelWidth
            case Enums.input.type_tag:
                return Enums.controlSize.lineEditTagWidth
            default:
                if (host._isSearch && host.collapsible) {
                    return host.expanded ? host.expandedWidth : host.collapsedWidth
                }
                return Enums.controlSize.inputDefaultWidth
        }
    }

    // Tag mode grows to fit the wrapped tag rows, never below the compact height.
    // 标签模式随标签换行增高，不低于紧凑高度。
    readonly property int contentHeight: {
        var loaded = host.loaderItem
        switch (host.inputType) {
            case Enums.input.type_label:
                return Enums.controlSize.inputHeightLabel
            case Enums.input.type_tag:
                return Math.max(
                    Enums.controlSize.inputHeightCompact,
                    loaded ? loaded.contentHeight : Enums.controlSize.inputHeightCompact
                )
            default:
                return Enums.controlSize.inputHeight
        }
    }
}
