// DrawerOutsideLogic - Outside-mode native window lifecycle 外侧模式原生窗口生命周期
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT

.pragma library

// Register native edge following for the visible outside window.
// 为可见外侧窗口注册原生边缘跟随。
function register(control, windowHelper) {
    if (!control._isOutside || !control._hostWindow
            || !control._outsideDrawerWindow
            || !control._outsideDrawerWindow.visible) return
    if (!windowHelper) return
    control._outsideFollowRegistered = windowHelper.registerWindowFollower(
        control._hostWindow,
        control._outsideDrawerWindow,
        control.position,
        control._outsideWindowExtent,
        true,
        control._outsideShadowSpread)
}

// Remove the native follower before hiding or destruction.
// 在隐藏或销毁前移除原生跟随。
function unregister(control, windowHelper) {
    if (control._outsideDrawerWindow && windowHelper) {
        windowHelper.unregisterWindowFollower(control._outsideDrawerWindow)
    }
    control._outsideFollowRegistered = false
}

// Submit position and size together with one native geometry call.
// 通过一次原生几何调用同时提交位置与尺寸。
function updateGeometry(control, windowHelper) {
    if (!control._isOutside || !control._hostWindow
            || !control._outsideDrawerWindow || !windowHelper) return false
    return windowHelper.updateWindowFollowerGeometry(
        control._hostWindow,
        control._outsideDrawerWindow,
        control.position,
        control._outsideWindowExtent,
        control._outsideShadowSpread)
}

// Coalesce host geometry notifications outside the drawer animation.
// 在抽屉动画以外合并宿主几何通知。
function scheduleHostSync(control, qt) {
    if (!control._isOutside || !control._outsideVisible
            || control._outsideHostSyncPending) return
    control._outsideHostSyncPending = true
    qt.callLater(control._flushOutsideHostSync)
}

function flushHostSync(control) {
    control._outsideHostSyncPending = false
    if (control._isOutside && control._outsideVisible
            && control._outsidePrepared) {
        control._updateOutsideWindowGeometry()
    }
}

// Animate only the clip extent; the HWND and content keep their final geometry.
// 只动画裁剪范围, HWND 与内容始终保持最终几何。
function startAnimation(control, animation, targetExtent, duration) {
    animation.stop()
    animation.from = control._outsideExtent
    animation.to = targetExtent
    animation.duration = duration === undefined
        ? control.animationDuration : duration
    if (animation.duration <= 0 || control._outsideExtent === targetExtent) {
        control._outsideExtent = targetExtent
        control._finishOutsideAnimation()
        return
    }
    animation.start()
}

// Correct Qt's post-show geometry once, then reveal the fixed window.
// 在 Qt 完成 show 后校正一次几何,随后再显露固定窗口。
function beginReveal(control) {
    if (!control._isOutside || !control._outsideVisible
            || control._outsidePrepared || control._isOpen) return
    control._updateOutsideWindowGeometry()
    control._outsidePrepared = true
    control._registerOutsideWindow()
    control._isOpen = true
    control._startOutsideAnimation(control._outsideFullExtent)
}

// Finish visibility and following from the real animation lifecycle.
// 根据真实动画生命周期收尾可见性与窗口跟随。
function finishAnimation(control, animation) {
    if (!control._isOutside || control._outsideResetting
            || !control._outsideVisible) return
    if (animation.running) return
    if (control._isOpen) {
        if (!control._outsideFollowRegistered) {
            control._registerOutsideWindow()
        }
        return
    }
    control._unregisterOutsideWindow()
    control._outsideVisible = false
    control._outsidePrepared = false
}

// Keep native antialiasing; DWM corners stay square so the QML shadow keeps its shape.
// 保留原生抗锯齿; DWM 圆角保持直角, 避免裁掉 QML 阴影与接缝侧的方角。
function applyNativeFrame(control, micaManager) {
    if (control._outsideDrawerWindow && micaManager) {
        micaManager.setWindowCorner(control._outsideDrawerWindow, false)
    }
}

// The HWND keeps no DWM shadow: the seam-side band would land on the host window.
// 该 HWND 始终不带 DWM 阴影: 否则接缝侧的阴影带会压到宿主窗口上。
function clearNativeShadow(control, shadowManager) {
    if (control._outsideNativeShadowCleared || !control._outsideDrawerWindow
            || !shadowManager) return
    if (shadowManager.disableShadowForWindow(control._outsideDrawerWindow)) {
        control._outsideNativeShadowCleared = true
    }
}
