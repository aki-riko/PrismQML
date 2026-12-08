// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import "../../.."

// SegmentedStrip - Segmented control item strip 分段控件项目条带
// Flow switches the main axis without a second delegate tree.
// Flow 切换主轴, 无需第二棵委托树。
Flow {
    id: segmentRow

    // ==================== Required Props 必需属性 ====================
    required property var segmentedControl

    // ==================== Public Props 公开属性 ====================
    property alias repeater: repeater

    // ==================== Content 内容 ====================
    flow: segmentRow.segmentedControl.vertical ? Flow.TopToBottom : Flow.LeftToRight
    anchors.centerIn: parent
    spacing: Enums.spacing.none

    Repeater {
        id: repeater
        model: segmentRow.segmentedControl._safeItems

        SegmentedItem {
            segmentedControl: segmentRow.segmentedControl
        }
    }
}
