// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import "../../.."
import QtQuick  // After library import: unprefixed native types stay unshadowed 置于库import后:去前缀后保原生类型不被库覆盖
import QtQuick.Layouts

// DataWidgetFooter - Data widget footer bar 数据组件底栏
// Keeps the footer text and layout out of the content helper.
// 把底栏文本与布局从内容层中拆出。
Rectangle {
    id: footerBar

    // ==================== Required Props 必需属性 ====================
    required property var dataControl

    // ==================== Size 尺寸 ====================
    Layout.fillWidth: true
    height: Enums.controlSize.inputHeightCompact
    color: dataControl.headerColor
    radius: dataControl._effectiveBorderRadius
    visible: dataControl.showFooter && dataControl.itemCount > 0
    opacity: visible ? 1 : 0

    Behavior on opacity {
        enabled: dataControl.animated
        NumberAnimation {
            duration: Enums.duration.normal
            easing.type: Easing.OutCubic
        }
    }

    // Top half fill 顶部半圆填充
    Rectangle {
        anchors.top: parent.top
        width: parent.width
        height: parent.height / 2
        color: parent.color
    }

    Label {
        anchors.centerIn: parent
        type: Enums.label.type_caption
        text: dataControl.footerText
              ? dataControl.footerText.replace("{count}", dataControl.itemCount)
              : Enums.trCount("total_items", dataControl.itemCount)
        font.pixelSize: Enums.typography.captionCompact
        color: dataControl.secondaryColor
    }
}
