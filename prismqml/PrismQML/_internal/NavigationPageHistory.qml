// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick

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
    // Visited page indices, oldest first; the last one is the current page.
    // 已访问页面下标, 最早的在前; 最后一项即当前页。
    property var _pages: []
    property bool _goingBack: false
    property int _topCount: 0
    property int _bottomCount: 0
    // QtObject has no default property, so the watcher is held as a property.
    // QtObject 没有默认属性, 监听器作为属性持有。
    property Connections _watch: Connections {
        function onCurrentIndexChanged() { control._record() }
        function onNavigationItemsChanged() { control._checkModel() }
        function onBottomNavigationItemsChanged() { control._checkModel() }
        target: control.host
    }

    // ==================== Public Methods 公开方法 ====================
    // Return to the previous page; false when there is none.
    // 返回上一页; 没有上一页时返回 false。
    function goBack() {
        if (!canGoBack) return false
        var pages = _pages.slice(0, _pages.length - 1)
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
        _pages = _pages.concat([page])
    }

    // Removing an item shifts the page indices after it, so older entries would
    // point at other pages; appending or relabelling keeps them valid.
    // 删除导航项会让其后的页面下标移位, 旧记录会指向别的页面; 追加或改文字则仍然有效。
    function _checkModel() {
        var top = host._safeNavigationItems.length
        var bottom = host._safeBottomNavigationItems.length
        if (top < _topCount || bottom < _bottomCount) _pages = [host.currentIndex]
        _topCount = top
        _bottomCount = bottom
    }

    Component.onCompleted: {
        _pages = [host.currentIndex]
        _checkModel()
    }
}
