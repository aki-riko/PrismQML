# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Domain bucket 1/7 of the former test_qml_architecture.py."""
import pytest  # noqa: F401
from qml_architecture_shared import *
from qml_architecture_shared import (
    _source,
    _declaration_indent,
    _assert_modularized,
    _CHART_INTERNAL,
    _CHART_MATH,
    _PICKER_INTERNAL,
    _PICKER_HSV,
    _PICKER_DIALOG,
    _PICKER_DROPDOWN,
)

def test_qml_files_respect_hard_size_limit():
    violations = []
    for path in sorted(QML_ROOT.rglob("*.qml")):
        relative = path.relative_to(ROOT).as_posix()
        line_count = len(path.read_text(encoding="utf-8").splitlines())
        if line_count > 700 and relative not in OVERSIZED_QML_EXCEPTIONS:
            violations.append(f"{relative}: {line_count} lines")

    assert violations == []

def test_windows_core_keeps_frame_modularized():
    entry = _source("prismqml/PrismQML/WindowsCore.qml")
    helper = _source(
        "prismqml/PrismQML/_internal/WindowsCoreFrame.qml"
    )
    source = entry.read_text(encoding="utf-8")
    helper_source = helper.read_text(encoding="utf-8")

    assert len(source.splitlines()) < 500
    assert helper.exists()
    assert len(helper_source.splitlines()) < 500
    assert "WindowsCoreFrame {" in source
    assert "required property var targetWindow" in helper_source
    assert "property alias contentData: contentContainer.data" in helper_source
    assert "property alias leftPanelData: leftPanelContainer.data" in helper_source
    assert "id: windowFrame\n" not in source
    assert "id: contentContainer" not in source
    assert "WindowDragHandle {" not in source

def test_windows_core_keeps_resize_timer_modularized():
    entry = _source("prismqml/PrismQML/WindowsCore.qml")
    helper = _source(
        "prismqml/PrismQML/_internal/WindowsResizeHandlesTimer.qml"
    )
    source = entry.read_text(encoding="utf-8")
    helper_source = helper.read_text(encoding="utf-8")

    assert len(source.splitlines()) < 500
    assert helper.exists()
    assert len(helper_source.splitlines()) < 80
    assert "WindowsResizeHandlesTimer {" in source
    assert "id: _resizeHandlesTimer" in source
    assert "host: window" in source
    assert "required property var host" in helper_source
    assert "interval: Enums.window.resizeHandlesDelayMs" in helper_source
    assert "host._resizeHandlesReady = true" in helper_source
    assert "\n    Timer {" not in source

def test_windows_split_keeps_startup_timer_modularized():
    entry = _source("prismqml/PrismQML/_internal/WindowsSplit.qml")
    helper = _source(
        "prismqml/PrismQML/_internal/WindowsSplitStartupTimer.qml"
    )
    source = entry.read_text(encoding="utf-8")
    helper_source = helper.read_text(encoding="utf-8")

    assert len(source.splitlines()) < 280
    assert helper.exists()
    assert len(helper_source.splitlines()) < 60
    assert "WindowsSplitStartupTimer {" in source
    assert "id: startupTimer" in source
    assert "targetLoader: coreLoader" in source
    assert 'objectName: "windowsSplitCoreLoader"' in source
    assert "\n Timer {" not in source
    assert "required property var targetLoader" in helper_source
    assert 'objectName: "windowsSplitStartupTimer"' in helper_source
    assert "interval: Enums.window.splitStartupDelayMs" in helper_source
    assert "running: true" in helper_source
    assert "onTriggered: targetLoader.active = true" in helper_source
    assert "coreLoader" not in helper_source

def test_windows_split_return_button_walks_page_history():
    """The return button goes back through visited pages, owned by one helper.
    返回按钮沿已访问页面返回, 历史由单一 helper 持有。"""
    entry = _source("prismqml/PrismQML/_internal/WindowsSplit.qml").read_text(
        encoding="utf-8"
    )
    helper = _source(
        "prismqml/PrismQML/_internal/NavigationPageHistory.qml"
    ).read_text(encoding="utf-8")
    view = _source("prismqml/PrismQML/navigation/NavigationView.qml").read_text(
        encoding="utf-8"
    )
    frame = _source("prismqml/PrismQML/_internal/WindowsCoreFrame.qml").read_text(
        encoding="utf-8"
    )
    assert len(helper.splitlines()) < 100
    assert "required property var host" in helper
    assert "readonly property bool canGoBack: _pages.length > 1" in helper
    # Going back must not record the switch it causes. 返回引起的切换不得再记录。
    assert "if (_goingBack) return" in helper
    assert "host.currentPageChanged(target)" in helper
    assert "NavigationPageHistory { host: window }" in entry
    assert "returnButtonEnabled: window.pageHistory.canGoBack" in entry
    assert "window.pageHistory.goBack()" in entry
    # The button sits in the title bar strip, so the drag area must leave it.
    # 按钮位于标题栏区域, 拖动区必须让开它。
    assert "_titleBarDragLeftInset: navCompactWidth" in entry
    assert "anchors.leftMargin: control._titleBarDragLeftInset" in frame
    assert "property bool returnButtonEnabled: true" in view
    assert "enabled: control.returnButtonEnabled" in view
    assert "Enums.textColor.disabled" in view

