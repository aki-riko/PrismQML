# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Key APIs on navigation panels whose model holds a group header.

导航面板模型含分组头时的按键 API: currentIndex 是页面槽位, 分组头不持有槽位, 因此
currentKey / currentItemChanged / currentItemUpdated 必须经页面槽位取回模型行,
setCurrentItem(key) 必须把匹配行换算成页面槽位, 分组头键为空操作。
"""

import pytest
from PySide6.QtCore import (
    Q_ARG,
    Q_RETURN_ARG,
    QCoreApplication,
    QEvent,
    QMetaObject,
    QUrl,
    Qt,
)
from PySide6.QtGui import QGuiApplication
from PySide6.QtQml import QQmlApplicationEngine, QQmlComponent
from PySide6.QtQuick import QQuickItem, QQuickWindow

from prismqml import register_types
from root_navigation_conventions_shared import (
    ROOT,
    _click_item,
    _descendants,
    _dispose_scene,
    _new_visible_windows,
    _pump,
    _wait_for,
)

# Model rows: Group header(0) Child One(1) Child Two(2) Page P(3) Page Q(4).
# Page slots skip the header: C1 0, C2 1, P 2, Q 3.
# 模型行: Group 分组头(0) Child One(1) Child Two(2) Page P(3) Page Q(4)。
# 页面槽位跳过分组头: C1 0、C2 1、P 2、Q 3。
SCENE = b"""
import QtQuick
import QtQuick.Window
import PrismQML

