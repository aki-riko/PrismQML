// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import ".."

// LeftPaneReveal - Animated reveal progress for the collapsible left pane
// 左侧面板揭示进度 - 左侧可收起面板的动画揭示进度
QtObject {
    id: reveal

    // ==================== Required Props 必需属性 ====================
    required property var host  // WindowCore owner 所属窗口

    // ==================== Internal Props 内部属性 ====================
    // 1 = pane fully revealed, 0 = pane fully hidden. 1 为完全展开, 0 为完全收起。
    property real progress: host._isLeftLayout && host._leftPaneExpanded ? 1 : 0
    // Gate the transition until startup settles so opening never animates in.
    // 启动稳定前不启用过渡, 避免首次显示从 0 滑入。
    property bool _ready: false

    Behavior on progress {
        enabled: host._leftPaneToggleVisible && reveal._ready
        NumberAnimation {
            duration: Enums.duration.medium
            easing.type: Easing.OutCubic
        }
    }

    Component.onCompleted: Qt.callLater(function() { reveal._ready = true })
}
