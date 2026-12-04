# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Selection controls are controlled. 选择类控件为受控型。

用户点击、拖拽只发请求信号，控件内部任何点击路径都不写 ``currentIndex``
（FilterBar 也不写 ``selectedIndices``）；名字里带 ``Changed`` 的信号是状态
变化通知，只要属性值真的变了就发，不管是谁改的。

Click and drag only emit request signals; no click path writes ``currentIndex``
(FilterBar never writes ``selectedIndices`` either). The ``*Changed`` signals are
state notifications: they fire whenever the value really changes, no matter who
changed it.
"""

from pathlib import Path

from PySide6.QtCore import (
    QCoreApplication,
    QEvent,
    QEventLoop,
    QPoint,
    QPointF,
    QTimer,
    Qt,
    QUrl,
)
from PySide6.QtQml import QQmlApplicationEngine, QQmlComponent
from PySide6.QtQuick import QQuickItem, QQuickWindow
from PySide6.QtTest import QTest

from prismqml import configure_qml_environment, register_types


ROOT = Path(__file__).resolve().parents[2]
# setData() only uses this as the component URL base; no file is read from it.
# setData() 只把它当组件 URL 基准, 不会去读这个文件。
SCENE_URL = QUrl.fromLocalFile(str(Path(__file__).resolve().parent / "selection-controlled.qml"))


def _pump(milliseconds: int = 12) -> None:
    loop = QEventLoop()
    QTimer.singleShot(milliseconds, loop.quit)
    loop.exec()


def _create_scene(qapp, source: str):
    configure_qml_environment()
    engine = QQmlApplicationEngine()
    warnings: list[str] = []
    engine.warnings.connect(
        lambda errors: warnings.extend(error.toString() for error in errors)
    )
    register_types(engine)
    component = QQmlComponent(engine)
    component.setData(source.encode("utf-8"), SCENE_URL)
    for _ in range(50):
        if component.status() != QQmlComponent.Status.Loading:
            break
        _pump(20)
    assert component.status() == QQmlComponent.Status.Ready, [
        error.toString() for error in component.errors()
    ]
    window = QQuickWindow()
    window.resize(1000, 700)
    root = component.create()
    assert isinstance(root, QQuickItem), [
        error.toString() for error in component.errors()
    ]
    root.setParentItem(window.contentItem())
    root.setSize(window.size())
    window.show()
    _pump(200)
    return engine, component, window, root, warnings


def _dispose_scene(engine, component, window) -> None:
    window.close()
    window.deleteLater()
    component.deleteLater()
    engine.collectGarbage()
    engine.clearComponentCache()
    engine.deleteLater()
    QCoreApplication.sendPostedEvents(None, QEvent.Type.DeferredDelete)
    _pump(20)


def _find(root: QQuickItem, name: str) -> QQuickItem:
    item = root.findChild(QQuickItem, name)
    assert item is not None, f"{name} not found"
    return item


def _delegates(control: QQuickItem, class_prefix: str) -> list[QQuickItem]:
    """Every delegate of the given QML class inside the control's visual tree."""
    found: list[QQuickItem] = []
    pending = [control]
    while pending:
        node = pending.pop(0)
        for child in node.childItems():
            if child.metaObject().className().startswith(class_prefix):
                found.append(child)
            else:
                pending.append(child)
    found.sort(key=lambda item: item.property("index"))
    return found


def _centre_in_window(window: QQuickWindow, item: QQuickItem) -> QPoint:
    scene_pos = item.mapToScene(QPointF(item.width() / 2, item.height() / 2))
    return QPoint(round(scene_pos.x()), round(scene_pos.y()))


def _click(window: QQuickWindow, item: QQuickItem) -> None:
    point = _centre_in_window(window, item)
    QTest.mouseMove(window, point)
    _pump(30)
    QTest.mousePress(
        window, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, point
    )
    _pump(30)
    QTest.mouseRelease(
        window, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, point
    )
    _pump(80)


def _rows(control: QQuickItem, name: str) -> list[list]:
    """Read a QML array-of-arrays property as plain Python lists."""
    value = control.property(name)
    if value is None:
        return []
    raw = value.toVariant() if hasattr(value, "toVariant") else value
    return [list(entry) for entry in raw]


