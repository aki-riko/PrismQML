// ViewportVisibility - Viewport visibility math 可视区域可见性计算
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT

.pragma library

// Recompute whether the target intersects the Flickable viewport.
// 重算目标是否与 Flickable 视口相交。
function updateViewport(mixin) {
    var target = mixin.target
    var flickableAncestor = mixin._flickableAncestor
    try {
        // An invisible target never animates, with or without a Flickable.
        // 不可见目标一律不动画，无论有没有 Flickable。
        if (!target) {
            mixin.isInViewport = false
            return
        }
        // No Flickable found, fall back to plain visibility 找不到 Flickable 时退回可见性
        if (!flickableAncestor || !target.visible) {
            mixin.isInViewport = target.visible
            return
        }
        // Check if contentItem exists 检查contentItem是否存在
        if (!flickableAncestor.contentItem) {
            mixin.isInViewport = true
            return
        }
        // Check if height is valid 检查高度是否有效
        if (flickableAncestor.height <= 0) {
            mixin.isInViewport = true
            return
        }
        var pos = target.mapToItem(flickableAncestor.contentItem, 0, 0)
        var viewTop = flickableAncestor.contentY
        var viewBottom = viewTop + flickableAncestor.height
        // Buffer to avoid edge flickering 缓冲区避免边缘闪烁
        var buffer = target.height
        mixin.isInViewport = (pos.y + target.height + buffer > viewTop)
            && (pos.y - buffer < viewBottom)
    } catch (e) {
        // Fallback to visible if any error occurs 发生任何错误时回退到可见
        mixin.isInViewport = true
    }
}
