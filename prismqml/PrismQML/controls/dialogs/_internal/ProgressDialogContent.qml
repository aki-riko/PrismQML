// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import "../../.."
import "../../icons"
import "../../feedback"
import "../../data"

// ProgressDialogContent - Progress dialog ring and text row 进度对话框的进度环与文字行
// Owns the dialog's horizontal content layout.
// 拥有对话框的水平内容布局。
Row {
    id: contentRow

    // ==================== Required Props 必需属性 ====================
    required property var dialogControl

    // ==================== Size 尺寸 ====================
    anchors.centerIn: parent
    spacing: Enums.spacing.xxxl

    // Progress indicator 进度指示器
    Item {
        id: progressIndicator

        width: contentRow.dialogControl.ringSize
        height: contentRow.dialogControl.ringSize
        anchors.verticalCenter: parent.verticalCenter

        ProgressRing {
            id: progressRing

            anchors.fill: parent
            strokeWidth: contentRow.dialogControl.ringStrokeWidth
            // Negative progress is indeterminate; otherwise use the bounded range.
            // 负进度表示不确定状态，否则使用固定百分比范围。
            indeterminate: contentRow.dialogControl._isIndeterminate
            value: contentRow.dialogControl._isIndeterminate
                ? contentRow.dialogControl._progressMinimum
                : contentRow.dialogControl.progress
            from: contentRow.dialogControl._progressMinimum
            to: contentRow.dialogControl._progressMaximum
        }

        Icon {
            objectName: "progressDialogCompletionIcon"
            anchors.centerIn: parent
            iconSize: Enums.iconSize.xxl
            icon: contentRow.dialogControl._progressComplete
                ? Enums.icon.checkmark : contentRow.dialogControl.progressIcon
            color: progressRing.progressColor
            visible: icon !== ""
        }
    }

    // Text column 文字列
    Column {
        anchors.verticalCenter: parent.verticalCenter
        spacing: Enums.spacing.s

        // Title 标题 - 20px bold
        Label {
            text: contentRow.dialogControl.title
            type: Enums.label.type_subtitle
            color: Enums.textColor.primary
            visible: text !== ""
        }

        // Content 内容 - 14px accent color
        Label {
            text: contentRow.dialogControl.content
            type: Enums.label.type_body
            color: Enums.accentColor  // Theme color 主题色
            wrapMode: Text.WordWrap
            width: Math.min(implicitWidth, 300)
            visible: text !== ""
        }
    }
}
