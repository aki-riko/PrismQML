// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import QtQuick.Controls as Controls

// PopupInlineSurface - In-window / Qt-window popup surface 页内/Qt 窗口弹层表面
// Owns the Controls.Popup declaration and forwards its lifecycle to the host.
// 拥有 Controls.Popup 声明，并把生命周期回调转交宿主。
Controls.Popup {
    id: inlinePopup

    // ==================== Required Props 必需属性 ====================
    required property var host
    required property var skin
    required property bool prewarming

    // ==================== Public Props 公开属性 ====================
    property alias contentLayer: inlinePopupContent

    // ==================== Signals 信号 ====================
    signal ownerClearRequested()
    signal surfaceClosed()
    signal ownerEnsureRequested()

    // ==================== Content 内容 ====================
    parent: inlinePopup.host._inlineParent ? inlinePopup.host._inlineParent
                                            : inlinePopup.host
    width: inlinePopup.host._outerWidth
    height: inlinePopup.host._outerHeight
    // Guard against `skin` being nulled during teardown: re-evaluating the binding
    // would throw "Cannot read property 'spacing' of null". Falls back to 0 only
    // while the popup is being destroyed; the non-null value is unchanged.
    // 兜底 skin 在退出销毁阶段被置空导致读 spacing 抛错；非空时取值不变，仅销毁期回退 0。
    padding: inlinePopup.skin ? inlinePopup.skin.spacing.none : 0
    // Preserve the requested anchor instead of centering an oversized popup.
    // 保持请求的锚点，避免超宽弹层被 Qt 自动居中后发生水平漂移。
    margins: -1
    modal: inlinePopup.host.modal
    focus: inlinePopup.host.stealFocus && !inlinePopup.prewarming
    popupType: inlinePopup.host.useQtPopupWindow
        ? Controls.Popup.Window
        : Controls.Popup.Item
    closePolicy: inlinePopup.host.closeOnClickOutside
        ? Controls.Popup.CloseOnPressOutside | Controls.Popup.CloseOnEscape
        : Controls.Popup.NoAutoClose
    background: null
    contentItem: Item { id: inlinePopupContent }

    onAboutToHide: inlinePopup.ownerClearRequested()
    onClosed: inlinePopup.surfaceClosed()
    onOpened: inlinePopup.ownerEnsureRequested()
}
