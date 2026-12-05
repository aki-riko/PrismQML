// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import QtQuick.Effects
import ".."
import "../effects"
import "../controls/data/Label"

// NavigationViewItem - Expandable navigation item 展开式导航项
// Horizontal layout: icon+text, supports compact mode 水平布局
Item {
    id: control
    
    // ==================== Public Props 公开属性 ====================
    property string text: ""
    property string icon: ""
    property bool selected: false
    property bool compact: false  // Compact mode (icon only) 紧凑模式
    property bool selectable: true  // Whether item can be selected 是否可选中
    // Grouping support 分组支持
    property bool hasChildren: false  // Row owns child rows 该行拥有子行
    property bool expanded: false  // Children are currently shown 子行当前可见
    property int depth: 0  // Nesting depth, 0 for top-level rows 嵌套深度, 顶层为 0
    property int indentPerLevel: Enums.spacing.xl  // Indent per nesting level 每层缩进

    // Tooltip support 工具提示支持
    property string toolTipText: ""
    property int toolTipDuration: Enums.duration.persistent
    property int toolTipShowDelay: Enums.duration.tooltipShowDelay
    property int toolTipHideDelay: Enums.duration.none
    property int toolTipPosition: Enums.position.top
    property int toolTipTextAlignment: Text.AlignLeft

    // ==================== Internal Props 内部属性 ====================
    property bool _toolTipShowPending: false
    property bool _toolTipSupportTracksHover: true
    
    // ==================== Readonly State 只读状态 ====================
    // Tooltip support owns the hover lifecycle while active
    // Tooltip 支持层激活期间负责维护悬停生命周期
    readonly property bool _toolTipHovered:
        !!(_toolTipLoader.item && _toolTipLoader.item.toolTipHovering)
    readonly property bool _effectiveHovered:
        _toolTipLoader.item ? _toolTipHovered : mouseArea.containsMouse
    readonly property bool hovered: _effectiveHovered
    readonly property bool pressed: mouseArea.pressed
    // Touch has no hover preview: on touch the hover treatment follows the press
    // 触摸没有 hover 预览: 触摸端 hover 视觉只在按压时生效, 避免松手后残留
    readonly property bool _touchActive: Touch.feedback(
        control._effectiveHovered,
        mouseArea.pressed)
    readonly property color accentColor: Enums.accentColor
    readonly property int _navItemRadius: Enums.radius.card
    readonly property color _navItemBackground: {
        if (control.selected) return Enums.stateColor.navSelected
        if (control.pressed || control._touchActive) return control._touchActive ? Enums.stateColor.hover : Enums.stateColor.pressed
        return Enums.transparent
    }
    readonly property int _navItemBorderWidth: 0
    readonly property color _navItemBorderColor: Enums.transparent
    readonly property color _navItemContentColor: control.selected ? control.accentColor : Enums.textColor.primary

    // ==================== Signals 信号 ====================
    signal clicked()
    // Emitted when a group row asks to toggle its children
    // 分组行请求切换子行时发射
    signal expandToggled()
    signal _toolTipTimersCanceled()

    // ==================== Public Methods 公开方法 ====================
    function showToolTip() {
        if (toolTipText === "") return
        _toolTipShowPending = true
        if (_toolTipLoader.item) _toolTipLoader.item.showToolTip()
    }

    function hideToolTip() {
        _cancelToolTipTimers()
        if (_toolTipLoader.item) _toolTipLoader.item.hideToolTip()
        else _toolTipShowPending = false
    }

    // ==================== Internal Methods 内部方法 ====================
    function _cancelToolTipTimers() {
        if (_toolTipLoader.item) _toolTipLoader.item.cancelTimers()
        _toolTipTimersCanceled()
    }

    function _startToolTipShowTimer() {
        if (_toolTipLoader.item) _toolTipLoader.item.startShowTimer()
    }

    function _stopToolTipShowTimer() {
        if (_toolTipLoader.item) _toolTipLoader.item.stopShowTimer()
    }

    function _startToolTipHideTimer() {
        if (_toolTipLoader.item) _toolTipLoader.item.startHideTimer()
    }

    function _dismissToolTip() {
        _cancelToolTipTimers()
        if (_toolTipLoader.item) _toolTipLoader.item.dismissToolTip()
        else _toolTipShowPending = false
    }
    
    // ==================== Size 尺寸 ====================
    implicitWidth: parent ? parent.width : Enums.controlSize.navPanelExpandWidth
    implicitHeight: Enums.controlSize.navItemHeight
    clip: true  // Clip overflow content, hide text in compact mode 裁剪超出内容，紧凑模式下隐藏文本
    
    // ==================== Content 内容 ====================
    // Background 背景
    Rectangle {
        id: bg
        anchors.fill: parent
        radius: control._navItemRadius
        
        color: control._navItemBackground
        border.width: control._navItemBorderWidth
        border.color: control._navItemBorderColor
        
        // No animation to avoid flicker 无动画避免闪烁
    }
    
    // Selection indicator managed by NavigationView 选中指示条由 NavigationView 管理
    // Removed: indicator is now managed by NavigationView with slide animation 已移除：指示条现在由NavigationView统一管理，支持滑动动画
    
    // Content (horizontal layout) 内容（水平布局）
    // Icon position: center in visible area in compact mode 图标位置：紧凑模式下需要在可见区域内居中
    // Visible area width = navPanelCompactWidth - navPanelPaddingH * 2 = 48 - 4*2 = 40px
    // Icon center = (40 - 20) / 2 = 10px
    Row {
        // Icon type check 图标判断
        readonly property bool isPathIcon: control.icon.length > 0 && 
            (control.icon.startsWith("file:") || control.icon.startsWith("qrc:") || 
             control.icon.endsWith(".svg") || control.icon.endsWith(".png") ||
             control.icon.endsWith(".jpg") || control.icon.endsWith(".jpeg"))

        // Check if avatar image (non-svg images need circular clipping) 是否为头像图片（非svg的图片需要圆形裁剪）
        readonly property bool isAvatarIcon: isPathIcon && !control.icon.endsWith(".svg")

        anchors.left: parent.left
        anchors.leftMargin: (Enums.controlSize.navPanelCompactWidth - Enums.controlSize.navPanelPaddingH * 2 - Enums.iconSize.xl) / 2
        anchors.verticalCenter: parent.verticalCenter
        spacing: Enums.spacing.l
        // Nested rows indent from the same origin; compact mode never indents
        // because it renders icons only. 嵌套行以同一原点缩进; 紧凑模式只画图标, 不缩进。
        transform: Translate {
            x: control.compact ? 0 : control.depth * control.indentPerLevel
        }
        
        Loader {
            anchors.verticalCenter: parent.verticalCenter
            active: control.icon !== ""
            sourceComponent: parent.isAvatarIcon
                ? avatarIconComponent
                : parent.isPathIcon
                    ? svgIconComponent
                    : textIconComponent
        }

        // SVG icon (apply color overlay) SVG图标（应用颜色叠加）
        Component {
            id: svgIconComponent

            Image {
                id: svgImage

                width: Enums.iconSize.xl
                height: Enums.iconSize.xl
                source: control.icon
                fillMode: Image.PreserveAspectFit

                // High quality scaling 高质量缩放
                sourceSize: Qt.size(width * Screen.devicePixelRatio, height * Screen.devicePixelRatio)
                smooth: true
                antialiasing: true

                // Apply color overlay for theme-aware icons 应用颜色叠加实现主题感知
                layer.enabled: svgImage.status === Image.Ready
                layer.effect: ColorOverlay {
                    color: control._navItemContentColor
                }
            }
        }

        // Avatar image (circular clipping, no color overlay) 头像图片（圆形裁剪，不应用颜色叠加）
        Component {
            id: avatarIconComponent

            Item {
                id: avatarContainer

                width: Enums.iconSize.xl
                height: Enums.iconSize.xl

                Image {
                    id: avatarImage

                    anchors.fill: parent
                    source: control.icon
                    fillMode: Image.PreserveAspectCrop
                    // High quality scaling 高质量缩放
                    sourceSize: Qt.size(width * Screen.devicePixelRatio, height * Screen.devicePixelRatio)
                    smooth: true
                    antialiasing: true

                    layer.enabled: avatarImage.status === Image.Ready
                    layer.smooth: true
                    layer.effect: MultiEffect {
                        maskEnabled: true
                        maskThresholdMin: 0.5
                        maskSpreadAtMin: 1.0
                        maskSource: ShaderEffectSource {
                            sourceItem: Rectangle {
                                width: avatarContainer.width
                                height: avatarContainer.height
                                radius: width / 2
                                antialiasing: true
                            }
                        }
                    }
                }
            }
        }

        // Emoji/text icon Emoji/文字图标
        Component {
            id: textIconComponent

            Label {
                type: Enums.label.type_subtitle
                text: control.icon
                color: control._navItemContentColor

                Behavior on color { ColorAnimation { duration: Enums.duration.fast } }
            }
        }
        
        // Text (hidden in compact mode) 文字（紧凑模式下隐藏）
        Label {
            type: Enums.label.type_body_small
            anchors.verticalCenter: parent.verticalCenter
            text: control.text
            visible: !control.compact
        }
    }
    
    // Expand chevron for group rows 分组行的展开箭头
    // Anchored to the row instead of the content Row so indentation cannot push
    // it out of view. 锚到整行而非内容 Row, 避免缩进把它推出可视区。
    // Loaded for group rows only, so leaf rows create no extra icon renderer.
    // 仅分组行加载, 叶子行不额外创建图标渲染器。
    Loader {
        id: expandChevronLoader

        anchors.right: parent.right
        anchors.rightMargin: Enums.spacing.m
        anchors.verticalCenter: parent.verticalCenter
        active: control.hasChildren
        visible: !control.compact
        sourceComponent: Component {
            Icon {
                id: expandChevron

                objectName: "navigationViewItemExpandChevron"
                icon: Enums.icon.chevron_down
                iconSize: Enums.iconSize.s
                color: control._navItemContentColor
                rotation: control.expanded ? 0 : -90
                // Turns with the rows, as TreeMenuDelegate does 与行同步转动, 同 TreeMenuDelegate
                Behavior on rotation {
                    NumberAnimation {
                        duration: Enums.duration.fast
                        easing.type: Easing.OutCubic
                    }
                }
            }
        }
    }

    // Mouse interaction 鼠标交互
    MouseArea {
        id: mouseArea
        anchors.fill: parent
        enabled: control.enabled
        hoverEnabled: true
        onClicked: {
            // A group row toggles its children; leaves keep the plain click path.
            // 分组行切换子行; 叶子行保持原有点击路径。
            if (control.hasChildren) control.expandToggled()
            else control.clicked()
        }
    }

    Loader {
        id: _toolTipLoader
        objectName: "_toolTipLoader"
        anchors.fill: parent
        active: control.toolTipText !== ""
        source: "../controls/containers/_internal/WidgetToolTipSupport.qml"

        onLoaded: {
            if (!item) return
            item.widget = control
            if (control._toolTipShowPending) item.showToolTip()
        }
    }
}
