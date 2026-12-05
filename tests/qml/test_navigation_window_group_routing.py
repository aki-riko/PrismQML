# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Key routing on navigation windows whose model holds group headers.

窗口导航模型含分组头时的按键路由: 分组头不持有页面槽位, 因此 findKeyIndex / navigateTo /
setCurrentItem 必须换算成页面槽位, removePage(key) 必须删除匹配的那一行。
"""

from PySide6.QtCore import Q_ARG, Q_RETURN_ARG, QMetaObject, Qt
from PySide6.QtGui import QGuiApplication
from PySide6.QtQuick import QQuickItem

from windows_split_conventions_shared import (
    _create_scene,
    _dispose_scene,
    _new_visible_windows,
    _pump,
    _wait_for,
)

# Model rows: Home(0) Content-header(1) Articles(2) Comments(3) Settings(4).
# Page slots skip the header: Home 0, Articles 1, Comments 2, Settings 3; the
# bottom Profile item routes to page_4.
# 模型行: Home(0) Content 分组头(1) Articles(2) Comments(3) Settings(4)。页面槽位跳过
# 分组头: Home 0、Articles 1、Comments 2、Settings 3; 底部 Profile 路由到 page_4。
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
        { "key": "home", "text": "Home", "icon": "" },
        { "text": "Content", "isGroup": true, "icon": "" },
        { "key": "articles", "text": "Articles", "parent": "Content", "icon": "" },
        { "key": "comments", "text": "Comments", "parent": "Content", "icon": "" },
        { "key": "settings", "text": "Settings", "icon": "" }
    ]
    bottomNavigationItems: [
        { "key": "page_4", "text": "Profile", "icon": "" }
    ]

    Item { objectName: "pageHome" }
    Item { objectName: "pageArticles" }
    Item { objectName: "pageComments" }
    Item { objectName: "pageSettings" }
    Item { objectName: "pageProfile" }
}
"""

PAGE_NAMES = ("pageHome", "pageArticles", "pageComments", "pageSettings", "pageProfile")


def _variant(value):
    return value.toVariant() if hasattr(value, "toVariant") else value


def _call(window, method, *args):
    """Invoke a QML function and return its value. 调用 QML 函数并返回其结果。"""
    return _variant(QMetaObject.invokeMethod(
        window, method, Qt.ConnectionType.DirectConnection,
        Q_RETURN_ARG("QVariant"),
        *(Q_ARG("QVariant", arg) for arg in args)))


def _top_texts(window):
    return [item["text"] for item in _variant(window.property("navigationItems"))]


def _visible_page(window):
    visible = [
        name for name in PAGE_NAMES
        if window.findChild(QQuickItem, name).isVisible()
    ]
    return visible[0] if len(visible) == 1 else visible


def _open(monkeypatch):
    engine, component, window, warnings = _create_scene(monkeypatch, SCENE)
    assert _wait_for(lambda: window.property("stackedWidget") is not None)
    stack = window.property("stackedWidget")
    assert _wait_for(lambda: stack.property("count") == len(PAGE_NAMES))
    nav = window.property("navigationView")
    assert nav is not None
    return engine, component, window, warnings, stack, nav


def _assert_on_page(window, stack, nav, page_slot, page_name) -> None:
    assert window.property("currentIndex") == page_slot
    assert nav.property("currentIndex") == page_slot
    assert _wait_for(lambda: stack.property("_displayIndex") == page_slot)
    assert _wait_for(lambda: _visible_page(window) == page_name)


