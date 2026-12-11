// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

import QtQuick
import QtQuick.Window
import com.prismqml.wasm_probe 1.0

// Stage 2 QML: reads the Rust QObject property and calls its invokable.
// 阶段 2 QML: 读取 Rust QObject 属性并调用其 invokable。
Window {
    id: root

    width: 360
    height: 240
    visible: true
    title: qsTr("PrismQML cxx-qt WASM probe")

    ProbeObject {
        id: probe
        count: 1
        label: "count=1"
    }

    Rectangle {
        anchors.fill: parent
        color: "#202020"

        Column {
            anchors.centerIn: parent
            spacing: 8

            Text {
                color: "#f0f0f0"
                font.pixelSize: 16
                text: qsTr("Rust property count: %1").arg(probe.count)
            }

            Text {
                color: "#f0f0f0"
                font.pixelSize: 16
                text: probe.label
            }
        }
    }

    Timer {
        interval: 500
        running: true
        repeat: false
        onTriggered: probe.incrementCount()
    }
}
