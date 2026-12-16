// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

import QtQuick
import PrismQML as Fluent

// IosProbePage - the single page of the iOS probe window. It ships inside
// prism's generated qrc (alias qt/qml/IosProbePage.qml) and proves the
// PrismQML component module loads on iOS: Fluent.Button and Fluent.Enums
// must resolve without errors. Mirrors AndroidProbePage.qml (the Android
// probe's validated route); keep the two files' structure aligned so future
// merges stay trivial.
// IosProbePage - iOS 探针窗口的唯一页面。随 prism 生成的 qrc 打包
// （alias qt/qml/IosProbePage.qml），证明 PrismQML 组件模块在 iOS 上可
// 加载：Fluent.Button 与 Fluent.Enums 必须无错误解析。与
// AndroidProbePage.qml（Android 探针已验证路线）镜像；保持两文件结构
// 对齐，便于将来合并。
Rectangle {
    id: page

    objectName: "probeIosPage"
    color: Fluent.Enums.backgroundColor

    // ==================== Content 内容 ====================
    Column {
        anchors.centerIn: parent
        spacing: Fluent.Enums.spacing.m

        Text {
            objectName: "probeIosTitle"
            text: "Rust host on iOS"
            color: Fluent.Enums.foregroundColor
            font.family: Fluent.Enums.fontFamily
            font.pixelSize: Fluent.Enums.typography.title
        }

        Rectangle {
            objectName: "probeIosSwatch"
            width: height
            height: Fluent.Enums.spacing.m
            radius: Fluent.Enums.radius.small
            color: Fluent.Enums.accentColor
        }

        Fluent.Button {
            objectName: "probeIosButton"
            text: "PrismQML button"
        }
    }
}