def test_find_key_index_returns_page_slots_past_group_headers(monkeypatch, qapp) -> None:
    windows_before = tuple(QGuiApplication.topLevelWindows())
    engine, component, window, warnings, _stack, _nav = _open(monkeypatch)
    try:
        assert _call(window, "findKeyIndex", "home") == 0
        # Keys and texts both resolve to the page slot, not the model row.
        # key 与文本都解析成页面槽位, 而不是模型行。
        assert _call(window, "findKeyIndex", "articles") == 1
        assert _call(window, "findKeyIndex", "Articles") == 1
        assert _call(window, "findKeyIndex", "comments") == 2
        assert _call(window, "findKeyIndex", "settings") == 3
        # A group header owns no page slot. 分组头不持有页面槽位。
        assert _call(window, "findKeyIndex", "Content") == -1
        assert _call(window, "findKeyIndex", "missing") == -1
        # Bottom items keep resolving through their page key. 底部项仍经页面键解析。
        assert _call(window, "findKeyIndex", "Profile") == 4
        assert warnings == []
    finally:
        _dispose_scene(engine, component, window)
        assert _new_visible_windows(windows_before) == []


def test_navigate_to_and_set_current_item_land_on_the_keyed_page(
        monkeypatch, qapp) -> None:
    windows_before = tuple(QGuiApplication.topLevelWindows())
    engine, component, window, warnings, stack, nav = _open(monkeypatch)
    try:
        _assert_on_page(window, stack, nav, 0, "pageHome")

        _call(window, "navigateTo", "articles")
        _assert_on_page(window, stack, nav, 1, "pageArticles")

        # Navigating to a group header is a no-op. 导航到分组头不产生任何切换。
        _call(window, "navigateTo", "Content")
        _pump(60)
        _assert_on_page(window, stack, nav, 1, "pageArticles")

        _call(window, "setCurrentItem", "settings")
        _assert_on_page(window, stack, nav, 3, "pageSettings")

        _call(window, "setCurrentItem", "Comments")
        _assert_on_page(window, stack, nav, 2, "pageComments")

        _call(window, "setCurrentItem", "Content")
        _pump(60)
        _assert_on_page(window, stack, nav, 2, "pageComments")

        # A number stays a page slot. 数字参数仍是页面槽位。
        _call(window, "navigateTo", 3)
        _assert_on_page(window, stack, nav, 3, "pageSettings")

        _call(window, "navigateTo", "Profile")
        _assert_on_page(window, stack, nav, 4, "pageProfile")
        assert warnings == []
    finally:
        _dispose_scene(engine, component, window)
        assert _new_visible_windows(windows_before) == []


def test_remove_page_by_key_removes_the_matching_row(monkeypatch, qapp) -> None:
    windows_before = tuple(QGuiApplication.topLevelWindows())
    engine, component, window, warnings, _stack, nav = _open(monkeypatch)
    try:
        # A bottom-only key never removes a top row, even when its page slot is a
        # valid top model index. 只匹配底部项的键不删除顶部行, 即便其页面槽位恰是合法的顶部下标。
        _call(window, "removePage", "Profile")
        _call(window, "removePage", "missing")
        _pump(30)
        assert _top_texts(window) == [
            "Home", "Content", "Articles", "Comments", "Settings"]

        _call(window, "navigateTo", "articles")
        _pump(30)
        assert nav.property("returnButtonEnabled") is True

        _call(window, "removePage", "comments")
        _pump(60)
        assert _top_texts(window) == ["Home", "Content", "Articles", "Settings"]
        # Removal still clears the return history. 删除仍会清空返回历史。
        assert nav.property("returnButtonEnabled") is False

        # A header key removes the header row itself. 分组头的键删除分组头这一行。
        _call(window, "removePage", "Content")
        _pump(60)
        assert _top_texts(window) == ["Home", "Articles", "Settings"]

        # A number is a model index into navigationItems. 数字参数是 navigationItems 的模型下标。
        _call(window, "removePage", 1)
        _pump(60)
        assert _top_texts(window) == ["Home", "Settings"]
        assert len(_variant(window.property("bottomNavigationItems"))) == 1
        assert warnings == []
    finally:
        _dispose_scene(engine, component, window)
        assert _new_visible_windows(windows_before) == []
