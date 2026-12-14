# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Menu action check gutter regression. 菜单动作勾选槽回归。

可勾选/单选项的文本起点必须在 checked 切换前后保持不动，普通行维持改动前基线。
Checkable/radio rows must keep one text origin across checked changes, and plain
rows must keep the measured pre-change baseline.
"""

from pathlib import Path

import pytest
from PySide6.QtCore import (
    Q_ARG,
    QCoreApplication,
    QEvent,
    QEventLoop,
    QMetaObject,
    QPointF,
    QTimer,
    QUrl,
)
from PySide6.QtQml import QQmlApplicationEngine, QQmlComponent
from PySide6.QtQuick import QQuickItem, QQuickWindow

from prismqml import register_types

ROOT = Path(__file__).resolve().parents[2]
SCENE_URL = QUrl.fromLocalFile(str(ROOT / "tests" / "qml" / "menu-action-gutter.qml"))

SCENE_SOURCE = b"""
import QtQuick
import PrismQML

Window {
    id: root
    objectName: "gutterWindow"

    width: 520
    height: 360
    visible: true

    MenuCore {
        id: menu
        objectName: "gutterMenu"
        closeOnClickOutside: false
    }

    function buildMenu() {
        menu.addAction("Checkable row with long text", "", "", {
            "actionId": "check",
            "checkable": true,
            "checked": true
        })
        menu.addAction("X", "", "", { "actionId": "plain" })
        menu.addAction("Radio one with long text", "", "", {
            "actionId": "r1",
            "radioGroup": "group",
            "checked": true
        })
        menu.addAction("Radio two with long text", "", "", {
            "actionId": "r2",
            "radioGroup": "group"
        })
    }

    function showMenu() { menu.open(60, 60) }
    function activate(actionId) {
        return menu.getAction(actionId).activate()
    }
    function menuWidth() { return menu.popupWidth }
}
"""

# 改动前在桌面 offscreen 场景实测的文本起点（相对弹层 contentItem）。
# 20 = panelOffset，4 = contentPadding，12 = Action 内 Row 左边距。
# Text origin measured on the pre-change desktop scene, relative to the popup contentItem.
PLAIN_TEXT_X = 36.0
# 勾选态 = 普通起点 + 勾选槽 spacing.xl(16) + Row spacing.l(12)。
CHECKED_TEXT_X = 64.0


def _pump(milliseconds: int = 30) -> None:
    loop = QEventLoop()
    QTimer.singleShot(milliseconds, loop.quit)
    loop.exec()


def _wait_for(predicate, timeout_ms: int = 1500) -> bool:
    elapsed = 0
    while elapsed < timeout_ms:
        if predicate():
            return True
        _pump()
        elapsed += 30
    return predicate()


def _create_scene():
    engine = QQmlApplicationEngine()
    engine.addImportPath(str(ROOT / "prismqml"))
    register_types(engine)
    component = QQmlComponent(engine)
    component.setData(SCENE_SOURCE, SCENE_URL)
    assert component.status() == QQmlComponent.Status.Ready, [
        error.toString() for error in component.errors()
    ]
    window = component.create(engine.rootContext())
    assert isinstance(window, QQuickWindow)
    menu = window.findChild(QQuickItem, "gutterMenu")
    assert menu is not None
    assert QMetaObject.invokeMethod(window, "buildMenu")
    _pump()
    return engine, component, window, menu


def _dispose_scene(engine, component, window) -> None:
    window.close()
    window.deleteLater()
    component.deleteLater()
    engine.collectGarbage()
    engine.clearComponentCache()
    engine.deleteLater()
    QCoreApplication.sendPostedEvents(None, QEvent.Type.DeferredDelete)
    QCoreApplication.processEvents()


@pytest.fixture
def gutter_scene(qapp):
    QCoreApplication.sendPostedEvents(None, QEvent.Type.DeferredDelete)
    QCoreApplication.processEvents()
    engine, component, window, menu = _create_scene()
    try:
        yield window, menu
    finally:
        _dispose_scene(engine, component, window)


def _open_menu(window, menu) -> QQuickItem:
    assert QMetaObject.invokeMethod(window, "showMenu")
    assert _wait_for(lambda: menu.property("isOpen"))
    popup = menu.property("_popupWindow")
    assert popup is not None
    content = popup.property("contentItem")
    assert isinstance(content, QQuickItem)
    return content


def _text_x(menu, content_item, action_id: str, text: str) -> float:
    action = menu.getAction(action_id)
    assert action is not None
    row = next(
        child
        for child in action.childItems()
        if child.metaObject().className().startswith("QQuickRow")
    )
    label = next(
        child
        for child in row.childItems()
        if child.metaObject().className().startswith("Label")
        and child.property("text") == text
    )
    return label.mapToItem(content_item, QPointF()).x()


def _set_checked(menu, action_id: str, checked: bool) -> None:
    action = menu.getAction(action_id)
    assert action is not None
    action.setProperty("checked", checked)
    assert bool(action.property("checked")) is checked
    assert QMetaObject.invokeMethod(menu, "_updateSize")
    _pump(60)


def test_plain_row_keeps_pre_change_text_x(gutter_scene):
    window, menu = gutter_scene
    content = _open_menu(window, menu)

    assert _text_x(menu, content, "plain", "X") == pytest.approx(PLAIN_TEXT_X)


def test_checkable_row_text_x_is_stable_across_toggle(gutter_scene):
    window, menu = gutter_scene
    content = _open_menu(window, menu)

    assert _text_x(
        menu, content, "check", "Checkable row with long text"
    ) == pytest.approx(CHECKED_TEXT_X)
    _set_checked(menu, "check", False)
    assert _text_x(
        menu, content, "check", "Checkable row with long text"
    ) == pytest.approx(CHECKED_TEXT_X)
    _set_checked(menu, "check", True)
    assert _text_x(
        menu, content, "check", "Checkable row with long text"
    ) == pytest.approx(CHECKED_TEXT_X)


def test_radio_group_rows_share_one_text_x(gutter_scene):
    window, menu = gutter_scene
    content = _open_menu(window, menu)

    first = _text_x(menu, content, "r1", "Radio one with long text")
    second = _text_x(menu, content, "r2", "Radio two with long text")
    assert first == pytest.approx(CHECKED_TEXT_X)
    assert second == pytest.approx(first)

    assert QMetaObject.invokeMethod(
        window, "activate", Q_ARG("QVariant", "r2")
    )
    _pump(60)
    assert bool(menu.getAction("r2").property("checked")) is True
    assert bool(menu.getAction("r1").property("checked")) is False
    assert _text_x(
        menu, content, "r1", "Radio one with long text"
    ) == pytest.approx(first)
    assert _text_x(
        menu, content, "r2", "Radio two with long text"
    ) == pytest.approx(first)


def test_menu_width_is_stable_when_check_gutters_hide(gutter_scene):
    window, menu = gutter_scene
    _open_menu(window, menu)

    checked_width = menu.property("popupWidth")
    assert checked_width > 0
    _set_checked(menu, "check", False)
    _set_checked(menu, "r1", False)
    _set_checked(menu, "r2", False)
    assert menu.property("popupWidth") == pytest.approx(checked_width)
