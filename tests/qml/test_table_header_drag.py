# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""TableWidget header column drag reorder regressions. 表头列拖拽重排回归。

覆盖四件事：
1. 拖过阈值松手 → 发出 `columnsReordered(from, to)`，参数是**列下标**；
2. 位移不足阈值 → 不发信号（普通点击排序/改列宽不受影响）；
3. `columnsMovable: false` 时完全不触发（默认关闭，老表格零行为变化）；
4. 引擎**不修改** `columns` —— 调用方的计算绑定必须原样存活。
"""

from pathlib import Path

import shiboken6
from PySide6.QtCore import (
    QCoreApplication,
    QEvent,
    QEventLoop,
    QPoint,
    QTimer,
    Qt,
    QtMsgType,
    QUrl,
    QObject,
    qInstallMessageHandler,
)
from PySide6.QtQml import QQmlApplicationEngine, QQmlComponent
from PySide6.QtQuick import QQuickItem
from PySide6.QtTest import QTest

from prismqml import configure_qml_environment, register_types
from prismqml.python.core.incubation import install_incubation_controller


_ROOT = Path(__file__).resolve().parents[2]
_QT_FAILURE_TYPES = {
    QtMsgType.QtWarningMsg,
    QtMsgType.QtCriticalMsg,
    QtMsgType.QtFatalMsg,
}

#: 列宽固定为 100/120/80/100，总宽 400；表头高度 32。
#: 用固定像素宽（而非比例）才能让「拖动多少像素 → 落在哪一列」有确定预期。
#: ⚠️ 场景含中文注释，必须是 `str` 再 `.encode("utf-8")` —— `b"""..."""` 只接受 ASCII。
_DRAG_SCENE = """
import QtQuick
import QtQuick.Window
import PrismQML

