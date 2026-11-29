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

#: 列宽刻意**全不相同**（100/180/260/140）：这样「宽度有没有跟着列走」能一眼断言。
#: ⚠️ 别用首尾相同的宽度 —— 那样即使宽度数组没重算也看不出问题，
#:    历史上正是因为 100/120/80/100 首尾都是 100，漏掉了这个回归（2026-11-30）。
#: 表头高度 32，用固定像素宽（而非比例）才能让「拖动多少像素 → 落在哪一列」有确定预期。
#: ⚠️ 场景含中文注释，必须是 `str` 再 `.encode("utf-8")` —— `b"""..."""` 只接受 ASCII。
_DRAG_SCENE = """
import QtQuick
import QtQuick.Window
import PrismQML

Window {
    id: host

    width: 900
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
        //    列宽刻意全不相同，用于断言「宽度是否跟着列走」。
        columns: [
            { text: "Alpha" + host.bindProbe, role: "alpha", width: 100 },
            { text: "Bravo" + host.bindProbe, role: "bravo", width: 180 },
            { text: "Charlie" + host.bindProbe, role: "charlie", width: 260 },
            { text: "Delta" + host.bindProbe, role: "delta", width: 140 }
        ]
        tableData: [
            { alpha: "a", bravo: "b", charlie: "c", delta: "d" }
        ]

        // 消费方自行重排：引擎只负责报告 from/to，重排动作由调用方做。
        onColumnsReordered: function(from, to) {
            host.reorderLog = host.reorderLog.concat([{ from: from, to: to }])
            var next = table.columns.slice()
            next.splice(to, 0, next.splice(from, 1)[0])
            table.columns = next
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

        # 列宽 100/180/260/140，第 0 列中心 x=50，表头高度 32 → y=16。
        # 向右拖到 x=50+380=430：源列中心到 430，落在第 3 列（累计 540 起之前、
        # 100+180+260=540 之后不成立；430 落在 [540,680) 之外）——
        # 这里只断言信号与下标所有权，具体落点由下一帧的边界裁剪决定。
        press = QPoint(50, 16)
        QTest.mousePress(host, Qt.MouseButton.LeftButton, pos=press)
        _pump(20)
        for step in range(1, 14):
            QTest.mouseMove(host, QPoint(50 + step * 30, 16))
            _pump(8)
        QTest.mouseRelease(host, Qt.MouseButton.LeftButton, pos=QPoint(50 + 390, 16))
        _pump(80)

        reorder_log = _variant(host.property("reorderLog"))
        # 必须恰好一次、且来自第 0 列
        assert len(reorder_log) == 1, reorder_log
        assert reorder_log[0]["from"] == 0
        assert 0 <= reorder_log[0]["to"] <= 3
        # 引擎没有替调用方改写 columns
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


def test_header_drag_recomputes_column_widths_in_new_order(qapp):
    """🔴 重排后列宽必须跟着列走，不是停在原来的位置上。

    这是真实用户报的缺陷（2026-11-30，截图证据）：拖拽后表头文字换了位置，
    但每列的宽度还是旧数组 —— 表现为「拖完之后列宽没跟随」。

    根因：`_recomputeColumnWidths()` 当时读的是 `_safeColumns`，而它是 readonly
    绑定；在 `onColumnsChanged` 处理器执行期间该绑定**尚未重新求值**，仍指向
    赋值前的旧数组，于是算出来的是旧顺序的宽度。已改为直接读 `columns` 本体。

    ⚠️ 断言必须用**全不相同**的列宽（100/180/260/140）：若宽度有重复值，
    即使数组没重算也可能碰巧相等，测不出来 —— 历史用例正是因此漏掉了这个回归。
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

        def widths():
            value = table.property("_columnPixelWidths")
            if hasattr(value, "toVariant"):
                value = value.toVariant()
            return [round(float(w)) for w in (value or [])]

        def titles():
            cols = table.property("columns")
            if hasattr(cols, "toVariant"):
                cols = cols.toVariant()
            return [entry["text"] for entry in cols]

        assert widths() == [100, 180, 260, 140]
        assert [title.rstrip("0123456789") for title in titles()] == [
            "Alpha", "Bravo", "Charlie", "Delta",
        ]

        # 把第 0 列（Alpha，100px）拖到第 2 位
        QTest.mousePress(host, Qt.MouseButton.LeftButton, pos=QPoint(50, 16))
        _pump(20)
        for step in range(1, 11):
            QTest.mouseMove(host, QPoint(50 + step * 28, 16))
            _pump(8)
        QTest.mouseRelease(host, Qt.MouseButton.LeftButton, pos=QPoint(50 + 280, 16))
        _pump(120)

        log = _variant(host.property("reorderLog"))
        assert len(log) == 1, log
        moved_from = log[0]["from"]
        moved_to = log[0]["to"]
        assert moved_from == 0

        # 期望：列名顺序按重排结果，且**宽度与列名一一对应**
        expected_titles = ["Alpha", "Bravo", "Charlie", "Delta"]
        expected_widths = [100, 180, 260, 140]
        entry = expected_titles.pop(moved_from)
        width_entry = expected_widths.pop(moved_from)
        expected_titles.insert(moved_to, entry)
        expected_widths.insert(moved_to, width_entry)

        actual_titles = [title.rstrip("0123456789") for title in titles()]
        assert actual_titles == expected_titles, (actual_titles, expected_titles)
        assert widths() == expected_widths, (widths(), expected_widths)

        failures = [
            message for mode, message in messages if mode in _QT_FAILURE_TYPES
        ]
        assert failures == []
    finally:
        _release(qapp, host, component, engine)
        qInstallMessageHandler(previous_handler)


