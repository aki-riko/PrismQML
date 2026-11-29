// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

// TableColumnWidth - Column width resolution for TableWidget TableWidget 列宽计算
//
// Split out of TableWidget.qml so the entry stays inside its 400-line architecture budget.
// Everything here is a pure computation over the caller's arguments: no QML objects, no
// bindings, no state. The host passes its current data source and viewport width in.
//
// 从 TableWidget.qml 拆出，使入口保持在其 400 行架构预算内。此处全部是对入参的纯计算：
// 不持有 QML 对象、绑定或状态。宿主把当前数据源与视口宽度传进来。
//
// Width rules 宽度规则:
//  1) col.autoWidth === true, or no explicit width → measure content, clamp to
//     [minWidth, maxWidth]. 自适应内容并钳制到 [minWidth, maxWidth]。
//  2) otherwise col.width < 1 is a viewport ratio, >= 1 is absolute pixels.
//     否则 < 1 视为视口比例，>= 1 视为绝对像素。
//  3) columns without width default to 0.15. 缺省 0.15。
.pragma library

// Default measureWidth: string-cast rowData[role] and estimate by char width.
// 默认 measureWidth: 取 rowData[role] 转字符串，按字符宽度估算。
// CJK (Unicode > 127) counts 14px, ASCII 8px; padding is added by the caller.
// 中文(Unicode > 127) 14px，英文/数字 8px；padding 由调用方统一加。
function defaultMeasureWidth(role) {
    return function(rowData) {
        if (!rowData) return 0;
        var v = rowData[role];
        if (v === undefined || v === null) return 0;
        // Array values (e.g. income/expense lists): estimate by JSON length
        // 数组类型（例如 income/expense [{amount, kind}, ...]）：按 JSON 字符长度估算。
        // This is only a fallback; callers usually supply an explicit measureWidth for money columns.
        // 这只是兜底，业务通常会显式给货币列写 measureWidth。
        var s = (typeof v === "object") ? JSON.stringify(v) : String(v);
        var w = 0;
        for (var k = 0; k < s.length; k++) {
            var ch = s.charCodeAt(k);
            w += ch > 127 ? 14 : 8;
        }
        return w;
    };
}

// Row count available for content sampling 可用于内容采样的行数
function rowCountForMeasure(tableData, hostRowCount) {
    if (!tableData) return 0;
    if (typeof tableData.length === "number") return tableData.length;
    // SqlListModel exposes a count() slot, steadier from QML than rowCount(QModelIndex).
    // SqlListModel 提供 count() slot，比直接调 rowCount(QModelIndex) 在 QML 端更稳。
    if (typeof tableData.count === "function") {
        try { return tableData.count(); } catch (e) {}
    }
    if (typeof tableData.rowCount === "function") {
        try { return tableData.rowCount(); } catch (e) {}
    }
    // Last fallback: the base DataWidgetCore rowCount property.
    // 最后 fallback：走基类 DataWidgetCore 的 rowCount property。
    if (typeof hostRowCount === "number" && hostRowCount > 0) return hostRowCount;
    return 0;
}

// One row for measurement 取一行用于测量
function rowForMeasure(tableData, idx) {
    if (!tableData) return null;
    if (typeof tableData.length === "number") return tableData[idx];
    if (typeof tableData.getRow === "function") return tableData.getRow(idx);
    return null;
}

// Resolve one column's pixel width 解析单列的像素宽度
// measureContext: { autoWidthColumns: [...], viewportWidth, tableData, hostRowCount }
function computeColumnWidth(col, context) {
    if (!col) col = {};
    col = Object.assign({}, col);
    if (typeof col.measureWidth !== "function") {
        col.measureWidth = defaultMeasureWidth(col.role);
    }
    // autoWidth decision: explicit boolean wins; otherwise missing width means auto.
    // autoWidth 决策：显式布尔优先；其余情况缺 width 即走自适应。
    var autoOn;
    if (typeof col.autoWidth === "boolean") {
        autoOn = col.autoWidth;
    } else {
        autoOn = (col.width === undefined || col.width === null);
    }
    if (autoOn) {
        var measure = col.measureWidth;
        var sampleSize = col.widthSampleSize || 100;
        var minW = col.minWidth || 60;
        var maxW = col.maxWidth || 600;
        // autoWidth columns reserve 32px total padding, matching mainstream table libraries.
        // Callers override with col.cellPadding.
        // autoWidth 列默认两侧合计 32px padding（左右各 16，跟主流表格库一致）。
        // 业务可显式 col.cellPadding 覆盖。
        var pad = (typeof col.cellPadding === "number") ? col.cellPadding : 32;
        var count = rowCountForMeasure(context.tableData, context.hostRowCount);
        var n = Math.min(sampleSize, count);
        // Header text width as the minimum baseline so long titles never clip.
        // 算表头文字宽度作为最小基线，列名比内容长时不至于截断。
        var headerText = String(col.text || "");
        var headerW = 0;
        for (var hi = 0; hi < headerText.length; hi++) {
            var hc = headerText.charCodeAt(hi);
            headerW += hc > 127 ? 14 : 8;
        }
        var max = Math.max(0, headerW);
        for (var r = 0; r < n; r++) {
            var rowData = rowForMeasure(context.tableData, r);
            if (!rowData) continue;
            try {
                var px = measure(rowData);
                if (typeof px === "number" && px > max) max = px;
            } catch (e) {
                console.warn("TableColumnWidth: measureWidth threw:", e);
            }
        }
        // Clamp after padding so short columns stay above minW.
        // 加 padding 后再 clamp，避免短内容列下溢到 minW 之下。
        return Math.max(minW, Math.min(max + pad, maxW));
    }
    // Static width: <1 ratio, >=1px, default 0.15.
    // 静态宽度：< 1 比例，>= 1 像素，缺省 0.15。
    var w = col.width || 0.15;
    return w < 1 ? context.viewportWidth * w : w;
}

// Resolve every column, then stretch all-auto layouts to fill the viewport.
// 解析全部列；全自适应时按比例放大铺满视口。
// Stretching only happens when no column pins an explicit width, so columns with a fixed
// width keep their value and DataWidgetCore enables horizontal scrolling instead.
// 只在没有任何列显式指定宽度时才拉伸；固定宽度列保持原值，由 DataWidgetCore 启用横向滚动。
function computeColumnWidths(columns, context) {
    var safeColumns = columns || [];
    var widths = [];
    for (var i = 0; i < safeColumns.length; i++) {
        widths.push(computeColumnWidth(safeColumns[i], context));
    }
    var allAuto = safeColumns.length > 0;
    for (var k = 0; k < safeColumns.length; k++) {
        var c = safeColumns[k] || {};
        var explicitWidth = (c.autoWidth === false)
            || (c.width !== undefined && c.width !== null);
        if (explicitWidth) { allAuto = false; break; }
    }
    if (allAuto && context.hostWidth > 0) {
        var sum = 0;
        for (var s = 0; s < widths.length; s++) sum += widths[s];
        var avail = context.viewportWidth;
        if (sum > 0 && sum < avail) {
            var scale = avail / sum;
            for (var t = 0; t < widths.length; t++) {
                widths[t] = Math.floor(widths[t] * scale);
            }
        }
    }
    return widths;
}
