// NavigationItemFactory - Build navigation item payloads 构建导航项数据
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

.pragma library

// NavigationItemFactory - Pure payload builders for window navigation rows
// 窗口导航行的纯数据构建器
//
// Kept out of NavigationWindowCore so the shell stays orchestration-only, per
// the modularization rule. Page slots are not decided here: a group header is
// simply marked, and the shells derive page indices from the mark.
// 从 NavigationWindowCore 抽出, 让外壳只保留编排职责。页面槽位不在此决定: 分组头
// 只被打上标记, 外壳据此推导页面索引。

// Page-bearing navigation row 携带页面的导航行
function pageItem(page, icon, text, selectedIcon, parent, isTransparent, visible,
                  fallbackKey) {
    return {
        "icon": icon || "",
        "text": text || "",
        "selectedIcon": selectedIcon || icon || "",
        // `key` keeps the original meaning it had here (text, else page_N) so
        // findKeyIndex/setCurrentItem callers do not change behaviour.
        // key 保持原有含义(文本, 否则 page_N), 使 findKeyIndex 等调用方行为不变。
        "key": text || fallbackKey || "",
        "parent": parent || "",
        // A page row owns a page slot; group headers do not.
        // 页面行持有页面槽位; 分组头不持有。
        "isGroup": false,
        "isTransparent": isTransparent || false,
        "visible": visible !== false
    }
}

// Page-less group header 不持有页面的分组头
function groupItem(icon, text, visible) {
    return {
        "icon": icon || "",
        "text": text || "",
        "selectedIcon": "",
        // A header is never a routing target, so it carries no key at all.
        // 分组头从不是路由目标, 因此不带 key。
        "parent": "",
        "isGroup": true,
        "isTransparent": false,
        "visible": visible !== false
    }
}

// Append an item to the given list, returning the new list copy
// 把一项追加到给定列表, 返回新的列表副本
function appended(items, item) {
    var list = items && typeof items.length === "number" ? items.slice() : []
    list.push(item)
    return list
}
