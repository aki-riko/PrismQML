// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

import QtQuick
import PrismQML as Fluent

// HomePage - first page bound to the Rust HostBackend 绑定 Rust HostBackend 的首页
Rectangle {
    id: page

    color: Fluent.Enums.backgroundColor

    // ==================== Content 内容 ====================
    Column {
        anchors.centerIn: parent
        spacing: Fluent.Enums.spacing.m

        Text {
            objectName: "probeHostLabel"
            text: "host = " + backend.hostName
            color: Fluent.Enums.foregroundColor
            font.family: Fluent.Enums.fontFamily
            font.pixelSize: Fluent.Enums.typography.title
        }

        Text {
            objectName: "probeClicksLabel"
            text: "clicks = " + backend.clicks
            color: Fluent.Enums.secondaryForeground
            font.family: Fluent.Enums.fontFamily
            font.pixelSize: Fluent.Enums.typography.body
        }

        Fluent.Button {
            objectName: "probeButton"
            text: "Call Rust invokable"
            onClicked: backend.bump()
        }
    }
}
