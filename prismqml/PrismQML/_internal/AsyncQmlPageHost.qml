// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick

// AsyncQmlPageHost - Incubated page host without its own visual overlay 不包含自有视觉遮罩的分帧页面宿主
Item {
    id: root

    // ==================== Public Props 公开属性 ====================
    property url pageSource: ""
    property var backend: null
    property bool loadRequested: false
    readonly property var contentItem: contentLoader.item
    property bool _targetReady: false
    property bool _pageLoadedReported: false
    // Python 侧就绪兜底开关：页面在限时内既不报错也永不就绪时由 AsyncQmlPage 置 true，
    // 强制揭幕，避免导航 loading 遮罩永久停留（2026-11-02 下游实测事故）。
    property bool readyDeadlineExpired: false

    // ==================== Readonly State 只读状态 ====================
    readonly property bool pageLoading: contentLoader.status === Loader.Loading
    // 兜底生效时不再要求目标自报就绪：内容已孵化出来（Loader.Ready）就够了。
    readonly property bool pageReady: contentLoader.status === Loader.Ready
        && (_targetReady || readyDeadlineExpired)
    readonly property bool _asynchronousPageLoaderEnabled:
        typeof PrismQmlAsynchronousPageLoaderEnabled === "undefined" ||
        PrismQmlAsynchronousPageLoaderEnabled
    // Forward the target's backdrop inset once it is shown (see PageBackdropInset.js).
    // 目标页显示后转发其背板让位宽度（见 PageBackdropInset.js）。
    readonly property real prismqmlLeadingBackdropInset: pageReady && contentItem
        && typeof contentItem.prismqmlLeadingBackdropInset === "number"
        ? contentItem.prismqmlLeadingBackdropInset : 0

    // ==================== Signals 信号 ====================
    signal pageLoaded()
    signal pageLoadFailed(string source)

    // ==================== Internal Methods 内部方法 ====================
    function _startLoading() {
        if (!loadRequested || pageSource.toString() === "") return
        root._targetReady = false
        root._pageLoadedReported = false
        root.readyDeadlineExpired = false
        contentLoader.setSource(pageSource, {"backend": backend})
        contentLoader.active = true
    }

    function _readTargetReady() {
        if (!contentLoader.item) return false
        var declaredReady = contentLoader.item["prismqmlAsyncReady"]
        return declaredReady === undefined || declaredReady === true
    }

    function _syncTargetReady() {
        if (root._pageLoadedReported) return
        root._targetReady = root._readTargetReady()
        root._reportPageLoaded()
    }

    function _reportPageLoaded() {
        if (!root.pageReady || root._pageLoadedReported) return
        root._pageLoadedReported = true
        root.pageLoaded()
    }

    objectName: "prismAsyncQmlPageHost"
    visible: pageReady
    onLoadRequestedChanged: _startLoading()

    // ==================== Content 内容 ====================
    Loader {
        id: contentLoader

        objectName: "asyncQmlPageContentLoader"
        anchors.fill: parent
        active: false
        asynchronous: root._asynchronousPageLoaderEnabled

        onLoaded: root._syncTargetReady()
        onStatusChanged: {
            if (status === Loader.Error) {
                root.pageLoadFailed(root.pageSource.toString())
            }
        }
    }

    Connections {
        function onPrismqmlAsyncReadyChanged() {
            root._syncTargetReady()
        }

        target: contentLoader.item
        ignoreUnknownSignals: true
    }
}
