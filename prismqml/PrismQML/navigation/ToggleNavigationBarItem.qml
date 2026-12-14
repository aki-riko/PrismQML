// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import ".."
import "../controls/icons"
import "../controls/data/Label"

// ToggleNavigationBarItem - Toggle navigation bar row 切换导航栏项
// Horizontal layout: icon+text, hover/pressed states 水平布局: 图标+文字, 悬停/按下态
Item {
    id: control

    // ==================== Public Props 公开属性 ====================
    property string text: ""
    property string icon: ""
    property bool selected: false
    // Grouping support 分组支持
    property bool hasChildren: false  // Row owns child rows 该行拥有子行
    property bool expanded: false  // Children are currently shown 子行当前可见
    // Neutral selection (WinUI Left): the row paints a static selected surface
    // and keeps normal text; the host's accent bar carries the motion. The
    // default leaves the surface to the host's accent capsule.
    // 中性选中 (WinUI Left): 行自绘静态选中底色并保持常规文字色, 动效由宿主的
    // 强调竖条承载。默认由宿主的强调色胶囊充当底色。
    property bool neutralSelection: false
    property int depth: 0  // Nesting depth, 0 for top-level rows 嵌套深度, 顶层为 0
    property int indentPerLevel: Enums.spacing.xl  // Indent per nesting level 每层缩进

    // ==================== Readonly State 只读状态 ====================
    readonly property bool hovered: hoverHandler.hovered
    readonly property bool pressed: tapHandler.pressed
    // Selected content colour: accent on the accent capsule, normal text on a
    // neutral selected surface. 选中内容色: 强调色胶囊上用强调前景, 中性选中底色上用常规文字。
    readonly property color _selectedContentColor: control.neutralSelection
        ? Enums.textColor.primary : Enums.accentForeground
    // Touch has no hover preview: on touch the hover treatment follows the press
    // 触摸没有 hover 预览: 触摸端 hover 视觉只在按压时生效, 避免松手后残留
    readonly property bool _touchActive: Touch.feedback(hovered, pressed)
    // Intrinsic width, so hosts can size to content instead of filling.
    // 固有宽度, 便于宿主按内容而非填充来定宽。
    readonly property real contentWidth: navContent.implicitWidth

    // ==================== Signals 信号 ====================
    signal clicked()
    // Emitted when a group row asks to toggle its children
    // 分组行请求切换子行时发射
    signal expandToggled()

    height: Enums.controlSize.buttonHeight

    // ==================== Content 内容 ====================
    Rectangle {
        anchors.fill: parent
        radius: Enums.radius.small
        objectName: "toggleNavigationBarItemSurface"
        // A neutral selected row shows its surface instantly, without animation.
        // 中性选中行的底色立即出现, 不带动画。
        visible: control.selected
            ? control.neutralSelection
            : (control._touchActive || control.pressed)
        color: control.selected ? Enums.stateColor.navSelected :
               control.pressed ? Enums.stateColor.transparentPressed :
               control._touchActive ? Enums.stateColor.transparentHover :
               Enums.transparent
    }

    Row {
        id: navContent
        anchors.left: parent.left
        anchors.leftMargin: Enums.spacing.m
        anchors.verticalCenter: parent.verticalCenter
        spacing: control.icon !== "" && control.text !== "" ? Enums.spacing.s : 0
        // Nested rows indent from the same origin 嵌套行以同一原点缩进
        transform: Translate { x: control.depth * control.indentPerLevel }

        Icon {
            icon: control.icon
            iconSize: Enums.iconSize.m
            color: control.selected ? control._selectedContentColor : Enums.textColor.primary
            visible: control.icon !== ""
            anchors.verticalCenter: parent.verticalCenter
        }

        Label {
            type: Enums.label.type_body
            text: control.text
            color: control.selected ? control._selectedContentColor : Enums.textColor.primary
            visible: control.text !== ""
            anchors.verticalCenter: parent.verticalCenter
        }
    }

    // Expand chevron for group rows 分组行的展开箭头
    // Anchored to the row so indentation cannot push it out of view.
    // 锚到整行, 避免缩进把它推出可视区。
    // Loaded for group rows only, so leaf rows create no extra icon renderer.
    // 仅分组行加载, 叶子行不额外创建图标渲染器。
    Loader {
        id: expandChevronLoader

        anchors.right: parent.right
        anchors.rightMargin: Enums.spacing.m
        anchors.verticalCenter: parent.verticalCenter
        active: control.hasChildren
        sourceComponent: Component {
            Icon {
                id: expandChevron

                objectName: "toggleNavigationBarItemExpandChevron"
                icon: Enums.icon.chevron_down
                iconSize: Enums.iconSize.s
                color: control.selected ? control._selectedContentColor : Enums.textColor.primary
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

    HoverHandler { id: hoverHandler; cursorShape: Qt.PointingHandCursor }
    TapHandler {
        id: tapHandler
        onTapped: {
            // A group row toggles its children; leaves keep the plain click path.
            // 分组行切换子行; 叶子行保持原有点击路径。
            if (control.hasChildren) control.expandToggled()
            else control.clicked()
        }
    }
}
