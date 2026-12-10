// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

import QtQuick
import PrismQML as Fluent

// ThirdPage - child page under the probe group 探针分组下的子页面
Rectangle {
    id: page

    objectName: "probeThirdPage"
    color: Fluent.Enums.backgroundColor

    // ==================== Content 内容 ====================
    Text {
        anchors.centerIn: parent
        text: "third page · group child"
        color: Fluent.Enums.foregroundColor
        font.family: Fluent.Enums.fontFamily
        font.pixelSize: Fluent.Enums.typography.title
    }
}
