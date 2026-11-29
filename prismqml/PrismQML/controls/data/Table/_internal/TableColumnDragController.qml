// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick

// TableColumnDragController - Header drag reorder orchestration 表头拖拽重排编排
//
// Split out of TableWidget so that entry stays inside its 400-line architecture budget.
// The header delegate only reports "pressed / moved / released"; landing-index clamping
// and commit both live here, so each column header does not re-implement the boundary
// rules. The controller owns no state of its own — the source/target indices stay on the
// host table, because the header delegate binds to them for its drag visuals.
//
// 从 TableWidget 拆出，使入口保持在其 400 行架构预算内。表头委托只上报「按下/位移/松手」，
// 落点钳制与提交都收在这里，避免每个列头各写一遍边界规则。本控制器不持有自身状态 ——
// 源/目标下标仍留在宿主表格上，因为表头委托要绑定它们来渲染拖拽态。
//
// 🔴 The host must keep `columns` untouched: it typically is a JS computed binding, and
//    assigning it from the engine silently breaks that binding so it stops tracking data
//    updates. This controller therefore only emits `columnsReordered(from, to)`.
// 🔴 宿主必须保持 `columns` 原样：它通常是 JS 计算绑定，由引擎直接赋值会静默打断该绑定，
//    此后再不跟随数据更新。因此本控制器只发 `columnsReordered(from, to)`。
QtObject {
    id: controller

    // ==================== Required Props 必需属性 ====================
    required property var host

    // ==================== Public Methods 公开方法 ====================
    // Start tracking a drag from one column 开始跟踪某列的拖拽
    function begin(index) {
        if (!host.columnsMovable) return
        if (index < 0 || index >= host._safeColumns.length) return
        host._columnDragSourceIndex = index
        host._columnDragTargetIndex = index
    }

    // Translate the source column's center by the drag delta into a target index.
    // 把源列中心点按拖拽位移换算成目标列下标（按累计像素宽定位，兼容列宽不等）。
    function updateTarget(sourceIndex, translationX) {
        if (!host._columnDragging) return
        var widths = host._columnPixelWidths || []
        var count = host._safeColumns.length
        if (count <= 0 || widths.length < count) return
        var centerX = 0
        for (var i = 0; i < sourceIndex; i++) centerX += widths[i] || 0
        centerX += (widths[sourceIndex] || 0) / 2 + translationX
        var cursorX = 0
        var target = count - 1
        for (var column = 0; column < count; column++) {
            var width = widths[column] || 0
            if (centerX < cursorX + width) {
                target = column
                break
            }
            cursorX += width
        }
        target = Math.max(0, Math.min(count - 1, target))
        if (target !== host._columnDragTargetIndex) host._columnDragTargetIndex = target
    }

    // Clear drag state, then publish the reorder when it actually moved.
    // 清空拖拽态；确实发生移动时才发布重排信号。
    function finish(commit) {
        var from = host._columnDragSourceIndex
        var to = host._columnDragTargetIndex
        host._columnDragSourceIndex = -1
        host._columnDragTargetIndex = -1
        if (!commit) return
        if (from < 0 || to < 0 || from === to) return
        host.columnsReordered(from, to)
    }
}
