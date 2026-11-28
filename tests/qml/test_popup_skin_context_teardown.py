# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Popup teardown after the skin singleton is gone. 皮肤单例消失后的弹层析构契约。

Application teardown destroys the global `Enums` singleton before the popup
windows it still owns are torn down. The popup skin chain ends at that singleton,
so every remaining evaluation of `_skin.opacityLevel` throws
"Cannot read property 'opacityLevel' of null/undefined" on exit. Kaleidos logged
that warning on every single shutdown.
应用退出时，全局 `Enums` 单例先于它仍持有的弹层窗口被销毁。弹层皮肤链末端正是该单例，
因此退出期间任何一次 `_skin.opacityLevel` 求值都会抛
"Cannot read property 'opacityLevel' of null/undefined"。Kaleidos 每次退出都会打这条警告。

Contracts locked here:
这里锁定的契约：

1. `_hiddenSurfaceOpacity` equals `Enums.opacityLevel.invisible` while the
   context is alive, so the fix cannot drift into a silent visual change.
2. Resetting appearance emits no `opacityLevel` warning once that singleton is
   destroyed, and the popup keeps working.
1. 上下文存活期间 `_hiddenSurfaceOpacity` 必须等于 `Enums.opacityLevel.invisible`，
   防止修复变成静默的视觉改动。
2. 该单例销毁后重置外观不得再抛 `opacityLevel` 警告，且弹层仍可正常工作。
"""

import shiboken6
import pytest
from PySide6.QtCore import QEventLoop, QTimer, QUrl
from PySide6.QtQml import QQmlComponent
from PySide6.QtQuick import QQuickItem

from prismqml import register_types


SCENE_SOURCE = """
import QtQuick
import QtQuick.Window
import PrismQML

Window {
    id: scene
    width: 320
    height: 200
    visible: true

    PopupWindowCore {
        id: popupCore
        objectName: "popupCore"
        useQtPopupWindow: true
        targetControl: null

        Item { width: 60; height: 40 }
    }
}
""".encode("utf-8")


def _pump(milliseconds: int = 30) -> None:
    loop = QEventLoop()
    QTimer.singleShot(milliseconds, loop.quit)
    loop.exec()


def _wait_for(predicate, timeout_ms: int = 2_000) -> bool:
    elapsed = 0
    while elapsed < timeout_ms:
        if predicate():
            return True
        _pump()
        elapsed += 30
    return predicate()


@pytest.fixture
def popup_scene(qapp, qml_engine):
    """Build the popup scene on the shared engine. 在共享引擎上构建弹层场景。"""
    warnings = []
    qml_engine.warnings.connect(
        lambda errors: warnings.extend(error.toString() for error in errors)
    )
    component = QQmlComponent(qml_engine)
    component.setData(SCENE_SOURCE, QUrl("popup-skin-context-teardown.qml"))
    assert _wait_for(lambda: component.status() != QQmlComponent.Status.Loading)
    assert component.status() == QQmlComponent.Status.Ready, [
        error.toString() for error in component.errors()
    ]
    root = component.create(qml_engine.rootContext())
    assert root is not None, [error.toString() for error in component.errors()]
    popup = root.findChild(QQuickItem, "popupCore")
    assert popup is not None
    assert _wait_for(lambda: popup.property("_skin") is not None)
    yield popup, warnings
    root.deleteLater()
    component.deleteLater()


def test_hidden_opacity_matches_enums_while_alive(popup_scene, qapp):
    """存活期间隐藏透明度必须与 Enums 完全一致，否则修复会变成视觉回归。
    The guarded value must equal the Enums token while the context is alive."""
    popup, _warnings = popup_scene
    expected = popup.property("_hiddenSurfaceOpacity")
    enum_value = popup.property("_skin").property("opacityLevel").property("invisible")
    assert expected == enum_value, (
        "_hiddenSurfaceOpacity 与 Enums.opacityLevel.invisible 不一致："
        f"{expected!r} != {enum_value!r}"
    )


def test_reset_emits_no_opacity_warning_after_singleton_destroyed(popup_scene, qapp, qml_engine):
    """单例销毁后重置外观不得再抛 opacityLevel 警告。
    Reset must not raise the opacityLevel warning once the singleton is gone."""
    popup, warnings = popup_scene

    enums = qml_engine.singletonInstance("PrismQML", "Enums")
    assert enums is not None and shiboken6.isValid(enums)
    enums.deleteLater()
    assert _wait_for(lambda: not shiboken6.isValid(enums)), (
        "Enums 单例未被销毁，测的不是退出路径"
    )

    warnings.clear()
    popup.forceReset()
    _pump(60)

    opacity_warnings = [warning for warning in warnings if "opacityLevel" in warning]
    assert not opacity_warnings, (
        "Enums 销毁后重置外观仍在读失效的 _skin.opacityLevel："
        f"{opacity_warnings}"
    )
