// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

.pragma library

.import "NavigationTree.js" as NavigationTree

// NavigationPanelLogic - Pure helpers for navigation panels 导航面板纯逻辑辅助

function isNavigationItemVisible(item) {
    return !!item && item.visible !== false
}

function createItem(key, icon, text, onClick, selectable, selectedIcon, visible) {
    return {
        "key": key,
        "icon": icon || "",
        "text": text || "",
        "selectedIcon": selectedIcon || icon || "",
        "selectable": selectable !== false,
        "visible": visible !== false,
        "onClick": onClick
    }
}

function routeMapFor(items) {
    var routeMap = {}
    for (var index = 0; index < items.length; index++) {
        if (items[index] && items[index].key) {
            routeMap[items[index].key] = index
        }
    }
    return routeMap
}

function indexForKeyOrText(items, key) {
    for (var index = 0; index < items.length; index++) {
        var item = items[index]
        if (item && (item.text === key || item.key === key)) return index
    }
    return -1
}

// Key (or text) of the top row owning a page slot, or "" past the top pages.
// 持有某页面槽位的顶部行的 key(或文本); 越过顶部页面时返回 ""。
function keyForPage(items, pageIndex) {
    var item = items[NavigationTree.modelIndexForPageIndex(items, pageIndex)]
    return item ? (item.key || item.text || "") : ""
}

// Page slot for a key or text, or -1. keyMap holds model rows; a row it lacks
// falls back to a key/text search. A group header owns no slot and yields -1.
// key 或文本对应的页面槽位, 找不到返回 -1。keyMap 存模型行, 其中没有时按 key/文本查找;
// 分组头不持有槽位, 返回 -1。
function pageForKey(items, keyMap, key) {
    var row = typeof keyMap[key] === "number" ? keyMap[key] : indexForKeyOrText(items, key)
    return NavigationTree.pageIndexForModelIndex(items, row)
}

function itemAt(topRepeater, bottomRepeater, modelLength, index) {
    if (!topRepeater) return null

    if (index >= 0 && index < topRepeater.count) {
        return topRepeater.itemAt(index)
    } else if (bottomRepeater) {
        var bottomIndex = index - modelLength
        if (bottomIndex >= 0 && bottomIndex < bottomRepeater.count) {
            return bottomRepeater.itemAt(bottomIndex)
        }
    }
    return null
}

function bottomItemForKey(items, repeater, key) {
    if (!repeater || !key) return null
    for (var index = 0; index < (items || []).length; index++) {
        var item = (items || [])[index]
        if (item && item.key === key) return repeater.itemAt(index)
    }
    return null
}

function bottomIndexForKey(items, key) {
    if (!key) return -1
    for (var index = 0; index < (items || []).length; index++) {
        var item = (items || [])[index]
        if (item && item.key === key) return index
    }
    return -1
}

function itemForKey(items, keyMap, key) {
    var index = keyMap[key]
    if (index !== undefined && index < items.length) return items[index]
    return null
}

function indicatorRect(item, control, indicatorX, indicatorWidth, indicatorHeight) {
    if (!item) return Qt.rect(0, 0, 0, 0)

    var mappedPos = item.mapToItem(control, 0, 0)
    var y = mappedPos.y + (item.height - indicatorHeight) / 2
    return Qt.rect(indicatorX, y, indicatorWidth, indicatorHeight)
}
