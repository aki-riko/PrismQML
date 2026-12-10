// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

import QtQuick
import QtQuick.Window
import PrismQML as Fluent

Window {
    id: root

    width: 520
    height: 360
    visible: true
    title: "PrismQML Rust host probe"
    color: ThemeManager.accentColor

    Column {
        anchors.centerIn: parent
        spacing: 16

        Text {
            text: "Rust host · " + ThemeManager.skin + " · " + ThemeManager.theme
            color: "white"
            font.pixelSize: 18
        }

        Fluent.Button {
            text: "Fluent Button from Rust host"
        }

        Rectangle {
            width: 240
            height: 8
            radius: 4
            color: ThemeManager.accentColorLight
        }
    }

    Timer {
        interval: 800
        running: true
        repeat: false

        onTriggered: {
            ThemeManager.setAccentColor("#22CC88")
            console.log("[probe] accent =", ThemeManager.accentColor)
        }
    }

    // The probe closes itself so the verification run terminates.
    // 探针自关闭，使验证运行能自行结束。
    Timer {
        interval: 3500
        running: true
        repeat: false
        onTriggered: Qt.quit()
    }

    Component.onCompleted: console.log("[probe] loaded, accent =", ThemeManager.accentColor)
}
