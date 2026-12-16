// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

import QtQuick
import PrismQML as Fluent

// AndroidProbePage - the single page of the Android probe window. It ships
// inside prism's generated qrc (alias qt/qml/AndroidProbePage.qml) and
// proves the PrismQML component module loads on Android: Fluent.Button and
// Fluent.Enums must resolve without errors.
// AndroidProbePage - Android 探针窗口的唯一页面。随 prism 生成的 qrc 打包
// （alias qt/qml/AndroidProbePage.qml），证明 PrismQML 组件模块在 Android 上
// 可加载：Fluent.Button 与 Fluent.Enums 必须无错误解析。
Rectangle {
    id: page

    objectName: "probeAndroidPage"
    color: Fluent.Enums.backgroundColor

    // ==================== Content 内容 ====================
    Column {
        anchors.centerIn: parent
        spacing: Fluent.Enums.spacing.m

        Text {
            objectName: "probeAndroidTitle"
            text: "Rust host on Android"
            color: Fluent.Enums.foregroundColor
            font.family: Fluent.Enums.fontFamily
            font.pixelSize: Fluent.Enums.typography.title
        }

        Rectangle {
            objectName: "probeAndroidSwatch"
            width: height
            height: Fluent.Enums.spacing.m
            radius: Fluent.Enums.radius.small
            color: Fluent.Enums.accentColor
        }

        Fluent.Button {
            objectName: "probeAndroidButton"
            text: "PrismQML button"
        }
    }
}