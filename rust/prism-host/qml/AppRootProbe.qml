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

    // Mirror of Python's Window.getContentItem: the named content container
    // below the shell (objectName "contentContainer", WindowsCoreFrame.qml),
    // falling back to the window's own contentItem. Exposed as a function so
    // the R5 self-check can call it through the meta-object.
    // Python 的 Window.getContentItem 镜像：外壳之下具名的内容容器
    // （objectName "contentContainer"，WindowsCoreFrame.qml），找不到时回退
    // 到窗口自身的 contentItem。暴露为函数供 R5 自检经元对象调用。
    function probeContentItem() {
        var found = appWindow.children
        for (var i = 0; i < found.length; ++i) {
            if (found[i].objectName === "contentContainer")
                return found[i]
        }
        return appWindow.contentItem
    }

    // Runtime language switch through the shell (Translator singleton), the
    // exact path prism::Window-side setLanguage drives; getLanguage reads it
    // back for the self-check assertion.
    // 经外壳的运行时语言切换（Translator 单例），与外壳侧 setLanguage 驱动的
    // 路径完全一致；getLanguage 供自检断言回读。
    function probeSetLanguage(lang) {
        appWindow.setLanguage(lang)
    }

    // Mirror of the language value for Rust-side readback: invoke_string can
    // only write, so the self-check reads this property after switching.
    // 供 Rust 侧回读的语言值镜像：invoke_string 只能写入，因此自检在切换后
    // 读取本属性。
    readonly property string probeLanguage: appWindow.getLanguage()

    // Drive the registered Store QML facade entirely through the engine:
    // read the initial value, write through setValue, read it back and report
    // whether the changed signal fired with the expected pair. The Rust side
    // asserts on these properties only.
    // 完全经引擎驱动已注册的 Store QML 门面：读初始值、经 setValue 写入、
    // 回读，并报告 changed 信号是否以期望的新旧值对触发。Rust 侧只对这些
    // 属性做断言。
    property bool probeStoreChangedSeen: false
    property string probeStoreOldValue: ""

    function probeStoreLoop() {
        if (typeof stage2Store === "undefined" || stage2Store === null)
            return "missing"
        var before = String(stage2Store.value("flag"))
        stage2Store.changed.connect(function (key, newValue, oldValue) {
            if (key === "flag") {
                probeStoreChangedSeen = true
                probeStoreOldValue = String(oldValue)
            }
        })
        var written = String(stage2Store.setValue("flag", true))
        var after = String(stage2Store.value("flag"))
        return before + "|" + written + "|" + after + "|"
            + probeStoreChangedSeen + "|" + probeStoreOldValue
    }

    // Destroys the overlay Item created onto contentItem. destroy() goes
    // through deleteLater and queues a DeferredDelete; a host that drives the
    // engine without a real event loop delivers those events itself (the R5
    // self-check does, through its selfcheck-only flush entry).
    // 销毁挂到 contentItem 上创建的覆盖层 Item。destroy() 走 deleteLater 并排队
    // 一个 DeferredDelete；没有真实事件循环、靠手工驱动引擎的宿主须自行投递这些
    // 事件（R5 自检经其仅自检的冲刷入口投递）。
    function destroyProbeOverlay() {
        if (probeOverlay.host !== null)
            probeOverlay.host.destroy()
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