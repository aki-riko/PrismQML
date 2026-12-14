// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import QtQuick.Effects

// Import components 导入组件
import PrismQML as Fluent
import "../prismqml/PrismQML/_internal" as FluentInternal
import "../prismqml/PrismQML/controls/buttons"
import "../prismqml/PrismQML/controls/containers"

// PrismQML Gallery - 组件展示应用
// 使用QtObject作为根元素，动态创建窗口
QtObject {
    id: root
    
    // Read window type from config 从配置读取窗口类型
    property int windowType: ConfigManager ? ConfigManager.windowType : Fluent.Enums.windowType.type_ms
    // Runtime changes apply after the next full restart. 运行时变更在下次完整启动后生效。
    property bool _startupLazyLoading: true
    // The display style is bound straight to ConfigManager (like windowType and
    // micaEnabled), so picking a style in the settings page takes effect on the
    // next lazy page load instead of only after a restart.
    // 展示形式直接绑定 ConfigManager(与 windowType/micaEnabled 同模式), 因此在设置页
    // 选择后于下次懒加载页面加载时生效, 而不必重启。
    readonly property int lazyLoadingStyle: ConfigManager
        ? ConfigManager.lazyLoadingStyle : 0
    // ==================== Common Config 公共配置 ====================
    readonly property int windowWidth: 1200
    readonly property int windowHeight: 800
    readonly property string windowTitle: "PrismQML Gallery"
    readonly property string windowIcon: "qrc:/app_icon.svg"
    readonly property bool windowIconColored: true  // Use colored icon 使用彩色图标
    // Gallery only presents the generic engine capability with an AI-shaped icon.
    // Gallery 仅用 AI 图标呈现引擎通用能力，动作语义仍由宿主决定。
    readonly property bool captionActionVisible: true
    readonly property string captionActionIcon: "Bot"
    readonly property string captionActionToolTip: "AI"
    readonly property bool captionActionEnabled: true
    readonly property int shadowMode: (ConfigManager && ConfigManager.dwmShadow) ? Fluent.Enums.windowShadow.mode_native : Fluent.Enums.windowShadow.mode_none
    readonly property bool micaEnabled: ConfigManager ? ConfigManager.micaEnabled : false
    readonly property bool lazyLoading: _startupLazyLoading
    readonly property string loadingText: Fluent.Translator.tr("gallery_d04fcbda737fc0c6", Fluent.Translator._v)
    readonly property string splashSubtitle: Fluent.Translator.tr("gallery_12422784480e8784", Fluent.Translator._v)
    
    // Icon path resolver function 图标路径解析函数
    function iconPath(name) {
        return Qt.resolvedUrl("../prismqml/PrismQML/controls/icons/fluent/" + name + ".svg")
    }

    function handleCaptionAction() {
        console.log("GALLERY_CAPTION_ACTION_TRIGGERED")
    }
    
    // Navigation item config 导航项配置
    // Group headers (`isGroup`) own no page slot: the page list below stays
    // exactly the same, and the engine allocates page indices to page-bearing
    // rows only. 分组头 isGroup 不占页面槽位: 下方页面列表完全不变, 引擎只把页面
    // 索引分配给携带页面的行。
    property var navItems: [
        { "text": Fluent.Translator.tr("gallery_bd0935ebd5850f3c", Fluent.Translator._v), "icon": iconPath("LayoutRowFour"), "isGroup": true },
        { "text": Fluent.Translator.tr("gallery_ad1c50c9367c756d", Fluent.Translator._v), "icon": iconPath("CursorClick"), "parent": Fluent.Translator.tr("gallery_bd0935ebd5850f3c", Fluent.Translator._v) },
        { "text": Fluent.Translator.tr("gallery_2087c777c06fefe5", Fluent.Translator._v), "icon": iconPath("Keyboard"), "parent": Fluent.Translator.tr("gallery_bd0935ebd5850f3c", Fluent.Translator._v) },
        { "text": Fluent.Translator.tr("gallery_1d0fd5f9336d9103", Fluent.Translator._v), "icon": iconPath("Tag"), "parent": Fluent.Translator.tr("gallery_bd0935ebd5850f3c", Fluent.Translator._v) },
        { "text": Fluent.Translator.tr("gallery_0d720eeea26466dd", Fluent.Translator._v), "icon": iconPath("Icons"), "parent": Fluent.Translator.tr("gallery_bd0935ebd5850f3c", Fluent.Translator._v) },
        { "text": Fluent.Translator.tr("gallery_7b0b7388ec0c5902", Fluent.Translator._v), "icon": iconPath("DataPie"), "isGroup": true },
        { "text": Fluent.Translator.tr("gallery_6d23f04b26967d64", Fluent.Translator._v), "icon": iconPath("LayoutRowFour"), "parent": Fluent.Translator.tr("gallery_7b0b7388ec0c5902", Fluent.Translator._v) },
        { "text": Fluent.Translator.tr("gallery_fb5640f8e12e3337", Fluent.Translator._v), "icon": iconPath("CardUI"), "parent": Fluent.Translator.tr("gallery_7b0b7388ec0c5902", Fluent.Translator._v) },
        { "text": Fluent.Translator.tr("gallery_8cb443ab83797881", Fluent.Translator._v), "icon": iconPath("DataPie"), "parent": Fluent.Translator.tr("gallery_7b0b7388ec0c5902", Fluent.Translator._v) },
        { "text": Fluent.Translator.tr("gallery_41fa43b860e11173", Fluent.Translator._v), "icon": iconPath("Navigation"), "isGroup": true },
        { "text": Fluent.Translator.tr("gallery_e72622fe470d04bc", Fluent.Translator._v), "icon": iconPath("CompassNorthwest"), "parent": Fluent.Translator.tr("gallery_41fa43b860e11173", Fluent.Translator._v) },
        { "text": Fluent.Translator.tr("gallery_4ce4cafdd0561280", Fluent.Translator._v), "icon": iconPath("Navigation"), "parent": Fluent.Translator.tr("gallery_41fa43b860e11173", Fluent.Translator._v) },
        { "text": Fluent.Translator.tr("gallery_85f05ecc2a4f3f5d", Fluent.Translator._v), "icon": iconPath("SlideMultiple"), "parent": Fluent.Translator.tr("gallery_41fa43b860e11173", Fluent.Translator._v) },
        { "text": Fluent.Translator.tr("gallery_9c7a9fcee92fb1ab", Fluent.Translator._v), "icon": iconPath("Sparkle"), "isGroup": true },
        { "text": Fluent.Translator.tr("gallery_8b2106ca13719cb2", Fluent.Translator._v), "icon": iconPath("Alert"), "parent": Fluent.Translator.tr("gallery_9c7a9fcee92fb1ab", Fluent.Translator._v) },
        { "text": Fluent.Translator.tr("gallery_8829dbcbcfce6e54", Fluent.Translator._v), "icon": iconPath("Sparkle"), "parent": Fluent.Translator.tr("gallery_9c7a9fcee92fb1ab", Fluent.Translator._v) },
        { "text": Fluent.Translator.tr("gallery_1b0049fcfd4163fe", Fluent.Translator._v), "icon": iconPath("Bot"), "parent": Fluent.Translator.tr("gallery_9c7a9fcee92fb1ab", Fluent.Translator._v) },
        { "text": Fluent.Translator.tr("gallery_736cff237d7d9255", Fluent.Translator._v), "icon": iconPath("ArrowSync"), "parent": Fluent.Translator.tr("gallery_9c7a9fcee92fb1ab", Fluent.Translator._v) }
    ]
    
    property var bottomNavItems: [
        { "text": Fluent.Translator.tr("gallery_0d0e1a86b3aa7877", Fluent.Translator._v), "icon": "qrc:/image/avatar/avatar.png", "selectable": false },
        { "text": Fluent.Translator.tr("gallery_df3d58c7d84b85f2", Fluent.Translator._v), "icon": iconPath("Settings"), "key": "SettingsPage" }
    ]
    
    property var pagePaths: [
        Qt.resolvedUrl("pages/ButtonPage.qml"),
        Qt.resolvedUrl("pages/InputPage.qml"),
        Qt.resolvedUrl("pages/LabelPage.qml"),
        Qt.resolvedUrl("pages/IconPage.qml"),
        Qt.resolvedUrl("pages/ContainerPage.qml"),
        Qt.resolvedUrl("pages/CardPage.qml"),
        Qt.resolvedUrl("pages/ChartPage.qml"),
        Qt.resolvedUrl("pages/NavigationPage.qml"),
        Qt.resolvedUrl("pages/MenuPage.qml"),
        Qt.resolvedUrl("pages/CarouselPage.qml"),
        Qt.resolvedUrl("pages/FeedbackPage.qml"),
        Qt.resolvedUrl("pages/EffectsPage.qml"),
        Qt.resolvedUrl("pages/AIAssistantPage.qml"),
        Qt.resolvedUrl("pages/AutoUpdatePage.qml"),
        Qt.resolvedUrl("pages/SettingsPage.qml")
    ]
    
    // Window instances 窗口实例
    property var windowInstance: null
    
    // Pick the component by type 根据类型选择组件
    property Component windowComponent: {
        switch (windowType) {
            case Fluent.Enums.windowType.type_fluent:
                return fluentWindowComponent
            case Fluent.Enums.windowType.type_ms:
                return msWindowComponent
            case Fluent.Enums.windowType.type_filled_split:
                return filledSplitWindowComponent
            case Fluent.Enums.windowType.type_left_navigation:
                return leftNavigationWindowComponent
            default:
                return msWindowComponent
        }
    }
    
    // Create windows at startup 启动时创建窗口
    Component.onCompleted: {
        _startupLazyLoading = ConfigManager ? ConfigManager.lazyLoading : true
        windowInstance = windowComponent.createObject(null)
    }

    Component.onDestruction: {
        if (windowInstance) windowInstance.destroy()
    }

    // ==================== Window Components ====================
    
    property Component fluentWindowComponent: Component {
        FluentInternal.WindowsSplit {
            width: root.windowWidth; height: root.windowHeight
            visible: false
            splashEnabled: false
            windowTitle: root.windowTitle
            windowIcon: root.windowIcon
            windowIconColored: root.windowIconColored
            captionActionVisible: root.captionActionVisible
            captionActionIcon: root.captionActionIcon
            captionActionToolTip: root.captionActionToolTip
            captionActionEnabled: root.captionActionEnabled
            shadowMode: root.shadowMode
            micaEnabled: root.micaEnabled
            lazyLoading: root.lazyLoading
            lazyLoadingStyle: root.lazyLoadingStyle
            loadingText: root.loadingText
            splashSubtitle: root.splashSubtitle
            navigationItems: root.navItems
            bottomNavigationItems: root.bottomNavItems
            pageSources: root.pagePaths
            onBottomItemClicked: (index) => {
                // Handle function items (e.g., avatar click) 处理功能项（如头像点击）
                if (index === 0) {
                    console.log("Avatar clicked")
                }
            }
            onCaptionActionTriggered: root.handleCaptionAction()
        }
    }
    
    property Component msWindowComponent: Component {
        FluentInternal.WindowsBar {
            width: root.windowWidth; height: root.windowHeight
            visible: false
            splashEnabled: false
            windowTitle: root.windowTitle
            windowIcon: root.windowIcon
            windowIconColored: root.windowIconColored
            captionActionVisible: root.captionActionVisible
            captionActionIcon: root.captionActionIcon
            captionActionToolTip: root.captionActionToolTip
            captionActionEnabled: root.captionActionEnabled
            shadowMode: root.shadowMode
            micaEnabled: root.micaEnabled
            lazyLoading: root.lazyLoading
            lazyLoadingStyle: root.lazyLoadingStyle
            loadingText: root.loadingText
            splashSubtitle: root.splashSubtitle
            navigationItems: root.navItems
            bottomNavigationItems: root.bottomNavItems
            pageSources: root.pagePaths
            onBottomItemClicked: (index) => {
                if (index === 0) console.log("Avatar clicked")
            }
            onCaptionActionTriggered: root.handleCaptionAction()
        }
    }
    
    property Component filledSplitWindowComponent: Component {
        FluentInternal.WindowsFilled {
            width: root.windowWidth; height: root.windowHeight
            visible: false
            splashEnabled: false
            windowTitle: root.windowTitle
            windowIcon: root.windowIcon
            windowIconColored: root.windowIconColored
            captionActionVisible: root.captionActionVisible
            captionActionIcon: root.captionActionIcon
            captionActionToolTip: root.captionActionToolTip
            captionActionEnabled: root.captionActionEnabled
            shadowMode: root.shadowMode
            micaEnabled: root.micaEnabled
            lazyLoading: root.lazyLoading
            lazyLoadingStyle: root.lazyLoadingStyle
            loadingText: root.loadingText
            splashSubtitle: root.splashSubtitle
            navigationItems: root.navItems
            bottomNavigationItems: root.bottomNavItems
            pageSources: root.pagePaths
            onBottomItemClicked: (index) => {
                if (index === 0) console.log("Avatar clicked")
            }
            onCaptionActionTriggered: root.handleCaptionAction()
        }
    }

    property Component leftNavigationWindowComponent: Component {
        FluentInternal.WindowsLeftNavigation {
            width: root.windowWidth; height: root.windowHeight
            visible: false
            splashEnabled: false
            windowTitle: root.windowTitle
            windowIcon: root.windowIcon
            windowIconColored: root.windowIconColored
            captionActionVisible: root.captionActionVisible
            captionActionIcon: root.captionActionIcon
            captionActionToolTip: root.captionActionToolTip
            captionActionEnabled: root.captionActionEnabled
            shadowMode: root.shadowMode
            micaEnabled: root.micaEnabled
            lazyLoading: root.lazyLoading
            lazyLoadingStyle: root.lazyLoadingStyle
            loadingText: root.loadingText
            splashSubtitle: root.splashSubtitle
            navigationItems: root.navItems
            bottomNavigationItems: root.bottomNavItems
            pageSources: root.pagePaths
            onBottomItemClicked: (index) => {
                if (index === 0) console.log("Avatar clicked")
            }
            onCaptionActionTriggered: root.handleCaptionAction()
        }
    }

}
