// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import "../../.."

// LazyLoadingOverlay - Public QML loading page for lazy switches
// 懒加载切换使用的公开 QML 加载页
QMLPage {
    id: loadingOverlay

    // ==================== Required Props 必需属性 ====================
    required property var host

    // ==================== Content 内容 ====================
    objectName: "lazyLoadingOverlay"
    width: parent ? parent.width : 0
    height: parent ? parent.height : 0
    text: loadingOverlay.host.loadingText
    style: loadingOverlay.host.loadingStyle
    // Keep the loading surface transparent so the window Mica backdrop remains visible.
    // 保持加载表面透明，让窗口云母背板持续可见。
    backgroundColor: Enums.transparent
    running: visible && opacity > 0
    visible: false
    opacity: 0
    y: 0
    x: 0
    scale: 1
    z: Enums.zIndex.controls

    onFinished: loadingOverlay.host._completeWaitIndicatorExit()
}
