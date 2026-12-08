// NotificationAnimatorGeometry - Notification slide geometry 通知滑动几何计算
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT

.pragma library

// Resolve the resting position for the animated target.
// 计算动画目标的静止位置。
function calculateBasePosition(animator, availableGeometry, screenMargin) {
    if (!animator || !animator.target) return
    var attachedGeometry = animator.parentItem
        && typeof animator.parentItem.calculate === "function"
        ? animator.parentItem.calculate() : null
    if (attachedGeometry) {
        animator._baseX = attachedGeometry.x
        animator._baseY = attachedGeometry.y
        return
    }

    var originX = 0
    var originY = 0
    var pw = 0
    var ph = 0

    if (animator.desktopMode) {
        var available = availableGeometry
            || { x: 0, y: 0, width: 0, height: 0 }
        originX = available.x
        originY = available.y
        pw = available.width
        ph = available.height
    } else {
        if (!animator.parentItem) return
        pw = animator.parentItem.width
        ph = animator.parentItem.height
    }

    if (animator._isLeft)
        animator._baseX = originX + screenMargin
    else if (animator._isRight)
        animator._baseX = originX + pw - animator._targetWidth - screenMargin
    else
        animator._baseX = originX + (pw - animator._targetWidth) / 2

    if (animator._isTop)
        animator._baseY = originY + screenMargin + animator.stackOffset
    else if (animator._isBottom)
        animator._baseY = originY + ph - animator._targetHeight
            - screenMargin - animator.stackOffset
    else
        animator._baseY = originY + (ph - animator._targetHeight) / 2
            + animator.stackOffset
}

// Move the target to the off-screen edge it enters from.
// 把目标放到它入场的那一侧屏幕外。
function setStartPosition(animator) {
    if (!animator || !animator.target) return
    var direction = animator.reverseShowDirection ? -1 : 1
    if (animator._isLeft) {
        animator.target.x = animator._baseX - animator._slideOffset * direction
        animator.target.y = animator._baseY
    } else if (animator._isRight) {
        animator.target.x = animator._baseX + animator._slideOffset * direction
        animator.target.y = animator._baseY
    } else {
        animator.target.x = animator._baseX
        animator.target.y = animator._isTop
            ? animator._baseY - animator._slideOffsetY * direction
            : (animator._isBottom
               ? animator._baseY + animator._slideOffsetY * direction
               : animator._baseY)
    }
}
