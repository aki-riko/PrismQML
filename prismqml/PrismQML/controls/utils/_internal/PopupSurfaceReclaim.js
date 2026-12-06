// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

.pragma library

// PopupSurfaceReclaim - Idle native popup surface reclamation
// 闲置原生弹层表面回收
//
// Background: a QQuickWindow keeps its own scenegraph render thread plus its RHI
// resources alive for as long as the window object exists, even while hidden.
// PopupWindowCore prewarms those windows so the first click opens on a warm path,
// which is correct, but the surface is pure cache: once the popup has been idle
// for a while the window should be dropped so the render thread can stop, and the
// next prewarm rebuilds it on demand.
// 背景：只要窗口对象存在，QQuickWindow 就会一直持有自己的 scenegraph 渲染线程与
// RHI 资源，窗口隐藏时也一样。PopupWindowCore 预热这些窗口，让首次点击走暖路径，
// 这本身是对的；但该表面只是缓存：弹层闲置一段时间后应当丢弃窗口让渲染线程停止，
// 下次预热再按需重建。
//
// The timer is created on demand, parented to the popup control so it dies with it,
// and destroyed again as soon as it fires or is cancelled. While armed it is a child
// of the popup control and shows up in that control's object tree.
// 计时器按需创建，挂在弹层控件下以便随其一起销毁；触发或被取消后立即销毁。
// 处于排队状态期间，它是弹层控件的子对象，会出现在该控件的对象树中。

var TIMER_SOURCE = "import QtQuick\n"    + "Timer {\n"
    + "    repeat: false\n"
    + "    property var controller\n"
    + "    onTriggered: {\n"
    + "        var owner = controller\n"
    + "        controller = null\n"
    + "        destroy()\n"
    + "        if (owner) owner._surfaceReclaimNow()\n"
    + "    }\n"
    + "}"

function _isBusy(control) {
    return control.isOpen === true
        || control.isClosing === true
        || control._openRequested === true
}

// Whether an idle surface may be released right now.
// 闲置表面此刻是否可以被释放。
function canReclaim(control) {
    if (control._usesControlsPopup) return false
    if (_isBusy(control)) return false
    if (control._nativeWindowRequested !== true) return false
    var nativeWindow = control._popupWindow
    // A visible surface is still on screen and must not be torn down.
    // 仍然可见的表面不能拆掉。
    return !(nativeWindow && nativeWindow.visible)
}

// Release the cached surface and the prewarmed mark describing it.
// 释放缓存表面，以及描述它的预热标记。
function reclaim(control) {
    if (!canReclaim(control)) return
    control._nativeWindowRequested = false
    control._prewarmed = false
    control._prewarmScheduled = false
}

// Destroy any queued reclaim timer for this popup.
// 销毁该弹层已排队的回收计时器。
function cancel(control) {
    var timer = control._reclaimTimer
    control._reclaimTimer = null
    if (!timer) return
    // destroy() is deferred: stop and detach first so a due timer cannot fire.
    // destroy() 是延迟的：先停止并解除关联，防止已到期的计时器仍然触发。
    timer.stop()
    timer.controller = null
    timer.destroy()
}

// Arm the idle reclaim for a hidden, unused surface.
// 为隐藏且未被使用的表面安排闲置回收。
function arm(control, qt) {
    cancel(control)
    if (control._usesControlsPopup) return null
    if (_isBusy(control)) return null
    if (control._nativeWindowRequested !== true) return null
    // The idle delay is the popupMetrics.surfaceReclaimDelayMs skin metric. A dead
    // skin context only occurs during teardown, where the surface dies anyway.
    // 闲置延迟取自皮肤度量 popupMetrics.surfaceReclaimDelayMs。皮肤上下文失效只会
    // 发生在退出期间，此时表面本就会随之销毁。
    var metrics = control._skin ? control._skin.popupMetrics : null
    if (!metrics) return null
    var timer = qt.createQmlObject(TIMER_SOURCE, control, "popupSurfaceReclaimTimer")
    if (!timer) return null
    timer.interval = metrics.surfaceReclaimDelayMs
    timer.controller = control
    // A QML Timer does not run until it is started.
    // QML 的 Timer 默认不运行，必须显式启动。
    timer.start()
    return timer
}