def test_windows_bar_keeps_startup_timer_modularized():
    entry = _source("prismqml/PrismQML/_internal/WindowsBar.qml")
    helper = _source(
        "prismqml/PrismQML/_internal/WindowsBarStartupTimer.qml"
    )
    source = entry.read_text(encoding="utf-8")
    helper_source = helper.read_text(encoding="utf-8")

    assert len(source.splitlines()) < 90
    assert helper.exists()
    assert len(helper_source.splitlines()) < 80
    assert "WindowsBarStartupTimer {" in source
    assert "id: startupTimer" in source
    assert "host: window" in source
    assert "targetLoader: mainLoader" in source
    assert 'objectName: "windowsBarMainLoader"' in source
    assert "\n        Timer {" not in source
    assert "required property var host" in helper_source
    assert "required property var targetLoader" in helper_source
    assert 'objectName: "windowsBarStartupTimer"' in helper_source
    assert "interval: Enums.duration.none" in helper_source
    assert "running: !host._startupContentStarted" in helper_source
    assert "targetLoader.setSource(Qt.resolvedUrl(\"WindowsBarContent.qml\")" in helper_source
    assert "targetLoader.active = true" in helper_source
    assert "host._startupContentStarted = true" in helper_source
    assert "profileTime(\"WindowsBar startupTimer triggered\")" in helper_source
    assert "profileTime(\"WindowsBar mainLoader.active=true\")" in helper_source
    assert "mainLoader.setSource" not in helper_source
    assert "id: mainLoader" not in helper_source

def test_left_navigation_keeps_startup_timer_modularized():
    entry = _source("prismqml/PrismQML/_internal/WindowsLeftNavigation.qml")
    helper = _source(
        "prismqml/PrismQML/_internal/WindowsLeftNavigationStartupTimer.qml"
    )
    source = entry.read_text(encoding="utf-8")
    helper_source = helper.read_text(encoding="utf-8")

    assert len(source.splitlines()) < 200
    assert helper.exists()
    assert len(helper_source.splitlines()) < 60
    assert "WindowsLeftNavigationStartupTimer {" in source
    assert "id: startupTimer" in source
    assert "targetLoader: mainLoader" in source
    assert 'objectName: "windowsLeftNavigationCoreLoader"' in source
    assert "\n        Timer {" not in source
    assert "required property var targetLoader" in helper_source
    assert 'objectName: "windowsLeftNavigationStartupTimer"' in helper_source
    assert "interval: Enums.window.splitStartupDelayMs" in helper_source
    assert "running: true" in helper_source
    assert "onTriggered: targetLoader.active = true" in helper_source
    assert "mainLoader" not in helper_source

def test_native_window_startup_keeps_delay_timer_modularized():
    entry = _source(
        "prismqml/PrismQML/_internal/NativeWindowStartupHelper.qml"
    )
    helper = _source(
        "prismqml/PrismQML/_internal/NativeWindowStartupDelayTimer.qml"
    )
    shadow = _source(
        "prismqml/PrismQML/_internal/NativeWindowShadowController.qml"
    )
    source = entry.read_text(encoding="utf-8")
    helper_source = helper.read_text(encoding="utf-8")
    shadow_source = shadow.read_text(encoding="utf-8")

    assert len(source.splitlines()) < 160
    assert helper.exists()
    assert len(helper_source.splitlines()) < 60
    assert "NativeWindowStartupDelayTimer {" in source
    assert "id: delayTimer" in source
    assert "host: root" in source
    assert "\n    Timer {" not in source
    # Native shadow enable/disable state lives in its own controller.
    # 原生阴影开关状态独立成控制器。
    assert shadow.exists()
    assert "NativeWindowShadowController {" in source
    assert len(shadow_source.splitlines()) < 60
    assert "required property var host" in shadow_source
    assert "ShadowManager.enableShadowForWindow(" in shadow_source
    assert "ShadowManager.disableShadowForWindow(" in shadow_source
    assert "ShadowManager.enableShadowForWindow(" not in source
    assert "required property var host" in helper_source
    assert 'objectName: "nativeWindowStartupDelayTimer"' in helper_source
    assert "interval: Enums.duration.instant" in helper_source
    assert "onTriggered: host._attemptNativeHook()" in helper_source
    assert "onTriggered: root._attemptNativeHook()" not in source

def test_window_icon_keeps_deferred_load_timer_modularized():
    entry = _source("prismqml/PrismQML/_internal/WindowIcon.qml")
    helper = _source(
        "prismqml/PrismQML/_internal/WindowIconDeferredLoadTimer.qml"
    )
    source = entry.read_text(encoding="utf-8")
    helper_source = helper.read_text(encoding="utf-8")

    assert len(source.splitlines()) < 120
    assert helper.exists()
    assert len(helper_source.splitlines()) < 60
    assert "WindowIconDeferredLoadTimer {" in source
    assert "id: deferredLoadTimer" in source
    assert "host: root" in source
    assert "deferredLoadTimer.restart()" in source
    assert "\n    Timer {" not in source
    assert "onTriggered: {" not in source
    assert "required property var host" in helper_source
    assert 'objectName: "windowIconDeferredLoadTimer"' in helper_source
    assert "interval: Enums.window.iconDeferredLoadDelayMs" in helper_source
    assert "repeat: false" in helper_source
    assert "onTriggered: host._deferredLoadReady = true" in helper_source
    assert "root._deferredLoadReady = true" not in source

def test_matrix_rain_keeps_animation_timer_modularized():
    entry = _source("prismqml/PrismQML/effects/MatrixRain.qml")
    helper = _source(
        "prismqml/PrismQML/effects/_internal/MatrixRainAnimationTimer.qml"
    )
    source = entry.read_text(encoding="utf-8")
    helper_source = helper.read_text(encoding="utf-8")

    assert len(source.splitlines()) < 500
    assert helper.exists()
    assert len(helper_source.splitlines()) < 60
    assert 'import "_internal" as MatrixRainInternal' in source
    assert "MatrixRainInternal.MatrixRainAnimationTimer {" in source
    assert "id: animationTimer" in source
    assert "host: root" in source
    assert "targetCanvas: canvas" in source
    assert "\n    Timer {" not in source
    assert "required property var host" in helper_source
    assert "required property var targetCanvas" in helper_source
    assert 'objectName: "matrixRainAnimationTimer"' in helper_source
    assert "FrameAnimation {" in helper_source
    assert "frameTime * 1000" in helper_source
    assert "function takeStepScale()" in helper_source
    assert "targetCanvas.requestPaint()" in helper_source
    assert "\nTimer {" not in helper_source

