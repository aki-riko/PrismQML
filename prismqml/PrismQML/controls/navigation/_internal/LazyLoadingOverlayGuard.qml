// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import "../../.."

// LazyLoadingOverlayGuard - Bounded lifecycle for the loading overlay 加载遮罩的有界生命周期
//
// The wait indicator must have a bounded life. Every stage of the switch is
// supposed to hand the overlay to its exit, but a dropped phase callback or
// a loader that never reports ready leaves the overlay on screen with no
// owner at all: visible=true, no pending target, and nobody calling finish().
// This guard releases exactly that state through the normal exit. A switch
// that still owns its target (pendingTargetIndex >= 0) keeps the full
// activation budget, so slow loads are never cut short; only an ownerless or
// long-stuck overlay is released.
// 等待指示必须有界。切换的每个阶段本应把遮罩交给退场, 但阶段回调丢失或 loader
// 始终不就绪时, 遮罩会以 visible=true 留在屏上且完全没有持有者, 也没有人调用
// finish()。守卫只针对这种状态, 并复用正常退场。仍持有目标的切换
// (pendingTargetIndex >= 0) 保留完整激活预算, 慢加载不会被截断; 只释放无持有者
// 或长时间卡死的遮罩。
Timer {
    id: guard

    // ==================== Required Props 必需属性 ====================
    required property var host
    required property var overlay

    // ==================== Internal Props 内部属性 ====================
    property real _visibleSince: 0
    // Sampled on every tick instead of bound over Date.now(). Date.now() is not
    // an observable dependency, so a binding over it evaluates once when
    // _visibleSince is written and then never grows again, which would make the
    // reported "visibleFor" duration permanently read as 0.
    // 每拍采样, 而非绑定 Date.now()。Date.now() 不是可观察依赖, 绑定只在
    // _visibleSince 写入时求值一次, 此后不再增长, 会让上报的 "visibleFor" 恒为 0。
    property real _visibleElapsed: 0

    // ==================== Content 内容 ====================
    objectName: "lazyOverlayLifecycleGuard"
    interval: Enums.duration.fast
    repeat: true
    running: guard.overlay.visible

    // ==================== Internal Methods 内部方法 ====================
    function _overlayHasGoneStale() {
        if (!guard.overlay.visible) return false
        // Only an ownerless overlay is released. A switch that still owns a
        // target keeps its overlay: releasing it early exposes the content area
        // before the target is ready, which the user perceives as a flash of the
        // previous page or of the bare background. The switch itself ends the
        // overlay through the normal reveal once the page is ready.
        // 只释放无主遮罩。仍持有目标的切换保留遮罩: 提前释放会在目标就绪前暴露
        // 内容区, 用户看到的就是旧页或空背景闪一下。目标就绪后由正常揭幕结束遮罩。
        return guard.host.pendingTargetIndex < 0
    }

    onRunningChanged: {
        guard._visibleSince = running ? Date.now() : 0
        guard._visibleElapsed = 0
    }
    onTriggered: {
        if (!guard.overlay.visible) return
        guard._visibleElapsed = guard._visibleSince > 0 ? Date.now() - guard._visibleSince : 0
        if (!guard._overlayHasGoneStale()) return
        guard.host._trace(
            "helper.overlay.lifecycle_guard",
            guard.host.pendingTargetIndex,
            "visibleFor=" + Math.round(guard._visibleElapsed))
        // Ownerless only (see _overlayHasGoneStale): an owned overlay is ended by
        // the normal reveal, so nothing has to be restored here.
        // 仅无主遮罩(见 _overlayHasGoneStale): 有主遮罩由正常揭幕结束, 此处无需恢复。
        guard.host._releaseOverlayIfVisible()
    }
}
