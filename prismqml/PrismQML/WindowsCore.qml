// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import QtQuick.Window
import "./_internal"
import "./_internal/WindowsCoreCloseLifecycle.js" as WindowsCoreCloseLifecycle
import "./controls/navigation"

// WindowsCore - Base class for all Window 所有 Window 的基类
// Pure QML: rounded corners + shadow + titlebar + resize 纯QML实现
// Supports top/left title bar layout 支持顶部/左侧标题栏布局
Window {
    id: window

    // ==================== Public Props 公开属性 ====================
    default property alias content: windowFrameLayer.contentData
    property alias leftPanelContent: windowFrameLayer.leftPanelData
    property bool startupProfilingVerbose: false
    readonly property color accentColor: Enums.accentColor
    property bool closeRequestAccepted: true
    // Hide-only close: the accepted close request plays the close animation, then
    // hides the window instead of destroying it (animated hide-to-tray).
    // 隐藏式关闭: 被接受的关闭请求播完关闭动画后隐藏窗口而非销毁(带动画的隐藏到托盘)。
    property bool closeRequestHideOnly: false
    property int titleBarPosition: Enums.windowType.title_bar_top
    // Left panel width for the left layout. 左侧布局的面板宽度。
    property int leftPanelWidth: Enums.window.navPanelMinWidth
    property string windowIcon: ""
    // Skip the color overlay for multicolor icons. 彩色图标跳过颜色覆盖。
    property bool windowIconColored: false
    property int titleBarHeight: Enums.window.titleBarHeight
    property int captionButtonHeight: Enums.window.captionButtonHeight
    readonly property int captionButtonWidth: Enums.window.captionButtonWidth
    // Optional host-defined action placed immediately before system buttons.
    // 可选宿主动作，固定放在系统按钮之前。
    property bool captionActionVisible: false
    property string captionActionIcon: ""
    property string captionActionToolTip: ""
    property bool captionActionEnabled: true
    property int titleBarLeftMargin: Enums.window.titleBarLeftMargin
    property string windowTitle: ""
    // Optional back control in the left title bar (left layout only). The host
    // owns the action; the window only places and styles the control.
    // 左侧标题栏可选返回按钮(仅左侧布局); 动作归宿主, 窗口只负责位置与样式。
    property bool titleBarBackButtonVisible: false
    property bool titleBarBackButtonEnabled: true
    // Optional centered title-bar content in the left layout (e.g. a search box).
    // Its root item should provide implicitWidth; out-of-bounds space is clamped.
    // 左侧布局标题栏可选居中内容(例如搜索框)。根元素应提供 implicitWidth; 越界空间会被夹紧。
    property Component titleBarCenterContent: null
    // Divider between the left panel and the content (left layout only).
    // 左栏与内容之间的分割线(仅左侧布局)。
    property bool panelDividerVisible: true
    property int windowRadius: Enums.surfaceRadius(Enums.radius.large)
    property int shadowSize: Enums.window.qmlShadowSize
    property color windowColor: Enums.backgroundColor
    property int shadowMode: Enums.windowShadow.mode_auto
    property int closeAnimationType: Enums.lazyAnimation.lazy_circle
    property Component closeAnimation: null

    // ==================== Internal Props 内部属性 ====================
    readonly property real _appStartTime: Date.now()
    property real _lastStartupProfileTime: _appStartTime
    property real _lastStartupDetailTime: _appStartTime
    readonly property bool _startupProfilingVerboseActive:
        startupProfilingVerbose ||
        (typeof PrismQmlStartupProfileVerbose !== "undefined" && PrismQmlStartupProfileVerbose)
    readonly property alias _showAnimationStarted: nativeWindowStartup.showAnimationStarted
    readonly property alias _showAnimationStartCount: nativeWindowStartup.showAnimationStartCount
    readonly property alias _startupPresentationReady:
        nativeWindowStartup.startupPresentationReady
    property alias _animScale: animHelper.animScale
    property alias _animOpacity: animHelper.animOpacity
    readonly property alias _windowAnimationHelper: animHelper
    property bool _closeInProgress: false
    property bool _closeCompletionPending: false
    property bool _closeSourceWasVisible: true
    // Latched copy of closeRequestHideOnly, frozen when the accepted close starts.
    // closeRequestHideOnly is a public property the bridge writes while the close request is
    // dispatched, but the finish only runs after the collapse animation and the frame-end
    // handshake; reading the live property there would let a later write flip how an already
    // accepted close completes. closeRequestAccepted has no such window because it is consumed
    // synchronously, so this mirrors that decision timing.
    // closeRequestHideOnly 的闩锁副本, 在已接受关闭发起那一刻定案。closeRequestHideOnly 是
    // 桥接在关闭请求分发期间写入的公开属性, 而收尾要等收缩动画与帧尾握手之后才跑; 那时再读
    // 活动属性, 后续写入就能改掉一次已被接受的关闭的收尾方式。closeRequestAccepted 没有这个
    // 空档, 因为它是同步消费的, 所以此处与那个决策时机保持一致。
    property bool _closeHideOnlyLatched: false
    // Leading strip of the top title bar left out of the drag area, so a shell
    // control drawn there (WindowsSplit's return button) receives clicks.
    // 顶部标题栏左端不参与拖动的宽度, 让外壳画在那里的控件(如 WindowsSplit 的返回按钮)能收到点击。
    property int _titleBarDragLeftInset: 0
    // Opt-in divider drag handle for the left layout (LeftNavigationWindow).
    // 左侧布局分隔拖拽手柄开关(仅 LeftNavigationWindow 启用)。
    property bool _leftPanelResizable: false
    // Left layout navigation pane expansion state (LeftNavigationWindow).
    // 左侧布局导航面板展开状态(LeftNavigationWindow 使用)。
    property bool _leftPaneExpanded: true
    // Opt-in left-title-bar button that toggles the pane (LeftNavigationWindow).
    // 左侧标题栏可选面板开关按钮(仅 LeftNavigationWindow 启用)。
    property bool _leftPaneToggleVisible: false
    property bool _titleChromeReady: true
    property bool _resizeHandlesReady: false
    property bool _dwmInitializationDone: false
    readonly property bool _platformSupportsNative: ShadowManager ? ShadowManager.useNative : false
    readonly property bool _useNativeShadow: {
        if (Enums.isVintageTicket) return false
        if (shadowMode === Enums.windowShadow.mode_none) return false
        if (shadowMode === Enums.windowShadow.mode_native) return true
        if (shadowMode === Enums.windowShadow.mode_qml) return false
        return _platformSupportsNative
    }
    readonly property bool _useQmlShadow: {
        if (Enums.isVintageTicket) return false
        if (shadowMode === Enums.windowShadow.mode_none) return false
        if (shadowMode === Enums.windowShadow.mode_native) return false
        if (shadowMode === Enums.windowShadow.mode_qml) return true
        return !_platformSupportsNative
    }

    // ==================== Readonly State 只读状态 ====================
    readonly property bool _isLeftLayout: titleBarPosition === Enums.windowType.title_bar_left
    readonly property bool _captionActionActive: captionActionVisible && captionActionIcon !== ""
    readonly property int _captionControlsWidth:
        captionButtonWidth * (3 + (_captionActionActive ? 1 : 0))
    readonly property bool isMaximized: window.visibility === Window.Maximized
    readonly property int margin: isMaximized ? 0 : (_useNativeShadow ? 0 : (_useQmlShadow ? shadowSize : 0))

    // ==================== Signals 信号 ====================
    // Fired after the native hook is attached; the shadow is armed after the first opaque frame.
    // 原生钩子接好后发射；阴影会在首个不透明帧后再接入。
    // 子类可挂这个信号设置 Mica 等会被 SWP_FRAMECHANGED 重置的 DWM 属性。
    signal nativeHookReady()
    // Fired synchronously after a close request is accepted, before HWND teardown.
    // 关闭请求确认后、HWND 销毁前同步触发。
    signal nativeCloseAccepted()
    // Fired when the optional host-defined caption action is activated.
    // 可选宿主标题栏动作被点击时发射。
    signal captionActionTriggered()
    // Fired when the optional left-title-bar back control is activated.
    // 可选的左侧标题栏返回按钮被激活时发射。
    signal titleBarBackRequested()
    // Fired before a user/system close request is accepted. Handlers may set 用户/系统关闭请求被接受前触发; 置 closeRequestAccepted=false 可保持窗口存活
    // closeRequestAccepted to false to keep the window alive.
    signal closeRequested()

    // ==================== Internal Methods 内部方法 ====================
    function logTime(msg) { console.log("[" + Math.round(Date.now() - _appStartTime) + "ms]", msg) }
    function profileTime(msg) {
        if (!_startupProfilingVerboseActive) return
        var now = Date.now()
        console.debug("[启动剖析] WindowsCore " + msg + ": +" +
                    Math.round(now - _lastStartupProfileTime) + "ms / total " +
                    Math.round(now - _appStartTime) + "ms")
        _lastStartupProfileTime = now
    }
    function profileDetail(msg) {
        if (!_startupProfilingVerboseActive) return
        var now = Date.now()
        console.debug("[启动剖析] WindowsCore DETAIL " + msg + ": +" +
                    Math.round(now - _lastStartupDetailTime) + "ms / total " +
                    Math.round(now - _appStartTime) + "ms")
        _lastStartupDetailTime = now
    }
    function profileDetailState(msg) {
        if (!_startupProfilingVerboseActive) return
        profileDetail(msg + " visible=" + visible +
                      " size=" + Math.round(width) + "x" + Math.round(height) +
                      " shadowMode=" + shadowMode +
                      " native=" + _useNativeShadow +
                      " qmlShadow=" + _useQmlShadow +
                      " leftLayout=" + _isLeftLayout)
    }
    function _cancelCloseRequest() {
        _closeInProgress = false
        _closeCompletionPending = false
        _closeHideOnlyLatched = false
        closeFrameWaiter.cancel()
        // stop() also restores this window's opacity if the overlay path hid it.
        // stop() 同时会在覆盖窗口那条路藏了本窗口时把不透明度还原。
        closeTransition.stop()
        windowFrameLayer.visible = _closeSourceWasVisible
        if (window.visible) {
            animHelper.restoreVisibleState()
        }
    }
    function _startAcceptedClose() {
        _closeInProgress = true
        _closeHideOnlyLatched = closeRequestHideOnly
        _closeSourceWasVisible = windowFrameLayer.visible
        // Nothing hwnd-level is dropped here on purpose. The collapse runs in the overlay
        // window (preferOverlayWindow), which has no Mica and no native shadow, and this
        // window is hidden by opacity once the overlay's mask frame is up — so there is
        // nothing left for a drop to accomplish. Dropping was also the flash itself: writing
        // DWMWA_SYSTEMBACKDROP_TYPE makes DWM recompose visibly. Isolated on a real machine
        // with a throwaway flag that dropped one effect per run — only the Mica variant
        // flashed. Offscreen tests cannot see this, so the gates for it are static.
        // 这里故意不撤任何 hwnd 级效果。收紧是在覆盖窗口里跑的(preferOverlayWindow), 那个
        // 窗口既没 Mica 也没原生阴影, 而本窗口在覆盖窗遮罩帧上屏后就被 opacity 藏了 ——
        // 所以撤除已无事可做。撤除本身就是闪烁源: 写 DWMWA_SYSTEMBACKDROP_TYPE 会让 DWM
        // 可见地重新合成。真机上用一次性开关逐个撤效果隔离过, 只有撤 Mica 那次会闪。
        // offscreen 测试看不到这个现象, 所以相关门禁只能是静态的。
        closeTransition.collapse(windowFrameLayer)
    }
    function _completeAcceptedClose() {
        WindowsCoreCloseLifecycle.completeAcceptedClose(
            window, windowFrameLayer, closeTransition, animHelper
        )
    }
    function _armAcceptedClose() {
        if (!_closeInProgress) return
        _closeCompletionPending = true
        closeFrameWaiter.arm()
    }
    function _handleCloseFrameEnd() {
        if (!_closeCompletionPending) return
        _closeCompletionPending = false
        Qt.callLater(window._completeAcceptedClose)
    }
    function _closeDesktopNotifications() {
        var component = Qt.createComponent(Qt.resolvedUrl("_internal/DesktopNotificationCloser.qml"))
        if (component.status !== Component.Ready) {
            console.warn("DesktopNotificationCloser not ready:", component.errorString())
            return
        }
        var closer = component.createObject(window)
        if (!closer) return
        closer.closeAll()
        closer.destroy()
    }
    function _syncTaskbarIcon(reason) {
        if (!windowIcon || typeof WindowHelper === "undefined" || !WindowHelper) return
        profileTime("WindowHelper.setAppIcon " + reason + " start")
        WindowHelper.setAppIcon(windowIcon)
        profileTime("WindowHelper.setAppIcon " + reason + " done")
    }
    function _syncNativeCorner(reason) {
        if (!_dwmInitializationDone ||
                typeof MicaManager === "undefined" || !MicaManager ||
                typeof MicaManager.setWindowCorner !== "function") return false
        profileTime("WindowsCore sync native corner " + reason + " start")
        var success = MicaManager.setWindowCorner(window, windowRadius > 0)
        profileTime("WindowsCore sync native corner " + reason +
                    " done success=" + success)
        return success
    }

    // ==================== Public Methods 公开方法 ====================
    function prepareBeforeShow() { nativeWindowStartup.prepareBeforeShow() }
    function requestClose() {
        if (_closeInProgress) return
        closeRequestAccepted = true
        closeRequestHideOnly = false
        closeRequested()
        if (closeRequestAccepted) {
            _startAcceptedClose()
        } else {
            _cancelCloseRequest()
        }
    }
    function animatedClose() {
        requestClose()
    }
    function restoreVisibleState() { animHelper.restoreVisibleState() }
    function ensureVisiblePaintState(reason) {
        if (_closeInProgress || !window.visible) return
        // Initial exposure stays transparent until Splash reaches frameSwapped.
        // Splash 首帧提交前保持透明，避免原生空白表面提前曝光。
        if (!nativeWindowStartup.showAnimationStarted) return
        if (window.opacity >= 0.99 && _animOpacity >= 0.99 && _animScale >= 0.99) return
        profileTime("ensureVisiblePaintState " + reason)
        animHelper.restoreVisibleState()
    }
    function animatedMinimize() {
        animHelper.animatedMinimize()
    }
    function animatedMaximize() { animHelper.animatedMaximize() }
    function animatedRestore() { animHelper.animatedRestore() }

    // ==================== Size 尺寸 ====================
    width: Enums.window.defaultWidth
    height: Enums.window.defaultHeight
    minimumWidth: Enums.window.minimumWidth
    minimumHeight: Enums.window.minimumHeight
    // QML-created windows should show by default. Python WindowCore injects QML 创建的窗口默认自行显示; Python WindowCore 会在 show 前注入 visible:false
    // visible: false into its generated root QML before calling Window.show().
    visible: true
    opacity: Enums.opacityLevel.invisible
    color: Enums.transparent
    flags: Qt.Window | Qt.FramelessWindowHint | Qt.WindowMinimizeButtonHint
    title: windowTitle  // Sync to native Window.title for taskbar 同步到原生标题用于任务栏显示

    onWindowIconChanged: _syncTaskbarIcon("windowIconChanged")
    onWindowRadiusChanged: _syncNativeCorner("windowRadiusChanged")
    // Reapply after the native HWND/taskbar button exists so Windows Shell does
    // not keep the generic icon cached from first show. 原生窗口与任务栏按钮
    // 就绪后再次同步，避免 Windows Shell 保留首次显示时的通用图标缓存。
    onNativeHookReady: {
        _syncNativeCorner("nativeHookReady")
        Qt.callLater(function() {
            window._syncTaskbarIcon("nativeHookReady")
        })
    }
    Component.onCompleted: {
        profileTime("Component.onCompleted start; NativeWindow defined=" +
                    (typeof NativeWindow !== "undefined"))
        animHelper.animScale = 0.95
        animHelper.animOpacity = 0
        profileTime("初始化动画状态")
        // Native startup helper finalizes attach after winId becomes available.
        // 延后 native hook: winId()/style 写入在冷启动可达 90ms+,不要阻塞 loadData。
        // 原生启动助手会在 winId 可用后完成 attach。
        nativeWindowStartup.start()
        profileTime("nativeWindowStartup.start")
        // ButtonSurface creates ButtonGlow.qml imperatively on first glow. Preload
        // its QML asynchronously before any page switch can overlap a background
        // page load: compiling it on the GUI thread would block the main thread or
        // stall while the async page loader holds the type-loader lock.
        // ButtonSurface 首次发光时用 Qt.createComponent 创建 ButtonGlow.qml。在任何
        // 切页可能和后台页面加载重叠之前异步预加载它: 在主线程编译会阻塞主线程,
        // 或与后台页面加载持有的类型加载器锁相撞而卡住。
        Qt.createComponent(Qt.resolvedUrl("controls/buttons/Button/_internal/ButtonGlow.qml"), Component.Asynchronous)
        _resizeHandlesTimer.start()
        profileTime("_resizeHandlesTimer.start")
    }
    onClosing: (close) => {
        if (!_closeInProgress) {
            closeRequestAccepted = true
            closeRequestHideOnly = false
            closeRequested()
            if (!closeRequestAccepted) {
                close.accepted = false
                _cancelCloseRequest()
                return
            }
            // Leave the first native close delivery before issuing the accepted close.
            // 首次原生关闭请求先退出当前分发, 再发起已接受的真实关闭。
            close.accepted = false
            _startAcceptedClose()
            return
        }
        nativeCloseAccepted()
        // Warning: onClosing fires on ANY close request, including hide-to-tray 注意: onClosing 在窗口收到「任何」关闭请求时都会触发,包括上层
        // event.ignore() 拦截后「隐藏到托盘」的场景 —— 此时窗口并未销毁,
        // 仍要继续使用。这里绝不能 detach NativeWindowHook,否则 hwnd 的
        // WS_CAPTION/THICKFRAME style 被还原 + 移出 NCCALCSIZE 过滤集合,
        // 之后再 show() 无法点亮 WS_VISIBLE,主窗口永久无法恢复显示。
        // detach 的正确时机是窗口「真正销毁」时,见下方 Component.onDestruction。
    }
    // Detach native hook only on real destruction, not on every closing 窗口真正销毁时才解除 native hook (而非每次 closing)。
    // QML 对象 destroy() / 引擎析构会触发此处;detach 内部对未 attach 的
    // hwnd 有保护,重复或无效调用安全。
    // 守卫必须同时挡 undefined 和 null: 析构期 context property NativeWindow
    // 可能已被置 null (typeof null === "object" 不等于 "undefined",单用
    // typeof 守卫会漏过 null 导致 "Cannot call method 'detach' of null")。
    Component.onDestruction: {
        if (typeof NativeWindow !== "undefined" && NativeWindow) {
            try {
                if (typeof NativeWindow.detach !== "function" ||
                        NativeWindow.detach(window) !== true) {
                    console.warn("NativeWindow.detach failed during window destruction")
                }
            } catch (error) {
                console.warn("NativeWindow.detach raised during window destruction:", error)
            }
        }
    }
    on_UseNativeShadowChanged: {
        profileTime("_useNativeShadow changed: " + _useNativeShadow)
        if (!_dwmInitializationDone) {
            profileTime("_useNativeShadow change skipped before DWM initialization")
            return
        }
        if (!ShadowManager) return
        nativeWindowStartup._syncNativeShadow(_useNativeShadow)
    }
    onVisibilityChanged: {
        if (window.visibility !== Window.Hidden && window.visibility !== Window.Minimized) {
            ensureVisiblePaintState("visibilityChanged")
        }
    }

    // Replay the show animation when shown from hidden, restoring full opacity 从隐藏恢复显示时重新播放显示动画,把 opacity 拉回 1。
    // 背景: 窗口 opacity 初值为 0(invisible),首个完整帧后由 startShow()
    // 直接设为 1。若下游在首帧门槛期间隐藏后再调用裸 show(), layered 窗口
    // 可能仍保持 alpha=0。这里在 visible 由 false→true 时恢复完整绘制状态,
    // 使直接调用 QWindow.show() 的下游也能正确恢复显示。
    onVisibleChanged: ensureVisiblePaintState("visibleChanged")

    // ==================== Content 内容 ====================
    WindowsCoreMirroring { host: window; rightToLeft: Enums.isRtl }  // RTL 镜像拆到 _internal

    NativeWindowStartupHelper {
        id: nativeWindowStartup
        targetWindow: window
        animationHelper: animHelper
        useNativeShadow: window._useNativeShadow
    }

    WindowAnimationHelper {
        id: animHelper
        targetWindow: window
    }

    PageTransition {
        id: closeTransition

        objectName: "windowClosePageTransition"
        anchors.fill: parent
        animationType: window.closeAnimationType
        customAnimation: window.closeAnimation
        // The main window carries DWM Mica and a native shadow, both hwnd-level and both
        // outside any QML mask's reach. Animate in the overlay window, which has neither.
        // 主窗口带着 DWM Mica 和原生阴影, 两者都是 hwnd 级、都在 QML 遮罩管不到的地方。
        // 改在覆盖窗口里做动画, 那个窗口两样都没有。
        preferOverlayWindow: true
        onCollapseFinished: Qt.callLater(window._armAcceptedClose)
    }

    WindowCloseFrameWaiter {
        id: closeFrameWaiter

        targetWindow: window
        onCompleted: window._handleCloseFrameEnd()
    }

    // Listen to ConfigManager directly. 直接监听 ConfigManager 信号。
    Connections {
        function onDwmShadowChanged() {
            if (!ShadowManager) return
            var enabled = ConfigManager.dwmShadow
            logTime("ConfigManager.dwmShadow changed: " + enabled)
            nativeWindowStartup._syncNativeShadow(enabled && window._useNativeShadow)
        }

        target: typeof ConfigManager !== "undefined" ? ConfigManager : null
    }

    WindowsResizeHandlesTimer {
        id: _resizeHandlesTimer
        host: window
    }

    // QML shadow host. QML 阴影宿主。
    Loader {
        id: shadowHost

        property var hostWindow: window

        objectName: "windowQmlShadowHost"

        anchors.fill: parent
        // This host is a sibling of windowFrameLayer, so the close circle's
        // layer mask never reaches it. It draws an opaque windowColor rect at
        // full window size, which stayed visible under the shrinking circle as
        // a rectangular blank. Drop it for the close collapse only: the shadow
        // belongs to the periphery being clipped away. Gated on
        // _closeInProgress, which only the window close path sets, so lazy page
        // transitions are unaffected.
        // 本宿主是 windowFrameLayer 的兄弟节点, 关闭圆环的 layer 遮罩到不了它。它
        // 以整窗尺寸画一个不透明的 windowColor 矩形, 于是在收紧的圆下面残留成一块
        // 矩形留白。仅在关闭收紧时去掉它: 阴影本就属于要被裁掉的外围。以
        // _closeInProgress 作门, 该标志只由窗口关闭路径设置, 故不影响懒加载页面过渡。
        active: !isMaximized && _useQmlShadow && !_closeInProgress
        visible: active
        opacity: _animOpacity
        scale: _animScale
        asynchronous: true
        source: active ? Qt.resolvedUrl("_internal/QmlShadowHost.qml") : ""
    }

    WindowsCoreFrame {
        id: windowFrameLayer

        anchors.fill: parent
        targetWindow: window
    }
}
