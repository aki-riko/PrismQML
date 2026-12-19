// NavigationTree - Flat model to display rows for grouped navigation
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

.pragma library

// NavigationTree - Pure helpers for grouped navigation rows 分组导航行纯逻辑
//
// The model stays a flat list whose index is the page slot. Group links ride on
// each item's `parent` field (the parent item's text). Display rows are a
// derived view: a flat list renders exactly the model itself, so layouts and
// page indices keep their existing meaning.
// 模型始终保持扁平, 下标即页面槽位。分组关系挂在每项的 `parent` 字段(父项文本)上。
// 显示行是派生的视图: 没有分组时渲染结果与模型完全一致, 布局与页面索引语义不变。

var MAX_DEPTH = 3

function safeList(items) {
    if (items === null || items === undefined) return []
    return typeof items.length === "number" ? items : []
}

function isVisible(item) {
    return !!item && item.visible !== false
}

function parentOf(item) {
    if (!item || item.parent === null || item.parent === undefined) return ""
    return String(item.parent)
}

function textOf(item) {
    if (!item || item.text === null || item.text === undefined) return ""
    return String(item.text)
}

// Build parentText -> [modelIndex] map 构建父文本到子模型下标列表的映射
function childMap(items) {
    var list = safeList(items)
    var map = {}
    for (var index = 0; index < list.length; index++) {
        var parent = parentOf(list[index])
        if (parent === "") continue
        if (!map[parent]) map[parent] = []
        map[parent].push(index)
    }
    return map
}

// Model indices that are grouped under `text` 归属到 text 之下的模型下标
function childrenOf(items, text, map) {
    var index = map || childMap(items)
    return index[String(text)] || []
}

// Whether the item owns any child 判断该项是否有子项
function hasChildren(items, item) {
    return parentOf(item) !== "" ? false : childrenOf(items, textOf(item)).length > 0
}

// Resolve the parent item for a text, ignoring visibility. A group header may
// itself be a child, so this must search every item, not just top-level ones.
// Group ownership must also not depend on visibility, otherwise a hidden header
// silently drops its children out of the navigation. An empty target never
// resolves: null entries stringify to "" and must not act as parents.
// 按文本解析父项, 不因父项隐藏或父项自身也是子项而失效; 分组头本身可以嵌套。
// 空文本永不解析: null 条目会字符串化成空串, 不能让它冒充父项。
function parentItemOf(items, text) {
    var list = safeList(items)
    var target = String(text)
    if (target === "") return null
    for (var index = 0; index < list.length; index++) {
        var item = list[index]
        if (item && textOf(item) === target) return item
    }
    return null
}

// Whether the text names an existing top-level parent item 判断文本是否为现存顶层父项
function isKnownParent(items, text) {
    return parentItemOf(items, text) !== null
}

// An item is a root row when it has no parent, when its parent is missing, or
// when its ancestor chain loops back to itself (a self-reference or a cycle).
// Orphaned, self-referencing and cyclic children stay visible instead of
// disappearing from navigation. The walk visits each item at most once.
// 没有父项、父项不存在、或祖先链绕回自身(自引用或成环)时按根行处理, 避免孤儿项、
// 自引用项与成环项从导航里消失。遍历时每项至多访问一次。
function isRootRow(items, item) {
    var list = safeList(items)
    var parent = parentOf(item)
    if (parent === "") return true
    if (!isKnownParent(list, parent)) return true
    var own = textOf(item)
    var seen = {}
    while (parent !== "" && !seen[parent]) {
        if (parent === own) return true
        seen[parent] = true
        var found = parentItemOf(list, parent)
        if (!found) return false
        parent = parentOf(found)
    }
    // The chain reached a top-level item, or a loop this item is not part of.
    // 祖先链到达顶层项, 或进入一个不含本项的环。
    return false
}

function depthOf(items, item) {
    var list = safeList(items)
    var guard = 0
    var current = item
    var depth = 0
    while (guard < MAX_DEPTH) {
        var parent = parentOf(current)
        if (parent === "") return depth
        var found = parentItemOf(list, parent)
        if (!found) return depth
        current = found
        depth += 1
        guard += 1
    }
    return depth
}

// Whether a group is expanded, falling back to the component default when the
// group has no explicit toggle state.
// 分组是否展开；未显式切换过时回退到组件的默认展开状态。
function groupExpanded(expandedKeys, text, defaultExpanded) {
    var openGroups = expandedKeys || {}
    var key = String(text)
    if (Object.prototype.hasOwnProperty.call(openGroups, key)) {
        return openGroups[key] === true
    }
    return defaultExpanded === true
}

