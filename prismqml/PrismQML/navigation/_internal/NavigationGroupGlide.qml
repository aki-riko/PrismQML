// NavigationGroupGlide - Indicator glide for a group toggle
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import "../.."

// NavigationGroupGlide - Carries the indicator to its new row during a toggle
// 分组开合期间把指示条带到新的承载行
//
// When a toggle hands the selection to another row (opening or closing the
// selection's group), the indicator travels there on the rows' rhythm instead
// of jumping. NavigationGroupReveal drives `progress` and owns the pass.
// 开合把选中交给另一行时(展开或收起选中页所在分组), 指示条按行的节奏滑过去而不是
// 瞬移。NavigationGroupReveal 驱动 progress 并负责整轮编排。
QtObject {
    id: control

    // ==================== Required Props 必需属性 ====================
    required property var host  // NavigationView / ToggleNavigationBar

    // ==================== Public Props 公开属性 ====================
    // Glide progress, on the displaced rows' rhythm 滑动进度, 与被挤动行同节奏
    property real progress: 1

    // ==================== Readonly State 只读状态 ====================
    readonly property bool following: _carrierRow !== null

    // ==================== Internal Props 内部属性 ====================
    // Row carrying the selection during the pass; the indicator follows it.
    // 本轮承载选中的行; 指示条跟随它。
    property var _carrierRow: null
    property bool _gliding: false
    // Content y the indicator glides from 指示条的滑动起点(内容坐标)
    property real _fromY: 0
    // The indicator lives outside the list, so it follows its row's y. A frame
    // callback would tick before the rows' Behavior and trail them by a frame.
    // 指示条在列表之外, 因此跟随所在行的 y。逐帧回调会先于行的 Behavior 执行, 落后一帧。
    property Connections follower: Connections {
        function onYChanged() { control._follow() }
        target: control._carrierRow
    }
    // Row the host's own switch animation aimed at after a page switch mid-pass,
    // and whether it moved on since. 本轮中途切页后宿主切页动画瞄准的行, 及其此后是否又移动。
    property var _aimRow: null
    property bool _aimStale: false
    property Connections aimWatch: Connections {
        function onYChanged() { control._aimStale = true }
        target: control._aimRow
    }

    // ==================== Public Methods 公开方法 ====================
    // Where the indicator stands on a row now, in content coordinates.
    // 指示条此刻在某行上的位置(内容坐标)。
    function origin(row) { return row ? row.y + host._indicatorShift : 0 }

    // Follow `to` for the pass, gliding from `fromY` when the selection changed
    // rows or the old row was mid-glide. 本轮跟随 to; 选中换行或旧行正在滑动时从 fromY 滑过去。
    function begin(from, fromY, to) {
        _carrierRow = to
        _gliding = !!from && !!to && (from !== to || fromY !== from.y)
            && host.indicatorAnimationEnabled !== false
        _fromY = fromY
        _follow()
    }

    function release() {
        _gliding = false
        _carrierRow = null
        host._indicatorShift = 0
    }

    // A page switch mid-pass hands the indicator back to the host's own switch
    // animation, which aims at `row` where it stands now.
    // 本轮中途切页时, 指示条交还宿主自己的切页动画, 它瞄准 row 此刻的位置。
    function handBack(row) {
        release()
        _aimRow = row
        _aimStale = false
    }

    // End the pass and put the indicator on its final row; after a hand-back,
    // only when the aimed row moved on, so a still row keeps the host's animation.
    // 结束本轮并把指示条放到最终所在行; 交还后仅当瞄准的行又移动过才重放, 不动的行保留宿主动画。
    function settle() {
        var resync = following || _aimStale
        release()
        _aimRow = null
        _aimStale = false
        progress = 1
        if (!resync) return
        host._syncIndicatorToRows()
        // One long frame can finish the pass before the rows' Behavior moves them
        // within the same tick; place the indicator again once that tick is done.
        // 一个长帧可能在同一拍里先结束本轮、后推进行的 Behavior; 该拍结束后再放置一次。
        Qt.callLater(host._syncIndicatorToRows)
    }

    // ==================== Internal Methods 内部方法 ====================
    // Place the indicator on its carrier, pulled back toward the glide origin.
    // 把指示条放到承载行上, 并按滑动进度向起点回拉。
    function _follow() {
        host._indicatorShift = _gliding && _carrierRow
            ? (_fromY - _carrierRow.y) * (1 - progress) : 0
        host._syncIndicatorToRows()
    }

    onProgressChanged: if (_gliding) _follow()
}
