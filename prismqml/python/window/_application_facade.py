# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

"""Static QApplication facade shared by ``App``. App 共享的 QApplication 静态门面。

Split out of ``app.py`` to keep that module inside its 700-line budget. Every method here
is a one-line pass-through to ``QApplication``/``QGuiApplication`` with no App state of
its own, so moving them out cannot change behaviour. ``App`` mixes this in, which keeps
the public surface identical (``App.screens()``, ``App.clipboard()`` and friends still
resolve through the normal MRO).

从 ``app.py`` 拆出，使该模块保持在其 700 行预算内。这里每个方法都是对
``QApplication``/``QGuiApplication`` 的一行透传，不持有任何 App 状态，因此移出不会改变
行为。``App`` 通过混入继承它们，公开面完全不变（``App.screens()``、``App.clipboard()``
等仍按正常 MRO 解析）。
"""

from __future__ import annotations

from PySide6.QtGui import QGuiApplication
from PySide6.QtWidgets import QApplication


class ApplicationFacadeMixin:
    """Expose the QApplication static facade as App class methods. 以 App 类方法暴露 QApplication 门面。"""

    @classmethod
    def exit(cls, returnCode: int = 0) -> None:
        """退出应用并返回指定代码 Exit with return code"""
        QApplication.exit(returnCode)

    @classmethod
    def processEvents(cls) -> None:
        """处理待处理的事件 Process pending events"""
        QApplication.processEvents()

    @classmethod
    def clipboard(cls):
        """获取剪贴板 Get clipboard"""
        return QApplication.clipboard()

    @classmethod
    def screens(cls) -> list:
        """获取所有屏幕 Get all screens"""
        return QApplication.screens()

    @classmethod
    def primaryScreen(cls):
        """获取主屏幕 Get primary screen"""
        return QApplication.primaryScreen()

    @classmethod
    def activeWindow(cls):
        """获取当前活动窗口 Get active window"""
        return QApplication.activeWindow()

    @classmethod
    def focusWidget(cls):
        """获取当前焦点控件 Get focus widget"""
        return QApplication.focusWidget()

    @classmethod
    def setApplicationName(cls, name: str) -> None:
        """设置应用名称 Set application name"""
        QApplication.setApplicationName(name)
        cls._update_fast_splash_metadata(title=name)

    @classmethod
    def setApplicationDisplayName(cls, name: str) -> None:
        """设置应用显示名称并同步启动页 Set display name and sync startup splash"""
        QApplication.setApplicationDisplayName(name)
        cls._update_fast_splash_metadata(title=name)

    @classmethod
    def applicationName(cls) -> str:
        """获取应用名称 Get application name"""
        return QApplication.applicationName()

    @classmethod
    def setApplicationVersion(cls, version: str) -> None:
        """设置应用版本 Set application version"""
        QApplication.setApplicationVersion(version)

    @classmethod
    def applicationVersion(cls) -> str:
        """获取应用版本 Get application version"""
        return QApplication.applicationVersion()

    @classmethod
    def setOrganizationName(cls, name: str) -> None:
        """设置组织名称 Set organization name"""
        QApplication.setOrganizationName(name)

    @classmethod
    def organizationName(cls) -> str:
        """获取组织名称 Get organization name"""
        return QApplication.organizationName()

    @classmethod
    def topLevelWidgets(cls) -> list:
        """获取所有顶层 widget Get all top-level widgets"""
        return QApplication.topLevelWidgets()

    @classmethod
    def allWidgets(cls) -> list:
        """获取所有 widget Get all widgets"""
        return QApplication.allWidgets()

    @classmethod
    def mouseButtons(cls):
        """获取当前鼠标按键状态 Get current mouse buttons state"""
        return QApplication.mouseButtons()

    @classmethod
    def keyboardModifiers(cls):
        """获取当前键盘修饰键状态 Get current keyboard modifiers state"""
        return QApplication.keyboardModifiers()

    @classmethod
    def installNativeEventFilter(cls, filter_obj) -> None:
        """安装原生事件过滤器 Install native event filter"""
        app = QApplication.instance()
        if app is not None:
            app.installNativeEventFilter(filter_obj)

    @classmethod
    def removeNativeEventFilter(cls, filter_obj) -> None:
        """移除原生事件过滤器 Remove native event filter"""
        app = QApplication.instance()
        if app is not None:
            app.removeNativeEventFilter(filter_obj)

    @classmethod
    def setFont(cls, font) -> None:
        """设置应用全局字体 Set application font"""
        QApplication.setFont(font)

    @classmethod
    def font(cls):
        """获取应用全局字体 Get application font"""
        return QApplication.font()

    @classmethod
    def setHighDpiScaleFactorRoundingPolicy(cls, policy) -> None:
        """设置高DPI缩放策略（必须在 App 创建前调用）Set high DPI rounding policy (must call before App creation)"""
        QGuiApplication.setHighDpiScaleFactorRoundingPolicy(policy)
