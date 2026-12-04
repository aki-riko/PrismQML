// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import ".."
import "../controls/navigation/_internal"
import "_internal"
import "_internal/NavigationLayout.js" as NavigationLayout
import "_internal/NavigationTree.js" as NavigationTree

// ToggleNavigationBar - Navigation bar with toggle buttons 切换按钮导航栏
// Mutually exclusive selection with sliding indicator 互斥选中带滑动指示器
Item {
    id: control
    
    // ==================== Public Props 公开属性 ====================
    property var model: []
    property var bottomItems: []
    property int currentIndex: 0
    property color backgroundColor: Enums.transparent
    property bool fillWidth: true
    property bool smoothScroll: true
    property int scrollDuration: Enums.duration.navigationScroll
    property real scrollStep: Enums.spacing.navigationScrollStep
    // Fade items near an overflowing edge to hint the list scrolls 溢出端渐隐以提示可滚动
    property bool scrollFadeEnabled: true
    // Reveal a thin overlay rail on hover 悬停时显形细浮层滚动轨
    property bool scrollRailEnabled: true
    // Let touch and mouse drag scroll the list 允许触摸与鼠标拖拽滚动列表
    property bool dragScrollEnabled: true

    // ==================== Internal Props 内部属性 ====================
    readonly property var _safeModel:
        model === null || model === undefined ? []
        : (typeof model.length === "number" ? model : [])
    readonly property var _safeBottomItems:
        bottomItems === null || bottomItems === undefined ? []
        : (typeof bottomItems.length === "number" ? bottomItems : [])

    // Maps key to page index for bottom page items 将 key 映射到页面索引，用于底部页面项
    property var _bottomPageIndexMap: ({})
    // Expanded group texts, keyed by item text (same identity the model's
    // `parent` field uses). 展开的分组文本集合, 以项文本为键, 与模型 parent 字段同一标识。
    property var _expandedGroups: ({})
    property bool _skipIndicatorAnimation: false
    property int _refreshTrigger: 0
    // Hide the shared indicator when the selected page has no visible nav item.
    // 当前页面没有可见导航项时隐藏共享选中指示器。
    property bool _indicatorVisible: true
    
    // Track if indicator is controlled by bottom page item 跟踪指示器是否由底部页面项控制
    property bool _bottomItemActive: false
    
    // Scroll offset for real-time indicator tracking 指示器实时跟踪的滚动偏移
    property real _scrollOffset: topFlickable.contentY

    // ==================== Readonly State 只读状态 ====================
    // 选中项的渐隐值; 底部固定项不在滚动区内, 不参与渐隐。
    readonly property real _selectedItemFade: scrollFade.selectionOpacity(
        control._getItemAt(control.currentIndex),
        !control._bottomItemActive
            && control.currentIndex >= 0
            && control.currentIndex < control._safeModel.length)
    // Indicator clips at the viewport bottom, so overflow while tracking a top
    // item never leaks into the pinned zone. The removed opaque bottomCover fell
    // back to opaque Enums.backgroundColor under Mica's transparent host colour.
    // 指示器裁到视口底边, 跟踪顶部项时溢出不会漏进固定项区。已移除的实色 bottomCover
    // 在 Mica 透明宿主色下回退成不透明的 Enums.backgroundColor, 刷出整宽色带。
    readonly property real _indicatorClipBottom: topFlickable.y + topFlickable.height
    // Display rows derived from the flat model plus the expanded group set. With
    // no grouping this reproduces the model one-to-one, in order.
    // 由扁平模型与展开集合派生的显示行。没有分组时与模型逐项同序一致。
    readonly property var _displayRows:
        NavigationTree.buildRows(control._safeModel, control._expandedGroups)

    // ==================== Signals 信号 ====================
    signal itemClicked(int index)
    signal bottomItemClicked(int index)

    // ==================== Public Methods 公开方法 ====================
    function smoothScrollTo(targetY) { topScrollBehavior.scrollTo(targetY) }
    function smoothScrollBy(delta) { topScrollBehavior.scrollBy(delta) }
    // ==================== Internal Methods 内部方法 ====================
    // Display-row lookups live in NavigationTree so both navigation shells share
    // one implementation. 显示行查询放在 NavigationTree, 两个导航外壳共用一份实现。
    function _rowDepthOf(modelIndex) {
        return NavigationTree.depthForModel(control._displayRows, modelIndex)
    }
    function _ownsChildren(modelIndex) {
        return NavigationTree.ownsChildrenForModel(control._displayRows, modelIndex)
    }
    function _isExpandedRow(modelIndex) {
        return NavigationTree.expandedForModel(control._displayRows, modelIndex)
    }
    // Toggle a group open or closed 切换分组展开状态
    function toggleGroup(modelIndex) {
        var item = control._safeModel[modelIndex]
        if (item) control._expandedGroups = NavigationTree.toggledGroups(
            control._expandedGroups, item.text)
    }

    // Route a top row click: group headers only toggle, page rows switch.
    // 顶部行点击路由: 分组头只切换展开, 页面行切换页面。
    function _handleRowClicked(modelIndex, pageIndex) {
        if (pageIndex < 0) return control.toggleGroup(modelIndex)
        control._bottomItemActive = false  // Clear bottom item state 清除底部项状态
        control.currentIndex = pageIndex
        control.itemClicked(pageIndex)
    }
    function _getItemAt(globalIndex) {
        if (globalIndex < 0) return null
        if (globalIndex < _safeModel.length) {
            return topRep.itemAt(globalIndex)
        }
        var bottomIndex = globalIndex - _safeModel.length
        if (bottomIndex < _safeBottomItems.length) {
            return bottomLayout.repeater.itemAt(bottomIndex)
        }
        return null
    }
    
    // Build the indicator rect (whole pill, full width, height follows the item) 构造指示器矩形 (整块胶囊, 横向占满, 纵向随 item)
    function _rectFor(y, h) {
        return Qt.rect(Enums.spacing.xs, y,
                       control.width - Enums.spacing.xs * 2, h)
    }

    function _applyIndicator(y, h, animate) {
        var endRect = _rectFor(y, h)
        if (animate && slidingIndicator._initialized) {
            slidingIndicator.startAnimation(slidingIndicator.getIndicatorRect(), endRect)
        } else {
            slidingIndicator.setGeometry(endRect)
        }
    }

    function _updateIndicator(animate) {
        var item = _getItemAt(currentIndex)
        control._indicatorVisible = !!item && (!item.modelData || item.modelData.visible !== false)
        if (!control._indicatorVisible) {
            slidingIndicator.stopAnimation()
            return
        }
        // Skip if bottom item is active (indicator controlled by updateIndicatorForBottomItem) 如果底部项激活则跳过（指示器由 updateIndicatorForBottomItem 控制）
        if (_bottomItemActive) return
        // Map item position to control coordinate 映射到control坐标系
        var mappedPos = item.mapToItem(control, 0, 0)
        _applyIndicator(mappedPos.y, item.height, animate)
    }

    // Update indicator for bottom page item by key 通过 key 更新底部页面项的指示器
    function updateIndicatorForBottomItem(key) {
        if (!key) return
        // Delay to ensure Repeater items are ready 延迟以确保 Repeater 项已准备好
        Qt.callLater(function() {
            for (var i = 0; i < _safeBottomItems.length; i++) {
                if (_safeBottomItems[i] && _safeBottomItems[i].key === key) {
                    var item = bottomLayout.repeater.itemAt(i)
                    control._indicatorVisible = !!item && (!item.modelData || item.modelData.visible !== false)
                    if (!control._indicatorVisible) {
                        _bottomItemActive = false
                        slidingIndicator.stopAnimation()
                        return
                    }
                    if (item) {
                        var mappedPos = item.mapToItem(control, 0, 0)
                        _bottomItemActive = true  // Mark bottom item as active 标记底部项激活
                        _applyIndicator(mappedPos.y, item.height, true)
                    }
                    break
                }
            }
        })
    }

    // ==================== Size 尺寸 ====================
    implicitWidth: fillWidth ? (parent ? parent.width : Enums.window.navPanelMinWidth) : (topLayout.width + Enums.spacing.m * 2)
    implicitHeight: parent ? parent.height : Enums.window.defaultHeight

    onCurrentIndexChanged: Qt.callLater(function() { if (!_skipIndicatorAnimation) _updateIndicator(true) })
    Component.onCompleted: Qt.callLater(function() { _updateIndicator(false) })

    // Real-time indicator tracking when scrolling 滚动时实时跟踪指示器
    on_ScrollOffsetChanged: {
        _indicatorTracker._scrolling = true
        _scrollStopTimer.restart()
        _updateIndicator(false)
    }

    ToggleNavigationIndicatorTrackerTimer {
        id: _indicatorTracker
        host: control
    }
    
    NavigationIndicatorScrollStopTimer {
        id: _scrollStopTimer
        tracker: _indicatorTracker
    }
    
    // ==================== Content 内容 ====================
    // Background 背景
    Rectangle {
        anchors.fill: parent
        color: control.backgroundColor
    }
    
    // Sliding indicator inside a clip container 滑动指示器（置于裁剪容器内）
    // The container keeps control-coordinate geometry: full height while a bottom
    // item is tracked or an animation runs, else clipped to the viewport bottom.
    // 容器保持控件坐标系几何: 跟踪底部项或动画中 → 全高(胶囊要能到达底部区), 否则
    // 裁到视口底边。
    Item {
        id: indicatorClip

        anchors.top: parent.top
        anchors.left: parent.left
        anchors.right: parent.right
        height: (control._bottomItemActive || slidingIndicator.running)
            ? control.height
            : control._indicatorClipBottom
        clip: true

        SlidingIndicator {
            id: slidingIndicator
            orientation: Qt.Vertical
            radius: Enums.radius.small
            visible: (control._safeModel.length + control._safeBottomItems.length) > 0
                && control._indicatorVisible
            // Keep the capsule in lockstep with the item it marks 胶囊与所标记的项锁步渐隐
            opacity: control._selectedItemFade
        }
    }

    // Edge fade state shared by the items and the indicator 导航项与指示器共用的渐隐状态
    NavigationScrollFade {
        id: scrollFade
        objectName: "toggleNavigationBarScrollFade"
        flickable: topFlickable
        active: control.scrollFadeEnabled
        itemHeight: Enums.controlSize.buttonHeight + Enums.spacing.xs
        itemCount: topRep.count
    }

    // Passive hover, steals no delegate TapHandler events 被动悬停探测, 不抢委托的 TapHandler 事件
    HoverHandler { id: hostHover }
    
    // Top navigation items 顶部导航项
    Flickable {
        id: topFlickable
        z: 1  // Content layer 内容层
        anchors.top: parent.top
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.topMargin: Enums.spacing.xs
        anchors.leftMargin: Enums.spacing.xs
        anchors.rightMargin: Enums.spacing.xs
        height: Math.max(0, parent.height - bottomLayout.height - Enums.spacing.xs * 2)
        
        contentWidth: width
        contentHeight: topLayout.height
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        // The delegates use TapHandler, which cooperates with Flickable natively.
        // 委托用 TapHandler, 与 Flickable 手势天然协作。
        interactive: control.dragScrollEnabled
        
        Item {
            id: topLayout
            width: parent.width
            // Only rows that actually occupy a display slot contribute spacing.
            // 只有真正占据显示槽位的行才贡献高度与间距。
            height: NavigationTree.rowsHeight(
                control._displayRows,
                Enums.controlSize.buttonHeight,
                Enums.spacing.xs)
            
            Repeater {
                id: topRep
                model: control._safeModel
                
                onItemAdded: Qt.callLater(function() { control._updateIndicator(false) })
                
                delegate: ToggleNavigationBarItem {
                    id: topNavItem

                    required property int index
                    required property var modelData

                    // A model row is visible when it holds a display slot; grouped
                    // children only take a slot while their group is expanded.
                    // 模型行在当前占据显示槽位时可见; 分组子项只在所属分组展开时占槽位。
                    readonly property int rowDepth: control._rowDepthOf(index)
                    readonly property bool rowSlot: rowDepth >= 0
                    // Selection and routing both work in page space, so a group
                    // header can sit in the model without owning a page.
                    // 选中与路由都走页面索引, 因此分组头可以留在模型里而不持有页面。
                    readonly property int pageIndex:
                        NavigationTree.pageIndexForModelIndex(control._safeModel, index)
                    // For objectName lookup and external reads 供 objectName 定位与外部读取
                    readonly property string itemText: text
                    readonly property bool itemVisible:
                        (!modelData || modelData.visible !== false) && rowSlot

                    visible: itemVisible
                    text: modelData ? (modelData.text || "") : ""
                    icon: modelData ? (modelData.icon || "") : ""
                    selected: itemVisible && pageIndex >= 0
                        && pageIndex === control.currentIndex

                    width: itemVisible
                        ? (control.fillWidth ? topLayout.width : contentWidth)
                        : 0
                    height: itemVisible ? Enums.controlSize.buttonHeight : 0
                    y: NavigationTree.rowYForModel(
                        control._displayRows, index,
                        Enums.controlSize.buttonHeight, Enums.spacing.xs)
                    depth: rowSlot ? rowDepth : 0
                    hasChildren: control._ownsChildren(index)
                    expanded: control._isExpandedRow(index)
                    opacity: scrollFade.opacityAt(y, height)

                    onExpandToggled: control.toggleGroup(index)
                    onClicked: control._handleRowClicked(index, pageIndex)
                }
            }
        }

        NavigationSmoothScroll {
            id: topScrollBehavior
            helperName: "toggleNavigationBarSmoothScrollHelper"
            flickable: topFlickable
            smoothScroll: control.smoothScroll
            duration: control.scrollDuration
            step: control.scrollStep
        }
    }

    // Overlay rail as a sibling of topFlickable; inside, it would scroll away.
    // 浮层滚动轨: 与 topFlickable 同级, 不在其内部 —— 放进去会随内容一起滚动。
    NavigationScrollRail {
        objectName: "toggleNavigationBarScrollRail"
        flickable: topFlickable
        active: control.scrollRailEnabled
        // The hover-revealed rail stays revealed on touch 悬停显形的滚动轨在触摸端常显
        hostHovered: Touch.reveal(hostHover.hovered)
    }
    
    // Bottom fixed items 底部固定项
    // 原 bottomCover 遮盖已移除: 指示器改由 indicatorClip 按 _indicatorClipBottom 裁剪,
    // 不再依赖颜色遮盖(Mica 下遮盖色不透明, 会在面板底部刷出一条整宽色带)。
    ToggleNavigationBarBottom {
        id: bottomLayout
        host: control
        items: control._safeBottomItems
        currentIndex: control.currentIndex
        fillWidth: control.fillWidth
        pageIndexMap: control._bottomPageIndexMap
        z: Enums.zIndex.controls + 1  // Above the indicator 高于指示器
        anchors.bottom: parent.bottom
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottomMargin: Enums.spacing.xs
        anchors.leftMargin: Enums.spacing.xs
        anchors.rightMargin: Enums.spacing.xs
        onItemClicked: (index) => control.bottomItemClicked(index)
    }
}
