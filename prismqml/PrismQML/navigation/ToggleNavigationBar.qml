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
    // Animate group expand/collapse row movement and reveal
    // 分组的展开/收起是否有行位移与显形动画
    property bool groupAnimationEnabled: true
    property bool neutralSelection: false // WinUI Left: static row surface + animated accent bar; default accent capsule 中性选中: 行内静态底色+带动画的强调竖条; 默认强调胶囊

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
    // Group-toggle glide offset; the reveal eases it back to 0 分组开合滑动偏移, 由 reveal 缓回 0
    property real _indicatorShift: 0
    // Exposed to the extracted row delegate, which owns the row opacity math.
    // 暴露给抽出的行委托, 由它负责行透明度计算。
    readonly property var scrollFadeHost: scrollFade

    // ==================== Readonly State 只读状态 ====================
    // 选中项的渐隐值; 底部固定项不在滚动区内, 不参与渐隐。
    readonly property real _selectedItemFade: scrollFade.selectionOpacity(
        control._carrierItemAt(control.currentIndex),
        !control._bottomItemActive
            && control.currentIndex >= 0
            && control.currentIndex < control._carrierRows.length)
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
    // Model row carrying each page's selection, indexed by page; a page inside a
    // collapsed group is marked on its group row. 每页选中由哪一模型行承载, 以页面
    // 索引为下标; 折叠分组内的页面标在其分组行上。
    readonly property var _carrierRows:
        NavigationTree.carrierRowMap(control._safeModel, control._displayRows)
    // Rows lay out by these; the reveal holds a collapsing tail group in place.
    // 行据此布局; 收起末尾分组时由 reveal 让它留在原位。
    readonly property var _layoutRows: groupReveal.layoutRows

    // ==================== Signals 信号 ====================
    signal itemClicked(int index)
    signal bottomItemClicked(int index)

    // ==================== Public Methods 公开方法 ====================
    function smoothScrollTo(targetY) { topScrollBehavior.scrollTo(targetY) }
    function smoothScrollBy(delta) { topScrollBehavior.scrollBy(delta) }
    // Toggle a group open or closed; the reveal owns the motion and the state
    // change. 切换分组展开状态; 动画与状态变更都由 groupReveal 负责。
    function toggleGroup(modelIndex) { groupReveal.toggle(modelIndex) }

    // ==================== Internal Methods 内部方法 ====================

    // Route a top row click: group headers only toggle, page rows switch.
    // 顶部行点击路由: 分组头只切换展开, 页面行切换页面。
    function _handleRowClicked(modelIndex, pageIndex) {
        if (pageIndex < 0) return control.toggleGroup(modelIndex)
        control._bottomItemActive = false  // Clear bottom item state 清除底部项状态
        control.itemClicked(pageIndex)  // Request only: host writes currentIndex 只请求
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
    // Top row carrying a page's selection, or null for pages past the top rows.
    // 承载某页选中的顶部行; 越过顶部行的页面返回 null。
    function _carrierItemAt(pageIndex) {
        var carriers = control._carrierRows
        if (pageIndex < 0 || pageIndex >= carriers.length) return null
        return topRep.itemAt(carriers[pageIndex])
    }
    // Keep the pill on its row while a group pass moves the rows.
    // 分组开合移动行时, 让胶囊贴住所在行。
    function _syncIndicatorToRows() { _updateIndicator(false) }

    // Build the indicator rect (whole pill, full width, height follows the item) 构造指示器矩形 (整块胶囊, 横向占满, 纵向随 item)
    function _rectFor(y, h) {
        return NavigationLayout.selectionRect(control.neutralSelection, Enums.spacing.xs, y,
            control.width - Enums.spacing.xs * 2, h, Enums.controlSize)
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
        var item = _carrierItemAt(currentIndex)
        // A bottom page has no top row; updateIndicatorForBottomItem owns its pill.
        // 底部页没有顶部行, 其胶囊由 updateIndicatorForBottomItem 负责。
        if (_bottomItemActive && !item) return
        control._indicatorVisible = !!item && (!item.modelData || item.modelData.visible !== false)
        if (!control._indicatorVisible) {
            slidingIndicator.stopAnimation()
            return
        }
        // Skip if bottom item is active (indicator controlled by updateIndicatorForBottomItem) 如果底部项激活则跳过（指示器由 updateIndicatorForBottomItem 控制）
        if (_bottomItemActive) return
        // Map item position to control coordinate 映射到control坐标系
        var mappedPos = item.mapToItem(control, 0, 0)
        _applyIndicator(mappedPos.y + control._indicatorShift, item.height, animate)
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
        z: control.neutralSelection ? Enums.zIndex.controlsAbove + 1 : 0 // The bar sits above the row surfaces 竖条压在行底色之上

        SlidingIndicator {
            id: slidingIndicator
            orientation: Qt.Vertical
            radius: control.neutralSelection ? Enums.radius.micro : Enums.radius.small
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
        eased: groupReveal.running
        itemHeight: Enums.controlSize.buttonHeight + Enums.spacing.xs
        itemCount: topRep.count
    }

    // Group expand/collapse motion, sharing one implementation with
    // NavigationView. 分组开合动画, 与 NavigationView 共用同一实现。
    NavigationGroupReveal {
        id: groupReveal
        host: control
        repeater: topRep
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
            // The eased bottom edge wipes a tail group in and out 缓动的底边擦入擦出末尾分组
            clip: groupReveal.running

            Repeater {
                id: topRep
                model: control._safeModel

                onItemAdded: Qt.callLater(function() { control._updateIndicator(false) })
                
                delegate: ToggleNavigationBarRow {
                    host: control
                    fadeSource: control.scrollFadeHost
                    rowWidth: control.fillWidth ? topLayout.width : contentWidth
                }
            }

            // Ease with the gliding rows so a scrolled collapse never clamps contentY in one frame.
            // 随滑动的行缓动, 滚动中收起时 contentY 不会一帧夹回。
            Behavior on height {
                enabled: groupReveal.running
                NumberAnimation { duration: Enums.duration.fast; easing.type: Easing.OutCubic }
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
    // The bottomCover mask is gone: indicatorClip clips the indicator at
    // _indicatorClipBottom instead of relying on a colour mask (opaque under Mica,
    // it painted a full-width band across the panel bottom).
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
