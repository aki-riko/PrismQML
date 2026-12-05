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
// have nearly cleared; a row that loses its slot hides at once. When a toggle
// hands the selection to another row, the indicator glides there on the rows'
// rhythm instead of jumping. Both shells route every toggle through here.
// 参照 ComboBoxTree: 被挤动的行滑到新槽位; 新获得槽位的行就地出现、先保持透明,
// 待相邻行基本让开后再淡入; 失去槽位的行立即隐藏。开合把选中交给另一行时, 指示条
// 按行的节奏滑过去而不是瞬移。两个外壳的每次开合都经过这里。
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
    // Indicator glide progress, on the displaced rows' rhythm 指示条滑动进度, 与被挤动行同节奏
    property real glide: 1

    // ==================== Readonly State 只读状态 ====================
    // Hosts ease their content height and fade edges while a pass runs.
    // 一轮进行期间, 宿主让内容高度与渐隐边缘随之缓动。
    readonly property bool running: motion.running

    // ==================== Internal Props 内部属性 ====================
    property var _enteringRows: []
    property var _leavingRows: []
    // Row carrying the selection during the pass; the indicator follows it.
    // 本轮承载选中的行; 指示条跟随它。
    property var _carrierRow: null
    // Content y the indicator glides from when the selection changed rows.
    // 选中换行时指示条的滑动起点(内容坐标)。
    property bool _gliding: false
    property real _glideFromY: 0
    // QtObject has no default property, so animations are held as properties.
    // The glide matches ComboBoxTree's displaced transition, the pause and fade
    // its add transition. QtObject 没有默认属性, 动画作为属性持有。滑动对应
    // ComboBoxTree 的 displaced 过渡, 暂停与淡入对应其 add 过渡。
    property SequentialAnimation motion: SequentialAnimation {
        ParallelAnimation {
            NumberAnimation {
                target: control; property: "glide"; from: 0; to: 1
                duration: Enums.duration.fast; easing.type: Easing.OutCubic
            }
            SequentialAnimation {
                PauseAnimation { duration: Enums.duration.ultraFast }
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
    // The indicator lives outside the list, so it follows its row's y. A frame
    // callback would tick before the rows' Behavior and trail them by a frame.
    // 指示条在列表之外, 因此跟随所在行的 y。逐帧回调会先于行的 Behavior 执行, 落后一帧。
    property Connections follower: Connections {
        function onYChanged() { control._follow() }
        target: control._carrierRow
    }
    // A page switch mid-pass hands the indicator back to the host's own animation.
    // 本轮中途切页时, 指示条交还宿主自己的切页动画。
    property Connections pageWatch: Connections {
        function onCurrentIndexChanged() { control._release() }
        target: control.running ? control.host : null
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
        // Where the indicator stands now, read before an interrupted pass lands.
        // 指示条此刻的位置, 须在被打断的上一轮落定前读取。
        var from = _carrier()
        var fromY = from ? from.y + host._indicatorShift : 0
        _begin(_rowItems(NavigationTree.appearingRows(before, after)),
               _rowItems(NavigationTree.appearingRows(after, before)))
        host._expandedGroups = next
        if (!running) {
            // A carrier can change without moving, and a still row emits no y
            // change; place the indicator once. 承载行可能改变却不移动, 不动的行
            // 不发出 y 变化; 因此单独放置一次。
            Qt.callLater(host._syncIndicatorToRows)
            return
        }
        _carrierRow = _carrier()
        _gliding = !!from && !!_carrierRow && (from !== _carrierRow || fromY !== from.y)
            && host.indicatorAnimationEnabled !== false
        _glideFromY = fromY
        _follow()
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

    // Place the indicator on its carrier, pulled back toward the glide origin.
    // 把指示条放到承载行上, 并按滑动进度向起点回拉。
    function _follow() {
        host._indicatorShift = _gliding && _carrierRow
            ? (_glideFromY - _carrierRow.y) * (1 - glide) : 0
        host._syncIndicatorToRows()
    }

    function _release() {
        _gliding = false
        _carrierRow = null
        host._indicatorShift = 0
    }

    // Entering and leaving rows jump straight to their slot (`_snapY`); only
    // rows displayed on both sides of the toggle glide.
    // 进出的行直接跳到槽位(_snapY); 只有开合前后都显示的行才滑动。
    function _begin(entering, leaving) {
        _land()
        if (!host.groupAnimationEnabled) return
        for (var i = 0; i < leaving.length; i++) leaving[i]._snapY = true
        for (var j = 0; j < entering.length; j++) {
            entering[j]._snapY = true
            entering[j]._revealFactor = 0
        }
        _enteringRows = entering
        _leavingRows = leaving
        progress = 0
        glide = 0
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
        var rows = _enteringRows.concat(_leavingRows)
        _enteringRows = []
        _leavingRows = []
        for (var i = 0; i < rows.length; i++) {
            if (!rows[i]) continue
            rows[i]._snapY = false
            rows[i]._revealFactor = 1
        }
        var following = _carrierRow !== null
        _release()
        progress = 1
        glide = 1
        if (following) host._syncIndicatorToRows()
    }

    onGlideChanged: if (_gliding) _follow()
    onProgressChanged: {
        for (var i = 0; i < _enteringRows.length; i++) {
            if (_enteringRows[i]) _enteringRows[i]._revealFactor = progress
        }
    }
}
