# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

"""DataWidgetCore deferred callbacks must not outlive their component.

DataWidgetCore 延迟回调不得比组件活得更久。

真实故障（Kaleidos 控制台，语音房公屏）：公屏由 ``Loader`` 异步孵化，入房瞬间 ``inRoom``
翻转、模型同时变化，``_refreshItemCount()`` 用 ``Qt.callLater()`` 排队的回调在组件被销毁后
才执行；此时对象所属 QML 上下文已失效，Qt 打印

    QQmlVMEMetaObject: Internal error - attempted to evaluate a function in an
    invalid context
    DataWidgetCore.qml:128: TypeError: Property '_immediateModelItemCount' of
    object ListView_QMLTYPE_nnn(...) is not a function (exception occurred
    during delayed function evaluation)

本文件钉住两条契约：

1. **组件在延迟回调执行前被销毁时，回调整趟放弃，不产生任何 invalid context 警告**；
2. **组件存活时延迟读取仍然生效**（不能以「什么都不排」换安静）。

销毁场景用「停用 Loader」复刻线上同款同步销毁路径：``Loader.active = false`` 在同一个调用
栈内删掉视图，而延迟回调仍在事件循环里排队。
"""

from __future__ import annotations

from contextlib import contextmanager
from pathlib import Path
from typing import Iterator

from PySide6.QtCore import (
    QAbstractListModel,
    QCoreApplication,
    QEvent,
    QEventLoop,
    QModelIndex,
    QObject,
    Property,
    Qt,
    QTimer,
    QUrl,
    Signal,
    qInstallMessageHandler,
)
from PySide6.QtQml import QQmlApplicationEngine, QQmlComponent
from PySide6.QtQuick import QQuickItem

from prismqml import register_types

ROOT = Path(__file__).resolve().parents[2]
SCENE_URL = QUrl("inline:data-widget-deferred-teardown.qml")
SCENE_SOURCE = b"""
import QtQuick
import PrismQML as Fluent

Item {
    id: root

    property alias hostActive: host.active

    width: 480
    height: 360

    Loader {
        id: host

        objectName: "deferredListHost"
        anchors.fill: parent
        active: true
        asynchronous: false

        sourceComponent: Fluent.ListView {
            objectName: "deferredList"
            anchors.fill: parent
            animated: false
            model: reportedMessageModel

            delegate: Item {
                required property string text
                width: 120
                height: 24
            }
        }
    }
}
"""
NOISY_MARKERS = ("invalid context", "is not a function")


class ResettableMessageModel(QAbstractListModel):
    """Expose the synchronous count real chat models provide. 暴露真实聊天模型的同步计数。"""

    TextRole = Qt.ItemDataRole.UserRole + 1
    countChanged = Signal()

    def __init__(self) -> None:
        super().__init__()
        self._messages: list[str] = []

    def rowCount(self, parent=QModelIndex()) -> int:
        """Return the current message count. 返回当前消息数量。"""
        return 0 if parent.isValid() else len(self._messages)

    def data(self, index, role=Qt.ItemDataRole.DisplayRole):
        """Return a message role value. 返回消息角色值。"""
        if not index.isValid() or not 0 <= index.row() < len(self._messages):
            return None
        if role == self.TextRole:
            return self._messages[index.row()]
        return None

    def roleNames(self) -> dict[int, bytes]:
        """Expose the text role to QML. 向 QML 暴露文本角色。"""
        return {self.TextRole: b"text"}

    @Property(int, notify=countChanged)
    def count(self) -> int:
        """Return the synchronous public count. 返回同步公开计数。"""
        return len(self._messages)

    def replace(self, messages: list[str]) -> None:
        """Replace all messages with one model reset. 通过一次模型重置替换全部消息。"""
        self.beginResetModel()
        self._messages = list(messages)
        self.endResetModel()
        self.countChanged.emit()


class _Model(ResettableMessageModel):
    """Minimal model instance used by the scenes. 场景使用的最小模型实例。"""


def _pump(milliseconds: int = 40) -> None:
    loop = QEventLoop()
    QTimer.singleShot(milliseconds, loop.quit)
    loop.exec()


