// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import "../../.."
import QtQuick
import QtQuick.Window

// PopupNativeWindow - Lazy native surface for PopupWindowCore 弹层核心的延迟原生窗口
Window {
    id: nativePopupWindow

    // ==================== Required Props 必需属性 ====================
    required property Item popupControl

    // ==================== Internal Props 内部属性 ====================
    // wasm-only margin press-to-close switch; desktop keeps platform behaviour.
    // wasm 专用的边距按下关闭开关; 桌面保持平台原有行为。
    property bool marginCloseEnabled: Qt.platform.os === "wasm"

    width: popupControl._outerWidth
    height: popupControl._outerHeight
    visible: false
    // A surface that leaves focus with its owner must also stay out of window
    // activation: otherwise the platform activates it on the first click inside it,
    // the owner window goes inactive, the owner's input loses activeFocus, and the
    // owner's focus-loss guard dismisses the very popup being clicked. Declaring the
    // window non-focusable keeps the owner authoritative for the whole interaction.
    // Qt.ToolTip is itself a window type, so the non-focusable hint can only be added
    // alongside it — never with another type flag such as Qt.Window.
    // 把焦点留给宿主的表面也必须不参与窗口激活：否则平台在首次点入时激活该窗口，
    // 宿主窗口转为非激活、宿主输入框失去 activeFocus，宿主的失焦守卫就会驳回正在被
    // 点击的这个弹层。声明窗口不可聚焦可让宿主在整个交互期间保持权威。
    // Qt.ToolTip 本身已是窗口类型，因此不可聚焦只能作为附加标志追加，绝不能再叠加
    // Qt.Window 之类的类型标志。
    flags: Qt.ToolTip | Qt.FramelessWindowHint | Qt.NoFluentShadowWindowHint
        | (popupControl.stealFocus ? 0 : Qt.WindowDoesNotAcceptFocus)
    color: popupControl.effectiveSkinContext.transparent
    onVisibleChanged: {
        if (visible && popupControl.stealFocus) keyHandler.forceActiveFocus()
        if (!visible) popupControl._handleSurfaceClosed()
    }

    // Auto close on focus lost 失焦自动关闭
    onActiveFocusItemChanged: {
        if (!activeFocusItem
                && popupControl.isOpen
                && popupControl.closeOnClickOutside) {
            Qt.callLater(function() {
                if (!nativePopupWindow.activeFocusItem && popupControl.isOpen) {
                    popupControl.close()
                }
            })
        }
    }

    Item {
        id: keyHandler

        anchors.fill: parent
        focus: popupControl.stealFocus
        Keys.onEscapePressed: function(event) {
            if (!popupControl.isOpen || !popupControl.closeOnClickOutside) return
            popupControl.close()
            event.accepted = true
        }
    }

    // wasm: a programmatic showMenu() can open the popup under the pointer, and
    // the transparent shadow margin is still part of this native window. A press
    // there must close the popup like a click outside the panel, while presses
    // inside the panel stay untouched so the first item click works. MouseArea is
    // used (not a PointerHandler) because it exposes `accepted` on press and the
    // repo already relies on that pass-through pattern (InputCore.qml).
    // wasm: 代码调用的 showMenu() 可能把弹层开在指针下方, 透明阴影边距仍属于本原生
    // 窗口; 按在边距上应像点击面板外部一样关闭, 面板内的按下则保持原样, 保证菜单项
    // 首击有效。选用 MouseArea 而非 PointerHandler, 因为它在按下时可写 `accepted`,
    // 且仓库已有同样的透传用法(InputCore.qml)。
    MouseArea {
        id: marginCloseArea

        property bool _pressInsidePanel: false

        objectName: "marginCloseArea"
        anchors.fill: parent
        enabled: nativePopupWindow.marginCloseEnabled
                 && popupControl.closeOnClickOutside && popupControl.isOpen
        onPressed: function(mouse) {
            _pressInsidePanel = mouse.x >= popupControl._panelOffset
                && mouse.x < popupControl._panelOffset + popupControl.popupWidth
                && mouse.y >= popupControl._panelOffset
                && mouse.y < popupControl._panelOffset + popupControl.popupHeight
            if (_pressInsidePanel) {
                mouse.accepted = false
                return
            }
            mouse.accepted = true
            popupControl.close()
        }
    }
}
