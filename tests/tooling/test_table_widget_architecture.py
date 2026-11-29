# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""TableWidget architecture gates. TableWidget 架构门禁。"""

from pathlib import Path


REPO_ROOT = Path(__file__).resolve().parents[2]
TABLE_WIDGET = (
    REPO_ROOT
    / "prismqml"
    / "PrismQML"
    / "controls"
    / "data"
    / "Table"
    / "TableWidget.qml"
)
DATA_CONTROLLER = TABLE_WIDGET.parent / "_internal" / "TableDataController.js"
COLUMN_WIDTH = TABLE_WIDGET.parent / "_internal" / "TableColumnWidth.js"
DRAG_CONTROLLER = TABLE_WIDGET.parent / "_internal" / "TableColumnDragController.qml"
TABLE_CONTENT = TABLE_WIDGET.parent / "_internal" / "TableWidgetContent.qml"
DATA_METHODS = {
    "_isPureJsArray",
    "addRow",
    "clearData",
    "removeRow",
    "getRow",
    "setRowCount",
    "setColumnCount",
    "setHorizontalHeaderLabels",
    "setItem",
    "item",
    "selectedItems",
    "sortItems",
    "setData",
    "setCellWidget",
    "cellWidget",
    "hasCellWidget",
}


def test_table_data_operations_are_delegated_without_qml_objects():
    entry_source = TABLE_WIDGET.read_text(encoding="utf-8")
    controller_source = DATA_CONTROLLER.read_text(encoding="utf-8")

    assert '.pragma library' in controller_source
    assert 'import "_internal/TableDataController.js" as TableDataController' in entry_source
    assert "TableInternal.TableDataController" not in entry_source
    for method in DATA_METHODS:
        assert f"function {method}(" in controller_source
        assert f"TableDataController.{method}(" in entry_source


def test_table_widget_modules_stay_within_architecture_limit():
    for path in (TABLE_WIDGET, DATA_CONTROLLER):
        assert len(path.read_text(encoding="utf-8").splitlines()) < 500


def test_table_widget_keeps_visual_content_modularized():
    entry_source = TABLE_WIDGET.read_text(encoding="utf-8")
    content_source = TABLE_CONTENT.read_text(encoding="utf-8")

    assert len(entry_source.splitlines()) < 400
    assert TABLE_CONTENT.exists()
    assert len(content_source.splitlines()) < 200
    assert 'import "_internal" as TableInternal' in entry_source
    assert "TableInternal.TableWidgetContent {" in entry_source
    assert "required property var table" in content_source
    assert "property alias paintedRowComponent: paintedRowComponent" in content_source
    assert "property alias contentDelegate: contentDelegateComponent" in content_source
    assert "property alias headerContent: headerContentComponent" in content_source
    assert "property alias defaultTableContextMenuLoader: defaultTableContextMenuLoader" in content_source

    for marker in (
        "TableInternal.TableRowDelegate {",
        "TableInternal.TableHeader {",
        "TableInternal.TableDefaultContextMenu {",
        "PaintedRow {",
        "Paginator {",
        "\n    Loader {",
        "\n    Connections {",
    ):
        assert marker not in entry_source


def test_table_column_width_and_drag_stay_in_internal_owners():
    """Width resolution and drag orchestration must stay out of the entry.

    列宽解析与拖拽编排必须留在 _internal 所有者中。

    表头拖动（b3e0627f）把 TableWidget 推到 459 行、超出 400 行预算。两处逻辑已按所有者拆出：
    列宽纯计算进 `TableColumnWidth.js`，拖拽编排进 `TableColumnDragController.qml`，入口只保留
    委托。这里锁定拆分结果，避免实现再次堆回入口。
    """
    entry_source = TABLE_WIDGET.read_text(encoding="utf-8")
    width_source = COLUMN_WIDTH.read_text(encoding="utf-8")
    drag_source = DRAG_CONTROLLER.read_text(encoding="utf-8")

    # 子模块存在且各自在自己预算内  Helpers exist within their own budgets.
    assert COLUMN_WIDTH.exists() and DRAG_CONTROLLER.exists()
    assert len(width_source.splitlines()) < 300
    assert len(drag_source.splitlines()) < 120
    assert ".pragma library" in width_source

    # 入口只做委托，不得再持有实现  Entry only delegates.
    assert 'import "_internal/TableColumnWidth.js" as TableColumnWidth' in entry_source
    assert "TableColumnWidth.computeColumnWidths(" in entry_source
    assert "required property var host" in drag_source
    assert "TableInternal.TableColumnDragController {" in entry_source
    assert "columnDragController.begin(" in entry_source
    assert "columnDragController.finish(" in entry_source

    # 纯计算标记不得回到入口  Pure-computation markers must not return.
    for token in (
        "JSON.stringify(v)",
        "widthSampleSize",
        "charCodeAt(hi)",
    ):
        assert token not in entry_source, f"列宽计算不得回到入口: {token}"
        assert token in width_source

    # 落点换算循环不得回到入口  Landing-index loop must not return.
    for token in ("cursorX", "activeTranslation"):
        assert token not in entry_source, f"拖拽落点换算不得回到入口: {token}"
    assert "cursorX" in drag_source