@contextmanager
def _capture_qt_messages() -> Iterator[list[str]]:
    messages: list[str] = []

    def handler(_mode, _context, message):
        messages.append(str(message))

    previous = qInstallMessageHandler(handler)
    try:
        yield messages
    finally:
        qInstallMessageHandler(previous)


def _create_scene(qapp, model: QObject, *, settle: bool = False):
    """Create the scene; ``settle`` lets its creation turn finish first.

    创建场景；``settle`` 为真时先让创建当轮完成，供「存活视图」用例使用。
    其余用例刻意不 settle：它们要的是「延迟动作仍在排队」的那个窗口。
    """
    engine = QQmlApplicationEngine()
    register_types(engine)
    engine.addImportPath(str(ROOT / "prismqml"))
    engine.rootContext().setContextProperty("reportedMessageModel", model)
    component = QQmlComponent(engine)
    component.setData(SCENE_SOURCE, SCENE_URL)
    for _ in range(100):
        if component.status() != QQmlComponent.Status.Loading:
            break
        _pump(10)
    assert component.status() == QQmlComponent.Status.Ready, [
        error.toString() for error in component.errors()
    ]
    scene = component.create(engine.rootContext())
    assert isinstance(scene, QQuickItem), [
        error.toString() for error in component.errors()
    ]
    if settle:
        qapp.processEvents()
    # Without settle the scene is handed over with its creation-turn deferred work
    # still queued, which is exactly the window Kaleidos hit.
    # 不 settle 时场景带着「创建当轮排队中的延迟动作」交给用例，正是 Kaleidos 踩到的窗口。
    return engine, component, scene


def _dispose(qapp, engine, component, scene) -> None:
    for obj in (scene, component, engine):
        if obj is not None:
            obj.deleteLater()
    QCoreApplication.sendPostedEvents(None, QEvent.Type.DeferredDelete)
    qapp.processEvents()


def _noisy(messages: list[str]) -> list[str]:
    return [
        message
        for message in messages
        if any(marker in message for marker in NOISY_MARKERS)
    ]


def test_view_destroyed_before_completion_tick_stays_silent(qapp):
    """Destroying the view in the creation turn must not run its queued init.

    创建当轮销毁视图时，排队中的初始化不得在失效上下文里执行。
    """
    model = _Model()
    engine, component, scene = _create_scene(qapp, model)
    try:
        with _capture_qt_messages() as messages:
            # 停用 Loader 在同一个调用栈内销毁视图，事件循环里的延迟回调仍在排队。
            assert scene.setProperty("hostActive", False)
            _pump(60)

        assert scene.findChild(QObject, "deferredList") is None
        assert not _noisy(messages), _noisy(messages)
    finally:
        _dispose(qapp, engine, component, scene)


def test_view_destroyed_after_model_reset_stays_silent(qapp):
    """Destroying the view after a model reset must drop the queued re-read.

    模型重置后销毁视图时，排队中的再读取必须整趟放弃。
    """
    model = _Model()
    engine, component, scene = _create_scene(qapp, model)
    try:
        with _capture_qt_messages() as messages:
            # 模型变化让 DataWidgetCore 排入一次延迟再读取。
            model.replace(["hello", "world"])

            # 同一调用栈内销毁视图：延迟再读取的回调仍在排队。
            assert scene.setProperty("hostActive", False)
            _pump(60)

        assert scene.findChild(QObject, "deferredList") is None
        assert not _noisy(messages), _noisy(messages)
    finally:
        _dispose(qapp, engine, component, scene)


def test_live_view_still_reconciles_item_count(qapp):
    """A surviving view must still publish the queued model count. 存活的视图仍须发布排队计数。"""
    model = _Model()
    engine, component, scene = _create_scene(qapp, model, settle=True)
    try:
        view = scene.findChild(QObject, "deferredList")
        assert view is not None
        assert view.property("count") == 0

        model.replace(["hello", "world", "again"])
        assert view.property("count") == 3

        _pump(60)
        assert view.property("count") == 3

        model.replace([])
        _pump(60)
        assert view.property("count") == 0
    finally:
        _dispose(qapp, engine, component, scene)