Window {
    id: host

    width: 420
    height: 240
    visible: true

    // 记录引擎发出的每一次重排，供 Python 侧断言
    property var reorderLog: []
    // 记录 columns 被引擎重新赋值的次数：必须是 0
    property int columnsWriteCount: 0

    // 绑定存活探针：columns 引用的不是别处数据，拖动后绑定若被打断就不再跟随
    property int bindProbe: 0

    TableWidget {
        id: table

        objectName: "table"
        anchors.fill: parent
        sortingEnabled: true
        columnsMovable: true

        // 🔴 这是**计算绑定**（引用 host.bindProbe）：引擎若直接给 columns 赋值，
        //    绑定会被静默替换掉，之后改 bindProbe 就不再跟随。
        columns: [
            { text: "Alpha" + host.bindProbe, role: "alpha", width: 100 },
            { text: "Bravo" + host.bindProbe, role: "bravo", width: 120 },
            { text: "Charlie" + host.bindProbe, role: "charlie", width: 80 },
            { text: "Delta" + host.bindProbe, role: "delta", width: 100 }
        ]
        tableData: [
            { alpha: "a", bravo: "b", charlie: "c", delta: "d" }
        ]

        // 消费方自行重排：引擎只负责报告 from/to
        onColumnsReordered: function(from, to) {
            host.reorderLog = host.reorderLog.concat([{ from: from, to: to }])
        }
    }
}
""".encode("utf-8")


def _pump(milliseconds: int = 20) -> None:
    loop = QEventLoop()
    QTimer.singleShot(milliseconds, loop.quit)
    loop.exec()


def _variant(value):
    return value.toVariant() if hasattr(value, "toVariant") else value


def _release(qapp, *objects) -> None:
    for item in objects:
        if item is not None and shiboken6.isValid(item):
            item.deleteLater()
    QCoreApplication.sendPostedEvents(None, QEvent.DeferredDelete)
    qapp.processEvents()


def _build_host(qapp):
    configure_qml_environment()
    engine = QQmlApplicationEngine()
    register_types(engine)
    install_incubation_controller(engine)
    component = QQmlComponent(engine)
    component.setData(
        _DRAG_SCENE,
        QUrl.fromLocalFile(str(_ROOT / "tests/qml/table-header-drag.qml")),
    )
    assert component.status() == QQmlComponent.Status.Ready, [
        error.toString() for error in component.errors()
    ]
    host = component.create(engine.rootContext())
    assert host is not None, [error.toString() for error in component.errors()]
    host.show()
    _pump(120)
    return engine, component, host


def test_header_drag_emits_columns_reordered_with_column_indices(qapp):
    """拖过阈值应报告起止列下标，且引擎不得自行改写 columns。

    拖拽重排只上报 from/to；`columns` 的所有权始终属于调用方。
    """
    messages = []
    previous_handler = qInstallMessageHandler(
        lambda mode, _context, message: messages.append((mode, str(message)))
    )
    engine = component = host = None
    try:
        engine, component, host = _build_host(qapp)
        table = host.findChild(QObject, "table")
        assert table is not None
        messages.clear()

        # 第 0 列中心约 x=50，表头高度 32 → y=16
        press = QPoint(50, 16)
        # 向右拖 260px：源列中心 50+260=310，落在第 3 列（累计 100+120+80=300 起）
        QTest.mousePress(host, Qt.MouseButton.LeftButton, pos=press)
        _pump(20)
        for step in range(1, 14):
            QTest.mouseMove(host, QPoint(50 + step * 20, 16))
            _pump(8)
        QTest.mouseRelease(host, Qt.MouseButton.LeftButton, pos=QPoint(50 + 260, 16))
        _pump(80)

        reorder_log = _variant(host.property("reorderLog"))
        assert reorder_log == [{"from": 0, "to": 3}], reorder_log
        # 引擎没有替调用方改写 columns（消费方示例里根本没订阅重排，故写入计数必为 0）
        assert host.property("columnsWriteCount") == 0
        assert _variant(table.property("_columnDragSourceIndex")) == -1
        assert _variant(table.property("_columnDragTargetIndex")) == -1

        failures = [
            message for mode, message in messages if mode in _QT_FAILURE_TYPES
        ]
        assert failures == []
    finally:
        _release(qapp, host, component, engine)
        qInstallMessageHandler(previous_handler)


def test_header_click_without_drag_keeps_sorting_and_sends_no_reorder(qapp):
    """位移不足阈值时按普通点击处理：列重排不触发，排序仍生效。"""
    messages = []
    previous_handler = qInstallMessageHandler(
        lambda mode, _context, message: messages.append((mode, str(message)))
    )
    engine = component = host = None
    try:
        engine, component, host = _build_host(qapp)
        table = host.findChild(QObject, "table")
        assert table is not None
        messages.clear()

        QTest.mouseClick(host, Qt.MouseButton.LeftButton, pos=QPoint(50, 16))
        _pump(80)

        assert _variant(host.property("reorderLog")) == []
        # 原有排序交互必须完好
        assert table.property("sortColumn") == 0
        assert table.property("sortOrder") == 0

        failures = [
            message for mode, message in messages if mode in _QT_FAILURE_TYPES
        ]
        assert failures == []
    finally:
        _release(qapp, host, component, engine)
        qInstallMessageHandler(previous_handler)


def test_header_drag_disabled_by_default_does_not_reorder(qapp):
    """默认 `columnsMovable: false`：同样的拖拽手势不得产生重排信号（老表格零变化）。"""
    messages = []
    previous_handler = qInstallMessageHandler(
        lambda mode, _context, message: messages.append((mode, str(message)))
    )
    engine = component = host = None
    try:
        engine, component, host = _build_host(qapp)
        table = host.findChild(QObject, "table")
        assert table is not None
        table.setProperty("columnsMovable", False)
        _pump(40)
        messages.clear()

        QTest.mousePress(host, Qt.MouseButton.LeftButton, pos=QPoint(50, 16))
        _pump(20)
        for step in range(1, 14):
            QTest.mouseMove(host, QPoint(50 + step * 20, 16))
            _pump(8)
        QTest.mouseRelease(host, Qt.MouseButton.LeftButton, pos=QPoint(50 + 260, 16))
        _pump(80)

        assert _variant(host.property("reorderLog")) == []
        assert _variant(table.property("_columnDragSourceIndex")) == -1

        failures = [
            message for mode, message in messages if mode in _QT_FAILURE_TYPES
        ]
        assert failures == []
    finally:
        _release(qapp, host, component, engine)
        qInstallMessageHandler(previous_handler)


def test_header_drag_keeps_callers_columns_binding_alive(qapp):
    """引擎不得打断 columns 的计算绑定 —— 重排后绑定仍需随外部数据变化。

    这是本功能最关键的边界：`columns` 由调用方装配（通常是 JS 计算绑定），
    引擎若直接赋值，绑定会被静默替换成静态数组，此后再不跟随数据源。
    """
    messages = []
    previous_handler = qInstallMessageHandler(
        lambda mode, _context, message: messages.append((mode, str(message)))
    )
    engine = component = host = None
    try:
        engine, component, host = _build_host(qapp)
        table = host.findChild(QObject, "table")
        assert table is not None

        # 绑定存活的前置证明：改 bindProbe，columns 跟着变。
        # 场景里列名是 "Alpha" + host.bindProbe，初始 bindProbe=0，
        # 所以先把末尾的 "0" 剥掉得到纯基底，再用它校验后续各次绑定求值。
        base = [
            entry["text"][:-1] for entry in _variant(table.property("columns"))
        ]
        assert base == ["Alpha", "Bravo", "Charlie", "Delta"], base

        host.setProperty("bindProbe", 7)
        _pump(60)
        assert [entry["text"] for entry in _variant(table.property("columns"))] == [
            text + "7" for text in base
        ]

        # 真实拖拽一次
        QTest.mousePress(host, Qt.MouseButton.LeftButton, pos=QPoint(50, 16))
        _pump(20)
        for step in range(1, 10):
            QTest.mouseMove(host, QPoint(50 + step * 18, 16))
            _pump(8)
        QTest.mouseRelease(host, Qt.MouseButton.LeftButton, pos=QPoint(50 + 180, 16))
        _pump(80)

        # 🔴 拖拽之后绑定必须仍是活的：再改一次 bindProbe 仍要跟随，
        #    否则说明引擎把 columns 覆盖成了静态数组。
        host.setProperty("bindProbe", 9)
        _pump(60)
        after = [entry["text"] for entry in _variant(table.property("columns"))]
        assert after == [text + "9" for text in base], after
        assert host.property("columnsWriteCount") == 0

        failures = [
            message for mode, message in messages if mode in _QT_FAILURE_TYPES
        ]
        assert failures == []
    finally:
        _release(qapp, host, component, engine)
        qInstallMessageHandler(previous_handler)
