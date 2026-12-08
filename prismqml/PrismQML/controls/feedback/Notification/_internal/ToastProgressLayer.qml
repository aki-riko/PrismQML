// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import QtQuick.Effects
import "../../../../"
import "../../Progress"
import "../../../icons"

// ToastProgressLayer - Toast progress bar and ring layer Toast 进度条与进度环层
// A Loader root keeps the object budget unchanged while the progress branches move out
// of the toast content helper.
// 以 Loader 为根，保证对象预算不变，同时把进度分支移出 Toast 内容层。
Loader {
    id: progressLayer

    // ==================== Required Props 必需属性 ====================
    required property var toast

    // ==================== Size 尺寸 ====================
    active: progressLayer.toast._isBarMode || progressLayer.toast._isRingMode
    x: progressLayer.toast._isRingMode ? Enums.infoBarMetrics.margin : 0
    y: progressLayer.toast._isRingMode
        ? (progressLayer.toast._isVertical
           ? Enums.spacing.l
           : ((parent ? parent.height : 0) - height) / 2)
        : 0
    width: progressLayer.toast._isRingMode
        ? Enums.infoBarMetrics.iconContainerSize
        : (parent ? parent.width : 0)
    height: progressLayer.toast._isRingMode
        ? Enums.infoBarMetrics.iconContainerSize
        : (parent ? parent.height : 0)
    sourceComponent: progressLayer.toast._isBarMode
        ? barComponent
        : (progressLayer.toast._isRingMode ? ringComponent : null)

    // ==================== Content 内容 ====================
    Component {
        id: barComponent

        // Progress bar 进度条（参考 Button 圆角裁剪方案）
        Item {
            Rectangle {
                id: toastProgressMask

                objectName: "toastProgressMask"
                anchors.fill: parent
                radius: progressLayer.toast._toastRadius
                layer.enabled: progressLayer.toast._isBarMode
                visible: false
            }

            Item {
                id: toastProgressContent

                objectName: "toastProgressContent"
                anchors.fill: parent
                layer.enabled: progressLayer.toast._isBarMode
                layer.effect: MultiEffect {
                    maskEnabled: true
                    maskSource: toastProgressMask
                    maskThresholdMin: 0.5
                    maskSpreadAtMin: 0.0
                }

                ProgressBar {
                    objectName: "toastProgressBar"
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    height: Enums.spacing.xs
                    value: progressLayer.toast.progress * 100
                    from: 0
                    to: 100
                    indeterminate: progressLayer.toast.feature
                                   === Enums.notification.feature_indeterminate_bar
                }
            }
        }
    }

    Component {
        id: ringComponent

        // Progress ring container: ref InfoBar margins and size 进度环容器：参考 InfoBar 的边距和尺寸
        Item {
            id: toastRingContainer

            ProgressRing {
                objectName: "toastProgressRing"
                anchors.centerIn: parent
                width: Enums.infoBarMetrics.iconSize
                height: width
                strokeWidth: Enums.border.normal
                value: progressLayer.toast.progress * 100
                from: 0
                to: 100
                indeterminate: progressLayer.toast.feature
                               === Enums.notification.feature_indeterminate_ring
                               && toastRingContainer.visible && progressLayer.toast.visible
                visible: !progressLayer.toast._progressComplete && (
                    progressLayer.toast.feature === Enums.notification.feature_progress_ring ||
                    (progressLayer.toast.feature === Enums.notification.feature_indeterminate_ring
                     && progressLayer.toast.visible)
                )
            }

            Icon {
                objectName: "toastProgressStateIcon"
                anchors.centerIn: parent
                iconSize: Enums.iconSize.micro
                icon: progressLayer.toast.progressIcon
                color: Enums.accentColor
                visible: !progressLayer.toast._progressComplete && icon !== ""
            }

            // Complete icon 完成图标
            Icon {
                objectName: "toastProgressCompleteIcon"
                anchors.centerIn: parent
                iconSize: Enums.infoBarMetrics.iconSize
                icon: Enums.icon.checkmark
                color: Enums.accentColor
                visible: progressLayer.toast._progressComplete
                opacity: 0

                NumberAnimation on opacity {
                    running: progressLayer.toast._progressComplete
                    from: 0; to: 1
                    duration: Enums.duration.normal
                }
            }
        }
    }
}