def test_matrix_rain_keeps_canvas_rendering_modularized():
    entry = _source("prismqml/PrismQML/effects/MatrixRain.qml")
    helper = _source(
        "prismqml/PrismQML/effects/_internal/MatrixRainCanvas.qml"
    )
    source = entry.read_text(encoding="utf-8")
    helper_source = helper.read_text(encoding="utf-8")

    assert len(source.splitlines()) < 250
    assert helper.exists()
    assert len(helper_source.splitlines()) < 240
    assert "MatrixRainInternal.MatrixRainCanvas {" in source
    assert "required property var host" in helper_source
    assert "onPaint:" in helper_source
    assert "function initDrops()" in helper_source
    assert "function clearCanvas()" in helper_source
    assert "\n    Canvas {" not in source

def test_data_widget_core_keeps_visual_content_modularized():
    entry = _source(
        "prismqml/PrismQML/controls/data/DataWidgetCore.qml"
    )
    helper = _source(
        "prismqml/PrismQML/controls/data/_internal/DataWidgetContent.qml"
    )
    status = _source(
        "prismqml/PrismQML/controls/data/_internal/DataWidgetStatusArea.qml"
    )
    footer = _source(
        "prismqml/PrismQML/controls/data/_internal/DataWidgetFooter.qml"
    )
    source = entry.read_text(encoding="utf-8")
    helper_source = helper.read_text(encoding="utf-8")
    status_source = status.read_text(encoding="utf-8")
    footer_source = footer.read_text(encoding="utf-8")

    assert len(source.splitlines()) < 250
    assert helper.exists()
    assert len(helper_source.splitlines()) < 500
    assert 'import "_internal"' in source
    assert "DataWidgetContent {" in source
    assert "required property var dataControl" in helper_source
    assert "property alias listView: listView" in helper_source
    assert "property alias scrollViewportState: scrollViewportState" in helper_source
    assert "contentLayer.needsVerticalScrollBar" in source
    assert "function createHorizontalScrollMixin()" in helper_source
    assert "horizontalScrollMixinComponent.createObject(contentArea)" in helper_source
    assert "Rectangle {" in helper_source
    assert "contentLayer.createHorizontalScrollMixin()" in source
    assert "RectangularShadow {" not in source
    assert "QtQ.ListView {" not in source
    assert "HorizontalScrollMixin {" not in source
    # Placeholder layers and footer stay in their own helpers.
    # 占位层与底栏各自独占视觉实现。
    assert "DataWidgetStatusArea {" in helper_source
    assert "DataWidgetFooter {" in helper_source
    assert "id: emptyArea" not in helper_source
    assert "id: skeletonArea" not in helper_source
    assert "id: footerBar" not in helper_source
    assert len(status_source.splitlines()) < 200
    assert "required property var dataControl" in status_source
    assert "id: emptyArea" in status_source
    assert "id: skeletonArea" in status_source
    assert "dataControl.itemCount === 0 && !dataControl.loading" in status_source
    assert len(footer_source.splitlines()) < 100
    assert "required property var dataControl" in footer_source
    assert 'footerText.replace("{count}", dataControl.itemCount)' in footer_source
    assert 'Enums.trCount("total_items", dataControl.itemCount)' in footer_source

def test_navigation_window_core_keeps_orchestration_modularized():
    entry = _source("prismqml/PrismQML/NavigationWindowCore.qml")
    loading = _source(
        "prismqml/PrismQML/_internal/NavigationWindowLoading.js"
    )
    routing = _source(
        "prismqml/PrismQML/_internal/NavigationWindowRouting.js"
    )
    source = entry.read_text(encoding="utf-8")

    assert len(source.splitlines()) < 500
    for helper in (loading, routing):
        assert helper.exists()
        helper_source = helper.read_text(encoding="utf-8")
        assert len(helper_source.splitlines()) < 500
        assert ".pragma library" in helper_source

    assert (
        'import "_internal/NavigationWindowLoading.js" '
        "as NavigationWindowLoading"
    ) in source
    assert (
        'import "_internal/NavigationWindowRouting.js" '
        "as NavigationWindowRouting"
    ) in source
    assert "NavigationWindowLoading.start(window, index)" in source
    assert "NavigationWindowLoading.completeVisual(window, index)" in source
    assert "NavigationWindowRouting.moveDefaultPages(window," in source
    assert "NavigationWindowRouting.syncSelection(window," in source
    assert "NavigationWindowRouting.handleBottomItemClicked(window," in source

def test_navigation_window_core_keeps_splash_timer_modularized():
    entry = _source("prismqml/PrismQML/NavigationWindowCore.qml")
    helper = _source(
        "prismqml/PrismQML/_internal/NavigationSplashTimer.qml"
    )
    source = entry.read_text(encoding="utf-8")
    helper_source = helper.read_text(encoding="utf-8")

    assert len(source.splitlines()) < 500
    assert helper.exists()
    assert len(helper_source.splitlines()) < 80
    assert 'import "_internal"' in source
    assert "NavigationSplashTimer {" in source
    assert "id: _splashTimer" in source
    assert "host: window" in source
    assert "Timer {" in helper_source
    assert "required property var host" in helper_source
    assert "property bool _minimumVisiblePhase: false" in helper_source
    assert "property int _minimumVisibleInterval:" in helper_source
    assert "property var _onTimeout: null" in helper_source
    assert "host._scheduleSplashDismiss()" in helper_source
    assert "Enums.duration.splashTimeout" in helper_source
    assert "property bool _minimumVisiblePhase: false" not in source
    assert "property var _onTimeout: null" not in source

def test_navigation_window_core_keeps_splash_page_wait_in_existing_module():
    entry = _source("prismqml/PrismQML/NavigationWindowCore.qml")
    routing = _source("prismqml/PrismQML/_internal/NavigationSplashRouting.js")
    source = entry.read_text(encoding="utf-8")
    routing_source = routing.read_text(encoding="utf-8")

    assert len(source.splitlines()) < 450
    assert 'import "_internal/NavigationSplashRouting.js" as NavigationSplashRouting' in source
    assert "function _dismissSplashWhenReady(stack) { NavigationSplashRouting.dismissWhenReady(window, stack) }" in source
    assert "function dismissWhenReady(host, stack)" in routing_source
    for token in (
        "stack._isPageLoaded(stack.currentIndex)",
        "stack.pageLoaded.connect(onPageLoaded)",
        "host._splashTimerObject._onTimeout = function()",
        "host._requestSplashDismiss()",
        "host._splashTimerObject.restart()",
    ):
        assert token in routing_source
    assert "function onPageLoaded(idx)" not in source

