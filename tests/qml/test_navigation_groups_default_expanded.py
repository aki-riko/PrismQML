# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Navigation group default-expanded contracts. 导航分组默认展开契约。"""

from pathlib import Path

import pytest
from PySide6.QtCore import (
    Q_ARG,
    QCoreApplication,
    QEvent,
    QEventLoop,
    Q_RETURN_ARG,
    QMetaObject,
    QTimer,
    QUrl,
    Qt,
)
from PySide6.QtQml import QQmlApplicationEngine, QQmlComponent
from PySide6.QtQuick import QQuickItem, QQuickWindow

from prismqml import configure_qml_environment, register_types
from windows_split_conventions_shared import (
    _create_scene as _create_window_scene,
    _dispose_scene as _dispose_window_scene,
    _wait_for,
)


ALL_TEXTS = ["Group A", "Child A1", "Child A2", "Group B", "Child B1", "Tail"]
HEADERS_ONLY = ["Group A", "Group B", "Tail"]

COMPONENT_SCENE = b"""
import QtQuick
import QtQuick.Window
import PrismQML

Window {
    id: win
    readonly property var groupedModel: [
        { "text": "Group A", "isGroup": true },
        { "text": "Child A1", "parent": "Group A" },
        { "text": "Child A2", "parent": "Group A" },
        { "text": "Group B", "isGroup": true },
        { "text": "Child B1", "parent": "Group B" },
        { "text": "Tail" }
    ]
    width: 900
    height: 600
    visible: true

    function visibleTexts(name) {
        var host = name === "defaultView" ? defaultView
            : name === "collapsedView" ? collapsedView
            : name === "defaultToggle" ? defaultToggle : collapsedToggle
        var out = []
        for (var i = 0; i < host.model.length; i++) {
            var item = typeof host.itemAt === "function"
                ? host.itemAt(i) : host._getItemAt(i)
            if (item && item.visible) out.push(item.text)
        }
        return out
    }

    NavigationView {
        id: defaultView
        objectName: "defaultView"
        x: 0
        width: 200
        height: parent.height
        titleBarHeight: 0
        showReturnButton: false
        indicatorAnimationEnabled: false
        groupAnimationEnabled: false
        model: win.groupedModel
    }
    NavigationView {
        id: collapsedView
        objectName: "collapsedView"
        x: 210
        width: 200
        height: parent.height
        titleBarHeight: 0
        showReturnButton: false
        indicatorAnimationEnabled: false
        groupAnimationEnabled: false
        defaultGroupsExpanded: false
        model: win.groupedModel
    }
    ToggleNavigationBar {
        id: defaultToggle
        objectName: "defaultToggle"
        x: 420
        width: 200
        height: parent.height
        groupAnimationEnabled: false
        model: win.groupedModel
    }
    ToggleNavigationBar {
        id: collapsedToggle
        objectName: "collapsedToggle"
        x: 630
        width: 200
        height: parent.height
        groupAnimationEnabled: false
        defaultGroupsExpanded: false
        model: win.groupedModel
    }
}
"""


def _pump(milliseconds: int = 12) -> None:
    loop = QEventLoop()
    QTimer.singleShot(milliseconds, loop.quit)
    loop.exec()


def _call(target, method, *args):
    result = QMetaObject.invokeMethod(
        target,
        method,
        Qt.ConnectionType.DirectConnection,
        Q_RETURN_ARG("QVariant"),
        *(Q_ARG("QVariant", arg) for arg in args),
    )
    return result.toVariant() if hasattr(result, "toVariant") else result


def _create_component_scene(qapp):
    configure_qml_environment()
    engine = QQmlApplicationEngine()
    warnings = []
    engine.warnings.connect(
        lambda errors: warnings.extend(error.toString() for error in errors)
    )
    register_types(engine)
    component = QQmlComponent(engine)
    component.setData(
        COMPONENT_SCENE,
        QUrl.fromLocalFile(
            str(Path(__file__).resolve().parent / "navigation-groups-default.qml")
        ),
    )
    assert component.status() == QQmlComponent.Status.Ready, [
        error.toString() for error in component.errors()
    ]
    window = component.create(engine.rootContext())
    assert isinstance(window, QQuickWindow), [
        error.toString() for error in component.errors()
    ]
    _pump(150)
    return engine, component, window, warnings


def _dispose_component_scene(engine, component, window) -> None:
    window.close()
    window.deleteLater()
    component.deleteLater()
    engine.collectGarbage()
    engine.clearComponentCache()
    engine.deleteLater()
    QCoreApplication.sendPostedEvents(None, QEvent.Type.DeferredDelete)
    _pump(20)


