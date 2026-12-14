// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

import QtQuick
import PrismQML as Fluent

// RustHostWasmHome - 首页，由 prism::Window::addPage 加载 由 addPage 加载的首页
Rectangle {
    id: page

    objectName: "RustHostWasmHome"
    color: Fluent.Enums.backgroundColor
    implicitWidth: 400
    implicitHeight: 200

    // ==================== Content 内容 ====================
    Column {
        anchors.centerIn: parent
        spacing: Fluent.Enums.spacing.l

        Text {
            objectName: "RustHostWasmHomeLabel"
            text: "RUST_HOST_WASM home page"
            color: Fluent.Enums.foregroundColor
            font.family: Fluent.Enums.fontFamily
            font.pixelSize: Fluent.Enums.typography.title
        }

        Fluent.Button {
            objectName: "RustHostWasmHomeButton"
            text: "Rust host OK"
        }
    }
}