# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""WindowCore left navigation pane state API contract. 左导航栏展开状态 API 合同。"""

from types import SimpleNamespace

from prismqml.python.window.window_core import WindowCore, WindowType


def _owner(window_type, *, window=None, pending=None):
    writes = []
    owner = SimpleNamespace(
        _window_type=window_type,
        _window=window,
        _pending_props={} if pending is None else pending,
        _set_window_property=lambda key, value: writes.append((key, value)),
    )
    return owner, writes


def test_navigation_pane_expanded_defaults_true_and_writes_left_window():
    owner, writes = _owner(WindowType.LEFT_NAVIGATION)
    assert WindowCore.is_navigation_pane_expanded(owner) is True

    WindowCore.set_navigation_pane_expanded(owner, False)

    assert writes == [("navigationPaneExpanded", False)]


def test_navigation_pane_expanded_reads_qml_state_and_pending_value():
    window = SimpleNamespace(property=lambda _key: True)
    owner, _writes = _owner(WindowType.LEFT_NAVIGATION, window=window)
    assert WindowCore.is_navigation_pane_expanded(owner) is True

    pending_owner, _writes = _owner(
        WindowType.LEFT_NAVIGATION, pending={"navigationPaneExpanded": False}
    )
    assert WindowCore.is_navigation_pane_expanded(pending_owner) is False


def test_navigation_pane_expanded_ignores_other_window_types():
    owner, writes = _owner(WindowType.SPLIT)
    WindowCore.set_navigation_pane_expanded(owner, False)
    assert writes == []
