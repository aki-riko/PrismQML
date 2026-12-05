// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import "../../.."
import "_internal" as FilterBarInternal

// FilterBarCore - Filter base class 过滤器基类
// Pill buttons in gray container 药丸按钮在灰色容器中
// Supports: pure text / pure icon / icon+text (auto-detect) 支持纯文本/纯图标/图标+文本（自动识别）
Rectangle {
    id: control

    // ==================== Public Props 公开属性 ====================
    // Items format 选项格式:
    //   - String: "All" (text) or "Home" (icon name if PascalCase >3 chars)
    //   - Object: { text: "Home", icon: "Home" } or { text: "Home" } or { icon: "Home" }
    property var items: []
    property int currentIndex: 0  // Current selected index (exclusive mode) 当前选中索引（互斥模式）
    property bool exclusive: true  // true=单选, false=多选
    property var selectedIndices: [0]  // Selected indexes (multi-select mode) 选中索引（多选模式）
    property int iconSize: Enums.iconSize.s  // Icon size for filter items 过滤项图标尺寸

    // ==================== Readonly State 只读状态 ====================
    readonly property var _safeItems:
        items === null || items === undefined ? []
        : (typeof items.length === "number" ? items : [])
    readonly property var _safeSelectedIndices:
        selectedIndices === null || selectedIndices === undefined ? []
        : (typeof selectedIndices.length === "number" ? selectedIndices : [])

    // Color callables can be overridden by subclasses 颜色回调可由子类覆盖
    // Container background 容器背景色
    property var getContainerColor: function() {
        return Enums.stateColor.filterContainer
    }

    // Item background 选项背景色
    property var getItemBackgroundColor: function(selected, hovered) {
        if (selected) {
            return Enums.accentColor
        }
        if (hovered) {
            return Enums.stateColor.filterItemHover
        }
        return Enums.transparent
    }

    // Item text color 选项文字颜色
    property var getItemTextColor: function(selected) {
        if (selected) {
            return Enums.themeColors.accentForeground
        }
        return Enums.textColor.primary
    }

    // ==================== Signals 信号 ====================
    // Request only: the host writes currentIndex back 只请求, 单选索引由宿主回写
    signal itemClicked(int index)
    // Request only: the payload is the toggled multi-select array, host writes it back
    // 多选点击请求, 参数是切换后的新数组, 宿主写回 selectedIndices
    signal selectionRequested(var indices)
    // State notifications from any source, never directly from a click. selectionChanged
    // fires on every new array assigned to selectedIndices, even with identical content;
    // indexChanged fires only when currentIndex takes a different value.
    // 状态变化通知, 不管是谁改的, 但不由点击直接发出。selectionChanged 在每次给
    // selectedIndices 赋新数组时都会发, 内容相同也发; indexChanged 只在 currentIndex 取到不同值时发。
    signal selectionChanged(var indices)
    signal indexChanged(int index)  // Renamed to avoid conflict with currentIndex property 重命名避免与属性冲突

    // ==================== Public Methods 公开方法 ====================
    // Parse item data - auto detect icon/text 解析选项数据 - 自动识别图标/文本
    // Returns: { icon: string, text: string }
    function parseItem(data) {
        // Object format 对象格式
        if (typeof data === "object" && data !== null) {
            return {
                icon: data.icon || "",
                text: data.text || ""
            }
        }
        // String format - auto detect 字符串格式 - 自动识别
        if (typeof data === "string") {
            // Check for icon name (PascalCase, >3 chars) 检查是否为图标名称（PascalCase，>3 字符）
            var isIconName = /^[A-Z][a-zA-Z0-9]+$/.test(data) && data.length > 3
            if (isIconName) {
                return { icon: data, text: "" }
            }
            return { icon: "", text: data }
        }
        return { icon: "", text: String(data) }
    }

    // Calculate item position for sliding indicator 计算滑动指示器位置
    function getItemX(idx) {
        if (idx < 0 || idx >= contentLayer.itemRepeater.count) return 0
        var x = 0
        for (var i = 0; i < idx; i++) {
            var item = contentLayer.itemRepeater.itemAt(i)
            if (item) x += item.width + Enums.spacing.xs
        }
        return x
    }

    function getItemWidth(idx) {
        if (idx < 0 || idx >= contentLayer.itemRepeater.count) return 0
        var item = contentLayer.itemRepeater.itemAt(idx)
        return item ? item.width : 0
    }

    function getCurrentIndex() { return currentIndex }

    function isEnabled() { return enabled }

    // ==================== Internal Methods 内部方法 ====================
    // Normalize a selection payload to a fresh array copy; null/undefined become empty.
    // 把选中载荷归一化为新的数组副本; null/undefined 归为空数组。
    function _normalizeIndices(value) {
        if (value === null || value === undefined) return []
        if (typeof value.length !== "number") return []
        if (typeof value === "string") return []
        return Array.isArray(value) ? value.slice() : Array.prototype.slice.call(value)
    }

    // ==================== Size 尺寸 ====================
    implicitWidth: contentLayer.contentWidth + Enums.spacing.m * 2
    implicitHeight: Enums.controlSize.inputHeightLarge  // 40
    radius: Enums.surfaceRadius(Enums.radius.small)

    // Appearance 外观
    color: getContainerColor()
    opacity: enabled ? 1.0 : 0.5
    onCurrentIndexChanged: indexChanged(currentIndex)
    // Notify with a normalized copy of the incoming value. Using the readonly mirror
    // would report the previous array (it is still latched within this frame), while
    // passing the raw value would leak null to listeners. Hosts that assign null get
    // an empty selection, matching _safeSelectedIndices.
    // 用规范化后的入参发通知: 只读镜像在同一帧内还停在旧数组, 而原样传值会把 null
    // 泄漏给监听方。宿主赋 null 时按空集处理, 与 _safeSelectedIndices 一致。
    onSelectedIndicesChanged: selectionChanged(_normalizeIndices(selectedIndices))

    // ==================== Content 内容 ====================
    FilterBarInternal.FilterBarContent {
        id: contentLayer
        filterControl: control
    }
}
