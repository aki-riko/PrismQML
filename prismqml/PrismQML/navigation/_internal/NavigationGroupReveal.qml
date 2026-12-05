// NavigationGroupReveal - Staged reveal for expanding navigation rows
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import "../.."
import "NavigationTree.js" as NavigationTree

// NavigationGroupReveal - Two-phase group expand/collapse 分组展开/收起的两段动画
//
// Follows ComboBoxTree: displaced rows glide to their new slot while a row that
// gains a slot appears in place, transparent, and fades in once its neighbours
// have nearly cleared. Sliding a new row in from elsewhere, or showing it at
// once, makes it overlap a row that is still travelling, which reads as doubled
// text. A row that loses its slot hides at once. Both shells route every toggle
// through here, so the ordering cannot drift between them.
// 参照 ComboBoxTree: 被挤动的行滑到新槽位; 新获得槽位的行就地出现、先保持透明,
// 待相邻行基本让开后再淡入。从别处滑入或立刻显形都会压在仍在移动的行上, 看起来像
// 文字重影。失去槽位的行立即隐藏。两个外壳的每次开合都经过这里, 顺序不会各自漂移。
QtObject {
    id: control

    // ==================== Required Props 必需属性 ====================
    required property var host  // NavigationView / ToggleNavigationBar
    // The host's top Repeater; rows are looked up by model index.
    // 宿主的顶部 Repeater; 按模型下标取行。
    required property var repeater

    // ==================== Public Props 公开属性 ====================
    // Hosts AND this into the fade binding (`active: enabled && !suspendFade`).
    // Content height jumps to its final value the moment a group opens, so new
    // rows are born inside the bottom fade band; the "more below" hint steps
    // aside until the pass lands. 宿主把它并进渐隐绑定。分组一打开内容高度就跳到
    // 终值, 新行一出生就落在底部渐隐带里, 因此"下面还有内容"的提示在本轮落定前先让位。
    property bool suspendFade: false
    // Fade-in progress of the rows entering in the current pass 本轮新出现行的淡入进度
    property real progress: 1

    // ==================== Readonly State 只读状态 ====================
    readonly property bool running: motion.running

    // ==================== Internal Props 内部属性 ====================
    // Rows touched by the current pass 本轮涉及的行
    property var _enteringRows: []
    property var _leavingRows: []
    // Row carrying the selection during the pass; the indicator follows it.
    // 本轮承载选中的行; 指示条跟随它。
    property var _carrierRow: null
    // QtObject has no default property, so animations are held as properties.
    // The pause and fade match ComboBoxTree's add transition; the pass outlasts
    // the rows' `Behavior on y`, so the indicator tracks the full displacement.
    // QtObject 没有默认属性, 动画作为属性持有。暂停与淡入与 ComboBoxTree 的 add 过渡
    // 一致; 整轮时长长于行的 Behavior on y, 指示条因此能跟完整个位移。
    property SequentialAnimation motion: SequentialAnimation {
        PauseAnimation { duration: Enums.duration.ultraFast }
        NumberAnimation {
            target: control
            property: "progress"
            from: 0
            to: 1
            duration: Enums.duration.fast
            easing.type: Easing.OutCubic
        }
        // Settle without stopping: this runs inside the animation itself.
        // 只落定不停止: 这里运行在动画自身内部。
        ScriptAction { script: control._settle() }
    }
    // The indicator lives outside the list, so it follows its row's y. A frame
    // callback would tick before the rows' Behavior and trail them by a frame.
    // 指示条在列表之外, 因此跟随所在行的 y。逐帧回调会先于行的 Behavior 执行,
    // 落后一帧。
    property Connections follower: Connections {
        function onYChanged() { control.host._syncIndicatorToRows() }
        target: control._carrierRow
    }
    // One frame after landing so the landing frame is painted before the fade
    // band recolours rows. 落定后一帧再恢复渐隐, 让落位帧先上屏。
    property Timer restoreTimer: Timer {
        objectName: "navigationGroupRevealRestoreTimer"
        interval: Enums.duration.none
        repeat: false
        onTriggered: control.suspendFade = false
    }

    // ==================== Public Methods 公开方法 ====================
    // Toggle the group at a model index. Rows are marked before the expanded set
    // changes, because their y bindings move the moment it does.
    // 切换模型下标处的分组。必须在展开集合变化之前标记行, 因为行的 y 绑定会在
    // 集合变化的同一刻移动。
    function toggle(modelIndex) {
        var item = host._safeModel[modelIndex]
        if (!item) return
        var before = host._displayRows
        var next = NavigationTree.toggledGroups(host._expandedGroups, item.text)
        var after = NavigationTree.buildRows(host._safeModel, next)
        _begin(_rowItems(NavigationTree.appearingRows(before, after)),
               _rowItems(NavigationTree.appearingRows(after, before)))
        host._expandedGroups = next
        if (running) _carrierRow = _rowItems([_carrierIndex()])[0] || null
        // The carrier may itself have changed (a group opening on the selected
        // page), and a row that does not move emits no y change; place it once.
        // 承载行本身可能已改变(选中页所在分组被打开), 而不移动的行不会发出 y 变化;
        // 因此单独放置一次指示条。
        Qt.callLater(host._syncIndicatorToRows)
    }

    // ==================== Internal Methods 内部方法 ====================
    // Model row carrying the current page, or -1 for a bottom page.
    // 承载当前页的模型行; 底部页返回 -1。
    function _carrierIndex() {
        var carriers = host._carrierRows
        var page = host.currentIndex
        return page >= 0 && page < carriers.length ? carriers[page] : -1
    }

    function _rowItems(indices) {
        var rows = []
        for (var i = 0; i < indices.length; i++) {
            var index = indices[i]
            var row = index >= 0 && index < repeater.count ? repeater.itemAt(index) : null
            if (row) rows.push(row)
        }
        return rows
    }

    // Entering and leaving rows jump straight to their slot (`_snapY`); only
    // rows displayed on both sides of the toggle glide.
    // 进出的行直接跳到槽位(_snapY); 只有开合前后都显示的行才滑动。
    function _begin(entering, leaving) {
        _land()
        restoreTimer.stop()
        if (!host.groupAnimationEnabled) return
        for (var i = 0; i < leaving.length; i++) leaving[i]._snapY = true
        for (var j = 0; j < entering.length; j++) {
            entering[j]._snapY = true
            entering[j]._revealFactor = 0
        }
        _enteringRows = entering
        _leavingRows = leaving
        progress = 0
        suspendFade = true
        motion.restart()
    }

    // Stop and settle the current pass when a new toggle interrupts it.
    // 新的开合打断本轮时, 停止并落定本轮。
    function _land() {
        motion.stop()
        _settle()
    }

    // Land every row of the pass and place the indicator on its final row.
    // 让本轮所有行落定, 并把指示条放到最终所在行。
    function _settle() {
        var rows = _enteringRows.concat(_leavingRows)
        _enteringRows = []
        _leavingRows = []
        _carrierRow = null
        for (var i = 0; i < rows.length; i++) {
            if (!rows[i]) continue
            rows[i]._snapY = false
            rows[i]._revealFactor = 1
        }
        progress = 1
        if (suspendFade) restoreTimer.restart()
        host._syncIndicatorToRows()
    }

    onProgressChanged: {
        for (var i = 0; i < _enteringRows.length; i++) {
            if (_enteringRows[i]) _enteringRows[i]._revealFactor = progress
        }
    }
}
