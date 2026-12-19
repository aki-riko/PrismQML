# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

"""Page-less group headers runtime contract. 分组头不占页面槽位的运行时契约。

Proves the property this feature exists for: inserting a group header into the
navigation model must not renumber any existing page, and page rows must still
route and select correctly.
本探针证明本特性存在的理由: 往导航模型里插分组头, 不能让任何既有页面重新编号,
且页面行仍能正确路由与选中。
"""

import sys
from pathlib import Path

from _test_process_bootstrap import configure_qml_test_process

configure_qml_test_process()

from PySide6.QtCore import QEventLoop, QTimer, QUrl  # noqa: E402
from PySide6.QtGui import QGuiApplication  # noqa: E402
from PySide6.QtQml import QQmlApplicationEngine, QQmlComponent  # noqa: E402
from PySide6.QtQuick import QQuickWindow  # noqa: E402

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from prismqml import configure_qml_environment, register_types  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]

SCENE = """
import QtQuick
import QtQuick.Window
import PrismQML

Window {
    id: win
    width: 420
    height: 600
    visible: false

    property int pageSwitches: 0
    property int lastPageIndex: -1

    function rowGeometry() {
        var out = []
        for (var i = 0; i < view.model.length; i++) {
            var item = view.itemAt(i)
            if (!item) { out.push({"text": "<missing>"}); continue }
            out.push({
                "index": i,
                "text": item.text,
                "visible": item.visible,
                "hasChildren": item.hasChildren,
                "expanded": item.expanded
            })
        }
        return out
    }

    function visibleTexts() {
        var out = []
        var rows = rowGeometry()
        for (var i = 0; i < rows.length; i++) {
            if (rows[i].visible) out.push(rows[i].text)
        }
        return out
    }

    function toggleGroupAt(index) { view.toggleGroup(index) }

    // Drive a row as a user click would: group rows toggle, page rows route.
    // 按用户点击的方式驱动一行: 分组行切换展开, 页面行路由。
    function clickRow(modelIndex) {
        var item = view.itemAt(modelIndex)
        if (!item) return
        var pageIndex = view._pageIndexOf(modelIndex)
        if (pageIndex < 0) view.toggleGroup(modelIndex)
        else view._onItemClicked(pageIndex, false)
    }

    NavigationView {
        id: view
        anchors.fill: parent
        defaultGroupsExpanded: false
        showReturnButton: false
        indicatorAnimationEnabled: false
        // A group header sits in the model but owns no page slot.
        model: [
            {"text": "Basics", "isGroup": true},
            {"text": "Buttons", "parent": "Basics"},
            {"text": "Inputs", "parent": "Basics"},
            {"text": "Settings"}
        ]
        onItemClicked: (index) => {
            win.pageSwitches += 1
            win.lastPageIndex = index
        }
    }
}
"""


def _pump(ms=30):
    loop = QEventLoop()
    QTimer.singleShot(ms, loop.quit)
    loop.exec()


def _py(value):
    if hasattr(value, "toVariant"):
        return value.toVariant()
    return value


def _wait(predicate, timeout_ms=2000):
    waited = 0
    while waited < timeout_ms:
        if predicate():
            return True
        _pump(20)
        waited += 20
    return predicate()


def main() -> int:
    app = QGuiApplication.instance() or QGuiApplication(sys.argv)
    configure_qml_environment()
    engine = QQmlApplicationEngine()
    qml_warnings = []

    def _on_warnings(warnings):
        for warning in warnings:
            qml_warnings.append(warning.toString())

    engine.warnings.connect(_on_warnings)
    register_types(engine)
    component = QQmlComponent(engine)
    component.setData(
        SCENE.encode("utf-8"),
        QUrl.fromLocalFile(str(ROOT / "tests" / "qml" / "page-less-groups-probe.qml")),
    )
    if component.isError():
        print("COMPONENT_ERROR", component.errorString())
        return 1
    window = component.create()
    if not isinstance(window, QQuickWindow):
        print("WINDOW_ERROR", type(window).__name__)
        return 1

    failures = []

    def expect(label, actual, predicate, detail=""):
        ok = predicate(actual)
        print(("OK   " if ok else "FAIL ") + f"{label} = {actual} {detail}")
        if not ok:
            failures.append(label)

    try:
        # Collapsed: only the header and the plain row occupy display slots.
        # 折叠时: 只有表头与普通行占据显示槽位。
        collapsed = _py(window.visibleTexts())
        expect("collapsed_visible", collapsed,
               lambda v: v == ["Basics", "Settings"])

        # Expand through the public toggle.
        window.toggleGroupAt(0)
        _wait(lambda: len(_py(window.visibleTexts())) == 4)
        expanded = _py(window.visibleTexts())
        expect("expanded_visible", expanded,
               lambda v: v == ["Basics", "Buttons", "Inputs", "Settings"])

        # Clicking a page row must report the PAGE SLOT, not the model index.
        # Basics is the header (no slot), so Buttons is page 0 and Settings page 2.
        # 点击页面行必须上报页面槽位而不是模型下标。表头无槽位, 因此 Buttons 为页面 0,
        # Settings 为页面 2。
        rows = _py(window.rowGeometry())
        buttons = [r for r in rows if r["text"] == "Buttons"][0]
        settings = [r for r in rows if r["text"] == "Settings"][0]
        expect("buttons_model_index", buttons["index"], lambda v: v == 1)
        expect("settings_model_index", settings["index"], lambda v: v == 3)
        expect("header_has_children", [r for r in rows if r["text"] == "Basics"][0]["hasChildren"],
               lambda v: v is True)

        # The header is a group row: clicking it must NOT emit a page switch.
        # 表头是分组行: 点击它绝不能发出页面切换。
        window.clickRow(0)
        _pump(60)
        expect("header_click_no_page_switch",
               window.property("pageSwitches"),
               lambda v: v == 0)
        expect("header_click_live_page",
               window.property("lastPageIndex"),
               lambda v: v == -1)

        # Collapse again, then click the page row after the header.
        window.toggleGroupAt(0)
        _wait(lambda: len(_py(window.visibleTexts())) == 2)
        window.clickRow(3)
        _pump(60)
        expect("page_row_click_switches",
               window.property("pageSwitches"),
               lambda v: v == 1)
        expect("page_row_reports_page_slot",
               window.property("lastPageIndex"),
               lambda v: v == 2)
    finally:
        window.close()
        window.deleteLater()
        _pump(50)

    if qml_warnings:
        print("\nQML_WARNINGS:")
        for line in qml_warnings:
            print(" -", line)
        failures.append("qml_warnings")

    if failures:
        print("\nFAILURES:", ", ".join(failures))
        return 1
    print("\nALL_PAGE_LESS_GROUP_CHECKS_PASSED")
    assert app is QGuiApplication.instance()
    return 0


if __name__ == "__main__":
    sys.exit(main())
