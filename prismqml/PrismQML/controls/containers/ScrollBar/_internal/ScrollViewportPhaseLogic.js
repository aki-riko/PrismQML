// ScrollViewportPhaseLogic - Scroll viewport measurement phases 滚动视口测量阶段
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT

.pragma library

// Final visibility from the base measurement plus cross-axis overflow.
// 由基础测量与交叉轴溢出得出最终可见性。
function settleCrossAxis(control) {
    if (control._destroying) return
    if (!control.target) {
        control._reserveVerticalGutter = false
        control._reserveHorizontalGutter = false
        control._needsVertical = false
        control._needsHorizontal = false
        control._updatePending = false
        return
    }
    var verticalEmpty = control.itemCount === 0 && !control.alwaysShowVertical
    var horizontalEmpty = control.itemCount === 0 && !control.alwaysShowHorizontal
    control._needsVertical = !verticalEmpty && (control._baseVertical
        || (control.scrollBarsEnabled && control.verticalEnabled
            && control.target.contentHeight > control.target.height))
    control._needsHorizontal = !horizontalEmpty && (control._baseHorizontal
        || (control.scrollBarsEnabled && control.horizontalEnabled
            && control.target.contentWidth > control.target.width))
    control._reserveVerticalGutter = control._needsVertical
    control._reserveHorizontalGutter = control._needsHorizontal
    // Keep geometry notifications suppressed until bindings and delegates settle.
    // 在绑定与委托完成布局前持续抑制由避让槽自身触发的几何通知。
    control._queuePhase(control._phaseClear)
}

// Measure overflow with no gutters and apply only the base gutters.
// 在无避让槽的完整视口中测量溢出，并只应用基础避让槽。
function measureWithoutGutters(control) {
    if (control._destroying) return
    if (!control.target) {
        control._reserveVerticalGutter = false
        control._reserveHorizontalGutter = false
        control._needsVertical = false
        control._needsHorizontal = false
        control._updatePending = false
        return
    }
    // ListView/GridView may retain the layout from the gutter-reduced width
    // for another turn. Commit that layout before reading content extents.
    // ListView/GridView 可能再保留一轮避让后宽度对应的布局；读取内容范围前先提交布局。
    if (typeof control.target.forceLayout === "function") control.target.forceLayout()
    var verticalEmpty = control.itemCount === 0 && !control.alwaysShowVertical
    var horizontalEmpty = control.itemCount === 0 && !control.alwaysShowHorizontal
    control._baseVertical = !verticalEmpty && control.scrollBarsEnabled
        && control.verticalEnabled
        && (control.alwaysShowVertical
            || control.target.contentHeight > control.target.height)
    control._baseHorizontal = !horizontalEmpty && control.scrollBarsEnabled
        && control.horizontalEnabled
        && (control.alwaysShowHorizontal
            || control.target.contentWidth > control.target.width)
    control._lastTargetWidth = control.target.width
    control._lastTargetHeight = control.target.height
    // Apply only the base gutters for cross-axis measurement. Keep the
    // committed visibility unchanged until the final state is known.
    // 仅为交叉轴测量应用基础 gutter，最终状态确定前不改变已提交可见性。
    control._reserveVerticalGutter = control._baseVertical
    control._reserveHorizontalGutter = control._baseHorizontal
    control._queuePhase(control._phaseSettle)
}

// Start a fresh measurement by removing committed gutters.
// 撤销已提交避让槽，开始新一轮测量。
function beginMeasurement(control) {
    if (control._destroying) return
    if (!control.target || !control.scrollBarsEnabled) {
        control._reserveVerticalGutter = false
        control._reserveHorizontalGutter = false
        control._needsVertical = false
        control._needsHorizontal = false
        control._updatePending = false
        control._rerunRequested = false
        return
    }
    control._lastTargetWidth = control.target.width
    control._lastTargetHeight = control.target.height
    // Remove gutters without exposing the measurement phase as committed
    // scrollbar visibility. 仅撤销测量 gutter，不把测量中间态暴露为滚动条可见性。
    control._reserveVerticalGutter = false
    control._reserveHorizontalGutter = false
    control._queuePhase(control._phaseMeasure)
}
