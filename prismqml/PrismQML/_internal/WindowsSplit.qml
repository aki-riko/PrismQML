// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import "../navigation"
import "../controls/navigation"
import "../controls/data"
import "../controls/feedback"
import ".."

// WindowsSplit - Expandable side navigation window 展开式侧边导航窗口
// The navigation panel keeps its expanded width and clips in compact mode.
// 导航面板保持展开宽度，紧凑模式通过裁剪显示。
NavigationWindowCore {
 id: window

 // ==================== Public Props 公开属性 ====================
 default property list<QtObject> pages
 property var pageSources: []

 // ==================== Readonly State 只读状态 ====================
 readonly property int navCompactWidth: Enums.controlSize.navPanelCompactWidth
 readonly property int navExpandWidth: Enums.controlSize.navPanelExpandWidth
 // Visited pages behind the return button 返回按钮背后的已访问页面
 readonly property NavigationPageHistory pageHistory: NavigationPageHistory { host: window }

 windowTitle: "Window"
 titleBarHeight: Enums.window.titleBarHeight
 _contentLeadingInsetSupported: true
 // The return button sits in the title bar strip; keep the drag area off it.
 // 返回按钮位于标题栏区域内; 拖动区须让开它。
 _titleBarDragLeftInset: navCompactWidth

 Component.onCompleted: {
 logTime("Window ready, lazyLoading: " + lazyLoading)
 // Apply both true and false so a persisted disabled state takes effect.
 // true 和 false 都执行，以确保持久化的关闭状态生效。
 if (_micaAvailable && MicaManager) {
 MicaManager.setMicaEffect(window, micaEnabled, Enums.isDark)
 }
 }
 
 content: Item {
 anchors.fill: parent
 anchors.topMargin: -window.titleBarHeight

 // Clear input focus from blank space. 点击空白区域清除输入焦点。
 MouseArea {
 anchors.fill: parent
 z: -999
 onClicked: parent.forceActiveFocus()
 }
 
 // Load the core UI asynchronously after the first window and splash frame.
 // 首个窗口与欢迎页帧渲染后再异步加载核心界面。
 WindowsSplitStartupTimer {
 id: startupTimer
 targetLoader: coreLoader
 }

 Loader {
 id: coreLoader
 objectName: "windowsSplitCoreLoader"
 anchors.fill: parent
 active: false
 asynchronous: true
 sourceComponent: coreComponent
 onLoaded: {
 window.navigationView = item.navAlias
 window.stackedWidget = item.stackAlias
 
 try {
 if (window.pages.length > 0) {
 window._moveDefaultPages(
 window.pages,
 window.stackedWidget.containerItem,
 "WindowsSplit"
 )
 }
 } finally {
 // Dismiss the splash after the home page is ready, not after the shell alone. 首页就绪后再关闭欢迎页，而不是仅等待框架壳。
 window._dismissSplashWhenReady(window.stackedWidget)
 }
 }
 }
 
 Component {
 id: coreComponent
 Item {
 id: componentRoot
 property alias navAlias: navInterface
 // alias 指向 helper 自己的 alias，一级目标合法 alias→alias is legal
 property alias stackAlias: pageStack.stackAlias

 anchors.fill: parent

 // Content area. 内容区域。
 ContentFrame {
 id: contentFrame
 anchors.left: parent.left
 anchors.leftMargin: window.navCompactWidth
 anchors.top: parent.top
 anchors.topMargin: window.titleBarHeight
 anchors.right: parent.right
 anchors.bottom: parent.bottom
 backgroundColor: window.contentBgColor
 cornerRadius: window.contentCornerRadius
 leadingInset: window.contentLeadingInset
 paperOriginX: window.navCompactWidth
 paperOriginY: window.titleBarHeight
 
 // Page stack and lazy-loading overlay 页面栈与懒加载覆盖层
 WindowsPageStack {
 id: pageStack

 host: window
 navAnimationEnabled: navInterface.indicatorAnimationEnabled
 overlayActive: window._pythonLoading
 overlayText: window.loadingText
 }
 }
 
 // Expanded navigation panel edge shadow. 展开导航面板边缘阴影。
 NavigationPanelShadow {
 objectName: "navigationPanelShadow"

 panel: navContainer
 active: navInterface.isExpanded
 }

 // Navigation panel container. 导航面板容器。
 Item {
 id: navContainer
 property bool isAnimating: false

 anchors.left: parent.left
 anchors.top: parent.top
 anchors.topMargin: -window.titleBarHeight
 anchors.bottom: parent.bottom
 width: navInterface.isExpanded ? window.navExpandWidth : window.navCompactWidth
 clip: true
 z: Enums.zIndex.popup
 
 Behavior on width {
 NumberAnimation {
 id: navWidthAnim
 duration: Enums.duration.medium
 easing.type: Easing.OutCubic
 onRunningChanged: {
 navContainer.isAnimating = running
 if (!running && !navInterface.isExpanded) {
 navInterface._acrylicImageReady = false
 }
 }
 }
 }
 
 NavigationView {
 id: navInterface
 property bool _acrylicImageReady: false
 property string _acrylicSource: ""

 anchors.left: parent.left
 anchors.top: parent.top
 anchors.bottom: parent.bottom
 width: window.navExpandWidth
 model: window.navigationItems
 bottomItems: window.bottomNavigationItems
 defaultGroupsExpanded: window.defaultGroupsExpanded
 showReturnButton: true
 returnButtonEnabled: window.pageHistory.canGoBack
 // One-way bind window.currentIndex to navInterface.currentIndex 单向绑定 window.currentIndex → navInterface.currentIndex
 currentIndex: window.currentIndex

 backgroundColor: window._micaActive ? Enums.transparent : Enums.backgroundColor
 acrylicEnabled: (isExpanded || navContainer.isAnimating) && window._micaActive && _acrylicImageReady
 acrylicImageSource: _acrylicSource

 onAboutToExpand: {
 if (window._micaActive && AcrylicHelper && AcrylicHelper.isAvailable) {
 var grabX = 0
 var grabY = 0
 var grabW = window.navExpandWidth
 var grabH = window.height
 var imageUrl = AcrylicHelper.grabAndBlur(window, grabX, grabY, grabW, grabH)
 if (imageUrl) {
 _acrylicSource = imageUrl
 _acrylicImageReady = true
 }
 }
 }

 onItemClicked: (index) => {
 window.currentIndex = index
 window.currentPageChanged(index)
 if (isExpanded) collapse()
 }
 onBottomItemClicked: (index) => {
 window._handleBottomItemClicked(index, navInterface, pageStack.stackAlias, window.pageSources)
 if (isExpanded) collapse()
 }
 onReturnButtonClicked: {
 window.pageHistory.goBack()
 if (isExpanded) collapse()
 }
 }
 }
 
 // Click outside to collapse. 点击外部区域时收起。
 MouseArea {
 anchors.left: navContainer.right
 anchors.top: parent.top
 anchors.topMargin: window.titleBarHeight
 anchors.right: parent.right
 anchors.bottom: parent.bottom
 visible: navInterface.isExpanded
 z: Enums.zIndex.modal
 onClicked: navInterface.collapse()
 }
 }
 }
 }
 
 titleBarLeftMargin: navCompactWidth

}
