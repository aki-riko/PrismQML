# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

"""Python addPage(parent=...) to QML group contract. Python 分组参数到 QML 的契约。

This probe proves the grouping data really reaches the window shell and that
the flat page slots keep their existing meaning while groups render as extra
rows.
本探针证明分组数据确实到达窗口外壳, 且分组渲染不改变扁平页面槽位的既有语义。
"""

import sys
import tempfile
from pathlib import Path

from _test_process_bootstrap import configure_qml_test_process

configure_qml_test_process()

from PySide6.QtCore import QEventLoop, QTimer  # noqa: E402
from PySide6.QtGui import QGuiApplication  # noqa: E402
from PySide6.QtQuick import QQuickItem, QQuickWindow  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]


def _pump(ms=20):
    loop = QEventLoop()
    QTimer.singleShot(ms, loop.quit)
    loop.exec()


def _to_py(value):
    """Convert a QJSValue result into plain Python data. 把 QJSValue 转成普通 Python 值。"""
    if hasattr(value, "toVariant"):
        return value.toVariant()
    return value


def _wait(predicate, timeout_ms=4000):
    waited = 0
    while waited < timeout_ms:
        if predicate():
            return True
        _pump(20)
        waited += 20
    return predicate()


def main() -> int:
    from prismqml import Window, WindowType
    from prismqml.python.window import mica_window

    class _UnavailableMicaManager:
        def is_available(self):
            return False

        def __getattr__(self, name):
            return lambda *args, **kwargs: None

    app = QGuiApplication.instance() or QGuiApplication(sys.argv)
    mica_window.get_mica_manager = lambda: _UnavailableMicaManager()

    failures = []

    def expect(label, actual, predicate):
        ok = predicate(actual)
        print(("OK  " if ok else "FAIL") + f" {label} = {actual}")
        if not ok:
            failures.append(label)

    with tempfile.TemporaryDirectory() as temp_dir:
        window = Window(window_type=WindowType.SPLIT)
        window.setWindowTitle("Group contract")
        window.resize(900, 640)
        # A group header plus two children and one plain row: the flat page
        # slots stay 0..3 in insertion order.
        # 一个分组头加两个子项和一个普通项: 扁平页面槽位仍按插入顺序为 0..3。
        window.addPage(None, "Home", "Home")
        window.addPage(None, "Folder", "Group A")
        window.addPage(None, "Page", "Child A1", parent="Group A")
        window.addPage(None, "Page", "Child A2", parent="Group A")
        window.addPage(None, "Settings", "Tail")
        window.show()
        _wait(lambda: getattr(window, "_window", None) is not None)

        try:
            root = window._window
            expect("window_created", root is not None, lambda v: v is not None)

            # The root model is the authoritative contract: one flat entry per
            # page slot, with the group link carried on each entry.
            # 根模型才是权威契约: 每个页面槽位一条扁平项, 分组关系挂在每条上。
            items = _to_py(root.property("navigationItems"))
            expect("model_is_list", items is not None, lambda v: v is not None)
            texts = [item.get("text") for item in items]
            parents = [item.get("parent") or "" for item in items]
            expect("model_texts", texts,
                   lambda v: v == ["Home", "Group A", "Child A1", "Child A2", "Tail"])
            expect("model_parents", parents,
                   lambda v: v == ["", "", "Group A", "Group A", ""])
            # Items must not gain a key: that would change the public currentKey.
            # 顶部项不得带上 key: 否则会改变公开的 currentKey。
            expect("no_key_on_top_items",
                   [("key" in item) for item in items],
                   lambda v: v == [False] * len(items))

            # Wait for the lazy shell, then verify the grouped rows render.
            # 等待懒加载外壳, 然后验证分组行渲染。
            _wait(lambda: root.property("navigationView") is not None, 6000)
            nav = root.property("navigationView")
            expect("navigation_view_bound", nav is not None, lambda v: v is not None)
            if nav is None:
                raise RuntimeError("navigationView never bound")
            expect("nav_model_texts",
                   [item.get("text") for item in _to_py(nav.property("model"))],
                   lambda v: v == ["Home", "Group A", "Child A1", "Child A2", "Tail"])

            # Expanded by default: children occupy slots immediately.
            # 默认展开: 子项一开始就占据显示槽位。
            def visible_slots():
                rows = _to_py(nav.property("_displayRows"))
                return [r.get("text") for r in rows
                        if r.get("visible") is not False] if rows else []

            _wait(lambda: len(visible_slots()) == 5)
            expect("expanded_slots_by_default", visible_slots(),
                   lambda v: v == ["Home", "Group A", "Child A1", "Child A2", "Tail"])
            expect("default_groups_expanded", window.is_default_groups_expanded(),
                   lambda v: v is True)

            # Toggle through the public path and confirm the children collapse.
            # 通过公开切换收起, 确认子项让出槽位。
            nav_toggle = nav.metaObject().indexOfMethod("toggleGroup(QVariant)")
            expect("toggle_group_exposed", nav_toggle >= 0, lambda v: v >= 0)
            if nav_toggle >= 0:
                from PySide6.QtCore import QMetaObject, Q_ARG

                QMetaObject.invokeMethod(nav, "toggleGroup", Q_ARG("QVariant", 1))
                _wait(lambda: "Child A1" not in visible_slots())
                expect("collapsed_slots", visible_slots(),
                       lambda v: v == ["Home", "Group A", "Tail"])
                QMetaObject.invokeMethod(nav, "toggleGroup", Q_ARG("QVariant", 1))
                _wait(lambda: "Child A1" in visible_slots())
                expect("expanded_slots", visible_slots(),
                       lambda v: v == ["Home", "Group A", "Child A1", "Child A2", "Tail"])

            # Page containers must stay one per navigation item.
            # 页面容器必须仍与导航项一一对应。
            containers = [root.findChild(QQuickItem, f"page_{i}") for i in range(5)]
            expect("page_slots", sum(1 for c in containers if c is not None),
                   lambda v: v == 5)
        finally:
            window.close()
            _pump(60)

    if failures:
        print("\nFAILURES:", ", ".join(failures))
        return 1
    print("\nALL_PYTHON_GROUP_CONTRACT_CHECKS_PASSED")
    assert app is QGuiApplication.instance()
    return 0


if __name__ == "__main__":
    sys.exit(main())
