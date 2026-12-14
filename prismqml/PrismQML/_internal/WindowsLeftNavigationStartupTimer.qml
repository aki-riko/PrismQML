// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import ".."

// WindowsLeftNavigationStartupTimer - Defer left-navigation core loading
// WindowsLeftNavigationStartupTimer - 延迟加载左侧常驻导航窗口核心界面
Timer {
    id: startupTimer

    // ==================== Required Props 必需属性 ====================
    required property var targetLoader

    objectName: "windowsLeftNavigationStartupTimer"
    interval: Enums.window.splitStartupDelayMs
    running: true
    onTriggered: targetLoader.active = true
}
