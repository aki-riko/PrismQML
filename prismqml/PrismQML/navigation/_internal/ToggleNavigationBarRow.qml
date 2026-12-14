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
    // Slot and depth follow the host's layout rows, which hold a collapsing tail
    // group in place while it wipes out. 槽位与深度跟随宿主的布局行; 收起末尾分组时
    // 布局行让它留在原位擦除。
    readonly property int rowDepth: NavigationTree.depthForModel(host._layoutRows, index)
    readonly property bool rowSlot: rowDepth >= 0
    // Selection and routing both work in page space, so a group header can sit
    // in the model without owning a page. 选中与路由都走页面索引, 分组头不持有页面。
    readonly property int pageIndex:
        NavigationTree.pageIndexForModelIndex(host._safeModel, index)
    // For objectName lookup and external reads 供 objectName 定位与外部读取
    readonly property string itemText: text
    readonly property bool itemVisible:
        (!modelData || modelData.visible !== false) && rowSlot

    // Driven by the host's NavigationGroupReveal: an entering row is held at 0
    // and fades in after its neighbours have nearly cleared.
    // 由宿主的 NavigationGroupReveal 驱动: 新出现的行先保持 0, 待相邻行基本让开后淡入。
    property real _revealFactor: 1
    // Entering and leaving rows jump to their slot instead of gliding there from
    // a stale y. 进出的行直接落到槽位, 不从陈旧的 y 滑过去。
    property bool _snapY: false

    visible: itemVisible
    text: modelData ? (modelData.text || "") : ""
    icon: modelData ? (modelData.icon || "") : ""
    // Selection style is owned by the host shell (WinUI Left vs filled).
    // 选中样式归宿主外壳所有 (WinUI Left 或填充式)。
    neutralSelection: host.neutralSelection
    // The row carrying the page is selected, so a collapsed header that holds it
    // keeps the selected look on hover and press. 承载当前页的行即选中行, 承载它的
    // 折叠分组头在悬停与按下时也保持选中外观。
    selected: itemVisible
        && NavigationTree.carriesPage(host._carrierRows, host.currentIndex, index)

    width: itemVisible ? rowWidth : 0
    height: itemVisible ? Enums.controlSize.buttonHeight : 0
    y: NavigationTree.rowYForModel(
        host._layoutRows, index,
        Enums.controlSize.buttonHeight, Enums.spacing.xs)
    // Displaced rows glide to their new slot. 被挤动的行滑到新槽位。
    Behavior on y {
        enabled: host.groupAnimationEnabled && !control._snapY
        NumberAnimation {
            duration: Enums.duration.fast
            easing.type: Easing.OutCubic
        }
    }
    depth: rowSlot ? rowDepth : 0
    hasChildren: NavigationTree.ownsChildrenForModel(host._layoutRows, index)
    // The chevron turns at once, before any held rows let go. 箭头立即转动, 不等留存行放手。
    expanded: NavigationTree.expandedForModel(host._displayRows, index)
    opacity: fadeSource.opacityAt(y, height) * _revealFactor

    onExpandToggled: host.toggleGroup(index)
    onClicked: host._handleRowClicked(index, pageIndex)
}
