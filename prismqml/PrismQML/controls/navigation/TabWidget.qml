// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import "../.."
import "_internal"

// TabWidget - Fluent tabs with independent page content Fluent 标签与独立页面内容
// TabBar owns tab interaction; TabWidget only composes the page area.
// TabBar 负责标签交互，TabWidget 只组合页面区域。
// TabWidget manages its own selection on click and drag; use TabBar directly when
// a fully controlled strip is required.
// TabWidget 自行处理点击与拖拽后的选中；需要完全受控时请直接用 TabBar。
Widget {
    id: control

    // ==================== Public Props 公开属性 ====================
    property alias tabs: tabBar.tabs
    property alias currentIndex: tabBar.currentIndex
    property alias closable: tabBar.closable
    property alias shadowEnabled: tabBar.shadowEnabled
    property alias movable: tabBar.movable
    property alias scrollable: tabBar.scrollable
    property alias showAddButton: tabBar.showAddButton
    property alias detailsEnabled: tabBar.detailsEnabled
    property alias contextMenuEnabled: tabBar.contextMenuEnabled
    property alias tabBarHeight: tabBar.tabBarHeight
    property alias stripWidth: tabBar.stripWidth
    property alias tabContentVerticalPadding: tabBar.tabContentVerticalPadding
    property alias tabWidth: tabBar.tabWidth
    property alias minimumTabWidth: tabBar.minimumTabWidth
    property alias maximumTabWidth: tabBar.maximumTabWidth
    property alias interactionEnabled: tabBar.interactionEnabled
    property alias canCloseTab: tabBar.canCloseTab
    // Strip main axis; Qt.Vertical puts the tab column on the leading edge
    // 条带主轴; Qt.Vertical 把标签列放到起始边
    property alias orientation: tabBar.orientation

    readonly property bool vertical: control.orientation === Qt.Vertical

    readonly property alias _safeTabs: tabBar._safeTabs
    readonly property alias _tabHeight: tabBar._tabHeight
    readonly property alias _tabBarHeight: tabBar._tabBarHeight
    readonly property alias _selectedTabRadius: tabBar._selectedTabRadius
    readonly property alias _selectedTabBorderWidth: tabBar._selectedTabBorderWidth
    readonly property alias _dragging: tabBar._dragging
    property alias _dragSourceIndex: tabBar._dragSourceIndex
    property alias _dragVisualIndex: tabBar._dragVisualIndex
    property alias _dragSourceOffsetX: tabBar._dragSourceOffsetX
    property alias _dragPointerRowX: tabBar._dragPointerRowX
    readonly property alias tabBarItem: tabBar

    // ==================== Signals 信号 ====================
    signal currentChanged(int index)
    signal tabClicked(int index)
    signal tabClosed(int index)
    signal tabAddClicked()
    signal tabDoubleClicked(int index)
    signal tabContextMenuRequested(int index, point position)
    signal tabsReordered(int from, int to)

    // ==================== Public Methods 公开方法 ====================
    function addTab(title, icon, content) { return tabBar.addTab(title, icon, content) }
    function insertTab(index, title, icon, content) {
        return tabBar.insertTab(index, title, icon, content)
    }
    function removeTab(index) { tabBar.removeTab(index) }
    function clear() { tabBar.clear() }
    function count() { return tabBar.count() }
    function tabText(index) { return tabBar.tabText(index) }
    function setTabText(index, text) { tabBar.setTabText(index, text) }
    function tabIcon(index) { return tabBar.tabIcon(index) }
    function setTabIcon(index, icon) { tabBar.setTabIcon(index, icon) }
    function setCurrentIndex(index) { tabBar.setCurrentIndex(index) }
    function tabsClosable() { return tabBar.tabsClosable() }

    // ==================== Size 尺寸 ====================
    contentWidth: Enums.controlSize.chartDefaultWidth
    contentHeight: Enums.controlSize.chartDefaultHeight

    onCurrentIndexChanged: currentChanged(currentIndex)

    // ==================== Content 内容 ====================
    TabBar {
        id: tabBar
        anchors.top: parent.top
        anchors.left: parent.left
        anchors.right: control.vertical ? undefined : parent.right
        anchors.bottom: control.vertical ? parent.bottom : undefined
        width: control.vertical ? tabBar.stripWidth : undefined
        height: control.vertical ? undefined : _tabBarHeight
    }

    TabContentPages {
        id: tabContentPages
        anchors.top: control.vertical ? parent.top : tabBar.bottom
        anchors.left: control.vertical ? tabBar.right : parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        host: control
    }

    Connections {
        // TabWidget owns click/drag selection: TabContentPages reads its own
        // currentIndex, so making it fully controlled would force every host to
        // write a handler. Use TabBar directly for the fully controlled contract.
        // TabWidget 自行处理点击与拖拽后的选中: 内容区直接读它自己的索引, 纯受控会让
        // 每个宿主都多写一套回写。需要完全受控请直接用 TabBar。
        function onTabClicked(index) {
            tabBar.setCurrentIndex(index)
            control.tabClicked(index)
        }
        function onTabClosed(index) { control.tabClosed(index) }
        function onTabAddClicked() { control.tabAddClicked() }
        function onTabDoubleClicked(index) { control.tabDoubleClicked(index) }
        function onTabContextMenuRequested(index, position) { control.tabContextMenuRequested(index, position) }
        function onTabsReordered(from, to) {
            control.tabsReordered(from, to)
            tabBar.setCurrentIndex(to)
        }

        target: tabBar
    }
}
