# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Idle native popup surface reclaim regressions. 闲置原生弹层表面回收回归测试。

A hidden native popup window keeps its scenegraph render thread alive, so every
path that leaves the surface hidden and idle must arm the idle reclaim. The
animated close and the prewarm tail already do; ``forceReset()`` skips the hide
animation (owner minimized/hidden, tray reopen, engine release) and must arm it
as well, otherwise ``_prewarmed`` stays true and no later prewarm re-arms it.
隐藏的原生弹层窗口会一直占住 scenegraph 渲染线程，因此所有让表面进入"隐藏且空闲"
的路径都必须安排闲置回收。动画关闭与预热收尾已经安排；``forceReset()`` 跳过了隐藏
动画（宿主最小化/隐藏、托盘重开、引擎释放），也必须安排，否则 ``_prewarmed`` 一直为
true，之后的预热直接返回，再也不会安排回收。
"""

from pathlib import Path

import shiboken6
from PySide6.QtCore import QCoreApplication, QEvent, QEventLoop, QMetaObject, QTimer, QUrl
from PySide6.QtGui import QWindow
from PySide6.QtQml import QQmlApplicationEngine, QQmlComponent
from PySide6.QtQuick import QQuickItem

from prismqml import register_types


ROOT = Path(__file__).resolve().parents[2]
RECLAIM_SOURCE_PATH = (
    ROOT / "prismqml" / "PrismQML" / "controls" / "utils" / "_internal"
    / "PopupSurfaceReclaim.js"
)
SCENE_URL = QUrl.fromLocalFile(str(ROOT / "tests" / "qml" / "popup-surface-reclaim.qml"))
SCENE_SOURCE = b"""
import QtQuick
import QtQuick.Window
import PrismQML

