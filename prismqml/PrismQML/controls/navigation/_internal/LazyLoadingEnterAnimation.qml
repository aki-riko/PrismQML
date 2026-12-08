// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick

// LazyLoadingEnterAnimation - Loading overlay entrance animation 加载遮罩入场动画
ParallelAnimation {
    id: enterAnimation

    // ==================== Required Props 必需属性 ====================
    required property var host
    required property var overlay

    // ==================== Content 内容 ====================
    NumberAnimation {
        target: enterAnimation.overlay
        property: "x"
        to: 0
        duration: enterAnimation.host.loadingAnimationDuration
        easing.type: Easing.OutCubic
    }
    NumberAnimation {
        target: enterAnimation.overlay
        property: "y"
        to: 0
        duration: enterAnimation.host.loadingAnimationDuration
        easing.type: Easing.OutCubic
    }
    NumberAnimation {
        target: enterAnimation.overlay
        property: "scale"
        to: 1
        duration: enterAnimation.host.loadingAnimationDuration
        easing.type: Easing.OutCubic
    }
    NumberAnimation {
        target: enterAnimation.overlay
        property: "opacity"
        to: 1
        duration: enterAnimation.host.loadingAnimationDuration
        easing.type: Easing.OutCubic
    }
}
