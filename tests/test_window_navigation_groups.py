# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""WindowCore navigation-group default state API contract. 导航分组默认展开状态 API 合同。"""

from types import SimpleNamespace

from prismqml.python.window.window_core import WindowCore


def _owner(*, window=None, pending=None):
    writes = []
    owner = SimpleNamespace(
        _window=window,
        _pending_props={} if pending is None else pending,
        _set_window_property=lambda key, value: writes.append((key, value)),
    )
    return owner, writes


def test_default_groups_expanded_defaults_true():
    owner, _writes = _owner()
    assert WindowCore.is_default_groups_expanded(owner) is True


def test_set_default_groups_expanded_writes_window_property():
    owner, writes = _owner()
    WindowCore.set_default_groups_expanded(owner, False)
    assert writes == [("defaultGroupsExpanded", False)]


def test_is_default_groups_expanded_reads_qml_or_pending_value():
    window = SimpleNamespace(property=lambda _key: False)
    owner, _writes = _owner(window=window)
    assert WindowCore.is_default_groups_expanded(owner) is False

    pending_owner, _writes = _owner(
        pending={"defaultGroupsExpanded": False}
    )
    assert WindowCore.is_default_groups_expanded(pending_owner) is False
