// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

import QtQuick
import PrismQML as Fluent

// RustHostWasmSecond - 第二页，验证 navigate_to 的懒加载 第二页，验证 navigate_to 懒加载
Rectangle {
    id: page

    objectName: "RustHostWasmSecond"
    color: Fluent.Enums.backgroundColor
    implicitWidth: 400
    implicitHeight: 200

    // ==================== Content 内容 ====================
    Column {
        anchors.centerIn: parent
        spacing: Fluent.Enums.spacing.l

        Text {
            objectName: "RustHostWasmSecondLabel"
            text: "RUST_HOST_WASM second page"
            color: Fluent.Enums.foregroundColor
            font.family: Fluent.Enums.fontFamily
            font.pixelSize: Fluent.Enums.typography.title
        }
    }
}