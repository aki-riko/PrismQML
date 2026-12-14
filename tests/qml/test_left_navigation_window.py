# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""WindowsLeftNavigation contracts. 左侧常驻展开导航窗口合同。

Locks the WinUI NavigationView ``PaneDisplayMode="Left"`` shell: the pane is
always expanded at the expanded width, selection is neutral (no accent
capsule), the pane divider is gone, the left title bar owns a back control
backed by page history, and the centred title content carries the search box.
锁定 WinUI NavigationView 的 Left 模式外壳: 面板以展开宽度常驻、选中为中性
(不是强调色胶囊)、没有面板分割线、左标题栏有由页面历史驱动的返回按钮, 且
标题栏居中内容承载搜索框。
"""

from PySide6.QtCore import QPointF, Q_RETURN_ARG, QMetaObject, QObject, Qt, QUrl
from PySide6.QtQuick import QQuickItem

from windows_split_conventions_shared import (
    INTERNAL_PATH,
    _create_scene,
    _dispose_scene,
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

EXPANDED_PANE_WIDTH = 320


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

        # Page content starts below the 48px title bar row.
        # 页面内容从 48 高标题栏行下方开始。
        assert _wait_for(lambda: window.property("stackedWidget") is not None)
        stack = window.property("stackedWidget")
        # The page switch lands instantly; only the indicator animates.
        # 页面切换立即落位; 只有指示条带动画。
        assert stack.property("animationEnabled") is False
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
