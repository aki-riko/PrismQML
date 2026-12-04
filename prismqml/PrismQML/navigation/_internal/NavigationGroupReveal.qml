// NavigationGroupReveal - Staged reveal for expanding navigation rows
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import "../.."

// NavigationGroupReveal - Two-phase reveal for group expand/collapse 分组展开的两段显形
//
// Kept out of both navigation shells because the ordering rule is subtle and
// must be identical in each: a revealed row has to wait until the rows it
// pushes aside have finished travelling. Revealing it immediately makes the
// two rows overlap for a few frames, which reads as doubled text.
// 从两个导航外壳抽出, 因为顺序规则微妙且必须完全一致: 显形的行要等到被它挤开的行
// 走完位移再出现。立刻显形会让两行重叠几帧, 看起来是文字重影。
QtObject {
    id: control

    // ==================== Required Props 必需属性 ====================
    required property var host  // NavigationView / ToggleNavigationBar

    // ==================== Public Props 公开属性 ====================
    // Whether a reveal pass is in flight; hosts suspend the scroll fade while
    // it is true. 是否有显形过程在进行; 宿主在此期间暂停滚动渐隐。
    readonly property bool running: rowCount > 0 || revealTimer.running
    readonly property int rowCount: pendingRows.length
    // Hosts AND this into the fade binding (`active: enabled && !suspendFade`).
    // Writing the fade's `active` directly would permanently break the host's
    // `scrollFadeEnabled` binding. 宿主把它并进渐隐绑定; 直接写渐隐的 active 会永久
    // 打断宿主的 scrollFadeEnabled 绑定。
    property bool suspendFade: false

    // ==================== Internal Props 内部属性 ====================
    // Rows waiting for the displacement pass before they fade in
    // 等待位移结束后再显形的行
    property var pendingRows: []
    // QtObject has no default property, so the timer is held as a property.
    // Its duration matches the row `Behavior on y`, so the two phases never
    // overlap. QtObject 没有默认属性, 因此计时器作为属性持有。时长与行的
    // Behavior on y 一致, 保证两段不重叠。
    property Timer revealTimer: Timer {
        objectName: "navigationGroupRevealTimer"
        interval: Enums.duration.fast
        repeat: false
        onTriggered: control.flush()
    }
    // One frame after the reveal so the landing frame is painted first.
    // 显形之后一帧, 让落位帧先上屏。
    property Timer restoreTimer: Timer {
        objectName: "navigationGroupRevealRestoreTimer"
        interval: Enums.duration.none
        repeat: false
        onTriggered: control._restoreFade()
    }

    // ==================== Public Methods 公开方法 ====================
    // Route a row's reveal. `hasSlot` decides the direction:
    //   gaining a slot  -> queue it, reveal after the pass
    //   losing a slot   -> hide at once, so it never lingers over a moved row
    //   no animation    -> apply the factor immediately
    // 路由行的显形。hasSlot 决定方向: 获得槽位则排队等位移结束, 失去槽位立即隐藏,
    // 关闭动画时直接赋值。
    function route(row, hasSlot) {
        if (!row) return
        if (!host.groupAnimationEnabled) {
            row._revealFactor = hasSlot === true ? 1 : 0
            return
        }
        if (hasSlot !== true) {
            row._revealFactor = 0
            return
        }
        // Content height jumps to its final value the moment a group opens, so
        // a brand-new child is born inside the bottom fade band and would show
        // up already dimmed. The fade is a "there is more below" hint, not a
        // transition effect, so it steps aside while rows are still travelling.
        // 分组一打开内容高度就跳到终值, 新子行一出生就落在底部渐隐带里, 于是出现即发灰。
        // 渐隐是"下面还有内容"的提示而非过渡效果, 因此行还在移动期间先让位。
        control.suspendFade = true
        pendingRows.push(row)
        revealTimer.restart()
    }

    // Flush every queued row to full opacity 让所有排队的行完全显形
    function flush() {
        var rows = pendingRows
        pendingRows = []
        for (var i = 0; i < rows.length; i++) {
            if (rows[i]) rows[i]._revealFactor = 1
        }
        // Rows have landed, so the "more below" hint is meaningful again.
        // 行已落位, "下面还有内容"的提示重新变得有意义。
        // Restore on the next tick: flipping the fade in the same frame as the
        // reveal would recolour rows before their landing frame is painted.
        // 下一拍再恢复: 与显形同帧翻转会在落位帧上屏前先给行重新上色。
        restoreTimer.restart()
    }

    // Applies the pending fade restore one frame after the rows land.
    // 在行落位后一帧再应用渐隐恢复。
    function _restoreFade() { control.suspendFade = false }
}