def test_navigation_window_core_keeps_mica_timers_modularized():
    entry = _source("prismqml/PrismQML/NavigationWindowCore.qml")
    backdrop = _source(
        "prismqml/PrismQML/_internal/NavigationMicaBackdropCommitTimer.qml"
    )
    reapply = _source(
        "prismqml/PrismQML/_internal/NavigationMicaReapplyTimer.qml"
    )
    source = entry.read_text(encoding="utf-8")
    backdrop_source = backdrop.read_text(encoding="utf-8")
    reapply_source = reapply.read_text(encoding="utf-8")

    assert len(source.splitlines()) <= 500
    for helper in (backdrop, reapply):
        assert helper.exists()
        assert len(helper.read_text(encoding="utf-8").splitlines()) < 80
    assert "NavigationMicaBackdropCommitTimer {" in source
    assert source.count("NavigationMicaReapplyTimer {") == 2
    assert "id: _micaBackdropCommitTimer" in source
    assert "id: _micaReapplyTimer" in source
    assert "id: _micaLateReapplyTimer" in source
    assert "required property var host" in backdrop_source
    assert "required property var host" in reapply_source
    assert "required property bool late" in reapply_source
    assert "host._micaBackdropReady = true" in backdrop_source
    assert "host._applyMicaEffect(" in reapply_source
    assert "Enums.window.micaReapplyDelayMs" in backdrop_source
    assert "Enums.window.micaLateReapplyDelayMs" in reapply_source
    assert "interval: Enums.window.micaReapplyDelayMs" not in source
    assert "interval: Enums.window.micaLateReapplyDelayMs" not in source
    assert "window._micaBackdropReady = true" not in source

def test_navigation_window_core_keeps_mica_policy_in_internal_module():
    entry = _source("prismqml/PrismQML/NavigationWindowCore.qml")
    mica = _source("prismqml/PrismQML/_internal/NavigationWindowMica.js")
    source = entry.read_text(encoding="utf-8")
    mica_source = mica.read_text(encoding="utf-8")

    assert len(source.splitlines()) < 480
    assert mica.exists()
    assert len(mica_source.splitlines()) < 100
    assert (
        'import "_internal/NavigationWindowMica.js" as NavigationWindowMica'
        in source
    )
    assert "function _applyMicaEffect(reason) { return NavigationWindowMica.apply(" in source
    assert "function _scheduleMicaReapply(reason) { NavigationWindowMica.scheduleReapply(" in source
    assert "_micaBackdropCommitTimer) }" in source
    assert "_micaLateReapplyTimer) }" in source
    for token in (
        "_closeInProgress && reason !== \"closeCancelled\"",
        "manager.setMicaEffect(window, window._micaActive, isDark)",
        "window._syncNativeCorner(\"mica:\" + reason)",
        "backdropCommitTimer.restart()",
        "reapplyTimer.restart()",
        "lateReapplyTimer.restart()",
    ):
        assert token in mica_source

def test_navigation_panel_keeps_background_layer_modularized():
    entry = _source("prismqml/PrismQML/navigation/NavigationPanelCore.qml")
    background = _source(
        "prismqml/PrismQML/navigation/_internal/NavigationPanelBackground.qml"
    )
    border = _source(
        "prismqml/PrismQML/navigation/_internal/NavigationPanelBorder.qml"
    )
    source = entry.read_text(encoding="utf-8")

    assert len(source.splitlines()) < 500
    assert 'import "_internal"' in source
    assert "NavigationPanelBackground {" in source
    assert "NavigationPanelBorder {" in source
    for helper in (background, border):
        assert helper.exists()
        helper_source = helper.read_text(encoding="utf-8")
        assert len(helper_source.splitlines()) < 300
        assert "required property var panel" in helper_source
        assert "readonly property var control: panel" in helper_source
    assert "z: -2" in background.read_text(encoding="utf-8")
    assert "property bool ticketPaperEnabled: true" in source
    assert (
        "visible: control.ticketPaperEnabled && Enums.isVintageTicket"
        in background.read_text(encoding="utf-8")
    )
    assert "id: bgCanvas" not in source
    assert "id: acrylicLayer" not in source
    assert "id: rightBorderCanvas" not in source
    assert "TicketPaper {" not in source

def test_navigation_panel_keeps_indicator_layer_modularized():
    entry = _source("prismqml/PrismQML/navigation/NavigationPanelCore.qml")
    source = entry.read_text(encoding="utf-8")

    assert len(source.splitlines()) < 500
    assert 'import "_internal"' in source
    assert "SlidingIndicator {" in source
    assert "id: indicatorClip" in source
    assert "id: navIndicator" in source
    assert "clip: true" in source
    assert "control.indicatorClipBottom" in source
    assert "Enums.zIndex.controlsAbove + 1" in source