def _flat(control: QQuickItem, name: str) -> list:
    """Read a flat QML array property as a plain Python list."""
    value = control.property(name)
    if value is None:
        return []
    return list(value.toVariant() if hasattr(value, "toVariant") else value)


def test_segmented_selector_pivot_clicks_only_request(qapp):
    """分段 / 选择条 / Pivot：真实点击只发请求，不写 currentIndex。"""
    source = """
import QtQuick
import PrismQML

Item {
    id: root

    width: 960
    height: 620

    Item { id: state; objectName: "state"; property int external: 0 }

    property var clickLog: []
    property var notifyLog: []

    property string segmentedNotifyKey: ""

    SegmentedControl {
        objectName: "segmented"
        x: 20
        y: 20
        width: 360
        height: 40
        items: [
            { key: "alpha", text: "Alpha" },
            { key: "bravo", text: "Bravo" },
            { key: "charlie", text: "Charlie" }
        ]
        currentIndex: state.external
        onItemClicked: (index, byUser) => root.clickLog.push(["segmented", index, byUser])
        onCurrentItemChanged: (key) => root.segmentedNotifyKey = key
    }

    SelectorBar {
        objectName: "selector"
        x: 20
        y: 90
        items: [
            { key: "alpha", text: "Alpha" },
            { key: "bravo", text: "Bravo" },
            { key: "charlie", text: "Charlie" }
        ]
        currentIndex: state.external
        onItemClicked: (index, byUser) => root.clickLog.push(["selector", index, byUser])
        onCurrentItemChanged: (key) => root.notifyLog.push(["selector", key])
    }

    Pivot {
        objectName: "pivot"
        x: 20
        y: 160
        items: [
            { key: "alpha", text: "Alpha" },
            { key: "bravo", text: "Bravo" },
            { key: "charlie", text: "Charlie" }
        ]
        currentIndex: state.external
        onItemClicked: (index, byUser) => root.clickLog.push(["pivot", index, byUser])
        onCurrentItemChanged: (key) => root.notifyLog.push(["pivot", key])
    }
}
"""
    engine, component, window, root, warnings = _create_scene(qapp, source)
    try:
        state = _find(root, "state")
        segmented = _find(root, "segmented")
        selector = _find(root, "selector")
        pivot = _find(root, "pivot")

        # 1) Clicking index 2 requests only: no index write, no notification.
        for control, cells_class in (
            (segmented, "SegmentedItem"),
            (selector, "SelectorBarItem"),
            (pivot, "PivotItem"),
        ):
            cells = _delegates(control, cells_class)
            assert len(cells) == 3, f"{cells_class} count"
            assert control.property("currentIndex") == 0
            _click(window, cells[2])
            assert control.property("currentIndex") == 0, (
                f"{control.objectName()} wrote currentIndex on click"
            )

        log = _rows(root, "clickLog")
        assert ["segmented", 2, True] in log, log
        assert ["selector", 2, True] in log, log
        assert ["pivot", 2, True] in log, log
        assert root.property("segmentedNotifyKey") == "", "通知在点击时发了"
        assert _rows(root, "notifyLog") == []

        # 2) External state drives the index: the inline binding is still alive and
        #    the notification fires for the value change.
        state.setProperty("external", 1)
        _pump(80)
        for control in (segmented, selector, pivot):
            assert control.property("currentIndex") == 1, (
                f"{control.objectName()} lost its inline binding"
            )
        assert root.property("segmentedNotifyKey") == "bravo"
        notify_log = _rows(root, "notifyLog")
        assert ["selector", "bravo"] in notify_log, notify_log
        assert ["pivot", "bravo"] in notify_log, notify_log

        # 3) Clicking the already-selected cell emits nothing (R2).
        before = len(_rows(root, "clickLog"))
        for control, cells_class in (
            (segmented, "SegmentedItem"),
            (selector, "SelectorBarItem"),
            (pivot, "PivotItem"),
        ):
            cells = _delegates(control, cells_class)
            _click(window, cells[1])
        after = len(_rows(root, "clickLog"))
        assert after == before, "点击已选中项仍发了请求信号"

        # 4) Clicking index 0 requests again; the test itself writes the index back
        #    and the indicator settles on cell 0.
        for control, cells_class in (
            (segmented, "SegmentedItem"),
            (selector, "SelectorBarItem"),
            (pivot, "PivotItem"),
        ):
            cells = _delegates(control, cells_class)
            _click(window, cells[0])
            assert control.property("currentIndex") == 1, "宿主未回写前索引就变了"

        final_log = _rows(root, "clickLog")
        assert ["segmented", 0, True] in final_log, final_log
        assert ["selector", 0, True] in final_log, final_log
        assert ["pivot", 0, True] in final_log, final_log

        for control, cells_class in (
            (segmented, "SegmentedItem"),
            (selector, "SelectorBarItem"),
            (pivot, "PivotItem"),
        ):
            control.setProperty("currentIndex", 0)
        _pump(400)
        for control in (segmented, selector, pivot):
            assert control.property("currentIndex") == 0

        assert [w for w in warnings if "currentIndex" in w] == [], warnings
    finally:
        _dispose_scene(engine, component, window)


