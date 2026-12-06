# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Runtime addPage/addGroup on QML navigation windows with group headers.

运行期在 QML 导航窗口上调用 addPage/addGroup: 空文本的回退 key 必须是新项将持有的
页面槽位(分组头不计入, 底部接在全部顶部页面之后); 底部分组头不受支持, 与 C++ 宿主
一致只告警、不添加。
"""

from PySide6.QtCore import Q_ARG, Q_RETURN_ARG, QMetaObject, Qt, qInstallMessageHandler
from PySide6.QtGui import QGuiApplication

from windows_split_conventions_shared import (
    _create_scene,
    _dispose_scene,
    _new_visible_windows,
    _pump,
    _wait_for,
)

# Top rows: Home, Content header, Articles, Comments, Extras header. Page slots
# skip both headers, so the top owns 0..2 and the bottom Profile page owns slot 3.
# 顶部行: Home、Content 分组头、Articles、Comments、Extras 分组头。页面槽位跳过两个
# 表头, 顶部持有 0..2, 底部 Profile 持有槽位 3。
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
        { "text": "Extras", "isGroup": true, "icon": "" }
    ]
    bottomNavigationItems: [
        { "key": "page_3", "text": "Profile", "icon": "" }
    ]

    function addBlankPage(position) {
        var item = addPage(null, "", "", "", position, "", false, true)
        return item ? item.key : null
    }
    function addBottomGroup() { return addGroup("Tools", "", "bottom", true) }
    function addTopGroup() {
        var item = addGroup("More", "", "top", true)
        return item ? item.isGroup : null
    }

    Item { objectName: "pageHome" }
    Item { objectName: "pageArticles" }
    Item { objectName: "pageComments" }
    Item { objectName: "pageProfile" }
}
"""


def _variant(value):
    return value.toVariant() if hasattr(value, "toVariant") else value


def _call(window, method, *args):
    """Invoke a QML function and return its value. 调用 QML 函数并返回其结果。"""
    return _variant(QMetaObject.invokeMethod(
        window, method, Qt.ConnectionType.DirectConnection,
        Q_RETURN_ARG("QVariant"),
        *(Q_ARG("QVariant", arg) for arg in args)))


def _rows(window, name):
    return _variant(window.property(name)) or []


def _open(monkeypatch):
    engine, component, window, warnings = _create_scene(monkeypatch, SCENE)
    assert _wait_for(lambda: window.property("stackedWidget") is not None)
    stack = window.property("stackedWidget")
    assert _wait_for(lambda: stack.property("count") == 4)
    return engine, component, window, warnings


def test_blank_text_fallback_keys_are_the_new_page_slots(monkeypatch, qapp) -> None:
    windows_before = tuple(QGuiApplication.topLevelWindows())
    engine, component, window, warnings = _open(monkeypatch)
    try:
        # The top owns slots 0..2, so the next top page owns slot 3 even though
        # the model already has five rows. 顶部持有 0..2, 下一个顶部页面持有槽位 3。
        assert _call(window, "addBlankPage", "top") == "page_3"
        assert _call(window, "findKeyIndex", "page_3") == 3
        # Bottom slots continue after every top page: four top pages, one bottom
        # page, and the six top rows must not count. 底部槽位接在全部顶部页面之后:
        # 顶部 4 页、底部已有 1 页, 顶部 6 行不得计入。
        assert _call(window, "addBlankPage", "bottom") == "page_5"
        assert _call(window, "findKeyIndex", "page_5") == 5
        assert warnings == []
    finally:
        _dispose_scene(engine, component, window)
        assert _new_visible_windows(windows_before) == []


def test_bottom_group_is_rejected_with_a_warning(monkeypatch, qapp) -> None:
    windows_before = tuple(QGuiApplication.topLevelWindows())
    engine, component, window, warnings = _open(monkeypatch)
    messages = []
    previous = qInstallMessageHandler(
        lambda _type, _context, message: messages.append(message))
    try:
        result = _call(window, "addBottomGroup")
        _pump(30)
        qInstallMessageHandler(previous)
        assert result is None
        assert [row["text"] for row in _rows(window, "bottomNavigationItems")] == [
            "Profile"]
        assert any("addGroup" in message and "Tools" in message for message in messages), (
            messages)
        # Top groups are still accepted. 顶部分组头照常接受。
        assert _call(window, "addTopGroup") is True
        assert _rows(window, "navigationItems")[-1]["text"] == "More"
        assert warnings == []
    finally:
        qInstallMessageHandler(None)
        _dispose_scene(engine, component, window)
        assert _new_visible_windows(windows_before) == []
