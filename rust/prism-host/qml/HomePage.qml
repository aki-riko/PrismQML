// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

import QtQuick
import QtQuick.Window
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

    // Provider probe row stays top-left, clear of the dropdown menu surface.
    // Provider 探针行固定在左上角，避免被下拉菜单遮挡。
    Row {
        anchors.top: parent.top
        anchors.left: parent.left
        anchors.margins: Fluent.Enums.spacing.l
        spacing: Fluent.Enums.spacing.m

        Image {
            objectName: "probeSvgImage"
            width: height
            height: Fluent.Enums.spacing.xxxl
            source: "image://svg/qrc:/qt/qml/PrismQML/controls/icons/fluent/Home.svg"
            fillMode: Image.PreserveAspectFit
        }

        Image {
            objectName: "probeQrImage"
            width: height
            height: Fluent.Enums.spacing.xxxl
            source: typeof QRCodeGenerator !== "undefined" && QRCodeGenerator
                ? QRCodeGenerator.getImageSource("https://example.com", 120,
                      "#000000", "#ffffff", "M")
                : ""
            fillMode: Image.PreserveAspectFit
        }

        Image {
            id: acrylicImage
            objectName: "probeAcrylicImage"
            width: height
            height: Fluent.Enums.spacing.xxxl
            fillMode: Image.PreserveAspectFit

            Timer {
                interval: 300
                running: true
                repeat: false
                onTriggered: {
                    if (typeof AcrylicHelper !== "undefined" && AcrylicHelper) {
                        acrylicImage.source = AcrylicHelper.grabAndBlur(
                            page.Window.window, 0, 0, 256, 160)
                    }
                }
            }
        }
    }
}
