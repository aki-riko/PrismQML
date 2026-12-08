// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import "../../.."
import QtQuick  // After library import: unprefixed native types stay unshadowed 置于库import后:去前缀后保原生类型不被库覆盖

// DataWidgetStatusArea - Empty state and loading skeleton 空状态与骨架屏
// Owns the placeholder layers that share the data widget body area.
// 拥有数据组件主体区域共用的占位层。
Item {
    id: statusArea

    // ==================== Required Props 必需属性 ====================
    required property var dataControl

    // ==================== Size 尺寸 ====================
    anchors.fill: parent

    // Empty state 空状态
    Item {
        id: emptyArea

        anchors.fill: parent
        visible: dataControl.itemCount === 0 && !dataControl.loading
        opacity: visible ? 1 : 0
        scale: visible ? 0.95 : 1

        Behavior on opacity {
            enabled: dataControl.animated
            NumberAnimation {
                duration: Enums.duration.enter
                easing.type: Easing.OutCubic
            }
        }
        Behavior on scale {
            enabled: dataControl.animated
            NumberAnimation {
                duration: Enums.duration.enter
                easing.type: Easing.OutCubic
            }
        }

        Label {
            anchors.centerIn: parent
            type: Enums.label.type_body
            text: dataControl.emptyText
            color: dataControl.secondaryColor
        }
    }

    // Loading skeleton 骨架屏
    Item {
        id: skeletonArea

        anchors.fill: parent
        visible: dataControl.loading
        opacity: dataControl.loading ? 1 : 0

        Behavior on opacity {
            enabled: dataControl.animated
            NumberAnimation {
                duration: Enums.duration.enter
                easing.type: Easing.OutCubic
            }
        }

        Column {
            anchors.fill: parent
            anchors.margins: Enums.spacing.m
            spacing: Enums.spacing.s

            Repeater {
                model: dataControl.loading ? Math.min(
                    5,
                    Math.max(3, Math.floor(
                        (skeletonArea.height - Enums.spacing.m * 2)
                        / (dataControl.rowHeight + Enums.spacing.s)
                    ))
                ) : 0

                Skeleton {
                    width: parent ? parent.width : 0
                    height: dataControl.rowHeight - Enums.spacing.s
                    loading: dataControl.loading
                }
            }
        }
    }
}