// Build display rows from the flat model and the expanded group set.
// `ancestors` guards the recursion: a cyclic `parent` chain would otherwise
// re-append the same subtree forever.
// 依据扁平模型与展开分组集合构建显示行。ancestors 用于防环, 否则成环的 parent
// 链会无限重复同一子树。
function buildRows(items, expandedKeys, defaultExpanded) {
    var list = safeList(items)
    // Name the input `openGroups` so the per-row booleans below cannot shadow it.
    // 把入参命名为 openGroups, 避免下方每行的布尔值把它覆盖掉。
    var openGroups = expandedKeys || {}
    var defaultOpen = defaultExpanded === true
    var rows = []
    // One shared parent map keeps the whole traversal O(n) instead of O(n^2).
    // The name must not shadow the loop index below.
    // 共用一份父映射, 让整次遍历保持 O(n) 而非 O(n^2)。变量名不能与下方循环下标重名。
    var parentMap = childMap(list)

    function appendChildren(parentText, depth, ancestors) {
        if (depth >= MAX_DEPTH) return
        var childIndices = childrenOf(list, parentText, parentMap)
        for (var i = 0; i < childIndices.length; i++) {
            var modelIndex = childIndices[i]
            var item = list[modelIndex]
            var childText = textOf(item)
            // Skip rows that would re-enter an ancestor or point at themselves, and
            // cycle members, which are already listed as root rows.
            // 跳过会重新进入祖先或指向自身的行, 以及已作为根行列出的成环项。
            if (ancestors[childText] || isRootRow(list, item)) continue
            var ownsChildren = childrenOf(list, childText, parentMap).length > 0
            var isExpanded = ownsChildren
                && groupExpanded(openGroups, childText, defaultOpen)
            rows.push({
                "modelIndex": modelIndex,
                "pageIndex": pageIndexForModelIndex(list, modelIndex),
                "isGroup": isGroupItem(item),
                "depth": depth,
                "hasChildren": ownsChildren,
                "expanded": isExpanded,
                "text": childText,
                "icon": (item && item.icon) || "",
                "parent": parentOf(item),
                "visible": isVisible(item)
            })
            if (isExpanded) {
                var nextAncestors = {}
                for (var key in ancestors) nextAncestors[key] = true
                nextAncestors[childText] = true
                appendChildren(childText, depth + 1, nextAncestors)
            }
        }
    }

    for (var index = 0; index < list.length; index++) {
        var item = list[index]
        if (!isRootRow(list, item)) continue
        var rootText = textOf(item)
        var ownsChildren = childrenOf(list, rootText, parentMap).length > 0
        var expanded = ownsChildren
            && groupExpanded(openGroups, rootText, defaultOpen)
        rows.push({
            "modelIndex": index,
            "pageIndex": pageIndexForModelIndex(list, index),
            "isGroup": isGroupItem(item),
            "depth": 0,
            "hasChildren": ownsChildren,
            "expanded": expanded,
            "text": rootText,
            "icon": (item && item.icon) || "",
            "parent": parentOf(item),
            "visible": isVisible(item)
        })
        if (expanded) {
            var rootAncestors = {}
            rootAncestors[rootText] = true
            appendChildren(rootText, 1, rootAncestors)
        }
    }
    return rows
}

// A group header is a navigation row that owns no page. Marking it lets the
// model carry headers without displacing any page slot.
// 分组头是不持有页面的导航行。显式标记后, 模型可以带表头而不挤动任何页面槽位。
function isGroupItem(item) {
    return !!item && item.isGroup === true
}

// Page index for a model index, or -1 for group rows and unusable input.
// Page indices count only non-group rows, so inserting headers never renumbers
// the pages that already exist.
// 模型下标对应的页面索引; 分组行或非法输入返回 -1。页面索引只统计非分组行,
// 因此插入表头不会重编号任何既有页面。
function pageIndexForModelIndex(items, modelIndex) {
    var list = safeList(items)
    if (modelIndex < 0 || modelIndex >= list.length) return -1
    if (isGroupItem(list[modelIndex])) return -1
    var page = 0
    for (var i = 0; i < modelIndex; i++) {
        if (!isGroupItem(list[i])) page += 1
    }
    return page
}

// Model index for a page index, or -1 when out of range.
// 页面索引对应的模型下标, 越界返回 -1。
function modelIndexForPageIndex(items, pageIndex) {
    var list = safeList(items)
    if (pageIndex < 0) return -1
    var page = 0
    for (var i = 0; i < list.length; i++) {
        if (isGroupItem(list[i])) continue
        if (page === pageIndex) return i
        page += 1
    }
    return -1
}

