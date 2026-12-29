# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""WindowsLeftNavigation contracts. 左侧常驻展开导航窗口合同。

Locks the WinUI NavigationView ``PaneDisplayMode="Left"`` shell: the pane is
always expanded at its own pane width, selection is a static surface plus
an accent bar, the pane divider is gone, the left title bar owns a back control
backed by page history, and the centred title content carries the search box.
锁定 WinUI NavigationView 的 Left 模式外壳: 面板以独立宽度常驻、选中为静态底色
加强调竖条、没有面板分割线、左标题栏有由页面历史驱动的返回按钮, 且
标题栏居中内容承载搜索框。
"""

from PySide6.QtCore import (
    QCoreApplication,
    QEventLoop,
    QPoint,
    QPointF,
    Q_RETURN_ARG,
    QMetaObject,
    QObject,
    QTimer,
    Qt,
    QUrl,
)
from PySide6.QtQuick import QQuickItem
from PySide6.QtTest import QTest

import time

from windows_split_conventions_shared import (
    INTERNAL_PATH,
    QGuiApplication,
    _create_scene,
    _dispose_scene,
    _new_visible_windows,
    _wait_for,
)

SCENE_URL = QUrl.fromLocalFile(
    str(INTERNAL_PATH / "windows-left-navigation-conventions.qml")
)

LEFT_NAVIGATION_SCENE_SOURCE = b"""
import QtQuick
import PrismQML
import "." as Internal

