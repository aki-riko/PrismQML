// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import QtQuick.Window
import "_internal"
import "_internal/NavigationWindowLoading.js" as NavigationWindowLoading
import "_internal/NavigationWindowRouting.js" as NavigationWindowRouting
import "_internal/NavigationSplashRouting.js" as NavigationSplashRouting
import "_internal/NavigationWindowMica.js" as NavigationWindowMica
import "_internal/PageBackdropInset.js" as PageBackdropInset
import "_internal/NavigationItemFactory.js" as NavigationItemFactory

// NavigationWindowCore - Base class for navigation windows 导航窗口基类
// Provides common navigation logic for all navigation windows 为所有导航窗口提供公共导航逻辑
WindowsCore {
    id: window

    // ==================== Public Props 公开属性 ====================
    property var navigationItems: []
    property var bottomNavigationItems: []
    property int currentIndex: 0
    // Navigation bar reference; subclasses must override it. 导航栏引用，由子类覆盖。
    property var navigationView: null
    // Page container reference; subclasses set it when ready. 页面容器引用，由子类在就绪后设置。
    property var stackedWidget: null
    property bool navigationSmoothScroll: true
    property int navigationScrollDuration: Enums.duration.navigationScroll
    property real navigationScrollStep: Enums.spacing.navigationScrollStep
    property bool micaEnabled: false
    property bool lazyLoading: false
    property int lazyAnimationType: Enums.lazyAnimation.lazy_circle
    property int lazyLoadingStyle: Enums.lazyLoadingStyle.style_ring
    property string loadingText: { Translator._v; return Translator.tr("loading") }
    property bool splashEnabled: true  // Enable the shared startup overlay 启用通用启动覆盖层
    property string splashIcon: ""  // Empty inherits windowIcon 空值继承窗口图标
    property string splashTitle: ""  // Empty inherits windowTitle 空值继承窗口标题
    property string splashSubtitle:
        typeof PrismQmlStartup !== "undefined" && PrismQmlStartup
            && typeof PrismQmlStartup.splashSubtitle === "string"
            ? PrismQmlStartup.splashSubtitle : ""  // Startup status text 启动状态文本
    property int splashMinimumVisibleDuration: Enums.duration.splashMinimumVisible  // Stable display after window exposure 窗口可见后的最短稳定展示时长
    property int splashRevealDuration: Enums.lazyLoadingTransitionMetrics.revealDuration  // Reveal animation length reused from the lazy switch exit; splash stays visible throughout 揭幕动画时长, 复用懒加载切换退场时长, 期间启动画面持续可见
    property int splashExitAnimationType: Enums.lazyAnimation.lazy_circle  // Built-in splash exit animation 内置启动画面退场动画
    property Component splashExitAnimation: null  // Custom splash exit Component 自定义启动画面退场 Component
    // Replaceable startup visual; the root must provide finish(). 可替换启动视觉，根对象须提供 finish()。
    property Component splashComponent: _defaultSplashComponent
    readonly property bool _usesDefaultSplashComponent: splashComponent === _defaultSplashComponent
    // ==================== Internal Props 内部属性 ====================
    // Splash instance owned by the shared loader. 由通用加载器持有的欢迎页实例。
    property var _splashInstance: null
    // Set by shells whose ContentFrame honours contentLeadingInset. 内容框会响应让位的窗口壳置 true。
    property bool _contentLeadingInsetSupported: false
    property bool _micaBackdropReady: false
    property bool _pythonLoading: false
    property int _pythonPendingIndex: -1
    property bool _pythonLazyCollapseComplete: false
    property bool _pythonLoadingFinishRequested: false
    property bool _pythonRevealScheduled: false
    // The concrete window shell keeps the Python loading page alive during exit.
    // 具体窗口壳在退场期间持续持有 Python 加载页。
    property var _pythonLoadingOverlay: null
    property bool _pythonPageMode: false
    // Persist readiness until the asynchronously loaded window shell exposes its stack.
    // 在异步窗口壳暴露堆叠容器前持久保存页面就绪状态。
    property var _pythonReadyIndexes: []
    property bool _nativeHookReady: false
    property string _micaReapplyReason: ""
    property bool _micaNativeApplySucceeded: false
    property bool _splashDismissed: false
    property bool _splashDismissRequested: false
    property bool _splashDismissSchedulePending: false
    property double _splashVisibleSinceMs: 0
    property bool _deferredSplashPending: false
    // Keep the embedded splash behind the independent FastSplash until its
    // first complete frame is ready for an atomic handoff.
    // 外部 FastSplash 交接完成前，先在 Loader 层隐藏内嵌启动画面，避免双表面暴露。
    property bool _fastSplashExternalCover: false
    readonly property var _splashTimerObject: _splashTimer

    // ==================== Readonly State 只读状态 ====================
    readonly property bool _micaAvailable: MicaManager ? MicaManager.isMicaSupported : false
    // Outlined skins own opaque surfaces, so Mica must stay disabled. 描边皮肤使用实色表面，因此必须关闭 Mica。
    readonly property bool _micaActive: micaEnabled && _micaAvailable && Enums.allowsMica
    readonly property bool _micaTransparent: _micaActive && _micaBackdropReady
    readonly property color contentBgColor: _micaTransparent
        ? Enums.stateColor.contentBgTransparent
        : Enums.stateColor.contentBg
    // Width the current page asks the content frame to leave to the transparent Mica backdrop.
    // 当前页请求内容框让给窗口云母背板的宽度；仅在云母真正透明时生效。
    readonly property real contentLeadingInset: _micaTransparent && _contentLeadingInsetSupported
        ? PageBackdropInset.declaredInset(stackedWidget ? stackedWidget.currentWidget : null) : 0
    readonly property int contentCornerRadius: Enums.surfaceRadius(Enums.radius.large)
    readonly property var _safeNavigationItems:
        navigationItems === null || navigationItems === undefined ? []
        : (typeof navigationItems.length === "number" ? navigationItems : [])
    readonly property var _safeBottomNavigationItems:
        bottomNavigationItems === null || bottomNavigationItems === undefined ? []
        : (typeof bottomNavigationItems.length === "number" ? bottomNavigationItems : [])

    // ==================== Signals 信号 ====================
    signal pythonPageReady(int index)
    signal bottomItemClicked(int index)
    signal currentPageChanged(int index)

    // ==================== Internal Methods 内部方法 ====================
    function _startPythonLoading(index) { NavigationWindowLoading.start(window, index) }
    function _finishPythonLoading() { NavigationWindowLoading.finish(window) }
    function _handlePythonLazyCollapseFinished(index) { NavigationWindowLoading.handleLazyCollapseFinished(window, index) }
    function _handlePythonLoadingOverlayReady() { NavigationWindowLoading.handleOverlayReady(window) }
    function _schedulePythonLazyReveal() { NavigationWindowLoading.scheduleLazyReveal(window) }
    function _resumePythonLazyReveal() { NavigationWindowLoading.resumeLazyReveal(window) }
    function _completePythonLoadingVisual(index) { NavigationWindowLoading.completeVisual(window, index) }
    function _beginPythonLoadingVisualExit(index) { NavigationWindowLoading.beginVisualExit(window, index) }
    function _markPythonPageReady(index) { NavigationWindowLoading.markPageReady(window, index) }
    function _syncPythonReadyPages() { NavigationWindowLoading.syncReadyPages(window) }

    function _registerStartupWindow() {
        if (_pythonPageMode || typeof PrismQmlStartup === "undefined" || !PrismQmlStartup) return
        try {
            PrismQmlStartup.registerStartupWindow(window)
        } catch (error) {
            console.warn("[NavigationWindowCore] startup window registration failed", error)
        }
    }

    function _activateDeferredSplash() { NavigationSplashRouting.activate(window) }
    function _enableDeferredSplash() { NavigationSplashRouting.enable(window) }

    function _applyMicaEffect(reason) { return NavigationWindowMica.apply(window, reason, MicaManager, Enums.isDark, _micaBackdropCommitTimer) }
    function _scheduleMicaReapply(reason) { NavigationWindowMica.scheduleReapply(window, reason, MicaManager, Enums.backdrop.mica, _micaBackdropCommitTimer, _micaReapplyTimer, _micaLateReapplyTimer) }

    function _moveDefaultPage(child, container, pageIndex, sourceIndex, ownerName) {
        if (!child || !(child instanceof Item)) {
            console.warn(
                "[" + ownerName + "] Skipping non-Item default child / " +
                "跳过非 Item 默认子对象: sourceIndex=" + sourceIndex
            )
            return false
        }

        try {
            child.parent = container
            child.width = Qt.binding(function() { return container.width })
            child.height = Qt.binding(function() { return container.height })
            child.x = 0
            child.y = 0
            child.scale = 1
            child.visible = (pageIndex === stackedWidget.currentIndex)
            child.opacity = (pageIndex === stackedWidget.currentIndex ? 1 : 0)
            return true
        } catch (error) {
            console.warn(
                "[" + ownerName + "] Failed to move default page / " +
                "迁移默认页面失败: sourceIndex=" + sourceIndex + ", error=" + error
            )
            return false
        }
    }

    function _moveDefaultPages(stagedItems, container, ownerName) { return NavigationWindowRouting.moveDefaultPages(window, stagedItems, container, ownerName) }

    function _dismissSplashWhenReady(stack) { NavigationSplashRouting.dismissWhenReady(window, stack) }

    function _markSplashVisible() {
        if (_splashVisibleSinceMs > 0 || !_splashInstance || !window.visible) return
        _splashVisibleSinceMs = Date.now()
        profileTime("NavigationWindowCore splash visible")
        _scheduleSplashDismiss()
    }

    function _requestSplashDismiss() {
        if (_splashDismissed) return
        _splashDismissRequested = true
        if (_splashDismissSchedulePending) return
        _splashDismissSchedulePending = true
        Qt.callLater(window._flushSplashDismissSchedule)
    }

    function _flushSplashDismissSchedule() {
        _splashDismissSchedulePending = false
        _scheduleSplashDismiss()
    }

    function _scheduleSplashDismiss() {
        if (_splashDismissed || !_splashDismissRequested) return
        if (_splashVisibleSinceMs <= 0) {
            profileTime("NavigationWindowCore splash wait visible")
            return
        }

        var elapsed = Date.now() - _splashVisibleSinceMs
        var remaining = Math.max(0, splashMinimumVisibleDuration - elapsed)
        if (remaining > 0) {
            _splashTimer._minimumVisiblePhase = true
            _splashTimer._minimumVisibleInterval = Math.max(
                Enums.duration.tick, Math.ceil(remaining)
            )
            _splashTimer.restart()
            profileTime("NavigationWindowCore splash wait minimum visible remaining=" + Math.ceil(remaining))
            return
        }
        _doDismissSplash()
    }

    function _doDismissSplash() {
        if (_splashDismissed) {
            profileTime("NavigationWindowCore _doDismissSplash skipped")
            return
        }
        _splashDismissed = true
        _splashDismissSchedulePending = false
        _splashTimer.stop()
        profileTime("NavigationWindowCore splash finish start")
        if (_splashInstance) _splashInstance.finish()
        profileTime("NavigationWindowCore splash finish done")
    }

    function _safeNavigationPageSources(pageSources) { return NavigationWindowRouting.safePageSources(pageSources) }
    function _windowPageSources() { return NavigationWindowRouting.windowPageSources(window) }
    function _findBottomPageItem(pageIndex, pageSources) { return NavigationWindowRouting.findBottomPageItem(window, pageIndex, pageSources) }
    function _syncNavigationSelection(pageIndex, navPanel, pageSources) { return NavigationWindowRouting.syncSelection(window, pageIndex, navPanel, pageSources) }
    function _handleBottomItemClicked(index, navPanel, stack, pageSources) { return NavigationWindowRouting.handleBottomItemClicked(window, index, navPanel, pageSources) }

    // ==================== Public Methods 公开方法 ====================
    function setMicaEffectEnabled(enabled) {
        var changed = micaEnabled !== enabled
        micaEnabled = enabled
        if (!_micaAvailable) {
            _micaNativeApplySucceeded = false
            _micaBackdropReady = false
            console.log("[NavigationWindowCore] Mica not available")
            return false
        }
        if (changed) return _micaNativeApplySucceeded
        return _applyMicaEffect("setMicaEffectEnabled")
    }

    function isMicaEffectEnabled() { return _micaTransparent }

    function setLanguage(lang) {
        Translator.setLanguage(lang)
    }

    function getLanguage() {
        return Translator.language
    }

    function addPage(page, icon, text, selectedIcon, position, parent, isTransparent, visible) {
        return _appendNavigationItem(position, NavigationItemFactory.pageItem(
            page, icon, text, selectedIcon, parent, isTransparent, visible,
            NavigationItemFactory.fallbackPageKey(
                _safeNavigationItems, _safeBottomNavigationItems, position)))
    }

    // addGroup - Add a page-less top group header. 添加不占页面槽位的顶部分组头。
    // The header renders as an expandable row; clicking it only toggles, because
    // page indices are allocated to page-bearing rows only. A bottom group is not
    // supported: it logs a warning, adds nothing and returns null.
    // 分组头渲染成可展开的行; 点击只切换展开, 因为页面索引只分配给携带页面的行。
    // 不支持底部分组: 只告警、不添加, 返回 null。
    function addGroup(text, icon, position, visible) {
        if (!NavigationItemFactory.acceptsGroup(position, text)) return null
        return _appendNavigationItem(
            position, NavigationItemFactory.groupItem(icon, text, visible))
    }

    // Append one row to the top or bottom list and return it.
    // 把一行追加到顶部或底部列表并返回它。
    function _appendNavigationItem(position, navItem) {
        if ((position || "top") === "bottom") {
            bottomNavigationItems = NavigationItemFactory.appended(
                _safeBottomNavigationItems, navItem)
        } else {
            navigationItems = NavigationItemFactory.appended(
                _safeNavigationItems, navItem)
        }
        return navItem
    }

    // Remove one top row. A number is a model index into navigationItems (group
    // headers count); a key or text removes the first matching top row, a header
    // included. Bottom items are never removed here.
    // 删除一行顶部导航项。数字是 navigationItems 的模型下标(分组头计入); key 或文本删除
    // 首个匹配的顶部行, 分组头同样可删。底部项不经此处删除。
    function removePage(keyOrIndex) {
        var idx = typeof keyOrIndex === "number" ? keyOrIndex
            : NavigationWindowRouting.modelIndexForKey(_safeNavigationItems, keyOrIndex)
        if (idx >= 0 && idx < _safeNavigationItems.length) {
            var items = _safeNavigationItems.slice()
            items.splice(idx, 1)
            navigationItems = items
        }
    }

    // A number is a page slot; a key or text resolves through findKeyIndex, so a
    // group header key is a no-op. 数字是页面槽位; key 或文本经 findKeyIndex 解析, 分组头键不切换。
    function navigateTo(indexOrKey) {
        var idx = typeof indexOrKey === "number" ? indexOrKey : findKeyIndex(indexOrKey)
        if (idx >= 0) {
            // Update the source index once; child bindings follow it automatically.
            // 只更新一次源索引，子组件通过绑定自动跟随。
            currentIndex = idx
        }
    }

    function setCurrentItem(key) { navigateTo(key) }

    // Page slot for a key or text, or -1; group headers own no slot and return -1.
    // key 或文本对应的页面槽位, 找不到返回 -1; 分组头不持有槽位, 返回 -1。
    function findKeyIndex(key) { return NavigationWindowRouting.pageIndexForKey(window, key, _windowPageSources()) }

    // Fills the windowFrame rect inside the masked layer (WindowsCoreFrame.qml:32), which the
    // close circle does clip. 填充被遮罩层内的 windowFrame 矩形(圆环裁得到它)。
    windowColor: _micaTransparent ? Enums.transparent : Enums.backgroundColor
    Component.onCompleted: {
        _markSplashVisible()
        _registerStartupWindow()
    }

    onCurrentIndexChanged: {
        _syncNavigationSelection(currentIndex, navigationView, _windowPageSources())
    }

    onNavigationViewChanged: {
        _syncNavigationSelection(currentIndex, navigationView, _windowPageSources())
    }

    onStackedWidgetChanged: _syncPythonReadyPages()

    onBottomNavigationItemsChanged: {
        _syncNavigationSelection(currentIndex, navigationView, _windowPageSources())
    }

    onMicaEnabledChanged: {
        if (_micaAvailable && MicaManager && _nativeHookReady) {
            _applyMicaEffect("micaEnabledChanged")
        } else {
            _micaBackdropReady = false
        }
    }

    onVisibleChanged: {
        if (visible) {
            _markSplashVisible()
            _scheduleMicaReapply("visibleChanged")
        }
        else {
            _micaBackdropCommitTimer.stop()
            _micaBackdropReady = false
        }
    }

    onVisibilityChanged: {
        if (window.visibility !== Window.Hidden && window.visibility !== Window.Minimized) {
            _scheduleMicaReapply("visibilityChanged")
        }
    }

    onActiveChanged: {
        if (active) _scheduleMicaReapply("activeChanged")
    }

    // Apply Mica only after the native hook completes its frame changes.
    // 仅在原生钩子完成窗口框架变更后应用 Mica，避免 DWM 背板被重置。
    onNativeHookReady: {
        if (!_micaAvailable) return
        profileTime("NavigationWindowCore nativeHookReady handler start")
        _nativeHookReady = true
        _applyMicaEffect("nativeHookReady")
        profileTime("NavigationWindowCore nativeHookReady handler done")
    }

    // ==================== Content 内容 ====================
    Component { id: _defaultSplashComponent; NavigationDefaultSplash { hostWindow: window } }

    Loader {
        id: _splashLoader

        objectName: "windowSplashLoader"
        parent: window.contentItem
        anchors.fill: parent
        z: Enums.zIndex.splash
        visible: !window._fastSplashExternalCover
        active: window.splashEnabled
        sourceComponent: window.splashComponent
        onItemChanged: {
            window._splashInstance = item
            if (item) {
                window.profileTime("NavigationWindowCore splash mounted")
                window._markSplashVisible()
                window._activateDeferredSplash()
            }
        }
    }

    NavigationSplashTimer {
        id: _splashTimer
        host: window
    }

    NavigationMicaBackdropCommitTimer {
        id: _micaBackdropCommitTimer
        host: window
    }

    NavigationMicaReapplyTimer {
        id: _micaReapplyTimer
        host: window
        late: false
    }

    NavigationMicaReapplyTimer {
        id: _micaLateReapplyTimer
        host: window
        late: true
    }

    // Keep ConfigManager changes as a fallback when a property binding is bypassed.
    // 当外部绕过属性绑定时，使用 ConfigManager 信号作为兜底。
    Connections {
        function onMicaEnabledChanged() {
            if (window._micaAvailable && MicaManager && window._nativeHookReady) {
                window.micaEnabled = ConfigManager.micaEnabled
                window._applyMicaEffect("configChanged")
            } else {
                window._micaBackdropReady = false
            }
        }

        target: typeof ConfigManager !== "undefined" ? ConfigManager : null
    }

    Connections {
        function onIsDarkChanged() {
            if (window._micaActive && MicaManager) window._scheduleMicaReapply("themeChanged")
        }
        function onAllowsMicaChanged() {
            if (MicaManager) window._applyMicaEffect("skinChanged")
        }

        target: Enums
        enabled: window._micaAvailable && window._nativeHookReady
    }
}