def test_navigation_panel_keeps_pure_logic_in_private_script():
    entry = _source("prismqml/PrismQML/navigation/NavigationPanelCore.qml")
    helper = _source(
        "prismqml/PrismQML/navigation/_internal/NavigationPanelLogic.js"
    )
    source = entry.read_text(encoding="utf-8")
    helper_source = helper.read_text(encoding="utf-8")

    assert len(source.splitlines()) < 500
    assert helper.exists()
    assert len(helper_source.splitlines()) < 120
    assert helper_source.startswith("// Copyright 2026 aki-riko")
    assert ".pragma library" in helper_source
    assert 'import "_internal/NavigationPanelLogic.js" as NavigationPanelLogic' in source
    for function in (
        "isNavigationItemVisible",
        "createItem",
        "routeMapFor",
        "indexForKeyOrText",
        "itemAt",
        "bottomItemForKey",
        "bottomIndexForKey",
        "itemForKey",
        "indicatorRect",
    ):
        assert f"function {function}(" in helper_source
    for call in (
        "NavigationPanelLogic.createItem(",
        "NavigationPanelLogic.routeMapFor(items)",
        "NavigationPanelLogic.itemAt(",
        "NavigationPanelLogic.bottomItemForKey(",
        "NavigationPanelLogic.bottomIndexForKey(",
        "NavigationPanelLogic.itemForKey(",
        "NavigationPanelLogic.indicatorRect(",
    ):
        assert call in source
    assert "Qt.callLater" not in helper_source
    assert "startAnimation(" not in helper_source
    assert "property alias" not in source
    assert "NavigationPanelLogic" not in _source(
        "prismqml/PrismQML/navigation/qmldir"
    ).read_text(encoding="utf-8")

def test_navigation_panel_keeps_indicator_timers_modularized():
    entry = _source("prismqml/PrismQML/navigation/NavigationPanelCore.qml")
    tracker = _source(
        "prismqml/PrismQML/navigation/_internal/"
        "NavigationIndicatorTrackerTimer.qml"
    )
    scroll_stop = _source(
        "prismqml/PrismQML/navigation/_internal/"
        "NavigationIndicatorScrollStopTimer.qml"
    )
    init_timer = _source(
        "prismqml/PrismQML/navigation/_internal/"
        "NavigationIndicatorInitTimer.qml"
    )
    source = entry.read_text(encoding="utf-8")
    tracker_source = tracker.read_text(encoding="utf-8")
    scroll_stop_source = scroll_stop.read_text(encoding="utf-8")
    init_source = init_timer.read_text(encoding="utf-8")

    assert len(source.splitlines()) < 500
    for helper in (tracker, scroll_stop, init_timer):
        assert helper.exists()
        assert len(helper.read_text(encoding="utf-8").splitlines()) < 80
    assert "NavigationIndicatorTrackerTimer {" in source
    assert "NavigationIndicatorScrollStopTimer {" in source
    assert "NavigationIndicatorInitTimer {" in source
    assert "id: indicatorTracker" in source
    assert "id: _scrollStopTimer" in source
    assert "id: _initTimer" in source
    assert source.count("host: control") == 2
    assert "indicator: navIndicator" in source
    assert "tracker: indicatorTracker" in source
    assert "required property var host" in tracker_source
    assert "required property var indicator" in tracker_source
    assert "required property var tracker" in scroll_stop_source
    assert "required property var host" in init_source
    assert "property bool _scrolling: false" in tracker_source
    assert "FrameAnimation {" in tracker_source
    assert "Enums.duration.tick" not in tracker_source
    assert "host._updateIndicatorPositionRealtime()" in tracker_source
    assert "tracker._scrolling = false" in scroll_stop_source
    assert "Enums.duration.fast" in scroll_stop_source
    assert "interval: _retrying ? Enums.duration.slow : Enums.duration.none" in init_source
    assert "function armInitialization()" in init_source
    assert "Enums.duration.notification" in init_source
    assert "host._initIndicatorPosition()" in init_source
    assert "\n    Timer {" not in source

def test_extracted_navigation_rows_own_the_fade_and_reveal():
    """抽出的分组行委托必须独占渐隐与显形两段动画。

    Both shells hand their rows to these delegates, so the scroll-fade binding
    and the staged reveal have exactly one owner. Losing either here would make
    the two sidebars drift apart.
    两个外壳都把行交给这些委托, 因此滚动渐隐绑定与分段显形各有唯一归属。任一缺失都会
    让两个侧边栏渐行渐远。
    """
    for relative in (
        "prismqml/PrismQML/navigation/_internal/NavigationViewRow.qml",
        "prismqml/PrismQML/navigation/_internal/ToggleNavigationBarRow.qml",
    ):
        entry = _source(relative)
        assert entry.exists(), relative
        source = entry.read_text(encoding="utf-8")
        # Scroll fade is still the single owner of row opacity.
        # 滚动渐隐仍是行透明度的唯一归属。
        assert "fadeSource.opacityAt(y, height) * _revealFactor" in source, relative
        # Rows lay out by the reveal's layout rows, so a collapsing tail group
        # keeps its slots while the eased edge wipes it out.
        # 行按 reveal 的布局行排布, 收起末尾分组时保留槽位, 由缓动的底边擦除。
        assert "NavigationTree.rowYForModel(\n        host._layoutRows," in source, relative
        assert "NavigationTree.depthForModel(host._layoutRows, index)" in source, relative
        assert "NavigationTree.expandedForModel(host._displayRows, index)" in source, relative
        # The reveal holds an entering row at 0 in place; only rows displayed on
        # both sides of a toggle glide, so text never overlaps.
        # 新出现的行就地保持 0; 只有开合前后都显示的行才滑动, 文字不会重叠。
        assert "property real _revealFactor: 1" in source, relative
        assert "property bool _snapY: false" in source, relative
        assert "_syncRowReveal" not in source, relative
        assert "Behavior on y {" in source, relative
        assert "enabled: host.groupAnimationEnabled && !control._snapY" in source, relative
        # The Repeater injects these; without them the delegate cannot resolve
        # its own row.
        # Repeater 注入这两个属性; 缺少时委托无法解析自身所在行。
        assert "required property int index" in source, relative
        assert "required property var modelData" in source, relative
        # Group rows are page-less, so selection must be page-space only.
        # 分组行不持有页面, 选中必须只按页面索引判断。
        assert "pageIndex" in source, relative
        # Selection follows the carrier map, so a collapsed header holding the
        # page keeps the selected look on hover and press.
        # 选中跟随承载映射, 承载当前页的折叠分组头悬停与按下时也保持选中外观。
        assert (
            "NavigationTree.carriesPage(host._carrierRows, host.currentIndex, index)"
            in source
        ), relative


