// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import ".."
import "../navigation"
import "../controls/inputs/Search"

// WindowsLeftNavigation - WinUI NavigationView (PaneDisplayMode="Left")
// 左侧常驻展开导航窗口 (WinUI NavigationView 的 Left 模式, Windows 设置同款布局)
// Left: title bar (back + title) over an expandable pane; right: content.
// 左侧: 标题栏(返回 + 标题)覆盖可展开的面板; 右侧: 内容区。
// The centred title-bar content carries the Windows Settings search box.
// 标题栏居中内容承载 Windows 设置同款搜索框。
NavigationWindowCore {
    id: window

    // ==================== Public Props 公开属性 ====================
    default property list<QtObject> pages
    property var pageSources: []
    property string searchPlaceholder: { _tv; return Translator.tr("search") }
    property var searchEntries: []
    // Whether the left navigation pane is expanded. Defaults to expanded and
    // may be overridden when the window is initialized.
    // 左导航栏是否展开。默认展开，可在窗口初始化时覆写。
    property bool navigationPaneExpanded: true

    // ==================== Readonly State 只读状态 ====================
    readonly property int _tv: Translator._v
    // Visited pages behind the title-bar back button 标题栏返回按钮背后的已访问页面
    readonly property NavigationPageHistory pageHistory: NavigationPageHistory { host: window }

    // ==================== Signals 信号 ====================
    signal searchEntrySelected(var entry)

    // ==================== Public Methods 公开方法 ====================
    function expandNavigationPane() { navigationPaneExpanded = true }
    function collapseNavigationPane() { navigationPaneExpanded = false }
    function toggleNavigationPane() { navigationPaneExpanded = !navigationPaneExpanded }

    windowTitle: ""
    // Use the left layout mode. 使用左侧布局模式。
    titleBarPosition: Enums.windowType.title_bar_left
    // WinUI NavigationView PaneDisplayMode="Left": the pane is always expanded
    // beside the content, at its own narrower width.
    // WinUI NavigationView Left 模式: 面板常驻在内容左侧, 使用独立的较窄宽度。
    leftPanelWidth: Enums.controlSize.navPanelLeftWidth
    // Override the base navigation reference. 覆盖基类导航引用。
    navigationView: navigationBar
    // No pane divider; the title bar owns a back control. 无面板分割线; 标题栏带返回按钮。
    panelDividerVisible: false
    // Divider drag handle resizes the pane at runtime. 分隔拖拽手柄可在运行时调整面板宽度。
    _leftPanelResizable: true
    // Collapse hides the navigation list and lets content fill the width.
    // 收起时隐藏导航列表并让内容区占满宽度。
    _leftPaneExpanded: navigationPaneExpanded
    // Title-bar menu button toggles the pane. 标题栏菜单按钮切换面板展开状态。
    _leftPaneToggleVisible: true
    titleBarBackButtonVisible: true
    titleBarBackButtonEnabled: pageHistory.canGoBack
    onTitleBarBackRequested: pageHistory.goBack()

    // Left panel content. 左侧面板内容。
    leftPanelContent: [
        ToggleNavigationBar {
            id: navigationBar
            anchors.fill: parent
            model: window.navigationItems
            bottomItems: window.bottomNavigationItems
            defaultGroupsExpanded: window.defaultGroupsExpanded
            neutralSelection: true
            smoothScroll: window.navigationSmoothScroll
            scrollDuration: window.navigationScrollDuration
            scrollStep: window.navigationScrollStep
            backgroundColor: window._micaActive ? Enums.transparent : Enums.backgroundColor
            // Controlled: clicks are written back by onItemClicked below
            // 受控型: 点击由下方 onItemClicked 回写窗口索引
            currentIndex: window.currentIndex

            onItemClicked: (index) => {
                window.currentIndex = index
                window.currentPageChanged(index)
            }
            onBottomItemClicked: (index) => {
                window._handleBottomItemClicked(index, navigationBar, window.stackedWidget, window.pageSources)
            }
        }
    ]

    // Content area starts below the title bar row, as in Windows Settings.
    // 内容区从标题栏行下方开始, 与 Windows 设置一致。
    content: Rectangle {
        anchors.fill: parent
        anchors.topMargin: window.titleBarHeight
        color: window.contentBgColor

        WindowsLeftNavigationStartupTimer {
            id: startupTimer
            targetLoader: mainLoader
        }

        Loader {
            id: mainLoader
            objectName: "windowsLeftNavigationCoreLoader"
            anchors.fill: parent
            active: false
            asynchronous: true
            sourceComponent: contentComponent

            onLoaded: {
                window.stackedWidget = item.stackAlias

                try {
                    if (window.pages.length > 0) {
                        window._moveDefaultPages(
                            window.pages,
                            window.stackedWidget.containerItem,
                            "WindowsLeftNavigation"
                        )
                    }
                } finally {
                    // Dismiss the splash after the home page is ready, not after the shell alone. 首页就绪后再关闭欢迎页，而不是仅等待框架壳。
                    window._dismissSplashWhenReady(window.stackedWidget)
                }
            }
        }

        Component {
            id: contentComponent
            Item {
                // alias 指向 helper 自己的 alias，一级目标合法 alias→alias is legal
                property alias stackAlias: pageStack.stackAlias

                anchors.fill: parent

                // Clear input focus from blank space. 点击空白区域清除输入焦点。
                MouseArea {
                    anchors.fill: parent
                    z: Enums.zIndex.background
                    onClicked: parent.forceActiveFocus()
                }

                // Page stack and lazy-loading overlay 页面栈与懒加载覆盖层
                WindowsPageStack {
                    id: pageStack

                    host: window
                    // ToggleNavigationBar 是 Item，没有 indicatorAnimationEnabled，此处恒为
                    // false。原代码用三元表达式把 undefined 吞成 falsy，行为相同；这里显式
                    // 布尔化以满足 required bool。修不修是单独议题，不并入本次去重。
                    // ToggleNavigationBar lacks the property, so this is always false, matching
                    // the ternary's undefined-to-falsy coercion before the extraction.
                    navAnimationEnabled: !!navigationBar.indicatorAnimationEnabled
                    overlayActive: window._pythonLoading
                    overlayText: window.loadingText
                }
            }
        }
    }

    // Full title bar customization: interactive content is the search box.
    // 完整标题栏定制: 交互内容为搜索框。
    titleBarCenterContent: Component {
        Item {
            implicitWidth: Enums.window.titleBarSearchWidth
            implicitHeight: Enums.window.titleBarHeight

            LocalSearchBar {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                placeholderText: window.searchPlaceholder
                entries: window.searchEntries
                onEntrySelected: (entry) => window.searchEntrySelected(entry)
            }
        }
    }
}