// Number of page-bearing rows in the model 模型中携带页面的行数
function pageCount(items) {
    var list = safeList(items)
    var count = 0
    for (var i = 0; i < list.length; i++) {
        if (!isGroupItem(list[i])) count += 1
    }
    return count
}

// Page-bearing items in order, so a position equals its page index. Flat hosts
// (the compact icon bar, the bottom tab bar) present exactly these.
// 按序返回携带页面的项, 位置即页面索引。平铺型宿主(紧凑图标栏、底部 Tab 栏)只呈现这些项。
function pageItems(items) {
    var list = safeList(items)
    var result = []
    for (var i = 0; i < list.length; i++) {
        if (!isGroupItem(list[i])) result.push(list[i])
    }
    return result
}

// Model index of the row carrying each page's selection, indexed by page.
// A page inside a collapsed group is carried by its nearest displayed ancestor,
// as in WinUI. A hidden page keeps its own invisible row, so it still shows no
// indicator, exactly as before grouping existed.
// 每个页面的选中由哪一行承载, 以页面索引为下标。折叠分组内的页面由最近的已显示祖先
// 承载(与 WinUI 一致); 隐藏页面保留自身不可见的行, 因此仍不显示指示条, 与分组出现前一致。
function carrierRowMap(items, rows) {
    var list = safeList(items)
    var displayRows = safeList(rows)
    var shown = {}
    for (var r = 0; r < displayRows.length; r++) {
        var row = displayRows[r]
        if (row && row.visible !== false) shown[row.modelIndex] = true
    }
    // Reverse fill so the first item with a text wins, matching parentItemOf.
    // 反向填充, 使同名时第一项胜出, 与 parentItemOf 一致。
    var indexByText = {}
    for (var t = list.length - 1; t >= 0; t--) indexByText[textOf(list[t])] = t
    var map = []
    for (var i = 0; i < list.length; i++) {
        if (!isGroupItem(list[i])) map.push(carrierOf(list, i, shown, indexByText))
    }
    return map
}

// Carrier of one model index; see carrierRowMap. 单个模型下标的承载行, 见 carrierRowMap。
function carrierOf(list, modelIndex, shown, indexByText) {
    if (shown[modelIndex] || !isVisible(list[modelIndex])) return modelIndex
    var current = list[modelIndex]
    // MAX_DEPTH bounds the walk, so a cyclic parent chain cannot loop.
    // MAX_DEPTH 限定步数, 成环的 parent 链不会死循环。
    for (var guard = 0; guard < MAX_DEPTH; guard++) {
        var ancestor = indexByText[parentOf(current)]
        if (parentOf(current) === "" || ancestor === undefined) break
        if (shown[ancestor]) return ancestor
        current = list[ancestor]
    }
    return modelIndex
}

// Whether a model row carries a page's selection, per carrierRowMap. A collapsed
// group header that carries the page therefore draws as selected, as in WinUI.
// 按 carrierRowMap 判断某模型行是否承载该页的选中。承载当前页的折叠分组头因此按
// 选中态绘制, 与 WinUI 一致。
function carriesPage(carriers, pageIndex, modelIndex) {
    var list = safeList(carriers)
    return pageIndex >= 0 && pageIndex < list.length && list[pageIndex] === modelIndex
}

// Model indices that gain a visible display row going from oldRows to newRows
// 从 oldRows 到 newRows 新获得可见显示行的模型下标
function appearingRows(oldRows, newRows) {
    var before = {}
    var previous = safeList(oldRows)
    for (var i = 0; i < previous.length; i++) {
        if (previous[i] && previous[i].visible !== false) before[previous[i].modelIndex] = true
    }
    var result = []
    var next = safeList(newRows)
    for (var j = 0; j < next.length; j++) {
        var row = next[j]
        if (row && row.visible !== false && !before[row.modelIndex]) result.push(row.modelIndex)
    }
    return result
}

// Whether a row shown on both sides of a toggle changes slot. False for a tail
// group: nothing glides, so the reveal must supply the motion itself.
// 开合前后都显示的行里是否有行换了槽位。末尾分组为 false: 没有行滑动, 动感须由显形自己提供。
function shiftsRows(oldRows, newRows) {
    var slots = {}
    var previous = visibleRows(oldRows)
    for (var i = 0; i < previous.length; i++) slots[previous[i].modelIndex] = i
    var next = visibleRows(newRows)
    for (var j = 0; j < next.length; j++) {
        var slot = slots[next[j].modelIndex]
        if (slot !== undefined && slot !== j) return true
    }
    return false
}