def test_group_toggles_share_one_combo_box_style_reveal():
    """分组开合由同一个 NavigationGroupReveal 编排, 节奏照抄 ComboBoxTree。

    Both shells must route every toggle through the shared reveal, which marks
    rows before the expanded set changes and keeps the indicator on its row.
    Writing the expanded set directly in a shell would skip all of that.
    两个外壳的每次开合都必须经过共用的 reveal: 它在展开集合变化前标记行, 并让指示条
    贴住所在行。外壳直接写展开集合会绕过这一切。
    """
    reveal = _source(
        "prismqml/PrismQML/navigation/_internal/NavigationGroupReveal.qml"
    ).read_text(encoding="utf-8")
    assert len(reveal.splitlines()) < 200
    assert "required property var host" in reveal
    assert "required property var repeater" in reveal
    assert "function toggle(modelIndex)" in reveal
    # ComboBoxTree's add transition: pause, then fade in. 与 ComboBoxTree 的 add 过渡一致。
    assert "PauseAnimation {" in reveal
    assert "duration: Enums.duration.fast" in reveal
    assert "easing.type: Easing.OutCubic" in reveal
    assert "Qt.callLater(host._syncIndicatorToRows)" in reveal
    assert "route(" not in reveal
    # A tail group: no pause before the fade, and its leaving rows hold their
    # slots until the pass settles. 末尾分组: 淡入前不停顿, 离开的行保留槽位到本轮落定。
    assert "NavigationTree.shiftsRows(before, after)" in reveal
    assert "control._shifting ? Enums.duration.ultraFast : Enums.duration.none" in reveal
    assert "readonly property var layoutRows:" in reveal
    # A toggle that hands the selection to another row glides the pill there.
    # The glide has its own owner; the reveal only drives its progress.
    # 开合把选中交给另一行时, 胶囊滑过去而不是瞬移。滑动有独立归属, reveal 只驱动进度。
    glide = _source(
        "prismqml/PrismQML/navigation/_internal/NavigationGroupGlide.qml"
    ).read_text(encoding="utf-8")
    assert len(glide.splitlines()) < 120
    assert "required property var host" in glide
    assert "host._indicatorShift = " in glide
    assert "host._syncIndicatorToRows()" in glide
    assert "function onYChanged() { control._follow() }" in glide
    assert "property NavigationGroupGlide glider:" in reveal
    assert 'target: control.glider; property: "progress"' in reveal
    assert "host._indicatorShift" not in reveal
    # Pausing the scroll fade popped rows when it came back; edges ease instead.
    # 暂停滚动渐隐会在恢复时让行突变; 改为边缘缓动。
    assert "suspendFade" not in reveal
    assert "property real _indicatorShift: 0" in _source(
        "prismqml/PrismQML/navigation/NavigationPanelCore.qml"
    ).read_text(encoding="utf-8")
    for relative in (
        "prismqml/PrismQML/navigation/NavigationView.qml",
        "prismqml/PrismQML/navigation/ToggleNavigationBar.qml",
    ):
        source = _source(relative).read_text(encoding="utf-8")
        assert "function toggleGroup(modelIndex) { groupReveal.toggle(modelIndex) }" in source, relative
        assert "repeater: topRep" in source, relative
        assert "NavigationTree.carrierRowMap(" in source, relative
        assert "eased: groupReveal.running" in source, relative
        assert "enabled: groupReveal.running" in source, relative
        # A tail group moves no row; the eased content edge clips it in and out.
        # 末尾分组不挤动任何行; 由缓动的内容边缘把它裁入裁出。
        assert "clip: groupReveal.running" in source, relative
        assert "readonly property var _layoutRows: groupReveal.layoutRows" in source, relative
        assert "suspendFade" not in source, relative
        assert "_expandedGroups = " not in source, relative
    # The chevron turns with the rows. 箭头随行转动。
    for relative in (
        "prismqml/PrismQML/navigation/NavigationViewItem.qml",
        "prismqml/PrismQML/navigation/ToggleNavigationBarItem.qml",
    ):
        source = _source(relative).read_text(encoding="utf-8")
        assert "Behavior on rotation {" in source, relative


def test_navigation_groups_default_expansion_is_exposed_and_window_bound():
    for relative in (
        "prismqml/PrismQML/navigation/NavigationView.qml",
        "prismqml/PrismQML/navigation/ToggleNavigationBar.qml",
    ):
        source = _source(relative).read_text(encoding="utf-8")
        assert "property bool defaultGroupsExpanded: true" in source, relative
        assert (
            "NavigationTree.buildRows(control._safeModel, control._expandedGroups,"
            in source
        ), relative
        assert "control.defaultGroupsExpanded)" in source, relative
    reveal = _source(
        "prismqml/PrismQML/navigation/_internal/NavigationGroupReveal.qml"
    ).read_text(encoding="utf-8")
    assert "host._expandedGroups, item.text, host.defaultGroupsExpanded)" in reveal
    assert "host._safeModel, next, host.defaultGroupsExpanded)" in reveal
    core = _source("prismqml/PrismQML/NavigationWindowCore.qml").read_text(
        encoding="utf-8"
    )
    assert "property bool defaultGroupsExpanded: true" in core
    for relative in (
        "prismqml/PrismQML/_internal/WindowsSplit.qml",
        "prismqml/PrismQML/_internal/WindowsLeftNavigation.qml",
    ):
        source = _source(relative).read_text(encoding="utf-8")
        assert "defaultGroupsExpanded: window.defaultGroupsExpanded" in source, relative


def test_flat_navigation_bars_list_page_items_only():
    """紧凑图标栏与底部 Tab 栏平铺页面项, 不渲染分组头。

    Their selection compares a row position with a page index, so a group
    header in the Repeater would shift every later page by one.
    它们的选中拿行位置比页面索引, Repeater 里一旦混入分组头, 之后的每一页都会错一位。
    """
    for relative in (
        "prismqml/PrismQML/navigation/NavigationBar.qml",
        "prismqml/PrismQML/navigation/BottomTabBar.qml",
    ):
        source = _source(relative).read_text(encoding="utf-8")
        assert "NavigationTree.pageItems(" in source, relative
        assert "model: control._safeModel" not in source, relative


