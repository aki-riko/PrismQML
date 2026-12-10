// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

import QtQuick
import PrismQML as Fluent

// HomePage - first page bound to the Rust HostBackend 绑定 Rust HostBackend 的首页
Rectangle {
    id: page

    property int menuClickCount: 0

    objectName: "probeHomePage"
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

        Rectangle {
            objectName: "probeAccentSwatch"
            width: height
            height: Fluent.Enums.spacing.m
            radius: Fluent.Enums.radius.small
            color: Fluent.Enums.accentColor
        }

        Fluent.Button {
            objectName: "probeButton"
            text: "Call Rust invokable"
            onClicked: backend.bump()
        }

        Fluent.Button {
            objectName: "probeDropdownButton"
            text: "Open menu"
            feature: Fluent.Enums.button.feature_dropdown
            menuItems: ["First item", "Second item"]
            onMenuItemClicked: page.menuClickCount += 1
        }
    }
}
