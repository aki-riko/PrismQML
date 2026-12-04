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
// The timer is created on demand, destroyed again as soon as it fires, and is
// never added to the popup control's object tree, which is contract tested for
// resident objects.
// 计时器按需创建、触发后立即销毁，并且绝不加入弹层控件的对象树（该树有常驻对象契约测试）。

var TIMER_SOURCE = "import QtQuick\n"
    + "Timer {\n"
    + "    repeat: false\n"
    + "    property var controller\n"
    + "    onTriggered: {\n"
    + "        var owner = controller\n"
    + "        controller = null\n"
    + "        destroy()\n"
    + "        if (owner) owner._surfaceReclaimFired()\n"
    + "    }\n"
    + "}"

function _isBusy(control) {
    return control.isOpen === true
        || control.isClosing === true
        || control._openRequested === true
}

// Whether an idle surface may be released right now.
// 闲置表面此刻是否可以被释放。
function _canReclaim(control) {
    if (control._usesControlsPopup) return false
    if (_isBusy(control)) return false
    if (control._nativeWindowRequested !== true) return false
    var nativeWindow = control._popupWindow
    // A visible surface is still on screen and must not be torn down.
    // 仍然可见的表面不能拆掉。
    if (nativeWindow && nativeWindow.visible) return false
    // A hide animation still owns the surface; wait for it to finish.
    // 隐藏动画仍持有该表面；等它播完再回收。
    return !control._hideAnimationRunning()
}

// Release the cached surface and the prewarmed mark describing it.
// 释放缓存表面，以及描述它的预热标记。
function reclaim(control) {
    if (!_canReclaim(control)) return
    control._nativeWindowRequested = false
    control._prewarmed = false
    control._prewarmScheduled = false
}

// Destroy any queued reclaim timer for this popup.
// 销毁该弹层已排队的回收计时器。
function cancel(control) {
    var timer = control._reclaimTimer
    control._reclaimTimer = null
    if (timer) timer.destroy()
}

// Arm the idle reclaim for a hidden, unused surface.
// 为隐藏且未被使用的表面安排闲置回收。
function schedule(control, qt) {
    cancel(control)
    if (control._usesControlsPopup) return
    if (_isBusy(control)) return
    if (control._nativeWindowRequested !== true) return
    // The popup control may be a plain Item with no attached Window, so fall back
    // to the control itself as the timer owner: the timer is still destroyed as
    // soon as it fires and never becomes a resident object of that control.
    // 弹层控件可能是未挂到 Window 的纯 Item，此时退回用控件自身作为计时器宿主；
    // 计时器触发后立即销毁，不会成为该控件的常驻对象。
    var window = control.Window ? control.Window.window : null
    var parent = (window && window.contentItem) ? window.contentItem : control
    var timer = qt.createQmlObject(TIMER_SOURCE, parent, "popupSurfaceReclaimTimer")
    if (!timer) return
    timer.interval = control._surfaceReclaimDelayMs
    timer.controller = control
    control._reclaimTimer = timer
    // A QML Timer does not run until it is started.
    // QML 的 Timer 默认不运行，必须显式启动。
    timer.start()
}
