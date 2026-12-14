// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick

// MetricsPopup - Popup surface metrics 弹层表面度量
// Static data only; kept in _internal so Metrics.qml stays inside its size gate.
// 仅静态数据; 放在 _internal 以保证 Metrics.qml 留在体积门禁内。
QtObject {
    id: popup

    // ==================== Public Props 公开属性 ====================
    readonly property int defaultSize: 200 // Default panel size 默认面板尺寸
    readonly property int windowPadding: 16
    // Reserve the full level8 shadow extent inside the native popup surface.
    // 为原生弹层表面预留完整的 level8 阴影外扩范围。
    readonly property int panelOffset: 20
    // Extra hit area outside the native popup window. The wasm pointer mapping can
    // hand a press on the window edge a local coordinate in (-1, 0), and Qt Quick
    // skips items whose contains() is false, leaving the press with no delivery
    // target at all; this slop keeps such a press inside the margin close area.
    // 原生弹层窗口外的额外命中区。wasm 的指针映射会把窗口边缘的按下算成 (-1, 0)
    // 的局部坐标, 而 Qt Quick 会跳过 contains() 为假的目标, 使按下没有任何投递
    // 对象; 该外扩让这类按下仍落在边距关闭区域内。
    readonly property int edgeHitSlop: 1
    readonly property int minWidth: 64
    readonly property int minHeight: 32
    readonly property int controlGap: 2
    readonly property int positionEpsilon: 1
    readonly property int showAnimDelayMs: 16
    readonly property int hideDelayMs: 150
    readonly property int closingDelayMs: 150
    readonly property int pickerRowCount: 4
    // Animation params - Show 显示动画参数
    readonly property int showOpacityDuration: 120 // Popup fade-in duration 弹层淡入时长
    readonly property int showRevealDuration: 240 // Popup plane reveal duration 弹层平面显现时长
    // Blur params 模糊参数
    readonly property real blurFrom: 0.3 // Initial blur 初始模糊
    readonly property real blurMid: 0.1 // Mid blur 中间模糊
    readonly property int blurMax: 16 // Max blur radius 最大模糊半径
    readonly property real blurMultiplier: 1.0 // Blur multiplier 模糊倍数
    // Animation params - Hide 隐藏动画参数
    readonly property int hideOpacityDuration: 100 // Popup fade-out duration 弹层淡出时长
    readonly property int hideRevealDuration: 110 // Popup plane hide duration 弹层平面收回时长
    // Idle delay before a hidden native surface is released. A hidden native popup
    // window keeps its own scenegraph render thread alive for the whole process
    // unless the window object is dropped, so an idle surface must be reclaimed.
    // The value stays well above hideDelayMs so a reopen during normal hover/click
    // interactions still finds a warm surface.
    // 隐藏的原生弹层表面在闲置多久后被释放。隐藏的原生弹层窗口会连带它的
    // scenegraph 渲染线程一起活到进程结束，除非窗口对象被丢弃，因此闲置表面必须回收。
    // 该值明显高于 hideDelayMs，使正常 hover/点击节奏内的重开仍然命中已预热的表面。
    readonly property int surfaceReclaimDelayMs: 30000
}
