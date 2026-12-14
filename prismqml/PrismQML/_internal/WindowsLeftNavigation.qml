// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import ".."
import "../controls/inputs/Search"

// WindowsLeftNavigation - WinUI NavigationView (PaneDisplayMode="Left")
// 左侧常驻展开导航窗口 (WinUI NavigationView 的 Left 模式, Windows 设置同款布局)
// Left: title bar (back + title) over an always-expanded pane; right: content.
// 左侧: 标题栏(返回 + 标题)覆盖常驻展开的面板; 右侧: 内容区。
// The centred title-bar content carries the Windows Settings search box.
// 标题栏居中内容承载 Windows 设置同款搜索框。
WindowsFilled {
    id: window

    // ==================== Public Props 公开属性 ====================
    property string searchPlaceholder: { _tv; return Translator.tr("search") }
    property var searchEntries: []

    // ==================== Readonly State 只读状态 ====================
    readonly property int _tv: Translator._v
    // Visited pages behind the title-bar back button 标题栏返回按钮背后的已访问页面
    readonly property NavigationPageHistory pageHistory: NavigationPageHistory { host: window }

    // ==================== Signals 信号 ====================
    signal searchEntrySelected(var entry)

    // WinUI NavigationView PaneDisplayMode="Left": the pane is always expanded
    // beside the content at the expanded width.
    // WinUI NavigationView Left 模式: 面板以展开宽度常驻在内容左侧。
    leftPanelWidth: Enums.controlSize.navPanelExpandWidth
    // Neutral selected row, no pane divider, title-bar back control.
    // 中性选中行、无面板分割线、标题栏返回按钮。
    navigationSelectionNeutral: true
    panelDividerVisible: false
    // Content starts below the title bar row, as in Windows Settings.
    // 内容从标题栏行下方开始, 与 Windows 设置一致。
    contentTopInset: titleBarHeight
    titleBarBackButtonVisible: true
    titleBarBackButtonEnabled: pageHistory.canGoBack
    onTitleBarBackRequested: pageHistory.goBack()

    // ==================== Content 内容 ====================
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
