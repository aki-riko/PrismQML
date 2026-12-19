# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

"""Grouped navigation runtime probe. 分组导航运行时探针。"""

import sys
from pathlib import Path

from _test_process_bootstrap import configure_qml_test_process

configure_qml_test_process()

from PySide6.QtCore import QEventLoop, QTimer, QUrl  # noqa: E402
from PySide6.QtGui import QGuiApplication  # noqa: E402
from PySide6.QtQml import QQmlApplicationEngine, QQmlComponent  # noqa: E402
from PySide6.QtQuick import QQuickItem, QQuickWindow  # noqa: E402

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from prismqml import configure_qml_environment, register_types  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]

SCENE = b"""
import QtQuick
import QtQuick.Window
import PrismQML

Window {
    id: win
    width: 420
    height: 600
    visible: false

    property alias viewCurrentIndex: view.currentIndex
    property alias viewExpandedGroups: view._expandedGroups

    function rowGeometry() {
        var out = []
        for (var i = 0; i < view.itemCount; i++) {
            var item = view.itemAt(i)
            if (!item) { out.push({"missing": i}); continue }
            out.push({
                "index": i,
                "text": item.text,
                "visible": item.visible,
                "y": item.y,
                "depth": item.depth,
                "hasChildren": item.hasChildren,
                "expanded": item.expanded
            })
        }
        return out
    }

    function toggleGroupAt(index) {
        view.toggleGroup(index)
    }

    function rowCount() { return view.itemCount }

    NavigationView {
        id: view
        anchors.fill: parent
        defaultGroupsExpanded: false
        showReturnButton: false
        indicatorAnimationEnabled: false
        model: [
            {"text": "Home"},
            {"text": "Group A", "icon": ""},
            {"text": "Child A1", "parent": "Group A"},
            {"text": "Child A2", "parent": "Group A"},
            {"text": "Group B"},
            {"text": "Child B1", "parent": "Group B"},
            {"text": "Tail"}
        ]
    }
}
"""


def _pump(ms=30):
    loop = QEventLoop()
    QTimer.singleShot(ms, loop.quit)
    loop.exec()


def _py(value):
    """Convert a QJSValue result into plain Python data. 把 QJSValue 转成普通 Python 值。"""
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


def _wait_stable(window, reads, label, timeout_ms=2000, settle=3):
    """Wait until a sampled value stops changing.

    Group expand/collapse animates row geometry, so a single immediate read can
    catch rows mid-travel. This polls until the value is stable across several
    consecutive samples before it is asserted on.
    分组展开/收起会让行几何动起来, 立即读一次可能取到移动中的行。这里轮询直到取值在
    连续若干次采样中稳定, 再交给断言。
    """
    previous = None
    stable = 0
    waited = 0
    while waited < timeout_ms:
        current = reads()
        if current == previous:
            stable += 1
            if stable >= settle:
                return current
        else:
            stable = 0
            previous = current
        _pump(20)
        waited += 20
    print(f"WARN not stable: {label} = {previous}")
    return previous


def main() -> int:
    app = QGuiApplication.instance() or QGuiApplication(sys.argv)
    configure_qml_environment()
    engine = QQmlApplicationEngine()
    register_types(engine)
    component = QQmlComponent(engine)
    component.setData(SCENE, QUrl.fromLocalFile(str(ROOT / "tests" / "qml" / "grouped-nav-probe.qml")))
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
        print(("OK  " if ok else "FAIL") + f" {label} = {actual} {detail}")
        if not ok:
            failures.append(label)

    try:
        rows = _py(window.rowGeometry())
        expect("row_count", len(rows), lambda v: v == 7)
        # Collapsed: children must not take visible slots.
        visible_texts = [r["text"] for r in rows if r.get("visible")]
        expect("collapsed_visible", visible_texts, lambda v: v == ["Home", "Group A", "Group B", "Tail"])
        # Collapsed rows must be contiguous: no gaps between the four slots.
        ys = [r["y"] for r in rows if r.get("visible")]
        expect("collapsed_contiguous", ys, lambda v: all(
            v[i + 1] - v[i] == ys[1] - ys[0] for i in range(len(v) - 1)
        ) if len(ys) > 1 else True)
        group_a = [r for r in rows if r["text"] == "Group A"][0]
        expect("group_a_has_children", group_a["hasChildren"], lambda v: v is True)
        expect("group_a_collapsed", group_a["expanded"], lambda v: v is False)

        # Expand Group A through the public toggle path.
        window.toggleGroupAt(1)
        _wait(lambda: any(r.get("text") == "Child A1" and r.get("visible")
                          for r in _py(window.rowGeometry())))
        rows = _py(window.rowGeometry())
        visible_texts = [r["text"] for r in rows if r.get("visible")]
        expect("expanded_visible", visible_texts,
               lambda v: v == ["Home", "Group A", "Child A1", "Child A2", "Group B", "Tail"])
        child = [r for r in rows if r["text"] == "Child A1"][0]
        expect("child_depth", child["depth"], lambda v: v == 1)
        expect("group_a_expanded", [r for r in rows if r["text"] == "Group A"][0]["expanded"],
               lambda v: v is True)
        # Group B stays collapsed while Group A is open.
        expect("group_b_still_collapsed",
               [r for r in rows if r["text"] == "Child B1"][0]["visible"],
               lambda v: v is False)

        # Rows must remain in visual order with no overlap, sampled only after
        # the displacement animation has settled.
        # 行必须保持视觉顺序且不重叠, 且只在位移动画稳定后采样。
        expanded_ys = _wait_stable(
            window,
            lambda: tuple(r["y"] for r in _py(window.rowGeometry()) if r.get("visible")),
            "expanded_ys",
        )
        expect("expanded_ordered", list(expanded_ys),
               lambda v: list(v) == sorted(v) and len(set(v)) == len(v))

        # Collapse again: children must give their slots back.
        window.toggleGroupAt(1)
        _wait(lambda: not any(r.get("text") == "Child A1" and r.get("visible")
                              for r in _py(window.rowGeometry())))
        rows = _py(window.rowGeometry())
        visible_texts = [r["text"] for r in rows if r.get("visible")]
        expect("recollected_visible", visible_texts,
               lambda v: v == ["Home", "Group A", "Group B", "Tail"])
    finally:
        window.close()
        window.deleteLater()
        _pump(50)

    if failures:
        print("\nFAILURES:", ", ".join(failures))
        return 1
    print("\nALL_GROUPED_NAVIGATION_CHECKS_PASSED")
    assert app is QGuiApplication.instance()
    return 0


if __name__ == "__main__":
    sys.exit(main())