TAB_SCENE = """
import QtQuick
import PrismQML

Item {
    id: root

    width: 640
    height: 220

    Item { id: state; objectName: "state"; property int external: 0 }

    property int clickedCount: 0
    property int lastClickedIndex: -1
    property int reorderedFrom: -2
    property int reorderedTo: -2
    property int reorderCount: 0
    property var changedLog: []

    __CONTROL__ {
        objectName: "tabs"
        x: 20
        y: 20
        width: 420
        movable: true
        tabs: ["Alpha", "Bravo", "Charlie"]
        currentIndex: state.external
        onTabClicked: (index) => {
            root.clickedCount++
            root.lastClickedIndex = index
        }
        onCurrentChanged: (index) => root.changedLog.push(index)
        onTabsReordered: (from, to) => {
            root.reorderCount++
            root.reorderedFrom = from
            root.reorderedTo = to
            var next = tabs.slice()
            next.splice(to, 0, next.splice(from, 1)[0])
            tabs = next
        }
    }
}
"""


def _tab_delegates(control: QQuickItem) -> list[QQuickItem]:
    found: list[QQuickItem] = []
    pending = [control]
    while pending:
        node = pending.pop(0)
        for child in node.childItems():
            if child.metaObject().className().startswith("TabItem"):
                found.append(child)
            else:
                pending.append(child)
    found.sort(key=lambda item: item.property("index"))
    return found


def _drag_tab(window: QQuickWindow, first: QQuickItem, second: QQuickItem) -> None:
    """Drag the first tab onto the second one (same sequence as the drag regression)."""
    start = first.mapToItem(window.contentItem(), QPointF(first.width() / 2, first.height() / 2))
    end = second.mapToItem(window.contentItem(), QPointF(second.width() / 2, second.height() / 2))
    start_point = QPoint(round(start.x()), round(start.y()))
    end_point = QPoint(round(end.x()), round(end.y()))
    middle_point = QPoint(
        round((start.x() + end.x()) / 2), round((start.y() + end.y()) / 2)
    )
    QTest.mouseMove(window, start_point)
    QTest.mousePress(
        window, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, start_point
    )
    QTest.mouseMove(window, middle_point, 10)
    QTest.mouseMove(window, end_point, 10)
    QTest.mouseRelease(
        window, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, end_point
    )
    _pump(200)


def test_tab_bar_click_and_drag_only_request(qapp):
    """独立 TabBar：点击与拖拽松手都只发信号，不写 currentIndex。"""
    engine, component, window, root, warnings = _create_scene(
        qapp, TAB_SCENE.replace("__CONTROL__", "TabBar")
    )
    try:
        state = _find(root, "state")
        tabs = _find(root, "tabs")
        cells = _tab_delegates(tabs)
        assert len(cells) == 3, "TabItem count"

        # 1) Clicking the third tab requests only.
        _click(window, cells[2])
        assert root.property("clickedCount") == 1
        assert root.property("lastClickedIndex") == 2
        assert tabs.property("currentIndex") == 0, "点击写了 currentIndex"
        assert _flat(root, "changedLog") == [], "currentChanged 在点击时发了"

        # 2) External state drives the index and notifies.
        state.setProperty("external", 2)
        _pump(120)
        assert tabs.property("currentIndex") == 2, "内联绑定被点击打断"
        assert _flat(root, "changedLog") == [2]

        # 3) Drag reorders to position 1; the index stays at 2.
        cells = _tab_delegates(tabs)
        _drag_tab(window, cells[0], cells[1])
        assert root.property("reorderCount") == 1, "拖拽未上报重排"
        assert root.property("reorderedFrom") == 0
        assert root.property("reorderedTo") == 1
        assert tabs.property("currentIndex") == 2, "拖拽写了 currentIndex"

        assert [w for w in warnings if "currentIndex" in w] == [], warnings
    finally:
        _dispose_scene(engine, component, window)


