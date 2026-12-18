// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import ".."

// LeftPanelResizeHandle - Draggable divider between the left panel and content
// 左栏分隔拖拽手柄 - 左侧面板与内容区之间的可拖动分隔条
Item {
    id: root

    // ==================== Required Props 必需属性 ====================
    required property var targetWindow  // Window whose leftPanelWidth is driven 被调整左栏宽度的窗口

    // ==================== Internal Props 内部属性 ====================
    property real _pressX: 0
    property int _pressWidth: 0

    // ==================== Readonly State 只读状态 ====================
    readonly property real _minWidth: Enums.window.navPanelMinWidth
    readonly property real _frameWidth: parent ? parent.width : 0
    readonly property real _maxWidth: Math.max(_minWidth, _frameWidth - _minWidth)
    // Touch has no hover preview: on touch the hover treatment follows the press
    // 触摸没有 hover 预览: 触摸端 hover 视觉只在按压时生效, 避免松手后残留
    readonly property bool _touchActive: Touch.feedback(handleArea.containsMouse, handleArea.pressed)
    readonly property color _handleColor: handleArea.pressed
        ? Enums.stateColor.controlBgPressed
        : (_touchActive ? Enums.stateColor.controlBgHover
                        : Enums.stateColor.controlBgTransparent)
    readonly property color _gripColor: handleArea.pressed
        ? Enums.stateColor.indicatorActive
        : (_touchActive ? Enums.stateColor.indicatorHover
                        : Enums.stateColor.indicator)

    // ==================== Internal Methods 内部方法 ====================
    function _boundedWidth(candidate) {
        if (!isFinite(candidate)) return root.targetWindow.leftPanelWidth
        return Math.max(root._minWidth, Math.min(root._maxWidth, Math.round(candidate)))
    }

    function _clampPaneWidth() {
        if (root._maxWidth <= root._minWidth) return
        if (root.targetWindow.leftPanelWidth > root._maxWidth) {
            root.targetWindow.leftPanelWidth = root._maxWidth
        }
    }

    // ==================== Size 尺寸 ====================
    width: Enums.window.navPanelResizeHandleWidth

    // ==================== Content 内容 ====================
    Rectangle {
        anchors.fill: parent
        color: root._handleColor
        HoverBehavior on color {
            active: root._touchActive && !handleArea.pressed
            enterDuration: Enums.duration.fast
        }

        // Grip pill — draggable cue 药丸抓手, 提示可拖拽
        Rectangle {
            id: grip

            readonly property int gripLength: (root._touchActive || handleArea.pressed)
                ? Enums.window.navPanelResizeGripLengthActive
                : Enums.window.navPanelResizeGripLength

            anchors.centerIn: parent
            width: Enums.border.thick
            height: gripLength
            radius: Enums.radius.pill
            color: root._gripColor

            HoverBehavior on height {
                active: root._touchActive && !handleArea.pressed
                enterDuration: Enums.duration.fast
            }
            HoverBehavior on color {
                active: root._touchActive && !handleArea.pressed
                enterDuration: Enums.duration.fast
            }
        }
    }

    MouseArea {
        id: handleArea

        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.SplitHCursor

        onPressed: (mouse) => {
            root._pressX = mapToItem(root.targetWindow.contentItem, mouse.x, 0).x
            root._pressWidth = Math.max(root.targetWindow.leftPanelWidth, root._minWidth)
        }

        onPositionChanged: (mouse) => {
            if (!pressed) return
            var currentX = mapToItem(root.targetWindow.contentItem, mouse.x, 0).x
            var direction = Enums.isRtl ? -1 : 1
            root.targetWindow.leftPanelWidth = root._boundedWidth(
                root._pressWidth + (currentX - root._pressX) * direction
            )
        }

        onDoubleClicked: {
            // Double-click resets to the shell's default pane width.
            // 双击复位到外壳默认面板宽度。
            root.targetWindow.leftPanelWidth = root._boundedWidth(
                Enums.controlSize.navPanelLeftWidth
            )
        }
    }

    Connections {
        function onWidthChanged() {
            root._clampPaneWidth()
        }

        target: root.parent
    }
}
