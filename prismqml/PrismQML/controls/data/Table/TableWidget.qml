// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import "../../.."
import ".."
import "../../menus/"
import "../../navigation/"
import "_internal" as TableInternal
import "_internal/TableDataController.js" as TableDataController
import "_internal/TableColumnWidth.js" as TableColumnWidth
import QtQuick  // After library import: unprefixed native types stay unshadowed 置于库import后:去前缀后保原生类型不被库覆盖

// TableWidget - Fluent style table widget 表格控件
// High performance with direct array model 使用直接数组模型的高性能实现
// QTableWidget API compatible QTableWidget API兼容
DataWidgetCore {
    id: root

    // ==================== Public Props 公开属性 ====================
    property var tableData: []  // Direct array model for performance 直接数组模型提升性能
    property var columns: []  // [{text, width, role}]

    // Centralized render mode: rows collapse into one Canvas paint pass 集中渲染模式 (Phase 4 100B 优化): true 时 delegate 用 PaintedRow,
    // 整行收敛到 1 个 Canvas paint(),quasi-90% 减少 QObject 开销。
    // 触发条件:
    // - 行数 >= 100k 且 delegate 子树 > 5 个 QObject 时强烈推荐
    // - 业务 delegate 不需要每 cell 单独 hover/click 时强烈推荐
    // 限制:
    // - 单 cell hover 反馈消失 (整行 hover 仍可)
    // - 内嵌 widget (CheckBox/ProgressBar 等) 无法在 paint 里渲染,需自定义 paintCallback
    property bool paintedRowMode: false
    // paintedRowMode=true 时由调用方提供自定义绘制逻辑 (例如绘制 income/expense 的小图标)
    // 接口: function(ctx, columns, rowData, width, height) -> void
    property var paintedRowExtra: null

    // Selection 选择
    property int currentRow: -1
    property int currentColumn: -1
    property var selectedRows: []
    property bool selectOnRightClick: false
    property color checkedColor: Enums.accentColor
    property color checkedColorDark: Enums.accentColor

    // Appearance 外观
    property bool showGrid: false
    property bool alternatingRowColors: true
    property bool sortingEnabled: false
    property int sortColumn: -1
    property int sortOrder: 0  // 0=ascending, 1=descending
    property bool borderVisible: true

    // Edit 编辑
    property bool editable: false

    // Column drag reorder 列拖拽重排
    // true 时表头可按住拖动重排列序。引擎**只发信号、不改 `columns`**：消费方的 `columns`
    // 往往是 JS 计算绑定，由引擎直接赋值会静默打断该绑定，此后再不跟随数据更新。
    // 编排逻辑见 _internal/TableColumnDragController.qml。
    property bool columnsMovable: false
    property int columnDragThreshold: 6  // 按下转重排的位移阈值
    // 拖拽源列 / 落点列下标（-1 表示未拖拽），供表头渲染拖拽态
    property int _columnDragSourceIndex: -1
    property int _columnDragTargetIndex: -1
    readonly property bool _columnDragging: _columnDragSourceIndex >= 0

    // Pagination 分页
    property bool showPagination: false
    property int currentPage: 1
    property int totalPages: 1
    property int visiblePages: 5

    // Computed values 计算值
    // 必须用普通 property + Connections 显式跟踪 model.modelReset/rowsInserted/rowsRemoved,
    // 因为 QAbstractListModel.rowCount() 是函数调用,QML binding 不会自动 invalidate
    property int rowCount: _calcRowCount()
    readonly property int columnCount: (_safeColumns || []).length
    readonly property real _columnViewportWidth: listView.width > 0 ? listView.width : root.width
    readonly property Component _paintedRowComponent: contentLayer.paintedRowComponent

    // Context menu 右键菜单
    property bool contextMenuEnabled: false
    property bool defaultContextMenuEnabled: false // System default context menu 系统自带默认上下文菜单

    // Cell widgets 单元格控件存储 {"row_col": QQuickItem}
    property var cellWidgets: ({})

    // Column-width single source of truth 列宽单一真相源
    // 每列实际像素宽度数组, 跟 columns 索引对齐。
    // 计算规则 (按优先级):
    //   1) column.autoWidth === true 且提供 measureWidth(rowData) → 扫前 N 行取 max,
    //      clamp 到 [minWidth, maxWidth]
    //   2) 否则按 column.width: < 1 视为内部视口宽度比例, >= 1 视为绝对像素
    //   3) column.width 缺省时 fallback 0.15
    // delegate / cellItem / contentTotalWidth / dblclick hit-test 全部从这里取,
    // 不再各自重算 (避免漂移)。
    property var _columnPixelWidths: []
    readonly property var _safeColumns:
        columns === null || columns === undefined ? []
        : (typeof columns.length === "number" ? columns : [])

    // ==================== Signals 信号 ====================
    signal pageChanged(int page)
    signal rowClicked(int index, var rowData)
    signal rowDoubleClicked(int index, var rowData)
    signal cellClicked(int row, int column)
    signal cellDoubleClicked(int row, int column)
    signal currentCellChanged(int currentRow, int currentColumn, int previousRow, int previousColumn)
    signal itemSelectionChanged()
    signal sortChanged(int column, int order)
    signal customContextMenuRequested(point pos)  // Context menu signal 右键菜单信号
    // Columns reordered by header drag 表头拖拽重排完成的信号
    // 参数是**列下标**（不是列键）。消费方在这里重排自己的 `columns`；
    // 引擎不代劳，以免打断调用方的计算绑定。
    signal columnsReordered(int from, int to)

    // ==================== Internal Methods 内部方法 ====================
    function _listOrEmpty(value) {
        return value && typeof value.length === "number" ? value : []
    }

    // Column drag reorder orchestration lives in _internal/TableColumnDragController.qml.
    // 列拖拽重排编排见 _internal/TableColumnDragController.qml。
    function _beginColumnDrag(index) { columnDragController.begin(index) }
    function _updateColumnDragTarget(sourceIndex, translationX) {
        columnDragController.updateTarget(sourceIndex, translationX)
    }
    function _finishColumnDrag(commit) { columnDragController.finish(commit) }

    function _calcRowCount() {
        if (!tableData) return 0
        // PySide6 把 list[dict] 转 QVariantList 给 QML, QVariantList 不是 JS Array
        // (Array.isArray 返回 false), 但有 length 属性。先按 length 判, 再 fallback。
        if (typeof tableData.length === 'number') return tableData.length
        if (typeof tableData.rowCount === 'function') return tableData.rowCount()
        if (tableData.count !== undefined) return tableData.count
        return 0
    }

    // Column width resolution lives in _internal/TableColumnWidth.js 列宽计算见子模块
    function _columnWidthContext() {
        return {
            "tableData": tableData,
            "hostRowCount": root.rowCount,
            "hostWidth": root.width,
            "viewportWidth": root._columnViewportWidth
        }
    }

    function _recomputeColumnWidths() {
        // 🔴 必须读 `columns` 本体，**不能**读 `_safeColumns`（2026-11-30 实测）：
        //    `_safeColumns` 是 readonly 绑定，在 `onColumnsChanged` 处理器执行期间
        //    它的绑定**尚未重新求值**，仍指向赋值前的旧数组。用它会算出旧顺序的列宽，
        //    表现为「拖拽后表头文字换了位置，但列宽还停在原来的列上」。
        //    实测证据：处理器里 columns=["Bravo","Charlie","Alpha"] 而
        //    _safeColumns 仍是 ["Alpha","Bravo","Charlie"]。
        _columnPixelWidths = TableColumnWidth.computeColumnWidths(
            _listOrEmpty(columns), _columnWidthContext())
    }

    function _defaultMeasureWidth(role) {
        return TableColumnWidth.defaultMeasureWidth(role)
    }

    function _computeColumnWidth(col) {
        return TableColumnWidth.computeColumnWidth(col, _columnWidthContext())
    }

    function _rowCountForMeasure() {
        return TableColumnWidth.rowCountForMeasure(tableData, root.rowCount)
    }

    function _getRowForMeasure(idx) {
        return TableColumnWidth.rowForMeasure(tableData, idx)
    }

    // Selection and row identity helpers 选择与行身份辅助方法
    function _isRowSelected(row) {
        return selectedRows.indexOf(row) >= 0
    }

    function _selectRow(row) {
        var prevRow = currentRow
        currentRow = row
        selectedRows = [row]
        if (prevRow !== row) {
            currentCellChanged(row, 0, prevRow, 0)
        }
        itemSelectionChanged()
    }

    // ==================== Public Methods 公开方法 ====================
    // Keep the public surface on TableWidget while delegating data state.
    // 保留 TableWidget 公开面，同时委托数据状态处理。
    function _isPureJsArray() { return TableDataController._isPureJsArray(root) }

    function addRow(data) { TableDataController.addRow(root, data) }

    function clearData() { TableDataController.clearData(root) }

    function removeRow(index) { TableDataController.removeRow(root, index) }

    function getRow(index) { return TableDataController.getRow(root, index) }

    function setRowCount(count) { TableDataController.setRowCount(root, count) }

    function setColumnCount(count) { TableDataController.setColumnCount(root, count) }

    function setHorizontalHeaderLabels(labels) {
        TableDataController.setHorizontalHeaderLabels(root, labels)
    }

    function setItem(row, column, value) {
        TableDataController.setItem(root, row, column, value)
    }

    function item(row, column) { return TableDataController.item(root, row, column) }

    function selectedItems() { return TableDataController.selectedItems(root) }

    function clearSelection() {
        selectedRows = []
        currentRow = -1
        currentColumn = -1
        itemSelectionChanged()
    }

    function selectRow(row) {
        if (row >= 0 && row < rowCount) {
            _selectRow(row)
        }
    }

    function setCurrentCell(row, column) {
        if (row >= 0 && row < rowCount) {
            _selectRow(row)
            currentColumn = column
        }
    }

    function currentItem() { return item(currentRow, currentColumn >= 0 ? currentColumn : 0) }
    // Sorting API 排序 API
    function sortItems(column, order) {
        TableDataController.sortItems(root, column, order)
        if (column >= 0 && column < (_safeColumns || []).length) {
            sortColumn = column
            sortOrder = order === 1 ? 1 : 0
            sortChanged(column, sortOrder)
        }
    }
    function toggleSort(column) {
        if (!sortingEnabled || column < 0 || column >= (_safeColumns || []).length) return
        var columnData = _safeColumns[column] || ({})
        if (!columnData.role) return
        var nextOrder = sortColumn === column && sortOrder === 0 ? 1 : 0
        sortItems(column, nextOrder)
    }

    // Scroll API 滚动 API
    function columnWidth(index) { return index >= 0 && index < _columnPixelWidths.length ? _columnPixelWidths[index] : 0 }

    function scrollToTop() { listView.positionViewAtBeginning() }
    function scrollToBottom() { listView.positionViewAtEnd() }
    function scrollToRow(row) {
        if (row >= 0 && row < rowCount)
            listView.positionViewAtIndex(row, ListView.Center)
    }

    // setData convenience API setData 便捷 API
    function setData(data, headers) {
        TableDataController.setData(root, data, headers)
    }

    // Cell widget support 单元格控件支持
    function setCellWidget(row, column, widget) {
        TableDataController.setCellWidget(root, row, column, widget)
    }

    function cellWidget(row, column) {
        return TableDataController.cellWidget(root, row, column)
    }

    function hasCellWidget(row, column) {
        return TableDataController.hasCellWidget(root, row, column)
    }

    function _showDefaultContextMenu(rowIndex, x, y) {
        var menu = contentLayer.defaultTableContextMenuLoader.item
        if (menu) menu.showMenu(rowIndex, x, y)
    }

    function _columnLabel(index) {
        return Translator.tr("column").replace("{index}", index)
    }

    // ==================== Size 尺寸 ====================
    // Base configuration 基类配置
    itemCount: rowCount
    listModel: tableData
    showHeader: (_safeColumns || []).length > 0

    // Total pixel width of all columns (base uses it for h-scroll) 计算所有列的总像素宽度 (基类 DataWidgetCore 据此判断是否启用横向滚动)。
    contentTotalWidth: {
        var total = 0
        for (var i = 0; i < _columnPixelWidths.length; i++) {
            total += _columnPixelWidths[i] || 0
        }
        return Math.abs(total - _columnViewportWidth) <= Math.max(1, Math.abs(_columnViewportWidth)) * Number.EPSILON * _columnPixelWidths.length ? _columnViewportWidth : total
    }

    // Triggers: columns array / data / root width changed 触发条件: columns 数组变 / 数据变 / root 宽度变
    onColumnsChanged: _recomputeColumnWidths()
    onWidthChanged: _recomputeColumnWidths()
    onTableDataChanged: { rowCount = _calcRowCount(); _recomputeColumnWidths() }
    onListModelChanged: _recomputeColumnWidths()

    // Layout override 覆盖内置布局
    // Adjust flickable bottom margin when pagination is shown 当显示分页时，调整滚动区域的底部边距以免被遮挡
    Component.onCompleted: {
        _recomputeColumnWidths()
        if (root.showPagination && typeof listView !== 'undefined') {
            listView.bottomMargin = 50 // Reserve space for pager 为底部分页器预留空间
        }

        // Ensure property exists before watching 确保listView存在再监控
        if (typeof listView !== 'undefined') {
            root.showPaginationChanged.connect(function() {
                listView.bottomMargin = root.showPagination ? 50 : 0
            })
        }
    }

    contentDelegate: contentLayer.contentDelegate
    headerContent: contentLayer.headerContent

    // ==================== Content 内容 ====================
    // Header drag reorder orchestration, kept out of the entry 表头拖拽编排, 不占入口篇幅
    TableInternal.TableColumnDragController {
        id: columnDragController
        host: root
    }

    TableInternal.TableWidgetContent {
        id: contentLayer
        table: root
    }
}
