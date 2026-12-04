// ToggleNavigationBarRow - One grouped row in the toggle navigation bar
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import "../.."
import ".."
import "."
import "NavigationTree.js" as NavigationTree

// ToggleNavigationBarRow - Delegate for one top row of ToggleNavigationBar
// ToggleNavigationBar 顶部一行的委托
// Extracted so the shell keeps orchestration only, and so the grouped-row
// animation lives in exactly one place per shell.
// 从外壳抽出, 让宿主只保留编排职责, 并让分组行动画在每类外壳里只有一处归属。
ToggleNavigationBarItem {
    id: control

    // ==================== Required Props 必需属性 ====================
    required property var host
    required property var rowWidth
    // The host's NavigationScrollFade; rows read their fade from it.
    // 宿主的 NavigationScrollFade; 行从它读取渐隐值。
    required property var fadeSource
    // Supplied by the owning Repeater 由所属 Repeater 注入
    required property int index
    required property var modelData

    // ==================== Readonly State 只读状态 ====================
    readonly property int rowDepth: host._rowDepthOf(index)
    readonly property bool rowSlot: rowDepth >= 0
    // Selection and routing both work in page space, so a group header can sit
    // in the model without owning a page. 选中与路由都走页面索引, 分组头不持有页面。
    readonly property int pageIndex:
        NavigationTree.pageIndexForModelIndex(host._safeModel, index)
    // For objectName lookup and external reads 供 objectName 定位与外部读取
    readonly property string itemText: text
    readonly property bool itemVisible:
        (!modelData || modelData.visible !== false) && rowSlot

    // A revealed row starts hidden and waits for its neighbours to clear before
    // fading in; revealing it immediately reads as doubled text.
    // 显形的行先隐藏, 等相邻行让开再淡入; 立刻显形会看起来像文字重影。
    property real _revealFactor: rowSlot ? 1 : 0

    onRowSlotChanged: host._syncRowReveal(control, rowSlot)

    // No fade-in here on purpose: the scroll fade is suspended while rows
    // travel, so a fade here would only read as a grey flash over the first
    // frames. 这里刻意不做淡入: 行移动期间滚动渐隐已暂停, 淡入只会表现为开头几帧发灰。

    visible: itemVisible
    text: modelData ? (modelData.text || "") : ""
    icon: modelData ? (modelData.icon || "") : ""
    selected: itemVisible && pageIndex >= 0 && pageIndex === host.currentIndex

    width: itemVisible ? rowWidth : 0
    height: itemVisible ? Enums.controlSize.buttonHeight : 0
    y: NavigationTree.rowYForModel(
        host._displayRows, index,
        Enums.controlSize.buttonHeight, Enums.spacing.xs)
    // Displaced rows glide to their new slot. 被挤动的行滑到新槽位。
    Behavior on y {
        enabled: host.groupAnimationEnabled
        NumberAnimation {
            duration: Enums.duration.fast
            easing.type: Easing.OutCubic
        }
    }
    depth: rowSlot ? rowDepth : 0
    hasChildren: host._ownsChildren(index)
    expanded: host._isExpandedRow(index)
    opacity: fadeSource.opacityAt(y, height) * _revealFactor

    onExpandToggled: host.toggleGroup(index)
    onClicked: host._handleRowClicked(index, pageIndex)
}