Window {
    id: root

    readonly property int reclaimDelayMs: Enums.popupMetrics.surfaceReclaimDelayMs

    function openPopup() { popup.openAtControl(target) }
    function prewarmPopup() { popup.prewarm() }
    function resetPopup() { popup.forceReset() }
    function hideOwner() { hide() }

    width: 360
    height: 240
    visible: true

    Item {
        id: target
        x: 20
        y: 20
        width: 120
        height: 40
    }

    PopupWindowCore {
        id: popup
        objectName: "reclaimPopup"
        popupWidth: 220
        popupHeight: 120

        Item { width: 60; height: 40 }
    }
}
"""


def _pump(milliseconds: int = 20) -> None:
    loop = QEventLoop()
    QTimer.singleShot(milliseconds, loop.quit)
    loop.exec()


def _wait_for(predicate, timeout_ms: int = 2_000) -> bool:
    elapsed = 0
    while elapsed < timeout_ms:
        if predicate():
            return True
        _pump()
        QCoreApplication.sendPostedEvents(None, QEvent.Type.DeferredDelete)
        elapsed += 20
    return predicate()


def _invoke(obj, method: str) -> None:
    assert QMetaObject.invokeMethod(obj, method), method


def _create_scene():
    engine = QQmlApplicationEngine()
    warnings = []
    engine.warnings.connect(
        lambda errors: warnings.extend(error.toString() for error in errors)
    )
    engine.addImportPath(str(ROOT / "prismqml"))
    register_types(engine)
    component = QQmlComponent(engine)
    component.setData(SCENE_SOURCE, SCENE_URL)
    assert _wait_for(lambda: component.status() != QQmlComponent.Status.Loading)
    assert component.status() == QQmlComponent.Status.Ready, [
        error.toString() for error in component.errors()
    ]
    root = component.create(engine.rootContext())
    assert isinstance(root, QWindow), [error.toString() for error in component.errors()]
    assert _wait_for(root.isExposed)
    popup = root.findChild(QQuickItem, "reclaimPopup")
    assert popup is not None
    return engine, component, root, popup, warnings


def _dispose_scene(engine, component, root) -> None:
    if shiboken6.isValid(root):
        _invoke(root, "resetPopup")
        root.close()
        root.deleteLater()
    component.deleteLater()
    engine.deleteLater()
    QCoreApplication.sendPostedEvents(None, QEvent.Type.DeferredDelete)
    _pump(20)


def _open_native_popup(root, popup) -> None:
    _invoke(root, "openPopup")
    assert _wait_for(
        lambda: popup.property("isOpen") and popup.property("_surfaceVisible")
    )
    # Opening cancels any queued reclaim. 打开会取消已排队的回收。
    assert popup.property("_reclaimTimer") is None


def _assert_reclaim_armed(root, popup):
    timer = popup.property("_reclaimTimer")
    assert timer is not None, "forceReset 隐藏原生表面后没有安排闲置回收"
    assert timer.property("running") is True
    assert timer.property("interval") == root.property("reclaimDelayMs")
    # The timer dies with the popup control it is parented to.
    # 计时器挂在弹层控件下，随弹层控件一起销毁。
    assert timer.parent() is popup
    return timer


def test_force_reset_arms_idle_reclaim_for_hidden_native_surface(qapp):
    engine, component, root, popup, warnings = _create_scene()
    try:
        _open_native_popup(root, popup)

        _invoke(root, "resetPopup")

        assert not popup.property("isOpen")
        assert not popup.property("_surfaceVisible")
        assert popup.property("_prewarmed") is True
        timer = _assert_reclaim_armed(root, popup)

        # Shorten the armed timer instead of waiting the real idle delay.
        # 缩短已安排的计时器，而不是真的等待闲置延迟。
        timer.setProperty("interval", 1)
        assert _wait_for(lambda: popup.property("_reclaimTimer") is None)
        assert popup.property("_nativeWindowRequested") is False
        assert popup.property("_prewarmed") is False
        assert _wait_for(lambda: popup.findChildren(QWindow) == [])
        assert warnings == []
    finally:
        _dispose_scene(engine, component, root)


def test_hiding_owner_arms_idle_reclaim_for_open_native_popup(qapp):
    engine, component, root, popup, warnings = _create_scene()
    try:
        _open_native_popup(root, popup)

        _invoke(root, "hideOwner")
        _pump(20)

        assert not popup.property("isOpen")
        assert not popup.property("isClosing")
        assert not popup.property("_surfaceVisible")
        _assert_reclaim_armed(root, popup)
        assert warnings == []
    finally:
        _dispose_scene(engine, component, root)


def test_cancel_stops_queued_reclaim_before_deferred_delete(qapp):
    engine, component, root, popup, warnings = _create_scene()
    try:
        _invoke(root, "prewarmPopup")
        assert _wait_for(lambda: popup.property("_prewarmed") is True)
        timer = _assert_reclaim_armed(root, popup)

        _invoke(root, "openPopup")

        # destroy() is deferred: the cancelled timer must already be inert.
        # destroy() 是延迟的：被取消的计时器此刻就必须失效。
        assert shiboken6.isValid(timer)
        assert timer.property("running") is False
        assert timer.property("controller") is None
        assert popup.property("_reclaimTimer") is None
        assert _wait_for(lambda: not shiboken6.isValid(timer))
        assert warnings == []
    finally:
        _dispose_scene(engine, component, root)


def test_reclaim_delay_comes_from_popup_metrics():
    """The idle delay is a skin metric, not a module constant. 闲置延迟取自皮肤度量。"""
    source = RECLAIM_SOURCE_PATH.read_text(encoding="utf-8")

    assert "IDLE_RECLAIM_DELAY_MS" not in source
    assert "popupMetrics" in source
    assert "surfaceReclaimDelayMs" in source
    # A `.pragma library` script cannot resolve the Window attached property.
    # `.pragma library` 脚本解析不到 Window 附加属性。
    assert "control.Window" not in source
