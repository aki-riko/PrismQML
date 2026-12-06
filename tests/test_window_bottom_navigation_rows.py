# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Bottom navigation rows on the Python host. Python 宿主的底部导航行。

The bottom bar renders a flat list, so a bottom group header could only vanish
and a bottom `parent` could never group anything. Like the C++ host, a bottom
group is rejected with a warning and a bottom `parent` is dropped with one.
底部栏只呈现扁平列表, 底部分组头只会凭空消失, 底部 `parent` 也无法分组。与 C++
宿主一致: 底部分组头告警后拒绝, 底部 `parent` 告警后丢弃。
"""

from __future__ import annotations

from types import SimpleNamespace

import pytest

from prismqml.python import config
from prismqml.python.window import _nav_slots, _window_builder, window_core


@pytest.fixture
def manager(monkeypatch):
    config_manager = SimpleNamespace(
        lazyLoading=True,
        appearancePersistenceEnabled=True,
        _bind_appearance_runtime=lambda _callback, *, apply_persisted=True: None,
    )
    monkeypatch.setattr(config, "getConfigManager", lambda: config_manager)
    return window_core.WindowCore()


@pytest.fixture
def warnings(monkeypatch):
    messages: list[str] = []
    monkeypatch.setattr(_nav_slots, "warning", messages.append, raising=False)
    return messages


def test_bottom_group_is_rejected_with_a_warning(manager, warnings):
    manager.addPage(None, "home", "Home")
    manager.addPage(None, "user", "User", "bottom")

    assert manager.addGroup("Tools", "Folder", position="bottom") == -1

    assert [item.text for item in manager._bottom_nav_items] == ["User"]
    assert len(warnings) == 1
    assert "addGroup" in warnings[0] and "Tools" in warnings[0]


def test_top_group_keeps_its_local_index(manager, warnings):
    manager.addPage(None, "home", "Home")

    assert manager.addGroup("Content", "Folder") == 1
    assert manager._nav_items[1].is_group is True
    assert warnings == []


def test_bottom_parent_is_dropped_with_a_warning(manager, warnings):
    manager.addGroup("Content", "Folder")

    index = manager.addPage(None, "user", "User", "bottom", parent="Content")

    assert index == 0
    item = manager._bottom_nav_items[0]
    assert item.parent_key == ""
    assert len(warnings) == 1
    assert "User" in warnings[0] and "Content" in warnings[0]


def test_top_parent_is_kept(manager, warnings):
    manager.addGroup("Content", "Folder")
    manager.addPage(None, "doc", "Articles", parent="Content")

    assert manager._nav_items[1].parent_key == "Content"
    assert warnings == []


def test_profile_log_counts_page_slots_not_group_headers(manager, monkeypatch, tmp_path):
    manager.addGroup("Content", "Folder")
    manager.addPage(None, "doc", "Articles", parent="Content")
    manager.addPage(None, "home", "Home")
    manager.addPage(None, "user", "User", "bottom")
    qml_file = tmp_path / "window.qml"
    qml_file.write_bytes(b"import QtQuick\n")
    messages: list[str] = []
    monkeypatch.setattr(_window_builder, "debug", messages.append)

    manager._profile_generated_window_qml(qml_file, "WindowsSplit")

    profile = [message for message in messages if "generated qml" in message]
    assert len(profile) == 1
    # Three rows on top but only two pages; one bottom page. 顶部三行仅两页, 底部一页。
    assert "nav=3, bottom=1, pages=3," in profile[0]