def test_sidebars_share_one_scroll_fade_implementation():
    """三种侧边栏共用同一份渐隐实现, 且渐隐参数只来自 Enums。

    The fade must stay in NavigationScrollFade with tokens from Enums, so the
    hint cannot drift apart between the three sidebars.
    """
    fade = _source("prismqml/PrismQML/navigation/_internal/NavigationScrollFade.qml")
    assert fade.exists()
    fade_source = fade.read_text(encoding="utf-8")

    # 渐隐参数必须走 Enums, 不得硬编码。 Tokens only, no hardcoded numbers.
    assert "Enums.navigationFade.bandItems" in fade_source
    assert "Enums.navigationFade.minOpacity" in fade_source
    assert "Enums.navigationFade.maxOpacity" in fade_source
    # 用真实 opacity 而非遮罩着色器, 才能在 Mica/透明背景下可见。
    # Real opacity, not a mask shader, so the hint survives Mica backgrounds.
    assert "MultiEffect" not in fade_source
    assert "ShaderEffect" not in fade_source
    assert "layer.effect" not in fade_source
    # 依赖登记守卫必须留在共用实现里 The dependency guard stays shared here
    assert "fade.itemCount > 0 && fade.flickable.contentHeight > 0" in fade_source
    # Edges carry a strength so a host can ease them instead of switching them.
    # 边缘带强度, 宿主才能让它缓动而不是直接切换。
    assert "property bool eased: false" in fade_source
    assert "fade.topStrength > 0" in fade_source
    assert "fade.bottomStrength > 0" in fade_source

    for relative in (
        "prismqml/PrismQML/navigation/NavigationBar.qml",
        "prismqml/PrismQML/navigation/ToggleNavigationBar.qml",
        "prismqml/PrismQML/navigation/NavigationView.qml",
    ):
        source = _source(relative).read_text(encoding="utf-8")
        assert "NavigationScrollFade {" in source, relative
        assert "property bool scrollFadeEnabled: true" in source, relative
        assert "active: control.scrollFadeEnabled" in source, relative
        # itemCount 必须绑定 Repeater, 否则绑定会锁死在 Repeater 尚空的首次求值。
        # Bind the Repeater or the binding latches on its empty first pass.
        assert "itemCount: topRep.count" in source, relative
        # The per-row opacity binding now lives in the extracted row delegates,
        # which the shells own; the contract follows it to its real owner rather
        # than duplicating the expression back into every shell.
        # 逐行透明度绑定现已移入抽出的行委托; 合同随实现迁到真实所有者, 不再要求外壳
        # 重复同一表达式。
        if relative.endswith(("ToggleNavigationBar.qml", "NavigationView.qml")):
            assert "scrollFadeHost: scrollFade" in source, relative
        else:
            assert "opacity: scrollFade.opacityAt(y, height)" in source, relative        # 指示器位于视口之外, 必须由选中项的渐隐驱动才能锁步。
        # The indicator is outside the viewport; drive it from the item's fade.
        assert "scrollFade.selectionOpacity(" in source, relative
        # 每个宿主都要有真实视口, 否则溢出项被裁且无法触达。
        # A real viewport per host, or overflow items are clipped and unreachable.
        assert "Flickable {" in source, relative
        # 视口可交互以支持触摸/拖拽, 但必须留一个可关的开关。
        # Interactive for touch and drag, but the switch must stay public.
        assert "interactive: control.dragScrollEnabled" in source, relative
        assert "property bool dragScrollEnabled: true" in source, relative
        # 实测委托的 MouseArea 不抢拖拽, 因此不得引入 pressDelay 白添点击延迟。
        # Measured: the delegates do not steal the drag, so no pressDelay may be
        # introduced — it would only cost every click a delay.
        # 只查真正的属性赋值 —— 整词匹配会连解释这条约定的注释一起命中。
        # Match the assignment only; a bare substring also hits the comment that
        # explains this very rule.
        assert not re.search(r"^\s*pressDelay\s*:", source, re.MULTILINE), relative
        assert "boundsBehavior: Flickable.StopAtBounds" in source, relative
        assert "clip: true" in source, relative
        assert "NavigationSmoothScroll {" in source, relative

def test_sidebars_share_one_scroll_rail_implementation():
    """三种侧边栏共用同一份浮层滚动轨, 且轨道绝不进入布局。

    The rail must stay an overlay: if it ever takes layout width it would
    squeeze the nav items, which is exactly what the user ruled out.
    """
    rail = _source("prismqml/PrismQML/navigation/_internal/NavigationScrollRail.qml")
    assert rail.exists()
    rail_source = rail.read_text(encoding="utf-8")

    # 轨道参数必须走 Enums, 不得硬编码。 Tokens only, no hardcoded numbers.
    assert "Enums.navigationRail.inset" in rail_source
    assert "Enums.navigationRail.thickness" in rail_source
    assert "Enums.navigationRail.idleOpacity" in rail_source
    assert "Enums.navigationRail.activeOpacity" in rail_source
    assert "Enums.navigationRail.revealDuration" in rail_source
    assert "Enums.navigationRail.hideDuration" in rail_source
    assert "Enums.navigationRail.idleDelay" in rail_source
    # 轨道复用既有 ScrollBar, 不另造一套滚动条。 Reuse ScrollBar, do not fork it.
    assert "ScrollBar {" in rail_source
    # 浮层锚在视口之上, 且不得声明 implicit 尺寸 —— 那会被父布局读取。
    # Anchored over the viewport, and no implicit size a parent layout could read.
    assert "anchors.right: rail.flickable.right" in rail_source
    assert "implicitWidth" not in rail_source
    assert "Layout." not in rail_source

    for relative in (
        "prismqml/PrismQML/navigation/NavigationBar.qml",
        "prismqml/PrismQML/navigation/ToggleNavigationBar.qml",
        "prismqml/PrismQML/navigation/NavigationView.qml",
    ):
        source = _source(relative).read_text(encoding="utf-8")
        assert "NavigationScrollRail {" in source, relative
        assert "property bool scrollRailEnabled: true" in source, relative
        assert "active: control.scrollRailEnabled" in source, relative
        assert "flickable: topFlickable" in source, relative
        # 悬停整个侧边栏才显形, 而非只悬停那条看不见的细线。
        # Reveal on hovering the sidebar, not the invisible hairline itself.
        # 触摸端没有 hover, 轨道必须常显, 因此显形判断统一经 Touch.reveal 映射。
        # Touch has no hover, so the rail stays revealed; the decision goes through
        # Touch.reveal (desktop: identical to hostHover.hovered).
        assert "hostHovered: Touch.reveal(hostHover.hovered)" in source, relative
        assert "HoverHandler {" in source, relative
        # 轨道必须与 Flickable 同级: 放进 Flickable 里会随内容滚走。同级即同缩进,
        # 嵌套会更深, 所以比对缩进能真正区分二者(仅比对文本先后则区分不了)。
        # Sibling of the Flickable; nested, the rail would scroll away with the
        # content. Siblings share indentation while a nested item is deeper, so
        # comparing indentation actually tells them apart — text order does not.
        rail_indent = _declaration_indent(source, "NavigationScrollRail {")
        flickable_indent = _declaration_indent(source, "Flickable {")
        assert rail_indent == flickable_indent, relative