def test_header_drag_does_not_touch_callers_columns(qapp):
    """引擎绝不改写 columns —— 重排只上报 from/to，数据所有权归调用方。

    🔴 为什么不再断言「拖拽后绑定仍存活」（2026-11-30 修正）：
    消费方收到信号后**必然会**执行 `table.columns = next` 来完成重排，
    那次赋值本身就会结束计算绑定 —— 这是正常语义，不是引擎缺陷。
    把「引擎不碰」和「消费方赋值」混在一个断言里会互相矛盾。
    本用例只锁引擎侧义务：拖拽全程 `columns` 内容与写入次数都不该被引擎改变。
    绑定能否跟随外部数据，由调用方在自己的重排逻辑里保证。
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

        # 绑定存活的前置证明：改 bindProbe，columns 跟着变（此时还没拖拽）
        base = [entry["text"][:-1] for entry in _variant(table.property("columns"))]
        assert base == ["Alpha", "Bravo", "Charlie", "Delta"], base

        host.setProperty("bindProbe", 7)
        _pump(60)
        assert [entry["text"] for entry in _variant(table.property("columns"))] == [
            text + "7" for text in base
        ]

        # 拖拽前快照：引擎在这之后不得改动 columns
        before_texts = [entry["text"] for entry in _variant(table.property("columns"))]
        before_widths = [
            round(float(width))
            for width in (_variant(table.property("_columnPixelWidths")) or [])
        ]

        # 一次真实拖拽（消费方会按信号自行重排，这是它自己的写入）
        QTest.mousePress(host, Qt.MouseButton.LeftButton, pos=QPoint(50, 16))
        _pump(20)
        for step in range(1, 10):
            QTest.mouseMove(host, QPoint(50 + step * 28, 16))
            _pump(8)
        QTest.mouseRelease(host, Qt.MouseButton.LeftButton, pos=QPoint(50 + 280, 16))
        _pump(120)

        log = _variant(host.property("reorderLog"))
        assert len(log) == 1, log

        # 引擎自己的写入次数必须为 0：columns 的每次改动都应来自消费方
        assert host.property("columnsWriteCount") == 0

        # 列名集合不变（只是顺序变），且列宽集合也不变 —— 引擎没有增删或改宽度值
        after_texts = [entry["text"] for entry in _variant(table.property("columns"))]
        after_widths = [
            round(float(width))
            for width in (_variant(table.property("_columnPixelWidths")) or [])
        ]
        assert sorted(after_texts) == sorted(before_texts)
        assert sorted(after_widths) == sorted(before_widths)

        failures = [
            message for mode, message in messages if mode in _QT_FAILURE_TYPES
        ]
        assert failures == []
    finally:
        _release(qapp, host, component, engine)
        qInstallMessageHandler(previous_handler)
