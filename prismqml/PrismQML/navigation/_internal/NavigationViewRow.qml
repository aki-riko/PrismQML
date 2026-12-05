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
    // Slot and depth follow the host's layout rows, which hold a collapsing tail
    // group in place while it wipes out. 槽位与深度跟随宿主的布局行; 收起末尾分组时
    // 布局行让它留在原位擦除。
    readonly property int rowDepth: NavigationTree.depthForModel(host._layoutRows, index)
    readonly property bool rowSlot: rowDepth >= 0
    readonly property bool itemVisible:
        (!modelData || modelData.visible !== false) && rowSlot
    // Selection and routing both work in page space, so a group header can sit
    // in the model without owning a page. 选中与路由都走页面索引, 分组头不持有页面。
    readonly property int pageIndex: host._pageIndexOf(index)
    readonly property bool isGroupRow: pageIndex < 0

    // Driven by the host's NavigationGroupReveal: an entering row is held at 0
    // and fades in after its neighbours have nearly cleared.
    // 由宿主的 NavigationGroupReveal 驱动: 新出现的行先保持 0, 待相邻行基本让开后淡入。
    property real _revealFactor: 1
    // Entering and leaving rows jump to their slot instead of gliding there from
    // a stale y. 进出的行直接落到槽位, 不从陈旧的 y 滑过去。
    property bool _snapY: false

    visible: itemVisible
    width: itemVisible ? parent.width : 0
    height: itemVisible ? implicitHeight : 0
    // Explicit coordinates keep rows contiguous around hidden entries.
    // 显式坐标让隐藏项前后的行保持连续。
    y: NavigationTree.rowYForModel(
        host._layoutRows, index,
        Enums.controlSize.navItemHeight,
        Enums.controlSize.navItemSpacing)
    // Displaced rows glide to their new slot. 被挤动的行滑到新槽位。
    Behavior on y {
        enabled: host.groupAnimationEnabled && !control._snapY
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
    // The row carrying the page is selected, so a collapsed header that holds it
    // keeps the selected look on hover and press. 承载当前页的行即选中行, 承载它的
    // 折叠分组头在悬停与按下时也保持选中外观。
    selected: itemVisible
        && NavigationTree.carriesPage(host._carrierRows, host.currentIndex, index)
    compact: host.isCompact
    depth: rowSlot ? rowDepth : 0
    hasChildren: NavigationTree.ownsChildrenForModel(host._layoutRows, index)
    // The chevron turns at once, before any held rows let go. 箭头立即转动, 不等留存行放手。
    expanded: NavigationTree.expandedForModel(host._displayRows, index)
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
