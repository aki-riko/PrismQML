// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

import QtQuick
import PrismQML as Fluent

// FileChangesProbePage - ListView bound to the generic Rust-driven list model
// registered as `fileChangeModel`. The Rust probe locates this page through
// probeTitle (AppRootProbe.qml's pattern) and reads aggregated row state from
// mirrored string properties, because QmlObject can fetch properties but
// cannot receive array returns. Rows are read through the model's getRow so
// the mirrors never lag a frame behind a rendered delegate. Roles follow
// prism::TableListModel's numbering (Qt::UserRole + 1), so the delegate
// expression matches ModelPage.qml.
// FileChangesProbePage —— 绑定到注册为 fileChangeModel 的通用 Rust 驱动列表
// 模型的 ListView。Rust 探针经 probeTitle 定位本页（AppRootProbe.qml 的模
// 式），并从镜像字符串属性读取聚合后的行状态——QmlObject 能取属性、拿不到
// 数组返回。行数据经模型的 getRow 读取，使镜像不会比已渲染的委托晚一帧。
// 角色编号沿用 prism::TableListModel（Qt::UserRole + 1），委托表达式与
// ModelPage.qml 一致。
Rectangle {
    id: page

    objectName: "fileChangesProbePage"
    color: Fluent.Enums.backgroundColor

    // ==================== Internal Props 内部属性 ====================
    // Read back through the handle table to prove the page exists; mirrors
    // AppRootProbe.qml's probeTitle pattern.
    // 经句柄表读回以证明页面存在；镜像 AppRootProbe.qml 的 probeTitle 模式。
    property string probeTitle: "file-changes-probe"

    // Aggregated row mirrors for QmlObject readers. The unit separator keeps
    // values distinguishable. probeStagedTypes/probeCheckboxStates pin the
    // typed-cell contract: staged must arrive as a real boolean (typeof) and
    // a false cell must render unchecked in CheckBox.checked - a string
    // "false" would be truthy.
    // 供 QmlObject 读取器的行聚合镜像。单元分隔符保证取值可区分。
    // probeStagedTypes / probeCheckboxStates 钉住带类型单元契约：staged 必须
    // 是真布尔（typeof），且 false 单元在 CheckBox.checked 里呈未勾选——
    // 字符串 "false" 会是真值。
    property string probeTextsJoined: ""
    property string probeCountText: ""
    property string probeStagedTypes: ""
    property string probeCheckboxStates: ""

    // ==================== Public Methods 公开方法 ====================
    // Refresh the mirrored properties from the model's current rows.
    // 从模型当前行刷新镜像属性。
    function refreshProbeMirrors() {
        var listView = fileList.listView;
        var count = listView ? listView.count : 0;
        if (count <= 0) {
            probeTextsJoined = "";
            probeCountText = "0";
            probeStagedTypes = "";
            probeCheckboxStates = "";
            return;
        }
        var viaModel = [];
        var types = [];
        var checks = [];
        for (var r = 0; r < count; ++r) {
            var item = fileChangeModel.getRow(r);
            viaModel.push(String(item.path) + " [" + String(item.status)
                + "] staged=" + String(item.staged));
            types.push(typeof item.staged);
            // CheckBox binding semantics: checked is exactly the truthiness
            // of the bound value, so mirror it without instantiating one.
            // CheckBox 绑定语义：checked 就是被绑值的真值，直接镜像而无需
            // 实例化控件。
            checks.push(item.staged ? "true" : "false");
        }
        probeTextsJoined = viaModel.join("\u0001");
        probeCountText = String(count);
        probeStagedTypes = types.join("\u0001");
        probeCheckboxStates = checks.join("\u0001");
    }

    // ==================== Content 内容 ====================
    Fluent.ListView {
        id: fileList
        objectName: "fileChangeProbeList"
        anchors.fill: parent
        anchors.margins: Fluent.Enums.spacing.m
        model: fileChangeModel
        onCountChanged: Qt.callLater(refreshProbeMirrors)
        Component.onCompleted: Qt.callLater(refreshProbeMirrors)

        delegate: Text {
            objectName: "fileChangeProbeDelegate"
            width: ListView.view.width
            height: 24
            text: model.path + " [" + model.status + "] staged=" + model.staged
            color: Fluent.Enums.foregroundColor
            font.family: Fluent.Enums.fontFamily
            font.pixelSize: Fluent.Enums.typography.bodySmall
        }
    }
}