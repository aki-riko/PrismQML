# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Page history survives only model changes that keep every page slot.

返回历史记录的是页面槽位。导航模型变化后, 只有纯末尾追加能让旧槽位仍指向同一页面;
插入、重排、页面变分组头、顶部追加挤动底部槽位都必须清空历史, 返回也绝不落到不存在的槽位。
"""

from PySide6.QtGui import QGuiApplication
from PySide6.QtQml import QQmlEngine, QQmlExpression

from windows_split_conventions_shared import (
    _create_scene,
    _dispose_scene,
    _new_visible_windows,
    _pump,
    _wait_for,
)

TOP_ITEMS = [
    {"key": "a", "text": "A", "icon": ""},
    {"key": "b", "text": "B", "icon": ""},
    {"key": "c", "text": "C", "icon": ""},
]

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

# Bottom Profile owns page slot 3, right after the three top pages.
# 底部 Profile 持有页面槽位 3, 紧接在三个顶部页面之后。
BOTTOM_SCENE = SCENE.replace(
    b'    Item { objectName: "pageA" }',
    b'    bottomNavigationItems: [\n'
    b'        { "key": "page_3", "text": "Profile", "icon": "" }\n'
    b'    ]\n\n'
    b'    Item { objectName: "pageA" }',
).replace(
    b'    Item { objectName: "pageC" }',
    b'    Item { objectName: "pageC" }\n    Item { objectName: "pageProfile" }',
)


class _History:
    """Reads the QML pageHistory through expressions, since PySide cannot wrap
    its QML-only type. 经表达式读取 pageHistory: PySide 无法包装这个仅 QML 的类型。"""

    def __init__(self, window) -> None:
        self._window = window

    def _eval(self, source: str):
        expression = QQmlExpression(
            QQmlEngine.contextForObject(self._window), self._window, source)
        result = expression.evaluate()
        assert not expression.hasError(), expression.error().toString()
        if isinstance(result, tuple):
            result = result[0]
        return result.toVariant() if hasattr(result, "toVariant") else result

    def property(self, name: str):
        return self._eval("pageHistory." + name)

    def go_back(self) -> bool:
        moved = self._eval("pageHistory.goBack()")
        _pump(30)
        return bool(moved)


def _open(monkeypatch, scene=SCENE):
    engine, component, window, warnings = _create_scene(monkeypatch, scene)
    assert _wait_for(lambda: window.property("navigationView") is not None)
    history = _History(window)
    assert history.property("canGoBack") is False
    return engine, component, window, warnings, history


def _visit(window, *pages) -> None:
    """Switch pages the way an item click does. 按导航项点击的方式切页。"""
    for page in pages:
        window.setProperty("currentIndex", page)
        window.currentPageChanged.emit(page)
        _pump(30)


def _set_top(window, items) -> None:
    window.setProperty("navigationItems", items)
    _pump(30)


def _visited_a_b_c(monkeypatch, scene=SCENE):
    opened = _open(monkeypatch, scene)
    window, history = opened[2], opened[4]
    _visit(window, 1, 2)
    assert history.property("canGoBack") is True
    return opened


def test_inserting_at_the_front_clears_the_history(monkeypatch, qapp) -> None:
    """Every slot shifts by one, so old entries would mean the previous page.
    所有槽位后移一位, 旧记录会指向前一页, 因此清空。"""
    windows_before = tuple(QGuiApplication.topLevelWindows())
    engine, component, window, warnings, history = _visited_a_b_c(monkeypatch)
    try:
        _set_top(window, [{"key": "x", "text": "X", "icon": ""}] + TOP_ITEMS)
        assert history.property("canGoBack") is False
        assert window.property("navigationView").property("returnButtonEnabled") is False
        assert history.go_back() is False
        assert window.property("currentIndex") == 2
        assert warnings == []
    finally:
        _dispose_scene(engine, component, window)
        assert _new_visible_windows(windows_before) == []


def test_same_length_reorder_clears_the_history(monkeypatch, qapp) -> None:
    windows_before = tuple(QGuiApplication.topLevelWindows())
    engine, component, window, warnings, history = _visited_a_b_c(monkeypatch)
    try:
        _set_top(window, list(reversed(TOP_ITEMS)))
        assert history.property("canGoBack") is False
        assert history.go_back() is False
        assert warnings == []
    finally:
        _dispose_scene(engine, component, window)
        assert _new_visible_windows(windows_before) == []


def test_page_turned_group_header_never_targets_a_missing_slot(monkeypatch, qapp) -> None:
    """Three pages become two; slot 2 no longer exists and is never a target.
    三个页面变两个; 槽位 2 已不存在, 绝不能作为返回目标。"""
    windows_before = tuple(QGuiApplication.topLevelWindows())
    engine, component, window, warnings, history = _visited_a_b_c(monkeypatch)
    try:
        requests = []
        window.currentPageChanged.connect(requests.append)
        _set_top(window, [
            TOP_ITEMS[0],
            {"text": "B", "isGroup": True, "icon": ""},
            TOP_ITEMS[2],
        ])
        assert history.property("canGoBack") is False
        assert history.go_back() is False
        assert requests == []

        # Leaving the missing slot drops it, so going back never returns there.
        # 离开不存在的槽位后它被丢弃, 返回不会再回到那里。
        _visit(window, 0)
        assert history.property("canGoBack") is False
        _visit(window, 1)
        requests.clear()
        assert history.go_back() is True
        assert window.property("currentIndex") == 0
        assert requests == [0]
        assert history.property("canGoBack") is False
        assert warnings == []
    finally:
        _dispose_scene(engine, component, window)
        assert _new_visible_windows(windows_before) == []


def test_pure_append_and_keyed_relabel_keep_the_history(monkeypatch, qapp) -> None:
    """Appending leaves every old slot in place; a key outlives a text change.
    末尾追加不移动任何旧槽位; 带 key 的行改文字(如切换语言)后身份不变。"""
    windows_before = tuple(QGuiApplication.topLevelWindows())
    engine, component, window, warnings, history = _visited_a_b_c(monkeypatch)
    try:
        relabelled = [dict(item, text=item["text"].lower()) for item in TOP_ITEMS]
        _set_top(window, relabelled + [{"key": "d", "text": "D", "icon": ""}])
        assert history.property("canGoBack") is True
        requests = []
        window.currentPageChanged.connect(requests.append)
        assert history.go_back() is True
        assert window.property("currentIndex") == 1
        assert history.go_back() is True
        assert window.property("currentIndex") == 0
        assert requests == [1, 0]
        assert history.property("canGoBack") is False
        assert warnings == []
    finally:
        _dispose_scene(engine, component, window)
        assert _new_visible_windows(windows_before) == []


def test_keyless_reorder_clears_the_history(monkeypatch, qapp) -> None:
    """Rows without a key (Python / C++ hosts) are told apart by their text.
    不带 key 的行(Python / C++ 宿主)按文本区分。"""
    windows_before = tuple(QGuiApplication.topLevelWindows())
    engine, component, window, warnings, history = _open(monkeypatch)
    try:
        keyless = [{"text": item["text"], "icon": ""} for item in TOP_ITEMS]
        _set_top(window, keyless)
        _visit(window, 1, 2)
        assert history.property("canGoBack") is True
        _set_top(window, list(reversed(keyless)))
        assert history.property("canGoBack") is False
        assert warnings == []
    finally:
        _dispose_scene(engine, component, window)
        assert _new_visible_windows(windows_before) == []


def test_top_append_with_bottom_pages_clears_the_history(monkeypatch, qapp) -> None:
    """A new top page takes slot 3 from the bottom page, so entries shift.
    新顶部页占走底部页的槽位 3, 记录随之错位, 因此清空; 底部追加则保留。"""
    windows_before = tuple(QGuiApplication.topLevelWindows())
    engine, component, window, warnings, history = _open(monkeypatch, BOTTOM_SCENE)
    try:
        _visit(window, 1, 3)
        assert history.property("canGoBack") is True

        # Appending a bottom page moves no existing slot. 追加底部页不移动任何既有槽位。
        window.setProperty("bottomNavigationItems", [
            {"key": "page_3", "text": "Profile", "icon": ""},
            {"key": "page_4", "text": "Help", "icon": ""},
        ])
        _pump(30)
        assert history.property("canGoBack") is True

        _set_top(window, TOP_ITEMS + [{"key": "d", "text": "D", "icon": ""}])
        assert history.property("canGoBack") is False
        assert history.go_back() is False
        assert warnings == []
    finally:
        _dispose_scene(engine, component, window)
        assert _new_visible_windows(windows_before) == []
