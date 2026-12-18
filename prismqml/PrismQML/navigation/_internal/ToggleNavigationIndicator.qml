// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import "../.."
import "NavigationLayout.js" as NavigationLayout

// ToggleNavigationIndicator - Indicator geometry and motion for ToggleNavigationBar
// 切换导航栏指示器 - 为 ToggleNavigationBar 提供指示器几何与动画
QtObject {
    id: helper

    // ==================== Required Props 必需属性 ====================
    required property var host  // ToggleNavigationBar owner 所属切换导航栏
    required property var indicator  // Shared SlidingIndicator 共享滑动指示器

    // ==================== Public Methods 公开方法 ====================
    // Build the indicator rect (whole pill, full width, height follows the item)
    // 构造指示器矩形 (整块胶囊, 横向占满, 纵向随 item)
    function rectFor(y, h) {
        return NavigationLayout.selectionRect(host.neutralSelection, Enums.spacing.xs, y,
            host.width - Enums.spacing.xs * 2, h, Enums.controlSize)
    }

    function apply(y, h, animate) {
        var endRect = rectFor(y, h)
        if (animate && indicator._initialized) {
            indicator.startAnimation(indicator.getIndicatorRect(), endRect)
        } else {
            indicator.setGeometry(endRect)
        }
    }
}
