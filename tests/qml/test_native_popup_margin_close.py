# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Wasm native-popup margin press-to-close regression. wasm 原生弹层边距按下关闭回归。"""

from PySide6.QtCore import QMetaObject, QPoint, Qt
from PySide6.QtTest import QTest

from test_menu_conventions import (  # noqa: F401
    _new_visible_windows,
    _wait_for,
    menu_scene,
)


def _open_tray(window, tray, windows_before):
    assert QMetaObject.invokeMethod(window, "showTray")
    assert _wait_for(
        lambda: len(_new_visible_windows(windows_before, window)) == 1
    )
    popup_window = _new_visible_windows(windows_before, window)[0]
    assert _wait_for(lambda: tray.property("isOpen"))
    return popup_window


def _close_tray(window, tray, windows_before):
    assert QMetaObject.invokeMethod(window, "hideTray")
    assert _wait_for(lambda: not tray.property("isOpen"))


def _assert_stays_open(popup_window, tray, point):
    QTest.mouseClick(popup_window, Qt.MouseButton.LeftButton, pos=point)
    assert _wait_for(lambda: tray.property("isOpen"))


def test_native_popup_margin_close_is_off_on_desktop(menu_scene):
    """Desktop keeps the platform behaviour: a margin press is not consumed.
    桌面保持平台行为: 边距按下不触发关闭。"""
    window, items, warnings, windows_before = menu_scene
    tray = items["systemTrayMenu"]
    popup_window = _open_tray(window, tray, windows_before)
    try:
        assert popup_window.property("marginCloseEnabled") is False
        QTest.mouseClick(
            popup_window, Qt.MouseButton.LeftButton, pos=QPoint(2, 2)
        )
        assert _wait_for(lambda: tray.property("isOpen"))
        assert warnings == []
    finally:
        _close_tray(window, tray, windows_before)


def test_native_popup_margin_close_when_enabled(menu_scene):
    """Forced on: margin closes, panel blank keeps open, first item click works.
    强制开启: 边距命中关闭, 面板空白保持打开, 菜单项首击有效。"""
    window, items, warnings, windows_before = menu_scene
    tray = items["systemTrayMenu"]
    tray.setProperty("popupWidth", 300)
    tray.setProperty("popupHeight", 300)
    panel = int(tray.property("_panelOffset"))
    triggered = []
    tray.actionTriggered.connect(triggered.append)

    popup_window = _open_tray(window, tray, windows_before)
    try:
        popup_window.setProperty("marginCloseEnabled", True)

        # Blank area inside the panel must not close or swallow the press.
        # 面板内空白处不得关闭, 也不得吞掉按下。
        _assert_stays_open(
            popup_window,
            tray,
            QPoint(panel + 300 - 5, panel + 300 - 5),
        )

        # First click on the first item must trigger it.
        # 第一次点击第一个菜单项必须生效。
        QTest.mouseClick(
            popup_window,
            Qt.MouseButton.LeftButton,
            pos=QPoint(panel + 20, panel + 12),
        )
        assert _wait_for(lambda: triggered == ["Open"])
        assert _wait_for(lambda: not tray.property("isOpen"))
        assert warnings == []
    finally:
        if tray.property("isOpen"):
            _close_tray(window, tray, windows_before)


def test_native_popup_margin_press_closes_when_enabled(menu_scene):
    """Forced on: pressing the transparent shadow margin closes the popup.
    强制开启: 按在透明阴影边距上关闭弹层。"""
    window, items, warnings, windows_before = menu_scene
    tray = items["systemTrayMenu"]
    panel = int(tray.property("_panelOffset"))

    popup_window = _open_tray(window, tray, windows_before)
    try:
        popup_window.setProperty("marginCloseEnabled", True)
        assert panel > 0
        QTest.mouseClick(
            popup_window,
            Qt.MouseButton.LeftButton,
            pos=QPoint(panel - 2, panel - 2),
        )
        assert _wait_for(lambda: not tray.property("isOpen"))
        assert warnings == []
    finally:
        if tray.property("isOpen"):
            _close_tray(window, tray, windows_before)


def test_native_popup_escape_still_closes_when_margin_close_enabled(menu_scene):
    """Escape keeps closing the native popup with the wasm switch forced on.
    强制开启边距关闭时, Esc 仍能关闭原生弹层。"""
    window, items, warnings, windows_before = menu_scene
    tray = items["systemTrayMenu"]

    popup_window = _open_tray(window, tray, windows_before)
    try:
        popup_window.setProperty("marginCloseEnabled", True)
        QTest.keyClick(popup_window, Qt.Key.Key_Escape)
        assert _wait_for(lambda: not tray.property("isOpen"))
        assert warnings == []
    finally:
        if tray.property("isOpen"):
            _close_tray(window, tray, windows_before)


def test_native_popup_margin_press_before_left_edge_closes(menu_scene):
    """A wasm press just outside the left edge still closes the popup.
    wasm 边缘亚像素: 左边界外 1px 的按下仍关闭弹层。"""
    window, items, warnings, windows_before = menu_scene
    tray = items["systemTrayMenu"]
    popup_window = _open_tray(window, tray, windows_before)
    try:
        popup_window.setProperty("marginCloseEnabled", True)
        mid_y = int(popup_window.height() / 2)
        QTest.mouseClick(
            popup_window,
            Qt.MouseButton.LeftButton,
            pos=QPoint(-1, mid_y),
        )
        assert _wait_for(lambda: not tray.property("isOpen"))
        assert warnings == []
    finally:
        if tray.property("isOpen"):
            _close_tray(window, tray, windows_before)


def test_native_popup_margin_press_after_right_edge_closes(menu_scene):
    """A wasm press just outside the right edge still closes the popup.
    wasm 边缘亚像素: 右边界外 1px 的按下仍关闭弹层。"""
    window, items, warnings, windows_before = menu_scene
    tray = items["systemTrayMenu"]
    popup_window = _open_tray(window, tray, windows_before)
    try:
        popup_window.setProperty("marginCloseEnabled", True)
        mid_y = int(popup_window.height() / 2)
        QTest.mouseClick(
            popup_window,
            Qt.MouseButton.LeftButton,
            pos=QPoint(int(popup_window.width()), mid_y),
        )
        assert _wait_for(lambda: not tray.property("isOpen"))
        assert warnings == []
    finally:
        if tray.property("isOpen"):
            _close_tray(window, tray, windows_before)


def test_native_popup_negative_edge_press_is_off_on_desktop(menu_scene):
    """Desktop keeps the platform behaviour outside the window edge too.
    桌面在窗口边缘外同样保持平台原有行为。"""
    window, items, warnings, windows_before = menu_scene
    tray = items["systemTrayMenu"]
    popup_window = _open_tray(window, tray, windows_before)
    try:
        assert popup_window.property("marginCloseEnabled") is False
        mid_y = int(popup_window.height() / 2)
        QTest.mouseClick(
            popup_window,
            Qt.MouseButton.LeftButton,
            pos=QPoint(-1, mid_y),
        )
        assert _wait_for(lambda: tray.property("isOpen"))
        assert warnings == []
    finally:
        _close_tray(window, tray, windows_before)