def test_tab_widget_still_selects_on_click_and_drag(qapp):
    """TabWidget 是唯一例外：点击与拖拽后由它自己写 currentIndex。"""
    engine, component, window, root, warnings = _create_scene(
        qapp, TAB_SCENE.replace("__CONTROL__", "TabWidget")
    )
    try:
        tabs = _find(root, "tabs")
        cells = _tab_delegates(tabs)
        assert len(cells) == 3, "TabItem count"

        # 1) A real click selects the tab and notifies.
        _click(window, cells[2])
        _pump(80)
        assert tabs.property("currentIndex") == 2, "TabWidget 点击后未选中"
        assert root.property("lastClickedIndex") == 2
        assert 2 in _flat(root, "changedLog"), _flat(root, "changedLog")

        # 2) Drag reorders the model and TabWidget moves the selection to the drop.
        cells = _tab_delegates(tabs)
        _drag_tab(window, cells[0], cells[1])
        assert root.property("reorderCount") == 1, "拖拽未上报重排"
        assert tabs.property("currentIndex") == 1, "TabWidget 拖拽后未选中落点"

        assert [w for w in warnings if "currentIndex" in w] == [], warnings
    finally:
        _dispose_scene(engine, component, window)


FILTER_SCENE = """
import QtQuick
import PrismQML

Item {
    id: root

    width: 760
    height: 260

    Item { id: state; objectName: "state"; property int single: 0; property var multi: [0] }

    property var clickLog: []
    property var indexLog: []
    property var selectionLog: []
    property var requestLog: []

    // Clearing the selection through the same property the host would write.
    // 用宿主会写的那条属性清空选中集。
    property bool nullRequest: false
    onNullRequestChanged: if (nullRequest) state.multi = null

    FilterBarCore {
        objectName: "exclusive"
        x: 40
        y: 40
        items: ["All", "Home", {"icon": "Image", "text": "Pictures"}]
        currentIndex: state.single
        onItemClicked: (index) => root.clickLog.push(index)
        onIndexChanged: (index) => root.indexLog.push(index)
    }

    FilterBarCore {
        objectName: "multi"
        x: 40
        y: 120
        exclusive: false
        items: ["All", {"icon": "Image", "text": "Pictures"}, "Web"]
        selectedIndices: state.multi
        onItemClicked: (index) => root.clickLog.push(1000 + index)
        onSelectionRequested: (indices) => root.requestLog.push(indices)
        onSelectionChanged: (indices) => root.selectionLog.push(indices)
    }
}
"""


