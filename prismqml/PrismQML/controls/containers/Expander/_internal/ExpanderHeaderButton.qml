// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import "../../../.."
import "../../../icons"

// ExpanderHeaderButton - Expand/collapse affordance for the header 头部展开/收起入口
// Owns the button background and rotating chevron.
// 拥有按钮背景与旋转箭头。
Item {
    id: expandButton

    // ==================== Required Props 必需属性 ====================
    required property var expanderControl
    required property bool pressed
    required property bool touchActive

    // ==================== Size 尺寸 ====================
    anchors.verticalCenter: parent.verticalCenter
    width: Enums.controlSize.expanderIconSize
    height: Enums.controlSize.expanderIconSize

    // ==================== Content 内容 ====================
    Rectangle {
        anchors.fill: parent
        radius: Enums.surfaceRadius(Enums.radius.small)
        color: {
            if (expandButton.pressed) return Enums.stateColor.expandBtnPressed
            if (expandButton.touchActive) return Enums.stateColor.expandBtnHover
            return Enums.transparent
        }
    }

    // Arrow icon with rotation 带旋转的箭头图标
    Icon {
        anchors.centerIn: parent
        iconSize: Enums.iconSize.tiny
        icon: Enums.icon.chevron_down
        color: Enums.textColor.secondary
        rotation: expandButton.expanderControl.expanded ? 180 : 0

        Behavior on rotation {
            NumberAnimation {
                duration: Enums.duration.medium
                easing.type: Easing.OutQuad
            }
        }
    }
}