Window {
    id: win

    readonly property var groupedModel: [
        { "key": "G", "text": "Group", "isGroup": true },
        { "key": "C1", "text": "Child One", "parent": "Group" },
        { "key": "C2", "text": "Child Two", "parent": "Group" },
        { "key": "P", "text": "Page P" },
        { "key": "Q", "text": "Page Q" }
    ]

    function panelNamed(name) { return name === "navigationBar" ? bar : view }
    function addRow(name) {
        panelNamed(name).addItem("R", "", "Page R", null, true, "", "top")
    }

    width: 760
    height: 520
    visible: true

    NavigationView {
        id: view
        objectName: "navigationView"
        width: 300
        height: parent.height
        isExpanded: true
        defaultGroupsExpanded: false
        showReturnButton: false
        indicatorAnimationEnabled: false
        groupAnimationEnabled: false
        model: win.groupedModel
    }

    NavigationBar {
        id: bar
        objectName: "navigationBar"
        x: 320
        height: parent.height
        indicatorAnimationEnabled: false
        model: win.groupedModel
    }

    ToggleNavigationBar {
        id: toggle
        objectName: "toggleNavigationBar"
        x: 420
        width: 260
        height: parent.height
        fillWidth: true
        defaultGroupsExpanded: false
        groupAnimationEnabled: false
        model: win.groupedModel
    }
}
"""

PAGE_KEYS = ("C1", "C2", "P", "Q")
PANELS = ("navigationView", "navigationBar")


def _variant(value):
    return value.toVariant() if hasattr(value, "toVariant") else value


def _call(target, method, *args):
    """Invoke a QML function and return its value. 调用 QML 函数并返回其结果。"""
    return _variant(QMetaObject.invokeMethod(
        target, method, Qt.ConnectionType.DirectConnection,
        Q_RETURN_ARG("QVariant"),
        *(Q_ARG("QVariant", arg) for arg in args)))


@pytest.fixture
def group_scene(qapp):
    QCoreApplication.sendPostedEvents(None, QEvent.Type.DeferredDelete)
    QCoreApplication.processEvents()
    windows_before = tuple(QGuiApplication.topLevelWindows())
    engine = QQmlApplicationEngine()
    warnings = []
    engine.warnings.connect(
        lambda errors: warnings.extend(error.toString() for error in errors))
    engine.addImportPath(str(ROOT / "prismqml"))
    register_types(engine)
    component = QQmlComponent(engine)
    component.setData(SCENE, QUrl.fromLocalFile(
        str(ROOT / "tests" / "qml" / "navigation-panel-group-keys.qml")))
    assert component.status() == QQmlComponent.Status.Ready, [
        error.toString() for error in component.errors()]
    window = component.create(engine.rootContext())
    assert isinstance(window, QQuickWindow)
    _pump(100)
    try:
        yield window, warnings
    finally:
        _dispose_scene(engine, component, window)
        assert _new_visible_windows(windows_before) == []


def _panel(window, name) -> QQuickItem:
    panel = window.findChild(QQuickItem, name)
    assert panel is not None, name
    return panel


@pytest.mark.parametrize("name", PANELS)
def test_current_key_and_change_payload_follow_page_slots(
        group_scene, name) -> None:
    window, warnings = group_scene
    panel = _panel(window, name)
    changed = []
    panel.currentItemChanged.connect(changed.append)
    updated = []
    if name == "navigationView":
        panel.currentItemUpdated.connect(updated.append)

    assert panel.property("currentIndex") == 0
    assert panel.property("currentKey") == "C1"
    for page in (1, 2, 3, 0):
        panel.setProperty("currentIndex", page)
        assert panel.property("currentKey") == PAGE_KEYS[page], page
    # The slot past the last top page belongs to a bottom page or nothing.
    # 越过最后一个顶部页面的槽位属于底部页面或不存在, 不对应任何顶部行。
    panel.setProperty("currentIndex", len(PAGE_KEYS))
    assert panel.property("currentKey") == ""

    assert changed == ["C2", "P", "Q", "C1"]
    if name == "navigationView":
        assert updated == changed
    assert warnings == []


@pytest.mark.parametrize("name", PANELS)
def test_set_current_item_lands_on_the_keyed_page_slot(
        group_scene, name) -> None:
    window, warnings = group_scene
    panel = _panel(window, name)

    _call(panel, "setCurrentItem", "P")
    assert panel.property("currentIndex") == 2
    assert panel.property("currentKey") == "P"
    # Texts resolve like keys. 文本与 key 同样解析。
    _call(panel, "setCurrentItem", "Page Q")
    assert panel.property("currentIndex") == 3
    _call(panel, "setCurrentItem", "C2")
    assert panel.property("currentIndex") == 1

    # A group header owns no page slot, by key or by text.
    # 分组头不持有页面槽位, 按 key 或文本都不切换。
    for header in ("G", "Group", "missing"):
        _call(panel, "setCurrentItem", header)
        assert panel.property("currentIndex") == 1, header
        assert panel.property("currentKey") == "C2", header
    assert warnings == []


@pytest.mark.parametrize("name", PANELS)
def test_added_rows_convert_model_rows_to_page_slots(
        group_scene, name) -> None:
    window, warnings = group_scene
    panel = _panel(window, name)

    _call(window, "addRow", name)
    assert len(_variant(panel.property("model"))) == 6
    # addItem stores model row 5; that row is page slot 4.
    # addItem 记录模型行 5, 该行对应页面槽位 4。
    _call(panel, "setCurrentItem", "R")
    assert panel.property("currentIndex") == 4
    assert panel.property("currentKey") == "R"
    assert _call(panel, "widget", "R")["text"] == "Page R"

    _call(panel, "setCurrentItem", "P")
    assert panel.property("currentIndex") == 2
    _call(panel, "removeWidget", "R")
    assert [row["text"] for row in _variant(panel.property("model"))] == [
        "Group", "Child One", "Child Two", "Page P", "Page Q"]
    assert _call(panel, "widget", "R") is None
    # The rebuilt map now carries the header key; it still selects nothing.
    # 重建后的映射包含分组头键, 仍然不切换。
    assert _call(panel, "widget", "G")["text"] == "Group"
    _call(panel, "setCurrentItem", "G")
    assert panel.property("currentIndex") == 2
    _call(panel, "setCurrentItem", "Q")
    assert panel.property("currentIndex") == 3
    assert warnings == []


def _toggle_rows(toggle):
    return [
        item for item in _descendants(toggle)
        if item.metaObject().indexOfProperty("itemText") >= 0
        and item.metaObject().indexOfProperty("pageIndex") >= 0
    ]


def _selected_rows(toggle):
    return [
        row.property("itemText") for row in _toggle_rows(toggle)
        if row.isVisible() and row.property("selected")
    ]


def test_toggle_navigation_bar_uses_the_same_page_slots(group_scene) -> None:
    """ToggleNavigationBar has no key API; its selection must agree on slots.

    ToggleNavigationBar 没有按键 API, 但它的选中必须与面板使用同一套页面槽位。
    """
    window, warnings = group_scene
    toggle = _panel(window, "toggleNavigationBar")
    clicked = []
    toggle.itemClicked.connect(clicked.append)

    # A page inside the collapsed group is carried by its header.
    # 折叠分组内的页面由分组头承载。
    assert _wait_for(lambda: _selected_rows(toggle) == ["Group"])
    _call(toggle, "toggleGroup", 0)
    texts = ("Child One", "Child Two", "Page P", "Page Q")
    for page in (0, 1, 2, 3):
        toggle.setProperty("currentIndex", page)
        assert _wait_for(lambda: _selected_rows(toggle) == [texts[page]]), page

    row = next(
        item for item in _toggle_rows(toggle)
        if item.property("itemText") == "Page P")
    assert row.property("pageIndex") == 2
    _click_item(window, row)
    assert _wait_for(lambda: clicked == [2])
    assert warnings == []
