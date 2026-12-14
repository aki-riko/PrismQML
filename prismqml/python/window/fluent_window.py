# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

"""PrismQML Window Classes - Python版窗口类

统一窗口入口模块。
"""

from typing import Optional
from PySide6.QtCore import QObject

from .window_core import WindowCloseEvent, WindowCore, WindowType, NavigationItem

# ==================== 统一窗口类 ====================

class Window(WindowCore):
    """PrismQML统一窗口类

    通过window_type参数选择窗口风格：
    - WindowType.SPLIT (0): 展开式侧边导航
    - WindowType.BAR (1): 紧凑侧边导航（默认）
    - WindowType.FILLED (2): 填充式分割窗口
    - WindowType.LEFT_NAVIGATION (3): 左侧常驻展开导航（WinUI NavigationView Left）

    Example:
        # 紧凑侧边导航（默认）
        window = Window()

        # 展开式侧边导航
        window = Window(window_type=WindowType.SPLIT)

        # 填充式分割窗口
        window = Window(window_type=WindowType.FILLED)

        # 左侧常驻展开导航（Windows 设置同款布局）
        window = Window(window_type=WindowType.LEFT_NAVIGATION)
    """

    def __init__(
        self, window_type: int = WindowType.BAR, parent: Optional[QObject] = None
    ):
        super().__init__(window_type=window_type, parent=parent)


# ==================== 导出 ====================

# App 类已提取到 app.py
from .app import App

__all__ = [
    "App",
    "Window",
    "WindowCloseEvent",
    "WindowCore",
    "WindowType",
    "NavigationItem",
]
