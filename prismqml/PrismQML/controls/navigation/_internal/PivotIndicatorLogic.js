// PivotIndicatorLogic - Pivot indicator geometry and retargeting 透视指示器几何与改道
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT

.pragma library

// Indicator rect; vertical pins the bar left, horizontal keeps the underline.
// 指示器矩形; 纵向竖条贴左, 横向保持下划线几何。
function rectAt(control, item, qt, enums) {
    if (!item) return qt.rect(0, 0, 0, 0)
    if (control.vertical) {
        return qt.rect(item.x,
                       item.y + (item.height - control.indicatorSize) / 2,
                       enums.border.thick,
                       control.indicatorSize)
    }
    return qt.rect(item.x + (item.width - control.indicatorSize) / 2,
                   control.height - enums.border.thick,
                   control.indicatorSize,
                   enums.border.thick)
}

// Move or retarget the shared indicator for the current selection.
// 按当前选中项移动或改道共享指示器。
function updateIndicator(control, repeater, indicator, syncTimer, qt, enums) {
    var newItem = repeater.itemAt(control.currentIndex)
    if (!newItem) {
        if (control.currentIndex >= 0 && control.currentIndex < control._safeItems.length) {
            // A valid model may briefly have no delegate while Repeater rebuilds
            // Repeater重建期间合法索引可能暂时没有delegate，延后一帧重试
            if (!syncTimer.running) syncTimer.restart()
            return
        }
        // Drop stale geometry while selection is invalid
        // 选择真实失效时撤销旧几何，避免指示器停在错误项目
        syncTimer.stop()
        indicator.stopAnimation()
        control._initialized = false
        control._prevIndex = -1
        return
    }
    syncTimer.stop()

    var endRect = rectAt(control, newItem, qt, enums)

    if (!control._initialized) {
        indicator.setGeometry(endRect)
        control._initialized = true
        control._prevIndex = control.currentIndex
        return
    }

    if (!control.indicatorAnimationEnabled
            || control._prevIndex === control.currentIndex) {
        indicator.setGeometry(endRect)
        control._prevIndex = control.currentIndex
        return
    }

    var prevItem = repeater.itemAt(control._prevIndex)
    if (prevItem) {
        // Retarget from the rendered frame instead of the previous destination
        // 连续切换时从当前渲染帧改道，避免瞬跳到上一个目标位置
        var startRect = indicator.running
            ? indicator.getIndicatorRect() : rectAt(control, prevItem, qt, enums)
        indicator.startAnimation(startRect, endRect)
    } else {
        indicator.setGeometry(endRect)
    }

    control._prevIndex = control.currentIndex
}
