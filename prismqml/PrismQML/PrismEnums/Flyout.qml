// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick

// Flyout - Flyout animation type enums 弹出层动画类型枚举
QtObject {
    readonly property int animation_none: 0         // No animation 无动画(默认)
    readonly property int animation_fade_in: 1      // Fade in 淡入
    readonly property int animation_pull_up: 2      // Pull up 上拉
    readonly property int animation_drop_down: 3    // Drop down 下拉
    readonly property int animation_slide_left: 4   // Slide left 左滑
    readonly property int animation_slide_right: 5  // Slide right 右滑
}
