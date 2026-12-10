# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

"""Minimal Python WindowsBar probe for the Mica/DWM comparison.
用于 Mica/DWM 对比的最小 Python WindowsBar 探针。"""

from __future__ import annotations

import ctypes
import json
import sys
import time
from ctypes import wintypes
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
# Probe rule: insert the source-tree repo root before importing prismqml.
# 探针规则：导入 prismqml 前先插入源码树仓库根目录。
sys.path.insert(0, str(REPO_ROOT))

from PySide6.QtCore import QCoreApplication  # noqa: E402

from prismqml import App, WindowType  # noqa: E402

ARTIFACT_DIR = REPO_ROOT / ".artifacts" / "rust" / "prism-host"
PNG_PATH = ARTIFACT_DIR / "python-probe-margin.png"
META_PATH = ARTIFACT_DIR / "python-probe-meta.json"
CONFIG_PATH = ARTIFACT_DIR / "python-probe-config.json"
TITLE = "PrismQML Mica Probe"
HWND_TOPMOST = ctypes.c_void_p(-1)
SWP_NOMOVE = 0x0002
SWP_NOSIZE = 0x0001
SWP_SHOWWINDOW = 0x0040

USER32 = ctypes.windll.user32
DWMAPI = ctypes.windll.dwmapi

ATTRS = {
    "backdrop": 38,  # DWMWA_SYSTEMBACKDROP_TYPE
    "dark": 20,  # DWMWA_USE_IMMERSIVE_DARK_MODE
    "corner": 33,  # DWMWA_WINDOW_CORNER_PREFERENCE
    "border": 34,  # DWMWA_BORDER_COLOR
}


def dwm_attr(hwnd: int, attribute: int) -> int:
    """Read one DWM integer attribute. 读取一个 DWM 整数属性。"""
    value = wintypes.DWORD()
    try:
        result = DWMAPI.DwmGetWindowAttribute(
            wintypes.HWND(hwnd), attribute, ctypes.byref(value), ctypes.sizeof(value)
        )
    except OSError:
        return -1
    return int(value.value) if result == 0 else -1


def main() -> int:
    ARTIFACT_DIR.mkdir(parents=True, exist_ok=True)
    app = App(
        argv=[sys.argv[0]],
        config_path=CONFIG_PATH,
        persist_appearance=False,
        window_width=1200,
        window_height=800,
    )
    window = app.create_window(WindowType.BAR)
    window.setWindowTitle(TITLE)
    # Disable the fast splash before showing; the probe must not capture it.
    # 显示前关闭快速启动页；探针不能把 splash 截进去。
    window.setSplashEnabled(False)
    window.show()

    deadline = time.monotonic() + 4.0
    while time.monotonic() < deadline:
        QCoreApplication.processEvents()
        time.sleep(0.02)

    quick_window = getattr(window, "_window", None)
    if quick_window is None:
        print("MICA_FOREGROUND_FAIL no QQuickWindow")
        return 2
    if not quick_window.isVisible():
        print("MICA_WINDOW_NOT_VISIBLE")
        return 2
    controller = getattr(app, "_fast_splash", None)
    splash = getattr(controller, "splash", None) if controller is not None else None
    if splash is not None and splash.isVisible():
        print("MICA_SPLASH_STILL_VISIBLE")
        return 4
    print("MICA_SPLASH_CLOSED")

    quick_window.setPosition(120, 120)
    hwnd = int(quick_window.winId())
    USER32.SetWindowPos(
        wintypes.HWND(hwnd),
        HWND_TOPMOST,
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
    )
    # DWM attributes are independent of foreground activation; read them first.
    # DWM 属性与前台激活无关，先读取。
    print(f"MICA_HWND {hwnd}")
    attributes = {name: dwm_attr(hwnd, attr) for name, attr in ATTRS.items()}
    for name, value in attributes.items():
        print(f"MICA_ATTR {name} {value}")
    META_PATH.write_text(
        json.dumps({"hwnd": hwnd, "attributes": attributes}, indent=2),
        encoding="utf-8",
    )

    foreground = int(USER32.GetForegroundWindow())
    print(f"MICA_FOREGROUND {foreground}")
    if foreground != hwnd:
        print("MICA_PIXEL_SKIPPED foreground_unavailable")
        return 0

    screen = quick_window.screen()
    rect = quick_window.geometry()
    margin = 48
    pixmap = screen.grabWindow(
        0,
        rect.x() - margin,
        rect.y() - margin,
        rect.width() + 2 * margin,
        rect.height() + 2 * margin,
    )
    if pixmap.isNull() or not pixmap.save(str(PNG_PATH), "PNG"):
        print("MICA_CAPTURE_FAIL")
        return 3
    print(f"MICA_CAPTURE {PNG_PATH}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
