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
    readonly property real contentHeight: {
        // 🔴 必须读本对象自己的 `loaderItem`，不能写 `host.loaderItem`：
        //    `loaderItem` 是这里的 required property，而 `host`（LineEditCore）
        //    上**没有**这个属性，`host.loaderItem` 恒为 undefined。
        //    后果：永远走 falsy 分支返回 inputHeightCompact，于是多行标签停留在
        //    单行高度、标签溢出到框外（2026-11-29 实测：tagsFlow 三行 108px，
        //    输入框仍只有 28px）。
        //    Read this object's own `loaderItem`; `host` has no such property.
        var loaded = loaderItem
        switch (host.inputType) {
            case Enums.input.type_label:
                return Enums.controlSize.inputHeightLabel
            case Enums.input.type_tag:
                // Single-line mode keeps a fixed one-row height; overflow scrolls
                // 单行模式固定一行高度，溢出靠横向滚动而不是增高
                if (host.singleLine) return Enums.controlSize.inputHeightCompact
                return Math.max(
                    Enums.controlSize.inputHeightCompact,
                    loaded ? loaded.contentHeight : Enums.controlSize.inputHeightCompact
                )
            default:
                return Enums.controlSize.inputHeight
        }
    }
}
