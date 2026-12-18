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
// have nearly cleared; a row that loses its slot hides at once. The indicator
// glide lives in NavigationGroupGlide. Both shells route every toggle through here.
// 参照 ComboBoxTree: 被挤动的行滑到新槽位; 新获得槽位的行就地出现、先保持透明,
// 待相邻行基本让开后再淡入; 失去槽位的行立即隐藏。指示条滑动由 NavigationGroupGlide
// 负责。两个外壳的每次开合都经过这里。
QtObject {
    id: control

    // ==================== Required Props 必需属性 ====================
    required property var host  // NavigationView / ToggleNavigationBar
    // The host's top Repeater; rows are looked up by model index.
    // 宿主的顶部 Repeater; 按模型下标取行。
    required property var repeater

    // ==================== Public Props 公开属性 ====================
    // Fade-in progress of the rows entering in the current pass 本轮新出现行的淡入进度
    property real progress: 1

    // ==================== Readonly State 只读状态 ====================
    // Hosts ease their content height and fade edges while a pass runs, and clip
    // to that eased height, the way ComboBoxTree's popup edge moves.
    // 一轮进行期间, 宿主让内容高度与渐隐边缘随之缓动, 并裁到缓动中的高度, 如同
    // ComboBoxTree 弹层边缘的移动。
    readonly property bool running: motion.running
    // Rows the host lays out by: the display rows, except that a collapsing tail
    // group keeps its slots until the eased edge has wiped it out.
    // 宿主据以布局的行: 即显示行; 唯独收起末尾分组时保留其槽位, 直到缓动的边缘把它擦除。
    readonly property var layoutRows: _held !== null ? _held : host._displayRows

    // ==================== Internal Props 内部属性 ====================
    property var _enteringRows: []
    property var _leavingRows: []
    // Pre-toggle rows held for a collapsing tail group 收起末尾分组时留存的开合前显示行
    property var _held: null
    // Whether the pass moves any row; a tail group moves none, so its rows fade
    // in at once instead of waiting for neighbours that never move.
    // 本轮是否有行移动; 末尾分组没有, 其新行立即淡入, 不必等永远不动的相邻行。
    property bool _shifting: true
    // QtObject has no default property, so helpers and animations are held as
    // properties. QtObject 没有默认属性, helper 与动画作为属性持有。
    property NavigationGroupGlide glider: NavigationGroupGlide { host: control.host }
    // A page switch mid-pass hands the indicator to the host's own animation.
    // 本轮中途切页时, 指示条交还宿主自己的切页动画。
    property Connections pageWatch: Connections {
        function onCurrentIndexChanged() { control.glider.handBack(control._carrier()) }
        target: control.running ? control.host : null
    }
    // Held rows are indexed by model row, so a new model lands the pass.
    // 留存行按模型下标索引, 因此换模型时本轮立即落定。
    property Connections modelWatch: Connections {
        function onModelChanged() { control._land() }
        target: control.running ? control.host : null
    }
    // The glide matches ComboBoxTree's displaced transition, the pause and fade
    // its add transition. 滑动对应 ComboBoxTree 的 displaced 过渡, 暂停与淡入对应其 add 过渡。
    property SequentialAnimation motion: SequentialAnimation {
        ParallelAnimation {
            NumberAnimation {
                target: control.glider; property: "progress"; from: 0; to: 1
                duration: Enums.duration.fast; easing.type: Easing.OutCubic
            }
            SequentialAnimation {
                PauseAnimation {
                    duration: control._shifting ? Enums.duration.ultraFast : Enums.duration.none
                }
                NumberAnimation {
                    target: control; property: "progress"; from: 0; to: 1
                    duration: Enums.duration.fast; easing.type: Easing.OutCubic
                }
            }
        }
        // Settle without stopping: this runs inside the animation itself.
        // 只落定不停止: 这里运行在动画自身内部。
        ScriptAction { script: control._settle() }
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
        var next = NavigationTree.toggledGroups(
            host._expandedGroups, item.text, host.defaultGroupsExpanded)
        var after = NavigationTree.buildRows(
            host._safeModel, next, host.defaultGroupsExpanded)
        // Where the indicator stands now, read before an interrupted pass lands.
        // 指示条此刻的位置, 须在被打断的上一轮落定前读取。
        var from = _carrier()
        var fromY = glider.origin(from)
        _begin(_rowItems(NavigationTree.appearingRows(before, after)),
               _rowItems(NavigationTree.appearingRows(after, before)),
               NavigationTree.shiftsRows(before, after) ? null : before)
        host._expandedGroups = next
        if (!running) {
            // A carrier can change without moving, and a still row emits no y
            // change; place the indicator once. 承载行可能改变却不移动, 不动的行
            // 不发出 y 变化; 因此单独放置一次。
            Qt.callLater(host._syncIndicatorToRows)
            return
        }
        glider.begin(from, fromY, _carrier())
    }

    // ==================== Internal Methods 内部方法 ====================
    // Row carrying the current page, or null for a bottom page 承载当前页的行; 底部页为 null
    function _carrier() {
        var carriers = host._carrierRows
        var page = host.currentIndex
        return _rowItems([page >= 0 && page < carriers.length ? carriers[page] : -1])[0] || null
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
    // rows displayed on both sides of the toggle glide. `stillRows` is the
    // pre-toggle layout when no row moves (a tail group), else null.
    // 进出的行直接跳到槽位(_snapY); 只有开合前后都显示的行才滑动。没有行移动时
    // (末尾分组) stillRows 为开合前布局, 否则为 null。
    function _begin(entering, leaving, stillRows) {
        _land()
        if (!host.groupAnimationEnabled) return
        _shifting = stillRows === null
        // Must be held before the expanded set changes, or the rows drop out.
        // 必须在展开集合变化之前留存, 否则这些行会先消失。
        if (!_shifting && leaving.length > 0) _held = stillRows
        for (var i = 0; i < leaving.length; i++) leaving[i]._snapY = true
        for (var j = 0; j < entering.length; j++) {
            entering[j]._snapY = true
            entering[j]._revealFactor = 0
        }
        _enteringRows = entering
        _leavingRows = leaving
        progress = 0
        glider.progress = 0
        motion.restart()
    }

    // Stop and settle the current pass when a new toggle interrupts it.
    // 新的开合打断本轮时, 停止并落定本轮。
    function _land() {
        motion.stop()
        _settle()
    }

    // Land every row of the pass and put the indicator on its final row.
    // 让本轮所有行落定, 并把指示条放到最终所在行。
    function _settle() {
        // Release held slots while rows still snap, so they hide in place.
        // 趁行仍在跳位时释放留存槽位, 让它们就地隐藏。
        _held = null
        var rows = _enteringRows.concat(_leavingRows)
        _enteringRows = []
        _leavingRows = []
        for (var i = 0; i < rows.length; i++) {
            if (!rows[i]) continue
            rows[i]._snapY = false
            rows[i]._revealFactor = 1
        }
        glider.settle()
        progress = 1
    }

    onProgressChanged: {
        for (var i = 0; i < _enteringRows.length; i++) {
            if (_enteringRows[i]) _enteringRows[i]._revealFactor = progress
        }
    }
}
