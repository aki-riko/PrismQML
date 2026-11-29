# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

"""DWM entry-point loading and platform probes. DWM 入口加载与平台探测。

Split out of ``mica_window`` to keep that module inside its 500-line budget. This module
only binds ``dwmapi`` symbols and answers "is this Windows 11"; it holds no window state.

从 ``mica_window`` 拆出，使该模块保持在其 500 行预算内。本模块只绑定 ``dwmapi`` 符号并
回答「是否为 Windows 11」，不持有任何窗口状态。
"""

import sys

from ..core.logger import warning

# Windows 11 build number threshold Windows 11 版本号阈值
WIN11_BUILD_THRESHOLD = 22000


def is_win11() -> bool:
    """Check if running on Windows 11 检查是否运行在 Windows 11"""
    if sys.platform != "win32":
        return False
    try:
        return sys.getwindowsversion().build >= WIN11_BUILD_THRESHOLD
    except AttributeError:
        return False


def _load_dwm_attribute(name: str, label: str):
    """Bind one Dwm*WindowAttribute entry point. 绑定单个 DWM 属性入口。

    Both directions share the identical ctypes signature, so the binding lives here once
    instead of being duplicated per entry point.
    两个方向共用完全相同的 ctypes 签名，因此绑定逻辑集中在此，避免逐个复制。
    """
    if sys.platform != "win32":
        return None

    try:
        import ctypes
        from ctypes import wintypes

        dwmapi = ctypes.windll.dwmapi
        attribute_fn = getattr(dwmapi, name)
        attribute_fn.argtypes = [
            wintypes.HWND,
            wintypes.DWORD,
            ctypes.c_void_p,
            wintypes.DWORD,
        ]
        attribute_fn.restype = ctypes.HRESULT
        return attribute_fn
    except (ImportError, AttributeError, OSError) as e:
        warning(f"Failed to load {label}: {e}")
        return None


def get_dwm_set_attr():
    """Get DwmSetWindowAttribute function 获取 DwmSetWindowAttribute 函数"""
    return _load_dwm_attribute("DwmSetWindowAttribute", "DWM API")


def get_dwm_get_attr():
    """Get DwmGetWindowAttribute function 获取 DwmGetWindowAttribute 函数

    回读背板状态专用：窗口重新激活等事件后，DWM 往往**并没有**丢掉背板，
    此时照旧重写会白白触发一次底色翻转（HDR 下表现为整窗闪烁）。
    该 API 只读取合成器已提交的属性，不触发 DWM 同步或重绘。
    """
    return _load_dwm_attribute("DwmGetWindowAttribute", "DWM getter")
