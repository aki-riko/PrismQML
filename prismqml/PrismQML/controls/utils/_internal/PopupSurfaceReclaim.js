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
// The timer is created on demand, destroyed again as soon as it fires, and is never
// added to the popup control's object tree (that tree is contract tested for
// resident objects).
// 计时器按需创建、触发后立即销毁，绝不加入弹层控件的对象树（该树有常驻对象契约测试）。

// Idle delay before a hidden surface is released. 30s stays far above the popup's
// own hide/closing delays, so a reopen during normal hover/click interactions
// still finds a warm surface; only a genuinely idle popup pays the rebuild.
// 隐藏表面被释放前的闲置延迟。30 秒远高于弹层自身的隐藏/关闭延迟，使正常
// hover/点击节奏内的重开仍命中已预热的表面；只有真正闲置的弹层才承担重建成本。
var IDLE_RECLAIM_DELAY_MS = 30000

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
    if (timer) timer.destroy()
}

// Arm the idle reclaim for a hidden, unused surface.
// 为隐藏且未被使用的表面安排闲置回收。
function arm(control, qt) {
    cancel(control)
    if (control._usesControlsPopup) return null
    if (_isBusy(control)) return null
    if (control._nativeWindowRequested !== true) return null
    var window = control.Window ? control.Window.window : null
    var parent = (window && window.contentItem) ? window.contentItem : control
    // Delay is a policy of this module, not of the popup control: keep the
    // popup-side surface deliberately minimal.
    // 延迟属于本模块的策略，不属于弹层控件：保持弹层侧接口刻意精简。
    var timer = qt.createQmlObject(TIMER_SOURCE, parent, "popupSurfaceReclaimTimer")
    if (!timer) return null
    timer.interval = IDLE_RECLAIM_DELAY_MS
    timer.controller = control
    // A QML Timer does not run until it is started.
    // QML 的 Timer 默认不运行，必须显式启动。
    timer.start()
    return timer
}
