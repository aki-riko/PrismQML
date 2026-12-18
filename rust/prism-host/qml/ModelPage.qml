// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

import QtQuick
import PrismQML as Fluent

// ModelPage - TableListModel / SqlListModel binding probe 模型绑定探针页
Rectangle {
    id: page

    objectName: "probeModelPage"
    color: Fluent.Enums.backgroundColor

    // ==================== Content 内容 ====================
    Row {
        anchors.fill: parent
        anchors.margins: Fluent.Enums.spacing.m
        spacing: Fluent.Enums.spacing.m

        Fluent.ListView {
            objectName: "tableProbeList"
            width: (parent.width - parent.spacing) / 2
            height: parent.height
            model: tableModel
            delegate: Text {
                width: ListView.view.width
                height: 24
                text: model.name + ":" + model.value
                color: Fluent.Enums.foregroundColor
                font.family: Fluent.Enums.fontFamily
                font.pixelSize: Fluent.Enums.typography.bodySmall
            }
        }

        Fluent.ListView {
            objectName: "sqlProbeList"
            width: (parent.width - parent.spacing) / 2
            height: parent.height
            model: sqlModel
            delegate: Text {
                width: ListView.view.width
                height: 24
                text: model.name
                color: Fluent.Enums.foregroundColor
                font.family: Fluent.Enums.fontFamily
                font.pixelSize: Fluent.Enums.typography.bodySmall
            }
        }

        // Rust-driven list model probe: roles come from the Rust backend, and
        // the C++ self-check drives insert/remove/dataChanged through the
        // registered context object. Rust 驱动列表模型探针：角色名来自 Rust
        // 后端，C++ 自检经注册的 context 对象驱动增删与 dataChanged。
        Fluent.ListView {
            objectName: "rustProbeList"
            width: parent.width
            height: parent.height
            model: rustListModel
            delegate: Text {
                width: ListView.view.width
                height: 24
                text: model.path + ":" + model.status + ":" + model.staged
                color: Fluent.Enums.foregroundColor
                font.family: Fluent.Enums.fontFamily
                font.pixelSize: Fluent.Enums.typography.bodySmall
            }
        }
    }
}
