// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import "../../../.."
import "../../../data"
import "../../../../effects"
import QtQuick
import QtQuick.Window  // After library import: native Window type stays unshadowed 置于库import后:原生Window名归库后不被覆盖

// TooltipCoreWindow - Native tooltip surface for TooltipCore TooltipCore 的原生提示表面
// Owns the tooltip window, its visuals, animations and follow-anchor timer.
// 拥有提示窗口、视觉、动画与跟随锚点定时器。
Item {
    id: windowHost

    // ==================== Required Props 必需属性 ====================
    required property var tooltipControl

    // ==================== Readonly State 只读状态 ====================
    readonly property bool windowVisible: tipWindow ? tipWindow.visible : false

    // ==================== Public Methods 公开方法 ====================
    function reposition(globalX, globalY) {
        if (!tipWindow) return
        tipWindow.x = globalX
        tipWindow.y = globalY
    }

    function open() {
        if (!tipWindow) return
        animOut.stop()
        tipWindow.visible = true
        animIn.start()
    }

    function close() {
        if (!tipWindow) return
        animIn.stop()
        animOut.start()
    }

    // ==================== Size 尺寸 ====================
    objectName: "tooltipWindowHost"
    width: 0
    height: 0

    // ==================== Content 内容 ====================
    // Follow a moving anchor only after the native host exists.
    // 仅在原生宿主创建后跟随移动锚点。
    TooltipFollowAnchorTimer {
        id: followTimer

        host: windowHost.tooltipControl
        nativeHost: windowHost
    }

    // Tooltip window 独立提示窗口
    Window {
        id: tipWindow

        flags: Qt.ToolTip | Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint
        color: Enums.transparent
        width: windowHost.tooltipControl.tooltipWidth
        height: windowHost.tooltipControl.tooltipHeight
        visible: false

        // Content container for scale animation 用于缩放动画的内容容器
        Item {
            id: content

            objectName: "tooltipContent"
            anchors.fill: parent
            opacity: 0
            scale: 0.8
            transformOrigin: Item.Center

            // Background styling 背景样式
            ShadowedRectangle {
                id: tipBackground

                anchors.fill: parent
                radius: windowHost.tooltipControl._tooltipRadius
                color: windowHost.tooltipControl._tooltipBackground
                border.width: windowHost.tooltipControl._tooltipBorderWidth
                border.color: windowHost.tooltipControl._tooltipBorderColor
                shadowLevel: windowHost.tooltipControl._tooltipShadowLevel
                shadowVisible: Enums.usesSoftElevation || Enums.usesNeumorphicElevation

                // Neo hard shadow neo 硬阴影
                NeoShadow {
                    target: tipBackground
                    visible: Enums.isNeobrutalism
                    z: -1
                }

                // ==================== Content 内容 ====================
                Label {
                    anchors.centerIn: parent
                    text: windowHost.tooltipControl.text
                    type: Enums.label.type_caption
                    color: Enums.textColor.primary
                }
            }
        }

        // Animations 动画
        ParallelAnimation {
            id: animIn

            NumberAnimation { target: content; property: "opacity"; from: 0.0; to: 1.0; duration: Enums.duration.normal }
            NumberAnimation { target: content; property: "scale"; from: 0.8; to: 1.0; duration: Enums.duration.normal; easing.type: Easing.OutBack }
        }
        ParallelAnimation {
            id: animOut

            onFinished: if (tipWindow) tipWindow.visible = false

            NumberAnimation { target: content; property: "opacity"; from: 1.0; to: 0.0; duration: Enums.duration.normal }
            NumberAnimation { target: content; property: "scale"; from: 1.0; to: 0.8; duration: Enums.duration.normal }
        }
    }
}