def _window_scene(host: str, expanded) -> bytes:
    override = ""
    if expanded is not None:
        override = f"    defaultGroupsExpanded: {'true' if expanded else 'false'}\n"
    return f"""
import QtQuick
import PrismQML
import "." as Internal

Internal.{host} {{
    objectName: "window"
    width: 900
    height: 640
    visible: true
    shadowMode: Enums.windowShadow.mode_none
    splashEnabled: false
    navigationSmoothScroll: false
{override}    navigationItems: [
        {{ "text": "Group A", "isGroup": true }},
        {{ "text": "Child A1", "parent": "Group A" }},
        {{ "text": "Child A2", "parent": "Group A" }},
        {{ "text": "Group B", "isGroup": true }},
        {{ "text": "Child B1", "parent": "Group B" }},
        {{ "text": "Tail" }}
    ]
    function visibleTexts() {{
        var nav = navigationView
        if (!nav) return []
        var out = []
        for (var i = 0; i < nav.model.length; i++) {{
            var item = typeof nav.itemAt === "function"
                ? nav.itemAt(i) : nav._getItemAt(i)
            if (item && item.visible) out.push(item.text)
        }}
        return out
    }}
}}
""".encode("utf-8")


def test_navigation_components_default_groups_to_expanded(qapp):
    engine, component, window, warnings = _create_component_scene(qapp)
    try:
        for name in ("defaultView", "defaultToggle"):
            host = window.findChild(QQuickItem, name)
            assert host is not None
            assert host.property("defaultGroupsExpanded") is True
            assert _call(window, "visibleTexts", name) == ALL_TEXTS, name
        for name in ("collapsedView", "collapsedToggle"):
            host = window.findChild(QQuickItem, name)
            assert host is not None
            assert host.property("defaultGroupsExpanded") is False
            assert _call(window, "visibleTexts", name) == HEADERS_ONLY, name
        assert warnings == []
    finally:
        _dispose_component_scene(engine, component, window)


def test_group_toggle_and_default_change_respect_explicit_state(qapp):
    engine, component, window, warnings = _create_component_scene(qapp)
    try:
        default_view = window.findChild(QQuickItem, "defaultView")
        collapsed_view = window.findChild(QQuickItem, "collapsedView")
        assert default_view is not None and collapsed_view is not None

        _call(default_view, "toggleGroup", 0)
        assert _wait_for(
            lambda: _call(window, "visibleTexts", "defaultView")
            == ["Group A", "Group B", "Child B1", "Tail"]
        )
        # Explicit collapse survives; untouched groups follow a default change.
        # 显式收起保持不变; 未切换过的分组跟随默认值变化。
        default_view.setProperty("defaultGroupsExpanded", False)
        assert _wait_for(
            lambda: _call(window, "visibleTexts", "defaultView") == HEADERS_ONLY
        )
        default_view.setProperty("defaultGroupsExpanded", True)
        assert _wait_for(
            lambda: _call(window, "visibleTexts", "defaultView")
            == ["Group A", "Group B", "Child B1", "Tail"]
        )

        _call(collapsed_view, "toggleGroup", 0)
        assert _wait_for(
            lambda: _call(window, "visibleTexts", "collapsedView")
            == ["Group A", "Child A1", "Child A2", "Group B", "Tail"]
        )
        assert warnings == []
    finally:
        _dispose_component_scene(engine, component, window)


@pytest.mark.parametrize("host", ("WindowsLeftNavigation", "WindowsSplit"))
@pytest.mark.parametrize(
    ("expanded", "expected"),
    ((None, ALL_TEXTS), (True, ALL_TEXTS), (False, HEADERS_ONLY)),
    ids=("default", "explicit-expanded", "collapsed"),
)
def test_window_shells_forward_default_group_expansion(
    monkeypatch, qapp, host, expanded, expected
):
    engine, component, window, warnings = _create_window_scene(
        monkeypatch, _window_scene(host, expanded)
    )
    try:
        assert window.property("defaultGroupsExpanded") is (
            False if expanded is False else True
        )
        assert _wait_for(lambda: _call(window, "visibleTexts") == expected), (
            host,
            expanded,
            _call(window, "visibleTexts"),
        )
        assert warnings == []
    finally:
        _dispose_window_scene(engine, component, window)


def test_window_default_groups_property_changes_live(monkeypatch, qapp):
    engine, component, window, warnings = _create_window_scene(
        monkeypatch, _window_scene("WindowsLeftNavigation", None)
    )
    try:
        assert _wait_for(lambda: _call(window, "visibleTexts") == ALL_TEXTS)
        window.setProperty("defaultGroupsExpanded", False)
        assert _wait_for(lambda: _call(window, "visibleTexts") == HEADERS_ONLY)
        window.setProperty("defaultGroupsExpanded", True)
        assert _wait_for(lambda: _call(window, "visibleTexts") == ALL_TEXTS)
        assert warnings == []
    finally:
        _dispose_window_scene(engine, component, window)
