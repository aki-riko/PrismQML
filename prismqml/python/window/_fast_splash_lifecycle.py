# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

"""Fast splash handoff and native ownership helpers. 快速启动页交接辅助。"""

import ctypes
import sys
from ctypes import wintypes

from PySide6.QtCore import QTimer, Qt

from ..core.logger import debug, info


def finish_embedded_handoff(controller) -> None:
    if (
        controller._closed
        or controller._handoff_done
        or controller._splash is None
        or controller._main_window is None
    ):
        return
    # The embedded Loader is mounted while FastSplash remains the only exposed
    # surface.  Release that cover, wait for one submitted frame, then hide the
    # external window.  This prevents a compositor frame from exposing both
    # splash surfaces during the handoff.
    main_window = controller._main_window
    gate = {"embedded_frame": False, "closed": False}

    def finish() -> None:
        if controller._closed or gate["closed"]:
            return
        gate["closed"] = True
        try:
            main_window.frameSwapped.disconnect(on_embedded_frame)
        except (AttributeError, RuntimeError, TypeError) as exc:
            debug(f"FastSplash 交接解绑主窗口 frameSwapped 未生效: {type(exc).__name__}: {exc}")
        controller._handoff_done = True
        controller._splash.setFlag(Qt.WindowType.WindowTransparentForInput, True)
        controller._splash.setVisible(False)

        def activate_main() -> None:
            if controller._closed or controller._main_window is None:
                return
            info("FastSplash 自定义 Splash 已绘制, 交接主窗口")
            controller._main_window.raise_()
            controller._main_window.requestActivate()

        QTimer.singleShot(0, activate_main)

    def on_embedded_frame() -> None:
        if controller._closed:
            return
        gate["embedded_frame"] = True
        finish()

    try:
        # The Loader-level property is the only visibility switch.  Setting it
        # before waiting for frameSwapped makes the transition one event-loop
        # transaction from the user's perspective.
        main_window.setProperty("_fastSplashExternalCover", False)
        main_window.frameSwapped.connect(on_embedded_frame)
        main_window.requestUpdate()
    except (AttributeError, RuntimeError, TypeError):
        finish()
        return

    def handoff_timeout() -> None:
        if gate["closed"]:
            return
        gate["embedded_frame"] = True
        finish()

    QTimer.singleShot(250, handoff_timeout)


def finish_reveal(controller) -> None:
    if (
        controller._closed
        or controller._handoff_done
        or controller._splash is None
        or controller._main_window is None
    ):
        return
    splash = controller._splash
    gate = {"hidden_frame": False, "closed": False}

    def handoff() -> None:
        if controller._closed or controller._handoff_done or gate["closed"] or not gate["hidden_frame"]:
            return
        gate["closed"] = True
        controller._handoff_done = True
        try:
            splash.frameSwapped.disconnect(on_hidden_frame)
        except (AttributeError, RuntimeError, TypeError) as exc:
            debug(f"FastSplash 揭幕解绑 splash frameSwapped 未生效: {type(exc).__name__}: {exc}")
        splash.setFlag(Qt.WindowType.WindowTransparentForInput, True)
        splash.setVisible(False)

        def activate_main() -> None:
            if controller._closed or controller._main_window is None:
                return
            info("FastSplash 揭幕完成, 交接主窗口")
            controller._main_window.raise_()
            controller._main_window.requestActivate()

        QTimer.singleShot(0, activate_main)

    def on_hidden_frame() -> None:
        gate["hidden_frame"] = True
        handoff()

    splash.frameSwapped.connect(on_hidden_frame)
    splash.requestUpdate()

    def handoff_timeout() -> None:
        if gate["closed"]:
            return
        gate["hidden_frame"] = True
        handoff()

    QTimer.singleShot(250, handoff_timeout)