def test_toggle_navigation_bar_keeps_indicator_timers_modularized():
    entry = _source("prismqml/PrismQML/navigation/ToggleNavigationBar.qml")
    tracker = _source(
        "prismqml/PrismQML/navigation/_internal/"
        "ToggleNavigationIndicatorTrackerTimer.qml"
    )
    scroll_stop = _source(
        "prismqml/PrismQML/navigation/_internal/"
        "NavigationIndicatorScrollStopTimer.qml"
    )
    source = entry.read_text(encoding="utf-8")
    tracker_source = tracker.read_text(encoding="utf-8")
    scroll_stop_source = scroll_stop.read_text(encoding="utf-8")

    assert len(source.splitlines()) < 370
    for helper in (tracker, scroll_stop):
        assert helper.exists()
        assert len(helper.read_text(encoding="utf-8").splitlines()) < 80
    assert "ToggleNavigationIndicatorTrackerTimer {" in source
    assert "NavigationIndicatorScrollStopTimer {" in source
    assert "id: _indicatorTracker" in source
    assert "id: _scrollStopTimer" in source
    assert "host: control" in source
    assert "tracker: _indicatorTracker" in source
    assert "required property var host" in tracker_source
    assert "property bool _scrolling: false" in tracker_source
    assert "FrameAnimation {" in tracker_source
    assert "Enums.duration.tick" not in tracker_source
    assert "host._updateIndicator(false)" in tracker_source
    assert "required property var tracker" in scroll_stop_source
    assert "Enums.duration.fast" in scroll_stop_source
    assert "tracker._scrolling = false" in scroll_stop_source
    assert "\n    Timer {" not in source

def test_stepper_keeps_showcase_layers_modularized():
    entry = _source("prismqml/PrismQML/controls/data/Step/Stepper.qml")
    motion = _source(
        "prismqml/PrismQML/controls/data/Step/_internal/StepperMotion.qml"
    )
    track = _source(
        "prismqml/PrismQML/controls/data/Step/_internal/StepperTrack.qml"
    )
    halo = _source(
        "prismqml/PrismQML/controls/data/Step/_internal/StepperHalo.qml"
    )
    burst = _source(
        "prismqml/PrismQML/controls/data/Step/_internal/StepperBurst.qml"
    )
    source = entry.read_text(encoding="utf-8")
    motion_source = motion.read_text(encoding="utf-8")
    track_source = track.read_text(encoding="utf-8")
    halo_source = halo.read_text(encoding="utf-8")
    burst_source = burst.read_text(encoding="utf-8")

    assert len(source.splitlines()) < 400
    for helper in (motion, track, halo, burst):
        assert helper.exists()
    for helper_source in (motion_source, track_source, halo_source, burst_source):
        assert len(helper_source.splitlines()) < 300
    assert 'import "_internal"' in source
    assert "StepperMotion {" in source
    assert "StepperTrack {" in source
    assert "StepperHalo {" in source
    assert "StepperBurst {" in source
    assert "required property real lineStartX" in track_source
    assert "required property real lineWidth" in track_source
    assert "required property real diameter" in halo_source
    assert "required property real diameter" in burst_source
    assert "readonly property bool animated: !Enums.reduceMotion" in motion_source
    assert "property bool _burstArmed: false" in source
    assert "if (isCompleted && _burstArmed) burst.burst()" in source
    # The highlight must scale with the rail, never with the rail length: a band
    # proportional to lineWidth smears into a wedge on a thin rail.
    # 流光宽度必须跟随轨宽而不是轨长：与 lineWidth 成比例的光带会在细轨上抹成楔形。
    assert "readonly property real _sweepWidth: thickness * 4" in track_source
    assert "lineWidth *" not in track_source.split("_sweepWidth", 1)[1].split("\n", 1)[0]
    # The rail thickness follows the indicator scale instead of a hairline token.
    # 轨道粗细跟随指示器尺度，而不是固定发丝线宽。
    assert (
        "readonly property real _railThickness: Math.max(Enums.border.thick,\n"
        "        indicatorSize * Enums.stepper.railThicknessRatio)" in source
    )
    # Showcase layers stay property-driven: no canvas painting, no timers and no
    # offscreen layers, so the render thread owns every frame.
    # 炫技层保持属性驱动：无画布绘制、无定时器、无离屏层，每一帧都由渲染线程负责。
    for helper_source in (motion_source, track_source, halo_source, burst_source):
        assert "Timer {" not in helper_source
        assert "Canvas {" not in helper_source
        assert "ShaderEffect" not in helper_source
        assert "layer.enabled" not in helper_source
        assert "Qt.rgba" not in helper_source
