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
    // Hit slop applied around this window by the margin close area below.
    // 下方边距关闭区域在本窗口四周应用的命中外扩。
    readonly property int _edgeHitSlop:
        popupControl.effectiveSkinContext.popupMetrics.edgeHitSlop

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

        readonly property int _edgeSlop: nativePopupWindow._edgeHitSlop
        property bool _pressInsidePanel: false

        objectName: "marginCloseArea"
        // Overhang the window by _edgeSlop on every side. A wasm press on the
        // window edge can carry a local coordinate in (-1, 0); Quick skips items
        // whose contains() is false, so without the overhang such a press reaches
        // no item at all and the popup stays open.
        // 四周外扩 _edgeSlop。wasm 上落在窗口边缘的按下可能带 (-1, 0) 的局部坐标,
        // 而 Quick 会跳过 contains() 为假的目标; 不外扩时这类按下没有任何投递
        // 对象, 弹层也就关不掉。
        x: -_edgeSlop
        y: -_edgeSlop
        width: parent.width + 2 * _edgeSlop
        height: parent.height + 2 * _edgeSlop
        enabled: nativePopupWindow.marginCloseEnabled
                 && popupControl.closeOnClickOutside && popupControl.isOpen
        onPressed: function(mouse) {
            // Convert back to window coordinates before the panel test so the
            // panel boundary keeps its exact pixel semantics.
            // 先换算回窗口坐标再做面板判定, 保证面板边界逐像素不变。
            var localX = mouse.x - _edgeSlop
            var localY = mouse.y - _edgeSlop
            _pressInsidePanel = localX >= popupControl._panelOffset
                && localX < popupControl._panelOffset + popupControl.popupWidth
                && localY >= popupControl._panelOffset
                && localY < popupControl._panelOffset + popupControl.popupHeight
            if (_pressInsidePanel) {
                mouse.accepted = false
                return
            }
            mouse.accepted = true
            popupControl.close()
        }
    }
}
