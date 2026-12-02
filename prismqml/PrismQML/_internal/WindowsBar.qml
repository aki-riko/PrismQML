// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import ".."

// WindowsBar - Top navigation window bar 顶部导航窗口栏
// Extends NavigationWindowCore with a vertical icon-and-text NavigationBar.
// 使用纵向图标与文字 NavigationBar 扩展 NavigationWindowCore。
NavigationWindowCore {
    id: window

    // ==================== Public Props 公开属性 ====================
    default property list<QtObject> pages
    property int contentTopMargin: Enums.spacing.none
    property var pageSources: []
    property bool _startupContentStarted: false

    // The compact layout swaps the side bar for a bottom tab bar, so nothing to step aside for.
    // 紧凑布局用底部标签栏替代侧栏，不让位。
    _contentLeadingInsetSupported:
        !(typeof PlatformInfo !== "undefined" && PlatformInfo && PlatformInfo.isCompact)

    windowTitle: ""
    titleBarHeight: Enums.spacing.xxxl * 2
    titleBarLeftMargin: Enums.spacing.xxl

    // Content layout. 内容布局。
    content: Item {
        anchors.fill: parent

        WindowsBarStartupTimer {
            id: startupTimer
            host: window
            targetLoader: mainLoader
        }

        Loader {
            id: mainLoader
            objectName: "windowsBarMainLoader"
            anchors.fill: parent
            active: false
            asynchronous: false

            onLoaded: {
                window.profileTime("WindowsBar mainLoader.onLoaded start")
                window.navigationView = item.navAlias
                window.stackedWidget = item.stackAlias
                window.profileTime("WindowsBar bind navigation/stack navReady=" + (window.navigationView !== null))

                try {
                    if (window.pages.length > 0) {
                        window.profileTime("WindowsBar move staged pages start count=" + window.pages.length)
                        window._moveDefaultPages(
                            window.pages,
                            window.stackedWidget.containerItem,
                            "WindowsBar"
                        )
                        window.profileTime("WindowsBar move staged pages done")
                    }
                } finally {
                    window.profileTime("WindowsBar dismissSplashWhenReady start")
                    window._dismissSplashWhenReady(window.stackedWidget)
                    window.profileTime("WindowsBar dismissSplashWhenReady done")
                }
            }
        }
    }

}
