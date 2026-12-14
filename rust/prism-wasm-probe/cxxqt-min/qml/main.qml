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
    property var _popupTarget: null
    property bool _popupOpened: false
    property bool _popupClosed: false
    property bool _popupFinished: false
    property var _eventLines: []
    property string _pinnedText: ""
    readonly property string platformOs: Qt.platform.os

    // ==================== Internal Methods 内部方法 ====================
    function wasmLog(text) {
        console.log(String(text))
    }

    function wasmPinned(text) {
        root._pinnedText = String(text)
    }

    function wasmEvent(text) {
        var lines = root._eventLines.slice()
        lines.push(String(text))
        while (lines.length > 15)
            lines.shift()
        root._eventLines = lines
    }

    function finishPopupCheck(ok) {
        if (root._popupFinished)
            return
        root._popupFinished = true
        popupCheckTimer.stop()
        console.log("WASM_RUNTIME check=popup result=" +
            (ok && root._popupOpened && root._popupClosed ? "OK" : "FAIL") +
            " detail=opened=" + (root._popupOpened ? 1 : 0) +
            " closed=" + (root._popupClosed ? 1 : 0))
    }

    width: 720
    height: 420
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

    // Last 15 tray-menu events, readable in a screenshot. 最近 15 条托盘事件,
    // 截图即可带回。
    Rectangle {
        x: 4
        y: 40
        width: root.width - 8
        height: root.height - 44
        color: "#B0000000"

        Text {
            anchors.fill: parent
            anchors.margins: 4
            color: "#7CFC00"
            font.family: "monospace"
            font.pixelSize: 10
            wrapMode: Text.WrapAnywhere
            text: root._eventLines.join("\n")
        }
    }

    // Pinned margin-close properties: outside the scrolling ring so a press
    // screenshot always carries them. 钉住边距关闭关键属性, 不参与事件环滚动。
    Rectangle {
        x: root.width - 340
        y: 4
        width: 336
        height: 30
        color: "#E0101010"

        Text {
            anchors.fill: parent
            anchors.margins: 3
            color: "#FFD24A"
            font.family: "monospace"
            font.pixelSize: 10
            wrapMode: Text.WrapAnywhere
            text: root._pinnedText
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
        // Runtime check: open and close a real PrismQML popup. useQtPopupWindow
        // forces PopupInlineSurface (QtQuick.Controls), which is also the path
        // AGENTS.md 4.8 requires for Button menus.
        // 运行时检查: 打开并关闭真实 PrismQML 弹层。useQtPopupWindow 强制走
        // PopupInlineSurface(QtQuick.Controls), 也是 AGENTS.md 4.8 对按钮菜单要求
        // 的路径。
        try {
            root._popupProbe = Qt.createQmlObject(
                'import PrismQML as Fluent\n' +
                'Fluent.PopupWindowCore { useQtPopupWindow: true; ' +
                'implicitContentWidth: 120; implicitContentHeight: 80 }',
                root)
            root._popupTarget = component
            popupCheckTimer.start()
            root._popupProbe.openAtControl(root._popupTarget)
        } catch (error) {
            console.log("WASM_RUNTIME check=popup result=FAIL detail=" + error)
        }
    }

    Connections {
        target: root._popupProbe
        ignoreUnknownSignals: true
        function onIsOpenChanged() {
            if (!root._popupProbe)
                return
            if (root._popupProbe.isOpen) {
                if (!root._popupOpened) {
                    root._popupOpened = true
                    root._popupProbe.close()
                }
            } else if (root._popupOpened && !root._popupClosed) {
                root._popupClosed = true
                root.finishPopupCheck(true)
            }
        }
    }

    Timer {
        id: popupCheckTimer
        interval: 3000
        repeat: false
        onTriggered: root.finishPopupCheck(false)
    }

    Timer {
        interval: 500
        running: true
        repeat: false
        onTriggered: probe.incrementCount()
    }
}
