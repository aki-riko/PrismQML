# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

"""ToggleNavigationBar grouped expansion probe. 切换导航栏分组展开探针。"""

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

SCENE = b"""
import QtQuick
import QtQuick.Window
import PrismQML

Window {
    id: win
    width: 420
    height: 600
    visible: false

    function rowGeometry() {
        var out = []
        for (var i = 0; i < bar.model.length; i++) {
            var item = bar._getItemAt(i)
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

    function toggleGroupAt(index) { bar.toggleGroup(index) }

    function bottomGeometry() {
        var out = []
        // Bottom rows are appended after the top model, so their global index
        // is model.length + local index.
        for (var i = 0; i < bar.bottomItems.length; i++) {
            var item = bar._getItemAt(bar.model.length + i)
            if (!item) { out.push({"text": "<missing>", "height": -1}); continue }
            out.push({"text": item.text, "height": item.height, "y": item.y})
        }
        return out
    }

    ToggleNavigationBar {
        id: bar
        anchors.fill: parent
        defaultGroupsExpanded: false
        model: [
            {"text": "Home"},
            {"text": "Group A"},
            {"text": "Child A1", "parent": "Group A"},
            {"text": "Child A2", "parent": "Group A"},
            {"text": "Tail"}
        ]
        // Bottom rows cover the extracted bottom list; without them that
        // component never instantiates and its context errors stay invisible.
        bottomItems: [
            {"text": "page_5", "key": "page_5", "selectable": true},
            {"text": "User", "selectable": false}
        ]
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


def _wait_stable(window, reads, label, timeout_ms=2000, settle=3):
    """Wait until a sampled value stops changing.

    Group expand/collapse animates row geometry, so an immediate read can catch
    rows mid-travel.
    分组展开/收起会让行几何动起来, 立即读一次可能取到移动中的行。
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
    # Any QML warning is a failure. A ReferenceError like a missing `Enums`
    # import leaves the row looking fine while it silently renders wrong, so a
    # values-only assertion can pass over a broken component.
    # 任何 QML 警告都算失败。缺 import 造成的 ReferenceError 会让行看起来正常却画错,
    # 只断言数值的探针会直接放过这种损坏的组件。
    qml_warnings = []

    def _on_warnings(warnings):
        for warning in warnings:
            qml_warnings.append(warning.toString())

    engine.warnings.connect(_on_warnings)
    register_types(engine)
    component = QQmlComponent(engine)
    component.setData(SCENE, QUrl.fromLocalFile(str(ROOT / "tests" / "qml" / "toggle-group-probe.qml")))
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
        expect("row_count", len(rows), lambda v: v == 5)
        visible_texts = [r["text"] for r in rows if r.get("visible")]
        expect("collapsed_visible", visible_texts,
               lambda v: v == ["Home", "Group A", "Tail"])
        ys = [r["y"] for r in rows if r.get("visible")]
        expect("collapsed_contiguous", ys,
               lambda v: len(v) < 2 or all(
                   abs(v[i + 1] - v[i] - (v[1] - v[0])) < 0.01
                   for i in range(len(v) - 1)))

        window.toggleGroupAt(1)
        _wait(lambda: any(r.get("text") == "Child A1" and r.get("visible")
                          for r in _py(window.rowGeometry())))
        rows = _py(window.rowGeometry())
        visible_texts = [r["text"] for r in rows if r.get("visible")]
        expect("expanded_visible", visible_texts,
               lambda v: v == ["Home", "Group A", "Child A1", "Child A2", "Tail"])
        expect("child_depth",
               [r for r in rows if r["text"] == "Child A1"][0]["depth"],
               lambda v: v == 1)
        # Sampled only after the displacement animation has settled, because
        # expand/collapse animates row geometry.
        # 只在位移动画稳定后采样, 因为展开/收起会让行几何动起来。
        expanded_ys = _wait_stable(
            window,
            lambda: tuple(r["y"] for r in _py(window.rowGeometry()) if r.get("visible")),
            "expanded_ys",
        )
        expect("expanded_ordered", list(expanded_ys),
               lambda v: list(v) == sorted(v) and len(set(v)) == len(v))

        window.toggleGroupAt(1)
        _wait(lambda: not any(r.get("text") == "Child A1" and r.get("visible")
                              for r in _py(window.rowGeometry())))
        rows = _py(window.rowGeometry())
        expect("recollected_visible", [r["text"] for r in rows if r.get("visible")],
               lambda v: v == ["Home", "Group A", "Tail"])

        # The pinned bottom list must actually instantiate and lay out.
        # 固定底部列表必须真正实例化并完成布局。
        bottom = _py(window.bottomGeometry()) or []
        expect("bottom_rows", [r["text"] for r in bottom],
               lambda v: v == ["page_5", "User"])
        expect("bottom_heights_positive", [r["height"] for r in bottom],
               lambda v: bool(v) and all(h > 0 for h in v))
    finally:
        window.close()
        window.deleteLater()
        _pump(50)

    # Warnings are collected last so every component has been instantiated.
    # 最后再检查警告, 确保所有组件都已实例化。
    if qml_warnings:
        print("\nQML_WARNINGS:")
        for line in qml_warnings:
            print(" -", line)
        failures.append("qml_warnings")

    if failures:
        print("\nFAILURES:", ", ".join(failures))
        return 1
    print("\nALL_TOGGLE_GROUP_CHECKS_PASSED")
    assert app is QGuiApplication.instance()
    return 0


if __name__ == "__main__":
    sys.exit(main())
