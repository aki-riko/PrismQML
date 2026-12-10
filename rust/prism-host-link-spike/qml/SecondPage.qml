// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

import QtQuick
import PrismQML as Fluent

// SecondPage - R0.5 navigation target 导航目标页
Rectangle {
    id: page

    objectName: "probeSecondPage"
    color: Fluent.Enums.backgroundColor

    // ==================== Content 内容 ====================
    Text {
        anchors.centerIn: parent
        text: "second page · clicks = " + probeBackend.clicks
        color: Fluent.Enums.foregroundColor
        font.family: Fluent.Enums.fontFamily
        font.pixelSize: Fluent.Enums.typography.title
    }
}