def test_filter_bar_clicks_only_request(qapp):
    """FilterBar：单选与多选点击都只发请求，变化通知随属性值发出。"""
    engine, component, window, root, warnings = _create_scene(qapp, FILTER_SCENE)
    try:
        state = _find(root, "state")
        exclusive = _find(root, "exclusive")
        multi = _find(root, "multi")

        exclusive_cells = _filter_cells(exclusive)
        multi_cells = _filter_cells(multi)
        assert len(exclusive_cells) == 3, "单选委托数量"
        assert len(multi_cells) == 3, "多选委托数量"

        # 1) Single-select click requests only, and repeats on the same cell.
        _click(window, exclusive_cells[2])
        assert exclusive.property("currentIndex") == 0, "单选点击写了 currentIndex"
        assert _flat(root, "indexLog") == [], "indexChanged 在点击时发了"

        _click(window, exclusive_cells[2])
        assert _flat(root, "clickLog") == [2, 2], "单选重复点击未重复请求"

        # 2) External state drives the single selection and notifies.
        state.setProperty("single", 2)
        _pump(120)
        assert exclusive.property("currentIndex") == 2, "内联绑定被点击打断"
        assert _flat(root, "indexLog") == [2], _flat(root, "indexLog")

        # 3) Multi-select click requests the toggled array, index untouched.
        before_selection = len(_log(root, "selectionLog"))
        _click(window, multi_cells[1])
        assert _variant_list(multi.property("selectedIndices")) == [0], (
            "多选点击写了 selectedIndices"
        )
        requests = [list(value) for value in root.property("requestLog").toVariant()]
        assert requests == [[0, 1]], requests
        assert len(_log(root, "selectionLog")) == before_selection, (
            "selectionChanged 在点击时发了"
        )

        # 4) External state drives the multi selection and notifies.
        state.setProperty("multi", [0, 1])
        _pump(120)
        assert _variant_list(multi.property("selectedIndices")) == [0, 1]
        assert _log(root, "selectionLog")[-1] == [0, 1]

        # 5) Assigning null must notify with an empty selection, never with null:
        #    hosts commonly reset the property and listeners index into the payload.
        #    宿主把选中集清成 null 时, 通知必须给空数组而不是 null。
        root.setProperty("nullRequest", True)
        _pump(120)
        assert multi.property("selectedIndices") is None, "场景未把选中集清成 null"
        assert _log(root, "selectionLog")[-1] == [], _log(root, "selectionLog")[-1]

        assert [w for w in warnings if "currentIndex" in w] == [], warnings
    finally:
        _dispose_scene(engine, component, window)


def _filter_cells(control: QQuickItem) -> list[QQuickItem]:
    found: list[QQuickItem] = []
    pending = [control]
    while pending:
        node = pending.pop(0)
        for child in node.childItems():
            if child.metaObject().indexOfProperty("parsedData") >= 0:
                found.append(child)
            else:
                pending.append(child)
    found.sort(key=lambda item: item.property("index"))
    return found


def _variant_list(value) -> list:
    raw = value.toVariant() if hasattr(value, "toVariant") else value
    return list(raw) if raw is not None else []


def _log(control: QQuickItem, name: str) -> list:
    """Read a QML log array as a list of plain Python lists."""
    raw = control.property(name)
    if raw is None:
        return []
    values = raw.toVariant() if hasattr(raw, "toVariant") else raw
    return [list(value) for value in values]


TOGGLE_SCENE = """
import QtQuick
import PrismQML

Item {
    id: root

    width: 320
    height: 420

    Item { id: state; objectName: "state"; property int external: 0 }

    property var clickLog: []

    ToggleNavigationBar {
        objectName: "toggle"
        width: parent.width
        height: parent.height
        model: [
            { text: "Alpha" },
            { text: "Bravo" },
            { text: "Charlie" }
        ]
        currentIndex: state.external
        onItemClicked: (index) => root.clickLog.push(index)
    }
}
"""


def _toggle_rows(control: QQuickItem) -> list[QQuickItem]:
    return [
        item
        for item in _descendants(control)
        if item.metaObject().indexOfProperty("itemText") >= 0
    ]


def _descendants(root: QQuickItem) -> list[QQuickItem]:
    found: list[QQuickItem] = []
    pending = list(root.childItems())
    while pending:
        child = pending.pop()
        found.append(child)
        pending.extend(child.childItems())
    return found


def test_toggle_navigation_bar_click_only_requests(qapp):
    """ToggleNavigationBar：真实点击只发 itemClicked，索引由宿主回写。"""
    engine, component, window, root, warnings = _create_scene(qapp, TOGGLE_SCENE)
    try:
        state = _find(root, "state")
        toggle = _find(root, "toggle")
        rows = _toggle_rows(toggle)
        assert len(rows) == 3, [row.property("itemText") for row in rows]

        by_text = {row.property("itemText"): row for row in rows}
        assert set(by_text) == {"Alpha", "Bravo", "Charlie"}, list(by_text)

        _click(window, by_text["Charlie"])
        _pump(80)
        assert _flat(root, "clickLog") == [2], _flat(root, "clickLog")
        assert toggle.property("currentIndex") == 0, "点击写了 currentIndex"

        state.setProperty("external", 2)
        _pump(120)
        assert toggle.property("currentIndex") == 2, "内联绑定被点击打断"

        assert [w for w in warnings if "currentIndex" in w] == [], warnings
    finally:
        _dispose_scene(engine, component, window)