Internal.WindowsLeftNavigation {
    objectName: "leftNavigationWindow"
    width: 1200
    height: 800
    visible: true
    shadowMode: Enums.windowShadow.mode_none
    splashEnabled: false
    navigationSmoothScroll: false
    navigationItems: [
        { key: "first", text: "First", icon: "Home" },
        { key: "second", text: "Second", icon: "Settings" }
    ]
    bottomNavigationItems: [
        { text: "Bottom", selectable: false }
    ]

    function neutralRowCount() {
        var bar = navigationView
        if (!bar) return -1
        var count = 0
        for (var i = 0; i < bar.model.length; i++) {
            var item = bar._getItemAt(i)
            if (item && item.neutralSelection) count += 1
        }
        return count
    }

    function bottomRowNeutral() {
        var bar = navigationView
        if (!bar) return false
        // Bottom rows follow the top model in the bar's global index space.
        var item = bar._getItemAt(bar.model.length)
        return !!(item && item.neutralSelection)
    }

    Item {
        objectName: "pageA"
    }

    Item {
        objectName: "pageB"
    }
}
"""

# Enums.controlSize.navPanelLeftWidth
EXPANDED_PANE_WIDTH = 256
# Enums.controlSize.navIndicatorWidth / navIndicatorHeight
INDICATOR_BAR_WIDTH = 3
INDICATOR_BAR_HEIGHT = 16
# Enums.window.navPanelMinWidth
NAV_PANEL_MIN_WIDTH = 200
# Enums.window.navPanelResizeHandleWidth
RESIZE_HANDLE_WIDTH = 8


def _pump(milliseconds: int = 10) -> None:
    loop = QEventLoop()
    QTimer.singleShot(milliseconds, loop.quit)
    loop.exec()


def _wait_wall(seconds: float) -> None:
    """Pump events over wall-clock time so QML sees separate pointer moves.
    按墙钟时间泵事件, 让 QML 看到独立的指针移动。"""
    deadline = time.perf_counter() + seconds
    while time.perf_counter() < deadline:
        QCoreApplication.processEvents()
        time.sleep(0.005)


def _drag_resize_handle(window, handle, delta_x: int, steps: int = 8) -> None:
    """Drag the divider handle horizontally. 水平拖动分隔手柄。"""
    centre = handle.mapToScene(QPointF(handle.width() / 2, handle.height() / 2))
    start = QPoint(round(centre.x()), round(centre.y()))
    QTest.mouseMove(window, start)
    QCoreApplication.processEvents()
    QTest.mousePress(
        window, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, start
    )
    for index in range(1, steps + 1):
        _wait_wall(0.025)
        QTest.mouseMove(
            window,
            QPoint(start.x() + delta_x * index // steps, start.y()),
        )
    _wait_wall(0.025)
    end = QPoint(start.x() + delta_x, start.y())
    QTest.mouseRelease(
        window, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, end
    )
    QCoreApplication.processEvents()


def _double_click_resize_handle(window, handle) -> None:
    """Double-click the divider handle. 双击分隔手柄。"""
    centre = handle.mapToScene(QPointF(handle.width() / 2, handle.height() / 2))
    QTest.mouseDClick(
        window,
        Qt.MouseButton.LeftButton,
        Qt.KeyboardModifier.NoModifier,
        QPoint(round(centre.x()), round(centre.y())),
    )
    QCoreApplication.processEvents()


def _walk(item, out):
    out.append(item)
    for child in item.childItems():
        _walk(child, out)


def _selection_geometry(navigation):
    """Selected row, indicator bar and whether the row surface shows.
    选中行、指示竖条, 以及行底色是否显示。"""
    items: list = []
    _walk(navigation, items)
    row = bar = surface = None
    for item in items:
        name = item.metaObject().className()
        if bar is None and "SlidingIndicator" in name and "Animation" not in name:
            shown = [c for c in item.childItems() if c.height() > 0 and c.isVisible()]
            if shown and item.isVisible():
                bar = shown[0]
        if (row is None and item.property("selected") is True and item.isVisible()
                and item.metaObject().indexOfProperty("rowSlot") >= 0):
            row = item
    if row is None or bar is None:
        return None
    surface = row.findChild(QQuickItem, "toggleNavigationBarItemSurface")
    return row, bar, bool(surface and surface.isVisible())


def _call(target, method):
    """Invoke a QML function and return its value. 调用 QML 函数并返回其结果。"""
    result = QMetaObject.invokeMethod(
        target,
        method,
        Qt.ConnectionType.DirectConnection,
        Q_RETURN_ARG("QVariant"),
    )
    return result.toVariant() if hasattr(result, "toVariant") else result


def test_left_navigation_uses_the_expanded_left_pane(monkeypatch, qapp):
    engine, component, window, warnings = _create_scene(
        monkeypatch, LEFT_NAVIGATION_SCENE_SOURCE
    )
    try:
        assert "WindowsLeftNavigation" in window.metaObject().className()
        assert window.property("leftPanelWidth") == EXPANDED_PANE_WIDTH
        assert window.property("panelDividerVisible") is False
        assert window.property("titleBarBackButtonVisible") is True

        assert _wait_for(lambda: window.property("navigationView") is not None)
        navigation = window.property("navigationView")
        assert navigation.property("neutralSelection") is True
        assert _wait_for(lambda: _call(window, "neutralRowCount") == 2)
        assert _wait_for(lambda: _call(window, "bottomRowNeutral") is True)

        # The back control is disabled until a second page is visited.
        # 在访问第二个页面前返回按钮是禁用的。
        back_button = window.findChild(QObject, "leftTitleBackButton")
        assert back_button is not None
        assert back_button.property("actionEnabled") is False

        window.setProperty("currentIndex", 1)
        assert _wait_for(lambda: back_button.property("actionEnabled") is True)
        assert QMetaObject.invokeMethod(back_button, "clicked")
        assert _wait_for(lambda: window.property("currentIndex") == 0)

        # Selection: the row paints a static neutral surface and the shared
        # sliding indicator is the short accent bar on the row's left edge.
        # 选中: 行绘制静态中性底色, 共用滑动指示器是贴行左缘的短强调竖条。
        assert _wait_for(lambda: _selection_geometry(navigation) is not None)
        row, bar, surface_visible = _selection_geometry(navigation)
        assert surface_visible is True
        assert round(bar.width()) == INDICATOR_BAR_WIDTH
        assert round(bar.height()) == INDICATOR_BAR_HEIGHT
        row_top = row.mapToScene(QPointF(0, 0))
        bar_top = bar.mapToScene(QPointF(0, 0))
        assert abs(bar_top.x() - row_top.x()) <= 1
        bar_centre = bar_top.y() + bar.height() / 2
        assert abs(bar_centre - (row_top.y() + row.height() / 2)) <= 1

        # Page content starts below the 48px title bar row.
        # 页面内容从 48 高标题栏行下方开始。
        assert _wait_for(lambda: window.property("stackedWidget") is not None)
        page_a = window.findChild(QQuickItem, "pageA")
        assert page_a is not None
        assert page_a.mapToScene(QPointF(0, 0)).y() >= 48

        assert warnings == []
    finally:
        _dispose_scene(engine, component, window)


def test_left_navigation_centres_the_search_box_in_the_title_bar(monkeypatch, qapp):
    engine, component, window, warnings = _create_scene(
        monkeypatch, LEFT_NAVIGATION_SCENE_SOURCE
    )
    try:
        loader = window.findChild(QObject, "titleBarCenterContentLoader")
        assert loader is not None
        assert _wait_for(lambda: loader.property("item") is not None)
        search_root = loader.property("item")
        assert search_root.isVisible()
        assert search_root.property("implicitWidth") == 600
        assert loader.property("width") > 0
        # The window-centre position is clamped out of the left pane.
        # 窗口中心位置被夹出左栏。
        assert loader.property("x") >= EXPANDED_PANE_WIDTH
        assert isinstance(search_root, QQuickItem)

        assert _wait_for(lambda: window.property("stackedWidget") is not None)
        stack = window.property("stackedWidget")
        assert stack is not None
        assert _wait_for(lambda: stack.property("count") == 2)

        assert warnings == []
    finally:
        _dispose_scene(engine, component, window)


def test_left_navigation_divider_handle_resizes_the_pane(monkeypatch, qapp):
    engine, component, window, warnings = _create_scene(
        monkeypatch, LEFT_NAVIGATION_SCENE_SOURCE
    )
    try:
        handle = window.findChild(QQuickItem, "leftPanelResizeHandle")
        assert handle is not None
        assert handle.isVisible()
        assert round(handle.width()) == RESIZE_HANDLE_WIDTH
        # The entrance animation scales the frame; geometry and pointer mapping
        # are only in window pixels once it settles.
        # 入场动画会缩放窗口框架; 落稳后几何与指针坐标才与窗口像素一致。
        assert _wait_for(lambda: window.property("_animScale") == 1.0)
        handle_centre = handle.mapToScene(
            QPointF(handle.width() / 2, handle.height() / 2)
        )
        # The hit area straddles the (invisible) pane divider.
        # 热区横跨那条不可见的面板分隔线。
        assert abs(handle_centre.x() - EXPANDED_PANE_WIDTH) <= 1.5

        _drag_resize_handle(window, handle, 80)
        assert _wait_for(
            lambda: window.property("leftPanelWidth") == EXPANDED_PANE_WIDTH + 80
        )
        assert _wait_for(lambda: window.property("stackedWidget") is not None)
        page_a = window.findChild(QQuickItem, "pageA")
        assert page_a is not None
        assert page_a.mapToScene(QPointF(0, 0)).x() >= EXPANDED_PANE_WIDTH + 80

        # Double-clicking the handle resets the pane to the shell default.
        # 双击手柄复位到外壳默认宽度。
        _double_click_resize_handle(window, handle)
        assert _wait_for(
            lambda: window.property("leftPanelWidth") == EXPANDED_PANE_WIDTH
        )

        # Dragging far left clamps to the shared minimum pane width.
        # 向左拖到底夹在共用的最小面板宽度。
        current_centre = handle.mapToScene(
            QPointF(handle.width() / 2, handle.height() / 2)
        )
        _drag_resize_handle(window, handle, 10 - round(current_centre.x()))
        assert _wait_for(
            lambda: window.property("leftPanelWidth") == NAV_PANEL_MIN_WIDTH
        )

        # Dragging far right leaves at least one minimum-width content area.
        # 向右拖到底时内容区至少保留一个最小宽度。
        _drag_resize_handle(window, handle, window.width())
        expected_max = window.width() - NAV_PANEL_MIN_WIDTH
        assert _wait_for(
            lambda: window.property("leftPanelWidth") == expected_max
        )
        assert warnings == []
    finally:
        _dispose_scene(engine, component, window)


def test_left_navigation_pane_expanded_state_is_configurable(monkeypatch, qapp):
    engine, component, window, warnings = _create_scene(
        monkeypatch, LEFT_NAVIGATION_SCENE_SOURCE
    )
    try:
        assert window.property("navigationPaneExpanded") is True
        assert _wait_for(lambda: window.property("navigationView") is not None)
        navigation = window.property("navigationView")
        pane = navigation.parentItem()
        content = window.findChild(QQuickItem, "contentContainer")
        handle = window.findChild(QQuickItem, "leftPanelResizeHandle")
        back_button = window.findChild(QObject, "leftTitleBackButton")
        toggle_button = window.findChild(QObject, "leftPaneToggleButton")
        assert pane is not None and content is not None
        assert handle is not None and back_button is not None
        assert toggle_button is not None
        assert toggle_button.property("visible") is True
        # WinUI TitleBar order: the back control leads, the pane toggle follows.
        # WinUI 标题栏顺序: 返回控件在前, 面板开关随后。
        back_x = back_button.mapToScene(QPointF(0, 0)).x()
        toggle_x = toggle_button.mapToScene(QPointF(0, 0)).x()
        assert back_x < toggle_x, (back_x, toggle_x)
        assert pane.isVisible() is True
        assert handle.isVisible() is True
        expanded_x = content.x()
        assert expanded_x > EXPANDED_PANE_WIDTH

        window.setProperty("leftPanelWidth", 320)
        assert _wait_for(lambda: content.x() > 320)
        expanded_x = content.x()

        assert QMetaObject.invokeMethod(toggle_button, "clicked")
        assert _wait_for(lambda: window.property("navigationPaneExpanded") is False)
        assert _wait_for(lambda: content.x() == 0)
        assert pane.isVisible() is False
        assert handle.isVisible() is False
        assert back_button.isVisible() is True
        assert toggle_button.property("visible") is True

        # The page follows the full-width content area. 页面跟随占满宽度的内容区。
        assert _wait_for(lambda: window.property("stackedWidget") is not None)
        page_a = window.findChild(QQuickItem, "pageA")
        assert page_a is not None
        assert page_a.mapToScene(QPointF(0, 0)).x() <= 1

        assert QMetaObject.invokeMethod(toggle_button, "clicked")
        assert _wait_for(lambda: window.property("navigationPaneExpanded") is True)
        assert _wait_for(lambda: content.x() == expanded_x)
        assert pane.isVisible() is True
        assert handle.isVisible() is True
        assert warnings == []
    finally:
        _dispose_scene(engine, component, window)


def test_left_navigation_pane_transition_animates(monkeypatch, qapp):
    engine, component, window, warnings = _create_scene(
        monkeypatch, LEFT_NAVIGATION_SCENE_SOURCE
    )
    try:
        toggle_button = window.findChild(QObject, "leftPaneToggleButton")
        assert toggle_button is not None
        reveal = window.findChild(QObject, "leftPaneReveal")
        assert reveal is not None
        assert _wait_for(lambda: reveal.property("progress") == 1)
        # Warm up the first toggles so first-time work cannot swallow a pass.
        # 预热前两次切换, 避免首次开销吞掉整段动画。
        assert QMetaObject.invokeMethod(toggle_button, "clicked")
        assert _wait_for(lambda: reveal.property("progress") == 0)
        assert QMetaObject.invokeMethod(toggle_button, "clicked")
        assert _wait_for(lambda: reveal.property("progress") == 1)

        assert QMetaObject.invokeMethod(toggle_button, "clicked")
        samples = []
        for _ in range(60):
            _pump(10)
            samples.append(float(reveal.property("progress")))
            if samples[-1] == 0:
                break
        assert samples[-1] == 0, samples
        assert any(0 < value < 1 for value in samples), samples
        assert warnings == []
    finally:
        _dispose_scene(engine, component, window)


def test_left_navigation_pane_toggle_click_is_not_swallowed_by_drag_area(
        monkeypatch, qapp):
    """The WinUI-order buttons receive clicks; the drag area stays behind them.

    按 WinUI 顺序排列的两个按钮必须收到点击; 拖动区留在它们下层。
    """
    windows_before = tuple(QGuiApplication.topLevelWindows())
    engine, component, window, warnings = _create_scene(
        monkeypatch, LEFT_NAVIGATION_SCENE_SOURCE
    )
    try:
        toggle_button = window.findChild(QObject, "leftPaneToggleButton")
        back_button = window.findChild(QObject, "leftTitleBackButton")
        assert toggle_button is not None and back_button is not None
        # Wait past the entrance animation so window pixels are stable.
        # 等入场动画结束, 窗口像素坐标才稳定。
        assert _wait_for(lambda: window.property("_animScale") == 1.0)

        def _click(button):
            centre = button.mapToScene(
                QPointF(button.width() / 2, button.height() / 2)).toPoint()
            QTest.mouseClick(window, Qt.MouseButton.LeftButton, pos=centre)
            QCoreApplication.processEvents()

        _click(toggle_button)
        assert _wait_for(lambda: window.property("navigationPaneExpanded") is False)
        _click(toggle_button)
        assert _wait_for(lambda: window.property("navigationPaneExpanded") is True)

        window.setProperty("currentIndex", 1)
        assert _wait_for(lambda: back_button.property("actionEnabled") is True)
        _click(back_button)
        assert _wait_for(lambda: window.property("currentIndex") == 0)
        assert warnings == []
        assert _new_visible_windows(windows_before, window) == []
    finally:
        _dispose_scene(engine, component, window)


def test_left_navigation_pane_can_start_collapsed_at_initialization(monkeypatch, qapp):
    source = LEFT_NAVIGATION_SCENE_SOURCE.replace(
        b"    navigationSmoothScroll: false\n",
        b"    navigationSmoothScroll: false\n    navigationPaneExpanded: false\n",
    )
    assert source != LEFT_NAVIGATION_SCENE_SOURCE
    engine, component, window, warnings = _create_scene(monkeypatch, source)
    try:
        assert window.property("navigationPaneExpanded") is False
        assert _wait_for(lambda: window.property("navigationView") is not None)
        navigation = window.property("navigationView")
        pane = navigation.parentItem()
        content = window.findChild(QQuickItem, "contentContainer")
        handle = window.findChild(QQuickItem, "leftPanelResizeHandle")
        back_button = window.findChild(QObject, "leftTitleBackButton")
        assert pane is not None and content is not None
        assert handle is not None and back_button is not None
        assert _wait_for(lambda: content.x() == 0)
        assert pane.isVisible() is False
        assert handle.isVisible() is False
        assert back_button.isVisible() is True

        assert QMetaObject.invokeMethod(window, "expandNavigationPane")
        assert _wait_for(lambda: window.property("navigationPaneExpanded") is True)
        assert _wait_for(lambda: content.x() > EXPANDED_PANE_WIDTH)
        assert pane.isVisible() is True
        assert handle.isVisible() is True
        assert warnings == []
    finally:
        _dispose_scene(engine, component, window)


def test_left_title_bar_places_icon_right_of_pane_toggle(monkeypatch, qapp):
    """Left title bar ordering: back, pane toggle, window icon, title text.
    左标题栏顺序: 返回按钮、面板折叠钮、窗口图标、标题文字互不重叠。"""
    engine, component, window, warnings = _create_scene(
        monkeypatch, LEFT_NAVIGATION_SCENE_SOURCE
    )
    try:
        # Activate the scene explicitly; hidden windows keep deferred loader
        # content (the title row) unrealized.
        # 显式激活场景; 隐藏窗口会延迟加载标题行内容。
        window.setVisible(True)
        # Wait past the entrance animation and for the loader-backed title row.
        # 等入场动画结束且加载器承载的标题行就绪。
        assert _wait_for(lambda: window.property("_animScale") == 1.0)
        assert _wait_for(lambda: window.property("stackedWidget") is not None)

        # Wait for the page stack like the existing layout tests do; only then
        # is the title row materialized under the drag area.
        # 与现有布局测试一致地等待页面栈就绪后, 标题栏才会在拖拽区下方实例化。
        assert _wait_for(lambda: window.property("stackedWidget") is not None)

        def _title_row():
            drag = window.findChild(QQuickItem, "leftTitleBarDragArea")
            if drag is None or not drag.parentItem():
                return []
            return drag.parentItem().childItems()

        children = _title_row()
        assert len(children) >= 4, f"title row not ready: {children}"
        title_icon = next(
            c for c in children if c.metaObject().className().startswith("WindowIcon")
        )
        title_text = next(
            c for c in children if c.metaObject().className() == "QQuickText"
        )
        toggle_button = next(
            c for c in children
            if c.objectName() == "leftPaneToggleButton"
        )
        back_button = next(
            c for c in children
            if c.objectName() == "leftTitleBackButton"
        )
        assert title_text is not None and title_icon is not None, (
            f"title items missing: text={title_text} icon={title_icon}"
        )
        assert title_text.isVisible()
        # Left-to-right chain with no overlap. The window icon stays invisible
        # when no windowIcon is set; its anchoring still matters because the
        # title text anchors off its right edge, so the text must clear both
        # buttons regardless of icon visibility.
        # 从左到右无重叠链。未设置 windowIcon 时窗口图标不可见, 但标题文字锚定
        # 在图标右缘, 无论图标可见与否都必须避开两个按钮。
        toggle_right = toggle_button.x() + toggle_button.width()
        assert title_text.x() >= toggle_right, (
            f"text overlaps pane toggle: text.x={title_text.x()} "
            f"toggle.right={toggle_right}"
        )
        assert title_icon.x() >= back_button.x() + back_button.width(), (
            f"icon overlaps back button: icon.x={title_icon.x()}"
        )
        # Title text keeps a real gap after the last visible leading control.
        # The icon anchoring must also clear both buttons: when the icon is
        # invisible its right edge still drives the text fallback chain, so a
        # wrong icon anchor would drag the text under the toggle as well.
        # 标题文字与最后一个可见的前置控件保持真实间距。图标锚定也必须避开两个按钮:
        # 图标不可见时其右缘仍驱动文字回退链, 错误的图标锚定同样会把文字压到折叠钮下。
        # Enums.window.titleIconGap is 8 (PrismEnums/Metrics.qml).
        assert title_icon.x() - back_button.x() - back_button.width() >= 8, (
            f"icon anchored too close to back button: icon.x={title_icon.x()} "
            f"back.right={back_button.x() + back_button.width()}"
        )
        assert title_text.x() - toggle_right >= 8, (
            f"title text gap too small: text.x={title_text.x()} "
            f"toggle.right={toggle_right}"
        )
        assert warnings == []
    finally:
        _dispose_scene(engine, component, window)
