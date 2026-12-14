// ToggleNavigationBarBottom - Pinned bottom rows 固定底部行
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
// Enums lives on the root module, so "../.." is required to resolve it.
// Enums 在根模块上, 必须用 "../.." 才能解析到。
import "../.."
import ".."
import "."
import "NavigationLayout.js" as NavigationLayout

// ToggleNavigationBarBottom - Owns the pinned bottom item list 承载固定底部项列表
// Extracted so the shell keeps orchestration only, per the modularization rule.
// 从外壳抽出, 让宿主只保留编排职责, 符合模块化规范。
Item {
    id: root

    // ==================== Required Props 必需属性 ====================
    required property var host
    required property var items
    required property int currentIndex
    required property bool fillWidth
    required property var pageIndexMap

    // ==================== Public Props 公开属性 ====================
    readonly property alias repeater: bottomRep

    // ==================== Signals 信号 ====================
    signal itemClicked(int index)

    height: NavigationLayout.contentHeight(
        root.items, Enums.controlSize.buttonHeight, Enums.spacing.xs)

    // ==================== Content 内容 ====================
    Repeater {
        id: bottomRep

        model: root.items

        delegate: ToggleNavigationBarItem {
            id: bottomNavItem

            required property int index
            required property var modelData

            readonly property int globalIndex: (root.host._safeModel || []).length + index
            // For objectName lookup and external reads 供 objectName 定位与外部读取
            readonly property string itemText: text
            readonly property bool itemSelectable: !modelData || modelData.selectable !== false
            readonly property bool itemVisible: !modelData || modelData.visible !== false

            visible: itemVisible
            text: modelData ? (modelData.text || "") : ""
            icon: modelData ? (modelData.icon || "") : ""
            // Bottom rows follow the host's selection style, like the top rows.
            // 底部行与顶部行一样跟随宿主的选中样式。
            neutralSelection: root.host.neutralSelection
            width: itemVisible ? (root.fillWidth ? parent.width : contentWidth) : 0
            height: itemVisible ? Enums.controlSize.buttonHeight : 0
            y: NavigationLayout.itemY(
                root.items, index, Enums.controlSize.buttonHeight, Enums.spacing.xs)

            // Bottom page items use key to find page index 底部页面项通过 key 查找页面索引来判断渲染状态
            selected: {
                if (!itemVisible) return false
                var item = root.items[index]
                var hasKey = item && item.key !== undefined
                var isSelectable = item && item.selectable !== false
                if (hasKey && isSelectable) {
                    // Page item: check if current page matches key 页面项：检查当前页面是否匹配 key
                    return root.currentIndex === root.pageIndexMap[item.key]
                }
                return false  // Function items are never selected 功能项永不选中
            }

            // Always emit signal, let window handle page switch 始终发送信号，让窗口组件处理页面切换
            onClicked: root.itemClicked(bottomNavItem.index)
        }
    }
}
