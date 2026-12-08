// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import "../../../.."
import QtQuick
import QtQuick.Window  // After library import: native Window type stays unshadowed 置于库import后:原生Window名归库后不被覆盖

// TipArrowWindow - Native arrow surface for tip popups 提示弹层的原生箭头表面
// Keeps the arrow window and its canvas out of the tip popup entry.
// 把箭头窗口及其画布从提示弹层入口中拆出。
Window {
    id: arrowWindow

    // ==================== Required Props 必需属性 ====================
    required property var popupControl
    required property var positionHelper

    // ==================== Public Methods 公开方法 ====================
    function showAt(position) {
        x = position.x
        y = position.y
        show()
        raise()
        requestArrowPaint()
    }

    function requestArrowPaint() { arrowCanvas.requestPaint() }

    // ==================== Content 内容 ====================
    objectName: "tipArrowWindow"
    flags: Qt.Tool | Qt.FramelessWindowHint | Qt.NoDropShadowWindowHint | Qt.WindowStaysOnTopHint
    color: Enums.transparent
    width: (arrowWindow.positionHelper.isLeft || arrowWindow.positionHelper.isRight)
           ? (arrowWindow.positionHelper.tailSize + 28) : 44
    height: (arrowWindow.positionHelper.isTop || arrowWindow.positionHelper.isBottom)
            ? (arrowWindow.positionHelper.tailSize + 28) : 44
    visible: false
    opacity: 0

    Item {
        id: arrowContainer
        anchors.centerIn: parent
        width: (arrowWindow.positionHelper.isLeft || arrowWindow.positionHelper.isRight)
               ? (arrowWindow.positionHelper.tailSize + 4) : 20
        height: (arrowWindow.positionHelper.isTop || arrowWindow.positionHelper.isBottom)
                ? (arrowWindow.positionHelper.tailSize + 4) : 20

        TipArrowCanvas {
            id: arrowCanvas
            anchors.fill: parent
            positionHelper: arrowWindow.positionHelper
            popupControl: arrowWindow.popupControl
        }
    }
}
