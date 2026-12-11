// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

import QtQuick
import QtQuick.Window

// Stage 1 minimal window: a rectangle and a text label.
// 阶段 1 最小窗口: 一个矩形与一段文本。
Window {
    id: root

    width: 360
    height: 240
    visible: true
    title: qsTr("PrismQML WASM probe")

    Rectangle {
        anchors.fill: parent
        color: "#202020"

        Text {
            anchors.centerIn: parent
            color: "#f0f0f0"
            font.pixelSize: 18
            text: qsTr("PrismQML WASM probe")
        }
    }
}
