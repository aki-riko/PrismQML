// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import "NavigationWindowRouting.js" as NavigationWindowRouting
import "../navigation/_internal/NavigationTree.js" as NavigationTree

// NavigationPageHistory - Visited pages behind a window's return button
// NavigationPageHistory - 窗口返回按钮背后的已访问页面记录
//
// Every page switch reaches the window as a currentIndex change (item clicks,
// bottom items, navigateTo), so this records that one property. Going back pops
// the current page and does not record the switch it causes.
// 每一次切页(导航项、底部项、navigateTo)最终都是窗口 currentIndex 的变化, 因此只记录
// 这一个属性。返回时弹出当前页, 由返回引起的切换不再记录。
QtObject {
    id: control

    // ==================== Required Props 必需属性 ====================
    required property var host  // NavigationWindowCore

    // ==================== Readonly State 只读状态 ====================
    readonly property bool canGoBack: _pages.length > 1

    // ==================== Internal Props 内部属性 ====================
    // Visited page slots, oldest first; only the last (current) one may lack a page.
    // 已访问页面槽位, 最早的在前; 只有最后一项(当前页)可能已没有页面。
    property var _pages: []
    property bool _goingBack: false
    property var _slots: []  // Identity of the page in each slot 每个槽位上页面的身份
    // QtObject has no default property, so the watcher is held as a property.
    // QtObject 没有默认属性, 监听器作为属性持有。
    property Connections _watch: Connections {
        function onCurrentIndexChanged() { control._record() }
        function onNavigationItemsChanged() { control._checkModel() }
        function onBottomNavigationItemsChanged() { control._checkModel() }
        target: control.host
    }

    // ==================== Public Methods 公开方法 ====================
    // Return to the previous page that still exists; false when there is none.
    // 返回仍然存在的上一页; 没有上一页时返回 false。
    function goBack() {
        var pages = _pages.slice(0, -1).filter(_hasSlot)
        if (pages.length === 0) return false
        var target = pages[pages.length - 1]
        _pages = pages
        _goingBack = true
        host.currentIndex = target
        _goingBack = false
        // Same request a click sends, so lazy pages load on the way back.
        // 与点击发出同一请求, 返回途中懒加载页也会加载。
        host.currentPageChanged(target)
        return true
    }

    // ==================== Internal Methods 内部方法 ====================
    function _record() {
        if (_goingBack) return
        var page = host.currentIndex
        if (_pages.length > 0 && _pages[_pages.length - 1] === page) return
        // A slot without a page is never kept as a target. 没有页面的槽位不保留为返回目标。
        _pages = _pages.filter(_hasSlot).concat([page])
    }

    function _hasSlot(page) { return _slots[page] !== undefined }

    // A key survives relabelling (language switch); keyless rows fall back to text.
    // key 在改文字(切换语言)后不变; 不带 key 的行退回按文本。
    function _identity(item) { return item && item.key ? "key:" + item.key : "text:" + NavigationTree.textOf(item) }

    // Top page rows take the first slots; a bottom row takes its routed slot if free.
    // 顶部页面行占前面的槽位; 底部行占其路由槽位, 已被顶部行占用时与 findKeyIndex 一样归顶部。
    function _snapshot() {
        var slots = NavigationTree.pageItems(host._safeNavigationItems).map(_identity)
        var bottom = host._safeBottomNavigationItems, sources = NavigationWindowRouting.windowPageSources(host)
        for (var i = 0; i < bottom.length; i++) {
            var slot = NavigationWindowRouting.resolveBottomPageIndex(bottom[i], sources)
            if (slot >= 0 && slots[slot] === undefined) slots[slot] = _identity(bottom[i])
        }
        return slots
    }

    // Entries keep their pages only if the old slots prefix the new; else reset.
    // 只有旧槽位是新槽位的前缀时旧记录才指向同一页面; 插入、删除、重排或页面/分组互换都会重置。
    function _checkModel() {
        var slots = _snapshot()
        var kept = slots.length >= _slots.length
        for (var i = 0; kept && i < _slots.length; i++) kept = slots[i] === _slots[i]
        _slots = slots
        if (!kept) _pages = [host.currentIndex]
    }

    Component.onCompleted: {
        _pages = [host.currentIndex]
        _checkModel()
    }
}
