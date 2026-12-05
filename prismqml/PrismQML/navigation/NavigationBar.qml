// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import ".."
import "_internal"
import "_internal/NavigationLayout.js" as NavigationLayout
import "_internal/NavigationTree.js" as NavigationTree

// NavigationBar - Fluent Design navigation bar (compact-nav window style) 导航栏
// Fixed width 72px, vertical layout (icon top, text bottom) 固定宽度垂直布局
// Extends NavigationPanelCore for common indicator/routing logic 继承NavigationPanelCore
NavigationPanelCore {
    id: control

    // ==================== Public Props 公开属性 ====================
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
    // Maps key to page index for bottom page items 将 key 映射到页面索引，用于底部页面项
    property var _bottomPageIndexMap: ({})

    // ==================== Readonly State 只读状态 ====================
    // The compact icon bar has no room for group headers, so it lists page items
    // flat in page order; a row position is then its page index.
    // 紧凑图标栏没有放分组头的空间, 按页面顺序平铺页面项; 行位置因此就是页面索引。
    readonly property var _pageItems: NavigationTree.pageItems(control._safeModel)
    // 选中项的渐隐值; 只在选中项属于可滚动区(顶部 repeater)时参与, 底部固定项不渐隐。
    readonly property real _selectedItemFade: scrollFade.selectionOpacity(
        control._getItemAt(control.currentIndex),
        control.currentIndex >= 0
            && control.currentIndex < control._pageItems.length)

    // ==================== Public Methods 公开方法 ====================
    function smoothScrollTo(targetY) { topScrollBehavior.scrollTo(targetY) }
    function smoothScrollBy(delta) { topScrollBehavior.scrollBy(delta) }

    // ==================== Size 尺寸 ====================
    implicitWidth: Enums.controlSize.navBarWidth
    implicitHeight: parent ? parent.height : 400
    
    // Indicator config 指示器配置
    indicatorX: Enums.spacing.xxs  // Edge position with minimal margin 边缘位置带最小间距
    indicatorWidth: Enums.controlSize.topNavIndicatorHeight
    indicatorHeight: Enums.controlSize.navIndicatorHeight
    backgroundColor: Enums.transparent
    borderEnabled: false  // compact-nav window style has no right border compact-nav window风格无右侧边框
    
    // Connect repeaters 连接 Repeater
    topRepeater: topRep
    bottomRepeater: bottomRep
    
    // Bind scroll offset for real-time indicator tracking 绑定滚动偏移以实时跟踪指示器
    scrollOffset: topFlickable.contentY
    // Indicator clip bottom = scrollable-area bottom edge, overflow is clipped away 指示器裁剪下界 = 可滚动区(topFlickable)底边, 滚动时指示器溢出此处被裁,
    // 不再露进底部固定项区(替代 Mica 下失效的 bottomCover 遮盖)。
    indicatorClipBottom: topFlickable.y + topFlickable.height
    // Keep the indicator in lockstep with the item it marks 指示器与所标记的项锁步渐隐
    indicatorOpacity: control._selectedItemFade

    NavigationIndicatorRecoveryTimer { host: control }

    // ==================== Content 内容 ====================
    // Edge fade state shared by the items and the indicator 导航项与指示器共用的渐隐状态
    NavigationScrollFade {
        id: scrollFade
        objectName: "navigationBarScrollFade"
        flickable: topFlickable
        active: control.scrollFadeEnabled
        itemHeight: Enums.controlSize.navBarItemHeight
        itemCount: topRep.count
    }

    // Passive hover, steals no delegate MouseArea events 被动悬停探测, 不抢委托的 MouseArea 事件
    HoverHandler { id: hostHover }

    // Top navigation items (scrollable) 顶部导航项（可滚动）
    Flickable {
        id: topFlickable
        anchors.top: parent.top
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.topMargin: Enums.spacing.xs
        height: Math.max(0, parent.height - bottomLayout.height - Enums.spacing.xs * 2)
        
        contentWidth: width
        contentHeight: topLayout.height
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        // The delegates' MouseArea does not steal the drag: with this on, drags
        // scroll and taps still emit itemClicked, so no pressDelay is needed;
        // adding one would only cost every click a delay.
        // 委托的 MouseArea 并不抢走拖拽: 实测开启后拖拽能滚, 点击照样发 itemClicked,
        // 所以不需要 pressDelay —— 加了只会给每次点击白添延迟。
        interactive: control.dragScrollEnabled
        
        Item {
            id: topLayout
            width: Enums.controlSize.navBarItemWidth
            height: NavigationLayout.contentHeight(
                control._pageItems,
                Enums.controlSize.navBarItemHeight,
                Enums.spacing.none)
            anchors.horizontalCenter: parent.horizontalCenter

            Repeater {
                id: topRep
                model: control._pageItems

                delegate: NavigationBarItem {
                    readonly property bool itemVisible: !modelData || modelData.visible !== false

                    visible: itemVisible
                    width: itemVisible ? implicitWidth : 0
                    height: itemVisible ? implicitHeight : 0
                    y: NavigationLayout.itemY(
                        control._pageItems,
                        index,
                        Enums.controlSize.navBarItemHeight,
                        Enums.spacing.none)
                    text: modelData ? (modelData.text || "") : ""
                    icon: modelData ? (modelData.icon || "") : ""
                    selectedIcon: modelData ? (modelData.selectedIcon || "") : ""
                    selected: itemVisible && index === control.currentIndex
                    opacity: scrollFade.opacityAt(y, height)

                    onClicked: control._onItemClicked(index, false)
                }
            }
        }

        NavigationSmoothScroll {
            id: topScrollBehavior
            helperName: "navigationBarSmoothScrollHelper"
            flickable: topFlickable
            smoothScroll: control.smoothScroll
            duration: control.scrollDuration
            step: control.scrollStep
        }
    }

    // Overlay rail as a sibling of topFlickable; inside, it would scroll away.
    // 浮层滚动轨: 与 topFlickable 同级, 不在其内部 —— 放进去会随内容一起滚动。
    NavigationScrollRail {
        objectName: "navigationBarScrollRail"
        flickable: topFlickable
        active: control.scrollRailEnabled
        // The hover-revealed rail stays revealed on touch 悬停显形的滚动轨在触摸端常显
        hostHovered: Touch.reveal(hostHover.hovered)
    }

    // Bottom fixed items 底部固定项
    // 注: 原 bottomCover 遮盖矩形已移除 — 指示器现由 NavigationPanelCore 的
    // indicatorClip 裁剪容器按 indicatorClipBottom 裁掉溢出部分, 不再依赖颜色遮盖
    // (Mica 模式下遮盖矩形透明遮不住指示器)。
    Item {
        id: bottomLayout
        width: Enums.controlSize.navBarItemWidth
        height: NavigationLayout.contentHeight(
            control._safeBottomItems,
            Enums.controlSize.navBarItemHeight,
            Enums.spacing.none)
        anchors.bottom: parent.bottom
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottomMargin: Enums.spacing.xs
        z: Enums.zIndex.controls + 1  // Above cover and indicator 高于遮盖层和指示器
        
        Repeater {
            id: bottomRep
            model: control._safeBottomItems

            delegate: NavigationBarItem {
                readonly property bool itemVisible: !modelData || modelData.visible !== false

                visible: itemVisible
                width: itemVisible ? implicitWidth : 0
                height: itemVisible ? implicitHeight : 0
                y: NavigationLayout.itemY(
                    control._safeBottomItems,
                    index,
                    Enums.controlSize.navBarItemHeight,
                    Enums.spacing.none)
                text: modelData ? (modelData.text || "") : ""
                icon: modelData ? (modelData.icon || "") : ""
                selectedIcon: modelData ? (modelData.selectedIcon || "") : ""
                // Bottom page items use key to find page index 底部页面项通过 key 查找页面索引来判断渲染状态
                selected: {
                    if (!itemVisible) return false
                    var item = control._safeBottomItems[index]
                    var hasKey = item && item.key !== undefined
                    var isSelectable = item && item.selectable !== false
                    if (hasKey && isSelectable) {
                        // Page item: check if current page matches key 页面项：检查当前页面是否匹配 key
                        return control.currentIndex === control._bottomPageIndexMap[item.key]
                    }
                    return false  // Function items are never selected 功能项永不选中
                }
                selectable: !modelData || modelData.selectable !== false
                
                onClicked: {
                    // Always emit signal, let window handle page switch 始终发送信号，让窗口组件处理页面切换
                    control.bottomItemClicked(index)
                }
            }
        }
    }
}
