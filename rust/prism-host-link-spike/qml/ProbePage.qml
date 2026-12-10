// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

import QtQuick
import PrismQML as Fluent

// ProbePage - R0.5 first page bound to the Rust backend 绑定 Rust 后端的 R0.5 首页
Rectangle {
    id: page

    color: Fluent.Enums.backgroundColor

    // ==================== Content 内容 ====================
    Column {
        anchors.centerIn: parent
        spacing: Fluent.Enums.spacing.m

        Text {
            objectName: "probeHostLabel"
            text: "host = " + probeBackend.hostName
            color: Fluent.Enums.foregroundColor
            font.family: Fluent.Enums.fontFamily
            font.pixelSize: Fluent.Enums.typography.title
        }

        Text {
            objectName: "probeClicksLabel"
            text: "clicks = " + probeBackend.clicks
            color: Fluent.Enums.secondaryForeground
            font.family: Fluent.Enums.fontFamily
            font.pixelSize: Fluent.Enums.typography.body
        }

        Fluent.Button {
            objectName: "probeButton"
            text: "Call Rust invokable"
            onClicked: probeBackend.bump()
        }
    }
}