// Rows that take part in presentation 参与呈现的显示行
function visibleRows(rows) {
    var list = safeList(rows)
    var result = []
    for (var i = 0; i < list.length; i++) {
        if (list[i] && list[i].visible !== false) result.push(list[i])
    }
    return result
}

// Display row position of a model index, or -1 模型下标对应的显示行位置, 找不到返回 -1
function rowIndexForModel(rows, modelIndex) {
    var list = safeList(rows)
    for (var i = 0; i < list.length; i++) {
        if (list[i] && list[i].modelIndex === modelIndex) return i
    }
    return -1
}

// Display row for a model index, or null 模型下标对应的显示行, 找不到返回 null
function rowForModel(rows, modelIndex) {
    var position = rowIndexForModel(rows, modelIndex)
    return position >= 0 ? safeList(rows)[position] : null
}

// Depth of a model index, or -1 when it holds no display slot
// 模型下标的显示深度, 未占用显示槽位时返回 -1
function depthForModel(rows, modelIndex) {
    var row = rowForModel(rows, modelIndex)
    return row ? row.depth : -1
}

// Whether a model index owns children 模型下标是否拥有子项
function ownsChildrenForModel(rows, modelIndex) {
    var row = rowForModel(rows, modelIndex)
    return row ? row.hasChildren : false
}

// Whether a model index is expanded 模型下标是否处于展开态
function expandedForModel(rows, modelIndex) {
    var row = rowForModel(rows, modelIndex)
    return row ? row.expanded : false
}

// Accumulated y of a model index among visible rows, or 0 when it has no row.
// A hidden row reports the y it would occupy, so the next visible row lands on
// exactly the same spot and hidden entries leave no gap.
// 模型下标在可见行中的累计 y, 没有对应行时返回 0。隐藏行返回它本应占据的 y,
// 使下一可见行恰好落在同一位置, 隐藏项不留空隙。
function rowYForModel(rows, modelIndex, itemHeight, itemSpacing) {
    var list = safeList(rows)
    var y = 0
    for (var i = 0; i < list.length; i++) {
        var row = list[i]
        if (!row) continue
        if (row.modelIndex === modelIndex) return y
        if (row.visible === false) continue
        y += itemHeight + itemSpacing
    }
    return 0
}

// Total height of the visible rows 可见行总高度
function rowsHeight(rows, itemHeight, itemSpacing) {
    var list = safeList(rows)
    var count = 0
    for (var i = 0; i < list.length; i++) {
        if (list[i] && list[i].visible !== false) count += 1
    }
    return count > 0 ? count * itemHeight + (count - 1) * itemSpacing : 0
}

// Toggle a group key in the expanded set, returning a new set.
// Overrides equal to the default are dropped so the model keeps only explicit
// deviations. 在展开集合中切换一个分组键, 返回新集合。与默认状态相同的覆盖会被移除,
// 只保留显式偏离默认值的项。
function toggledGroups(expandedKeys, key, defaultExpanded) {
    var next = {}
    var source = expandedKeys || {}
    var defaultOpen = defaultExpanded === true
    for (var existing in source) {
        if (source[existing] === true || source[existing] === false) {
            next[existing] = source[existing]
        }
    }
    var target = String(key)
    if (target === "") return next
    var nextState = !groupExpanded(source, target, defaultOpen)
    if (nextState === defaultOpen) delete next[target]
    else next[target] = nextState
    return next
}

// Model index of a display row position, or -1 显示行位置对应的模型下标
function modelIndexForRow(rows, rowIndex) {
    var list = safeList(rows)
    if (rowIndex < 0 || rowIndex >= list.length) return -1
    return list[rowIndex] ? list[rowIndex].modelIndex : -1
}

// Ancestor texts of an item, nearest first 某项的祖先文本, 由近及远
function ancestorTexts(items, item, maxDepth) {
    var list = safeList(items)
    var limit = maxDepth === undefined ? MAX_DEPTH : maxDepth
    var result = []
    var current = item
    var guard = 0
    var seen = {}
    while (guard < limit) {
        var parent = parentOf(current)
        if (parent === "") break
        // A self-reference or a cycle would otherwise walk forever.
        // 自引用或成环必须在这里截断, 否则会一直走下去。
        var own = textOf(current)
        if (parent === own || seen[parent]) break
        seen[parent] = true
        var found = parentItemOf(list, parent)
        if (!found) break
        result.push(parent)
        current = found
        guard += 1
    }
    return result
}

// Expanded set that reveals the item, derived from its ancestors 由祖先推导出需展开的集合
function expandedSetFor(items, item) {
    var ancestors = ancestorTexts(items, item)
    var result = {}
    for (var i = 0; i < ancestors.length; i++) result[ancestors[i]] = true
    return result
}
