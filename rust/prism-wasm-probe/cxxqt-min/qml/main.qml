// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

import QtQuick
import QtQuick.Window
import com.prismqml.wasm_probe 1.0

// Stage 2 QML: reads the Rust QObject property and calls its invokable.
// 阶段 2 QML: 读取 Rust QObject 属性并调用其 invokable。
Window {
    id: root

    // ==================== Internal Props 内部属性 ====================
    property var _popupProbe: null
    property bool _popupOpened: false

    // ==================== Internal Methods 内部方法 ====================
    function wasmLog(text) {
        console.log(String(text))
    }

    width: 360
    height: 240
    visible: true
    title: qsTr("PrismQML cxx-qt WASM probe")

    ProbeObject {
        id: probe
        count: 1
        label: "count=1"
    }

    Rectangle {
        anchors.fill: parent
        color: "#202020"

        Column {
            anchors.centerIn: parent
            spacing: 8

            Text {
                color: "#f0f0f0"
                font.pixelSize: 16
                text: qsTr("Rust property count: %1").arg(probe.count)
            }

            Text {
                color: "#f0f0f0"
                font.pixelSize: 16
                text: probe.label
            }
        }
    }

    Component.onCompleted: {
        // Only the prism link probe registers this context property; the plain
        // cxx-qt probe has no PrismQML import path, so it skips the check.
        // 只有 prism 链接探针注册该 context 属性; 纯 cxx-qt 探针没有 PrismQML
        // 导入路径, 因此跳过该检查。
        if (typeof wasmRuntimeChecks === "undefined")
            return
        // Runtime check: import a real PrismQML component (Button) through the
        // qrc import path registered by prism::App.
        // 运行时检查: 通过 prism::App 注册的 qrc 导入路径加载真实 PrismQML 组件。
        try {
            var component = Qt.createQmlObject(
                'import PrismQML as Fluent\n' +
                'Fluent.Button { text: "wasm probe"; width: 96; height: 32 }',
                root)
            console.log("WASM_RUNTIME check=prismqml_component result=" +
                (component ? "OK" : "FAIL") + " detail=button_created")
        } catch (error) {
            console.log("WASM_RUNTIME check=prismqml_component result=FAIL detail=" +
                error)
        }
        // Runtime check: open and close a real PrismQML popup (PopupWindowCore
        // exercises PopupInlineSurface, which imports QtQuick.Controls).
        // 运行时检查: 打开并关闭真实 PrismQML 弹层(PopupWindowCore 会走
        // PopupInlineSurface, 即 QtQuick.Controls 的引入点)。
        try {
            root._popupProbe = Qt.createQmlObject(
                'import PrismQML as Fluent\n' +
                'Fluent.PopupWindowCore { implicitContentWidth: 120; ' +
                'implicitContentHeight: 80 }',
                root)
            root._popupProbe.open(60, 60)
            root._popupOpened = root._popupProbe.isOpen === true
            if (root._popupOpened)
                root._popupProbe.close()
            popupCheckTimer.start()
        } catch (error) {
            console.log("WASM_RUNTIME check=popup result=FAIL detail=" + error)
        }
    }

    Timer {
        id: popupCheckTimer
        interval: 800
        repeat: false
        onTriggered: {
            var closed = !root._popupProbe || root._popupProbe.isOpen !== true
            console.log("WASM_RUNTIME check=popup result=" +
                (root._popupOpened && closed ? "OK" : "FAIL") +
                " detail=open_close")
        }
    }

    Timer {
        interval: 500
        running: true
        repeat: false
        onTriggered: probe.incrementCount()
    }
}
