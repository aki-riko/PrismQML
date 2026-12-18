# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

"""Window navigation state API mixin. 窗口导航状态 API 混入。"""

from ..core.logger import warning


class WindowNavigationStateMixin:
    """WindowCore navigation pane and group state APIs. 窗口导航栏与分组状态 API。"""

    def set_navigation_pane_expanded(self, expanded: bool):
        """设置左导航窗口左栏展开状态（默认展开，仅 LEFT_NAVIGATION 生效）。"""
        from .window_core import WindowType

        if self._window_type != WindowType.LEFT_NAVIGATION:
            warning("set_navigation_pane_expanded 仅支持 LEFT_NAVIGATION 窗口")
            return
        self._set_window_property("navigationPaneExpanded", bool(expanded))

    def is_navigation_pane_expanded(self) -> bool:
        """返回左导航窗口左栏是否展开（默认展开）。"""
        value = self._window.property("navigationPaneExpanded") if self._window else None
        if value is None:
            value = self._pending_props.get("navigationPaneExpanded", True)
        return bool(value)

    def set_default_groups_expanded(self, expanded: bool):
        """设置导航分组初始默认展开状态（默认展开；show() 前调用可覆盖初始化状态）。"""
        self._set_window_property("defaultGroupsExpanded", bool(expanded))

    def is_default_groups_expanded(self) -> bool:
        """返回导航分组默认展开状态（默认 True）。"""
        value = self._window.property("defaultGroupsExpanded") if self._window else None
        if value is None:
            value = self._pending_props.get("defaultGroupsExpanded", True)
        return bool(value)
