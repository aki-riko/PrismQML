// NavigationWindowMica - Mica application and rescheduling Mica 应用与重调度
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT

.pragma library

function apply(window, reason, manager, isDark, backdropCommitTimer) {
    // A reapply during collapse would repaint Mica outside the closing circle.
    // 折叠期间重应用会让 Mica 在收缩圆外重绘。
    if (!manager || !window._micaAvailable || !window._nativeHookReady
            || (window._closeInProgress && reason !== "closeCancelled")) {
        window._micaNativeApplySucceeded = false
        window._micaBackdropReady = false
        return false
    }
    window.profileTime("NavigationWindowCore apply Mica " + reason + " start")
    var success = manager.setMicaEffect(window, window._micaActive, isDark)
    // Mica writes DWMWCP_ROUND even when disabling, so restore the QML frame corner.
    // 即使关闭背板，Mica 也会写 DWMWCP_ROUND，因此恢复为 QML 窗框圆角。
    window._syncNativeCorner("mica:" + reason)
    window._micaNativeApplySucceeded = success
    window._micaBackdropReady = false
    backdropCommitTimer.stop()
    if (window._micaActive && success) backdropCommitTimer.restart()
    window.profileTime(
        "NavigationWindowCore apply Mica " + reason + " done success=" + success
    )
    return success
}

function scheduleReapply(window, reason, manager, micaBackdrop, backdropCommitTimer, reapplyTimer, lateReapplyTimer) {
    if (!window._micaActive || !window._nativeHookReady || window._closeInProgress)
        return
    // Skip the whole reapply when DWM already holds the requested backdrop.
    // 背板仍在 DWM 里时整体跳过重应用。
    //
    // 背景：每次主窗口重新激活（例如下拉/菜单这类独立原生弹层抢了一次焦点再还回来）
    // 都会走到这里。而重应用要做三件**会改窗口底色**的事：先关透明兜底（整窗翻成实色）、
    // 16ms 后重写 DWM 背板 + 圆角、再 180ms 兜底重写一次。SDR 下这只是一次轻微跳变，
    // HDR 下整窗在"透出桌面"与"不透明"之间翻两次，就是用户报的闪烁。
    //
    // 关键事实：这些事件里 DWM 的背板通常**根本没丢**。回读一次属性即可确认，
    // 确认了就什么都不做——不关兜底、不发 setWindowAttribute、不重写圆角、不启动兜底定时器。
    // 回读取不到（返回 -1 / manager 无该方法）时一律按"状态不明"处理，照旧重应用，
    // 保证真丢了背板的场景（切屏、主题切换、分辨率变化）行为完全不变。
    if (backdropStillApplied(window, manager, micaBackdrop)) {
        window.profileTime("NavigationWindowCore Mica reapply skipped (" + reason + ")")
        return
    }
    // Hide the transparent fallback until DWM confirms the backdrop again.
    // DWM 再次确认背板前先关闭透明兜底，避免只剩透明外壳。
    window._micaBackdropReady = false
    backdropCommitTimer.stop()
    window._micaReapplyReason = reason
    reapplyTimer.restart()
    lateReapplyTimer.restart()
}

function backdropStillApplied(window, manager, micaBackdrop) {
    // Read the committed backdrop; only a definitive "already Mica" may skip.
    // 回读已提交的背板；只有明确读到"已经是 Mica"才允许跳过。
    if (!manager || typeof manager.readBackdropType !== "function") return false
    // `window` 参数本身已是 Window（与 apply() 里 setMicaEffect(window, ...) 同一对象），
    // 不得再取 .window —— Window 没有该属性，会拿到 undefined 让回读永远失败。
    var current = manager.readBackdropType(window)
    return current === micaBackdrop   // Enums.backdrop.mica = DWMSBT_MAINWINDOW
}
