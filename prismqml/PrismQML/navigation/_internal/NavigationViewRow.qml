// NavigationViewRow - One grouped row in the expandable navigation view
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import "../.."
import ".."
import "."
import "NavigationTree.js" as NavigationTree

// NavigationViewRow - Delegate for one top row of NavigationView
// NavigationView 顶部一行的委托
// Extracted so the shell keeps orchestration only, and so the grouped-row
// animation lives in exactly one place per shell.
// 从外壳抽出, 让宿主只保留编排职责, 并让分组行动画在每类外壳里只有一处归属。
NavigationViewItem {
    id: control

    // ==================== Required Props 必需属性 ====================
    required property var host
    // The host's NavigationScrollFade; rows read their fade from it.
    // 宿主的 NavigationScrollFade; 行从它读取渐隐值。
    required property var fadeSource
    // Supplied by the owning Repeater 由所属 Repeater 注入
    required property int index
    required property var modelData

    // ==================== Readonly State 只读状态 ====================
    readonly property int rowDepth: host._rowDepthOf(index)
    readonly property bool rowSlot: rowDepth >= 0
    readonly property bool itemVisible:
        (!modelData || modelData.visible !== false) && rowSlot
    // Selection and routing both work in page space, so a group header can sit
    // in the model without owning a page. 选中与路由都走页面索引, 分组头不持有页面。
    readonly property int pageIndex: host._pageIndexOf(index)
    readonly property bool isGroupRow: pageIndex < 0

    // A revealed row starts hidden and waits for its neighbours to clear before
    // fading in; revealing it immediately reads as doubled text.
    // 显形的行先隐藏, 等相邻行让开再淡入; 立刻显形会看起来像文字重影。
    property real _revealFactor: rowSlot ? 1 : 0

    onRowSlotChanged: host._syncRowReveal(control, rowSlot)

    // No fade-in here on purpose: the scroll fade is suspended while rows
    // travel, so there is nothing to blend against and a fade here would only
    // read as a grey flash over the first frames.
    // 这里刻意不做淡入: 行移动期间滚动渐隐已暂停, 无从混合, 淡入只会表现为开头几帧
    // 发灰闪烁。

    visible: itemVisible
    width: itemVisible ? parent.width : 0
    height: itemVisible ? implicitHeight : 0
    // Explicit coordinates keep rows contiguous around hidden entries.
    // 显式坐标让隐藏项前后的行保持连续。
    y: NavigationTree.rowYForModel(
        host._displayRows, index,
        Enums.controlSize.navItemHeight,
        Enums.controlSize.navItemSpacing)
    // Displaced rows glide to their new slot. 被挤动的行滑到新槽位。
    Behavior on y {
        enabled: host.groupAnimationEnabled
        NumberAnimation {
            duration: Enums.duration.fast
            easing.type: Easing.OutCubic
        }
    }

    text: modelData ? (modelData.text || "") : ""
    icon: modelData ? (modelData.icon || "") : ""
    toolTipText: host.showCompactItemToolTips && host.isCompact ? text : ""
    toolTipShowDelay: host.compactItemToolTipShowDelay
    toolTipPosition: Enums.position.right
    selected: itemVisible && !isGroupRow && pageIndex === host.currentIndex
    compact: host.isCompact
    depth: rowSlot ? rowDepth : 0
    hasChildren: host._ownsChildren(index)
    expanded: host._isExpandedRow(index)
    // Scroll fade stays the single owner of row opacity; the reveal factor
    // multiplies into it instead of replacing the binding.
    // 滚动渐隐仍是行透明度的唯一归属; 显形因子乘进去而不是替换绑定。
    opacity: fadeSource.opacityAt(y, height) * _revealFactor

    onClicked: {
        // A group header only toggles; it owns no page to switch to.
        // 分组头只切换展开, 它没有可切换的页面。
        if (isGroupRow) host.toggleGroup(index)
        else host._onItemClicked(pageIndex, false)
    }
    onExpandToggled: host.toggleGroup(index)
}
