# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""WindowsSplit return button walks back through visited pages.

分栏窗口的返回按钮沿已访问页面逐级返回; 没有上一页时置灰且不响应点击。
"""

from PySide6.QtCore import QPointF, Qt
from PySide6.QtGui import QGuiApplication
from PySide6.QtQuick import QQuickItem
from PySide6.QtTest import QTest

from windows_split_conventions_shared import (
    _create_scene,
    _dispose_scene,
    _new_visible_windows,
    _pump,
    _wait_for,
)

SCENE = b"""
import QtQuick
import PrismQML
import "." as Internal

Internal.WindowsSplit {
    width: 760
    height: 540
    visible: true
    shadowMode: Enums.windowShadow.mode_none
    navigationItems: [
        { "key": "a", "text": "A", "icon": "" },
        { "key": "b", "text": "B", "icon": "" },
        { "key": "c", "text": "C", "icon": "" }
    ]

    Item { objectName: "pageA" }
    Item { objectName: "pageB" }
    Item { objectName: "pageC" }
}
"""


def _click(window, item) -> None:
    point = item.mapToScene(QPointF(item.width() / 2, item.height() / 2)).toPoint()
    QTest.mouseClick(window, Qt.MouseButton.LeftButton, pos=point)
    _pump(60)


def _open(monkeypatch):
    engine, component, window, warnings = _create_scene(monkeypatch, SCENE)
    assert _wait_for(lambda: window.property("navigationView") is not None)
    nav = window.property("navigationView")
    button = window.findChild(QQuickItem, "navigationReturnButton")
    assert button is not None and button.isVisible()
    return engine, component, window, warnings, nav, button


def _visit(window, *pages) -> None:
    """Switch pages the way an item click does. 按导航项点击的方式切页。"""
    for page in pages:
        window.setProperty("currentIndex", page)
        window.currentPageChanged.emit(page)
        _pump(30)


def test_return_button_is_disabled_without_history(monkeypatch, qapp) -> None:
    windows_before = tuple(QGuiApplication.topLevelWindows())
    engine, component, window, warnings, nav, button = _open(monkeypatch)
    try:
        assert nav.property("returnButtonEnabled") is False
        requests = []
        window.currentPageChanged.connect(requests.append)
        _click(window, button)
        assert window.property("currentIndex") == 0
        assert requests == []
        assert warnings == []
    finally:
        _dispose_scene(engine, component, window)
        assert _new_visible_windows(windows_before) == []


def test_return_button_walks_back_through_visited_pages(monkeypatch, qapp) -> None:
    windows_before = tuple(QGuiApplication.topLevelWindows())
    engine, component, window, warnings, nav, button = _open(monkeypatch)
    try:
        _visit(window, 1, 2, 2)
        assert nav.property("returnButtonEnabled") is True
        requests = []
        window.currentPageChanged.connect(requests.append)

        # A repeated page is recorded once, so one click goes 2 -> 1.
        # 连续重复的页面只记一次, 因此一次点击即 2 -> 1。
        _click(window, button)
        assert window.property("currentIndex") == 1
        assert nav.property("currentIndex") == 1
        assert requests == [1]
        assert nav.property("returnButtonEnabled") is True

        # Going back records nothing, so the next click reaches the first page.
        # 返回本身不记录, 下一次点击回到第一页。
        _click(window, button)
        assert window.property("currentIndex") == 0
        assert requests == [1, 0]
        assert nav.property("returnButtonEnabled") is False

        _click(window, button)
        assert window.property("currentIndex") == 0
        assert requests == [1, 0]

        # A new visit after going back starts recording again.
        # 返回后再访问新页面, 重新开始记录。
        _visit(window, 2)
        assert nav.property("returnButtonEnabled") is True
        _click(window, button)
        assert window.property("currentIndex") == 0
        assert warnings == []
    finally:
        _dispose_scene(engine, component, window)
        assert _new_visible_windows(windows_before) == []


def test_removing_a_row_from_the_model_clears_the_history(monkeypatch, qapp) -> None:
    """Removing a row shifts later page slots, so old entries would mean other pages.
    删除一行会让其后页面槽位移位, 旧记录会指向别的页面, 因此清空。"""
    windows_before = tuple(QGuiApplication.topLevelWindows())
    engine, component, window, warnings, nav, _button = _open(monkeypatch)
    try:
        _visit(window, 1, 2)
        assert nav.property("returnButtonEnabled") is True
        window.setProperty("navigationItems", [
            {"key": "a", "text": "A", "icon": ""},
            {"key": "c", "text": "C", "icon": ""},
        ])
        _pump(60)
        assert nav.property("returnButtonEnabled") is False
        assert warnings == []
    finally:
        _dispose_scene(engine, component, window)
        assert _new_visible_windows(windows_before) == []