def bind_owner(splash, main) -> bool:
    splash.setTransientParent(main)
    if sys.platform != "win32":
        return splash.transientParent() == main
    splash_hwnd = int(splash.winId())
    main_hwnd = int(main.winId())
    if not splash_hwnd or not main_hwnd:
        return False
    user32 = ctypes.WinDLL("user32", use_last_error=True)
    set_owner = user32.SetWindowLongPtrW
    set_owner.argtypes = [wintypes.HWND, ctypes.c_int, ctypes.c_ssize_t]
    set_owner.restype = ctypes.c_ssize_t
    ctypes.set_last_error(0)
    set_owner(splash_hwnd, -8, main_hwnd)
    if ctypes.get_last_error():
        return False
    get_owner = user32.GetWindow
    get_owner.argtypes = [wintypes.HWND, wintypes.UINT]
    get_owner.restype = wintypes.HWND
    return int(get_owner(splash_hwnd, 4) or 0) == main_hwnd


def raise_owned_splash(splash, main) -> None:
    if sys.platform != "win32":
        splash.raise_()
        return
    user32 = ctypes.WinDLL("user32", use_last_error=True)
    set_window_pos = user32.SetWindowPos
    set_window_pos.argtypes = [
        wintypes.HWND,
        wintypes.HWND,
        ctypes.c_int,
        ctypes.c_int,
        ctypes.c_int,
        ctypes.c_int,
        wintypes.UINT,
    ]
    set_window_pos.restype = wintypes.BOOL
    flags = 0x0001 | 0x0002 | 0x0010  # SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE
    set_window_pos(int(splash.winId()), wintypes.HWND(0), 0, 0, 0, 0, flags)


def _disconnect_if_alive(window, slot, label: str) -> None:
    """Disconnect one frameSwapped slot only while its window is still alive.

    仅当窗口仍然存活时才断开 frameSwapped 槽。

    ``frameSwapped.disconnect()`` on an already-destroyed ``QQuickWindow`` crashes inside
    libpyside: the bound signal object lives in C++, and the Python-level ``try/except``
    cannot catch a segmentation fault. Teardown order is not guaranteed across platforms
    (Linux in particular destroys top-level windows before the Python controller drops its
    reference), so the liveness check must happen before touching the signal at all.
    对**已销毁**的 ``QQuickWindow`` 调 ``frameSwapped.disconnect()`` 会在 libpyside 内段错误：
    绑定信号对象位于 C++ 层，Python 的 ``try/except`` 无法捕获段错误。各平台的析构顺序并无保证
    （Linux 尤其会在 Python 控制器放下引用之前就销毁顶层窗口），因此必须在触碰信号前先校验存活。
    """
    if window is None:
        return
    import shiboken6

    if not shiboken6.isValid(window):
        return
    try:
        window.frameSwapped.disconnect(slot)
    except (AttributeError, RuntimeError, TypeError) as exc:
        debug(f"FastSplash 关闭解绑{label} frameSwapped 未生效: {type(exc).__name__}: {exc}")


def _hide_if_alive(window) -> None:
    """Hide one window, tolerating teardown races and test doubles.

    隐藏一个窗口，容忍析构竞态与测试替身。

    Like the disconnect above, ``setVisible`` on a destroyed window crashes in C++, so the
    liveness check comes first. The ``try`` also keeps the historical tolerance for surfaces
    without a ``setVisible`` (test doubles) and for windows destroyed mid-call.
    与上面的解绑同理：对已销毁窗口调 ``setVisible`` 会在 C++ 层崩溃，因此先校验存活。
    ``try`` 同时保留既有容错：允许没有 ``setVisible`` 的测试替身，以及调用中途被销毁的窗口。
    """
    import shiboken6

    if window is None or not shiboken6.isValid(window):
        return
    try:
        window.setVisible(False)
    except (AttributeError, RuntimeError, TypeError) as exc:
        debug(f"FastSplash 关闭隐藏 splash 未生效: {type(exc).__name__}: {exc}")


def close(controller) -> None:
    """Hide the retained QQuickWindow during application teardown."""
    controller._closed = True
    controller._handoff_done = True
    if controller._ready_timer is not None:
        controller._ready_timer.stop()
    _disconnect_if_alive(controller._main_window, controller._on_main_frame, "主窗口")
    if controller._splash is not None:
        _disconnect_if_alive(controller._splash, controller._on_splash_frame, "splash")
        _hide_if_alive(controller._splash)
