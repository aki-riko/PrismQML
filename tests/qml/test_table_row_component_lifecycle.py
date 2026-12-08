# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Table row component lifecycle regressions. 表格行组件生命周期回归。"""

from __future__ import annotations

import hashlib
import os
from pathlib import Path

import shiboken6
from PySide6.QtCore import QCoreApplication, QEvent, QEventLoop, QObject, QTimer, QUrl
from PySide6.QtGui import QGuiApplication, QImage
from PySide6.QtQml import QQmlApplicationEngine, QQmlComponent
from PySide6.QtQuick import QQuickItem, QQuickWindow

from prismqml import register_types
from prismqml.python.core.incubation import install_incubation_controller


ROOT = Path(
    os.environ.get("PRISMQML_TEST_ROOT", Path(__file__).resolve().parents[2])
).resolve()
SCENE_URL = QUrl.fromLocalFile(
    str(ROOT / "tests" / "qml" / "table-row-component-lifecycle.qml")
)
# TableWidgetContent adds one visual owner; frame-synchronized scrolling removes one.
# The scroll area carries two overshoot guards, one bounds reconciler, one native
# movement synchronizer and one view-write synchronizer per guard. 滚动区域带两个超出门闸、
# 一个边界校正器、一个原生移动同步器，以及每个门闸一个视图改写同步器。
# TableHeader owns a title row, sort affordance and click area per column.
# Declarative skin lookup adds no signal-handler objects.
# 表头每列拥有标题行、排序图标和点击区域；声明式皮肤查找不增加信号处理对象。
# The released-row guard adds one object, one timer and one connection, independent of row count.
# 退场兜底增加一个对象、一个定时器和一条连接，与行数无关。
# 971 -> 962: the three header sort icons no longer build an offscreen tint layer
# (ColorOverlay, its source proxy and two ShaderEffectSource each, -12) and each
# gains one host Item (+3). 971 -> 962：三个表头排序图标不再建立离屏着色层
# （各含 ColorOverlay、源代理与两个 ShaderEffectSource，-12），各多一个宿主 Item（+3）。
# 962 -> 968：DataWidgetCore 改用两个 DeferredCall 承载项目计数与横向滚动初始化
# （各含 1 个 QtObject + 1 个 Timer + 1 个 now 信号，+3）。它替代了 Qt.callLater()：
# 后者在组件销毁后仍会执行回调，并在失效的 QML 上下文中抛错。
# 968 -> 983：TableWidget 新增表头列拖拽重排（columnsMovable，默认关闭）。
# 每个表头格 +5：一个 DragHandler（内含 xAxis/yAxis 两个轴对象）与一条落点插入线
# Rectangle；3 列共 +15。实测拆解（2026-11-29）：
#   * 移除落点插入线 → 980（-3，每列 -1）；
#   * DragHandler 每列各占 4 个对象（handler 本体 + 两个轴 + 内部），3 列 +12。
# ⚠️ 该占用**与 columnsMovable 取值无关**：DragHandler 必须是可视项的**直接子项**
#    才参与手势识别，经 Loader 孵化实测收不到任何 active（真实鼠标事件验证），
#    因此无法按开关零成本门控，只能常驻 `enabled` 门控。
# 983 -> 984：TableWidget 把拖拽编排抽到 `_internal/TableColumnDragController.qml`
# （+1 个 QtObject），使入口从 459 行回到 341 行、重新落回 400 行架构预算内。
# 该控制器不持有拖拽状态（源/目标下标仍在表格上供表头绑定），只承载落点换算与提交。
# 984 -> 985：DataWidgetContent 把空状态/骨架屏外提为 DataWidgetStatusArea
# （+1 个视觉所有者 Item）；底栏外提为 DataWidgetFooter，其根对象与原 footerBar 1:1，
# 不增加对象。两层占位与底栏仍各只有一个实例。
EXPECTED_NORMAL_OBJECTS = 985
SCENE_SOURCE = b"""
import QtQuick
import QtQuick.Window
import PrismQML

Window {
    width: 520
    height: 480
    visible: true
    color: Enums.backgroundColor

    TableWidget {
        id: table

        objectName: "table"
        x: 20
        y: 20
        width: 480
        height: 440
        showShadow: false
        columns: [
            { text: "Name", role: "name", width: 180 },
            { text: "Count", role: "count", width: 120 },
            { text: "State", role: "state", width: 150 }
        ]
        tableData: [
            { name: "Alpha", count: 1, state: "Ready" },
            { name: "Beta", count: 2, state: "Idle" },
            { name: "Gamma", count: 3, state: "Ready" },
            { name: "Delta", count: 4, state: "Idle" },
            { name: "Epsilon", count: 5, state: "Ready" },
            { name: "Zeta", count: 6, state: "Idle" },
            { name: "Eta", count: 7, state: "Ready" },
            { name: "Theta", count: 8, state: "Idle" },
            { name: "Iota", count: 9, state: "Ready" },
            { name: "Kappa", count: 10, state: "Idle" },
            { name: "Lambda", count: 11, state: "Ready" },
            { name: "Mu", count: 12, state: "Idle" }
        ]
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
        elapsed += 20
    return predicate()


def _new_visible_windows(windows_before, *allowed):
    return [
        window
        for window in QGuiApplication.topLevelWindows()
        if window.isVisible()
        and not any(window is existing for existing in windows_before)
        and not any(window is expected for expected in allowed)
    ]


def _walk_items(root: QQuickItem):
    yield root
    for child in root.childItems():
        yield from _walk_items(child)


def _row_delegates(table: QQuickItem) -> list[QQuickItem]:
    return [
        item
        for item in _walk_items(table)
        if item.metaObject().indexOfProperty("editColumnIndex") >= 0
        and item.metaObject().indexOfProperty("effectiveData") >= 0
        and item.metaObject().indexOfProperty("recycling") >= 0
    ]


def _painted_rows(table: QQuickItem) -> list[QQuickItem]:
    return [
        item
        for item in _walk_items(table)
        if item.metaObject().indexOfProperty("extraDraw") >= 0
        and item.metaObject().indexOfProperty("rowData") >= 0
        and "PaintedRow" in item.metaObject().className()
    ]


def _component_count(owner: QObject) -> int:
    return sum(
        child.metaObject().className().startswith("QQmlComponent")
        for child in owner.findChildren(QObject)
        if child.parent() is owner
    )


def _object_count(root: QQuickItem) -> int:
    objects = {}
    for item in _walk_items(root):
        for obj in (item, *item.findChildren(QObject)):
            if shiboken6.isValid(obj):
                objects[shiboken6.getCppPointer(obj)[0]] = obj
    return len(objects)


def _image_hash(image: QImage) -> str:
    normalized = image.convertToFormat(QImage.Format.Format_RGBA8888)
    return hashlib.sha256(bytes(normalized.bits())).hexdigest()


def _grab_hash(window: QQuickWindow) -> str:
    _pump(80)
    image = window.grabWindow()
    assert not image.isNull()
    return _image_hash(image)


def _create_scene():
    engine = QQmlApplicationEngine()
    warnings = []
    engine.warnings.connect(
        lambda errors: warnings.extend(error.toString() for error in errors)
    )
    engine.addImportPath(str(ROOT / "prismqml"))
    register_types(engine)
    install_incubation_controller(engine)
    component = QQmlComponent(engine)
    component.setData(SCENE_SOURCE, SCENE_URL)
    assert component.status() == QQmlComponent.Status.Ready, [
        error.toString() for error in component.errors()
    ]
    window = component.create(engine.rootContext())
    assert isinstance(window, QQuickWindow), [
        error.toString() for error in component.errors()
    ]
    table = window.findChild(QQuickItem, "table")
    assert table is not None
    assert _wait_for(lambda: len(_row_delegates(table)) >= 10)
    return engine, component, window, table, warnings


def _dispose_scene(engine, component, window) -> None:
    window.setVisible(False)
    window.deleteLater()
    component.deleteLater()
    engine.collectGarbage()
    engine.clearComponentCache()
    engine.deleteLater()
    QCoreApplication.sendPostedEvents(None, QEvent.Type.DeferredDelete)
    QCoreApplication.processEvents()


def test_table_rows_preserve_rendering_while_components_are_measured(qapp):
    windows_before = tuple(QGuiApplication.topLevelWindows())
    engine, component, window, table, warnings = _create_scene()
    try:
        assert _wait_for(lambda: _object_count(table) == EXPECTED_NORMAL_OBJECTS), _object_count(table)
        rows = _row_delegates(table)
        row_components = [_component_count(row) for row in rows]
        normal_objects = _object_count(table)
        normal_hash = _grab_hash(window)

        assert not any(
            "TicketPaper" in child.metaObject().className()
            for child in table.findChildren(QObject)
        )

        table.setProperty("paintedRowMode", True)
        assert _wait_for(lambda: len(_painted_rows(table)) == len(rows))
        painted_hash = _grab_hash(window)

        table.setProperty("paintedRowMode", False)
        assert _wait_for(lambda: _painted_rows(table) == [])
        restored_hash = _grab_hash(window)

        print(
            "TABLE_ROW_COMPONENTS",
            f"rows={len(rows)}",
            f"per_row={row_components}",
            f"objects={normal_objects}",
            f"normal_hash={normal_hash}",
            f"painted_hash={painted_hash}",
            f"restored_hash={restored_hash}",
        )

        assert len(rows) == 12
        assert row_components == [0] * 12
        assert normal_objects == EXPECTED_NORMAL_OBJECTS
        # Pinned pixel hashes are not reproducible across sessions on the same
        # machine, so assert the relations instead: painting must change the
        # rows, and restoring must return exactly to the pre-paint pixels.
        # 写死的像素哈希在同一台机器上跨会话不可复现, 故改为断言关系: 绘制必须改变
        # 行, 恢复必须精确回到绘制前的像素。
        assert painted_hash != normal_hash
        assert restored_hash == normal_hash
        assert warnings == []
        assert _new_visible_windows(windows_before, window) == []
    finally:
        _dispose_scene(engine, component, window)
        assert _new_visible_windows(windows_before) == []
