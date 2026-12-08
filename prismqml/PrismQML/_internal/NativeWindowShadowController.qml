// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick

// NativeWindowShadowController - Native DWM shadow lifecycle 原生 DWM 阴影生命周期
// Owns the shadow enable/disable state for the startup transaction.
// 拥有启动事务中的原生阴影开关状态。
QtObject {
    id: controller

    // ==================== Required Props 必需属性 ====================
    required property var host

    // ==================== Public Props 公开属性 ====================
    property bool nativeShadowEnabled: false

    // ==================== Public Methods 公开方法 ====================
    function sync(enabled) {
        if (enabled) enable()
        else disable()
    }

    function enable() {
        if (controller.nativeShadowEnabled || !controller.host.useNativeShadow
                || !controller.host.targetWindow
                || !controller.host.visibleFramePresented
                || !controller.host.targetWindow.visible
                || controller.host.targetWindow._closeInProgress
                || typeof ShadowManager === "undefined" || !ShadowManager) return
        controller.host.targetWindow.profileTime(
            "ShadowManager.enableShadowForWindow start")
        var applied = ShadowManager.enableShadowForWindow(
            controller.host.targetWindow)
        controller.host.targetWindow.profileTime(
            "ShadowManager.enableShadowForWindow done")
        if (applied) controller.nativeShadowEnabled = true
    }

    function disable() {
        if (!controller.nativeShadowEnabled || !controller.host.targetWindow
                || typeof ShadowManager === "undefined" || !ShadowManager) return
        var applied = ShadowManager.disableShadowForWindow(
            controller.host.targetWindow)
        if (applied) controller.nativeShadowEnabled = false
    }
}
