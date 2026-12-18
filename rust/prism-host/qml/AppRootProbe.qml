// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

import QtQuick
import PrismQML as Fluent

// AppRootProbe - Gitora-shaped application root for the R5 self-check. A
// plain QtObject root creates the window internally, hangs an overlay off
// window.contentItem and exposes activateWindow(); the Rust host drives it
// through load_root / context properties / meta-object calls only. The value
// context properties registered before load are read here with the same
// Gitora shapes (AppInfo map, icons dir list, logo path, trace flag).
// AppRootProbe —— R5 自检用的仿 Gitora 应用根。纯 QtObject 根在内部创建窗口、
// 把覆盖层挂到 window.contentItem 并暴露 activateWindow()；Rust 宿主仅经
// load_root / 上下文属性 / 元对象调用驱动它。加载前注册的值类型上下文属性在此
// 以相同的 Gitora 形态读取（AppInfo map、图标目录 list、logo 路径、trace 开关）。
QtObject {
    id: appRoot

    objectName: "appRoot"

    // ==================== Internal Props 内部属性 ====================
    property string probeTitle: appWindow.windowTitle
    property int counterValue: 0
    property bool traceOn: traceFlag.enabled

    readonly property bool probeTraceEnabled: typeof AppTraceEnabled !== "undefined"
        ? AppTraceEnabled
        : false
    readonly property string probeLogo: typeof AppLogo !== "undefined" ? AppLogo : ""
    readonly property string probeAppName: typeof AppInfo !== "undefined"
        ? AppInfo["app.name"]
        : ""
    readonly property int probeListCount: typeof AppIconsDir !== "undefined"
        ? AppIconsDir.length
        : -1

    // ==================== Public Methods 公开方法 ====================
    function activateWindow() {
        if (appWindow.visible)
            appWindow.raise()
        else
            appWindow.show()
        appWindow.requestActivate()
    }

    function setWindowTitle(title) {
        appWindow.windowTitle = title
    }

    function bumpCounter(amount) {
        counterValue += amount
    }

    function toggleTrace(enabled) {
        traceFlag.enabled = enabled
    }

    // Detaches the overlay Item created onto contentItem so the self-check can
    // free it from the C++ side. Measured on Windows/Qt 6.10.3 with the host
    // driving the engine by hand: the QML-side deferred destroy()/deleteLater()
    // queue never lands (tried every pump variant; even inline members stay
    // alive), while QObject::delete from C++ frees immediately. The check
    // therefore proves handle liveness against a real free — exactly what the
    // QPointer-backed table must survive.
    // 把挂到 contentItem 上的覆盖层 Item 摘下来，供自检从 C++ 侧释放。Windows/
    // Qt 6.10.3 实测、宿主手工泵引擎时：QML 侧延迟的 destroy()/deleteLater()
    // 队列从不落地（各种泵送方式均试过，连内联成员也不死），而 C++ 侧的
    // QObject::delete 立即释放。该检查因此针对真实释放验证句柄存活性——这正是
    // QPointer 句柄表必须挺过的场景。
    function detachProbeOverlay() {
        if (probeOverlay.host !== null)
            probeOverlay.host = null
    }

    // ==================== Content 内容 ====================
    property QtObject appWindow: Fluent.Windows {}

    property QtObject appWindowTitle: QtObject {
        property string windowTitle: "Rust Root Probe"
    }

    property QtObject traceFlag: QtObject {
        property bool enabled: true
    }

    // The overlay mirrors Gitora's ToastProgressHost slot on contentItem.
    // 覆盖层镜像 Gitora 挂在 contentItem 上的 ToastProgressHost 槽位。
    property QtObject probeOverlay: QtObject {
        property Item host: null
    }

    // A named child below the root for the find_child_by_name checks; its
    // marker property is written from Rust and read back.
    // 根之下的具名子对象，供 find_child_by_name 检查使用；其 marker 属性由 Rust
    // 写入并读回。
    property QtObject probeBadgeHolder: QtObject {
        objectName: "probeBadgeHolder"
        property string marker: ""
    }

    // The shell syncs its own `windowTitle` property to QWindow::title
    // (WindowsCore.qml: `title: windowTitle`), so renaming goes through that
    // property — the same one prism::Window::setWindowTitle drives.
    // 外壳把自己的 `windowTitle` 属性同步到 QWindow::title（WindowsCore.qml：
    // `title: windowTitle`），因此改名走该属性——与 prism::Window::setWindowTitle
    // 驱动的是同一个。
    Component.onCompleted: {
        var overlayItem = Qt.createQmlObject(
            "import QtQuick; Item { objectName: \"probeOverlayItem\" }",
            appWindow.contentItem,
            "probeOverlay")
        probeOverlay.host = overlayItem
    }
}