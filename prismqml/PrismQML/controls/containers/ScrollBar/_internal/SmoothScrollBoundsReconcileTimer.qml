// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import "../../../.."

// SmoothScrollBoundsReconcileTimer - Reconcile one scroll axis after bounds changes
// SmoothScrollBoundsReconcileTimer - 边界变化后校准一个滚动轴
Timer {
    id: reconcileTimer

    // ==================== Required Props 必需属性 ====================
    required property var scrollHelper
    required property bool verticalAxis

    objectName: verticalAxis
        ? "smoothScrollVerticalReconcileTimer"
        : "smoothScrollHorizontalReconcileTimer"
    interval: Enums.duration.instant
    repeat: false
    onTriggered: {
        // The owning helper can already be gone when a pending tick lands during
        // teardown; calling into it then raises a TypeError that fails the warning gate.
        // 析构期间待处理的 tick 落地时，宿主 helper 可能已销毁；此时调用它会抛
        // TypeError 并让警告门禁失败。
        if (!scrollHelper) return
        if (verticalAxis) scrollHelper._reconcileVerticalBounds()
        else scrollHelper._reconcileHorizontalBounds()
    }
}
