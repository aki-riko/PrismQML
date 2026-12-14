# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Domain bucket 8/8: selection controls are controlled. 选择类控件为受控型。

用户点击、拖拽只发请求信号，控件内部任何点击路径都不写索引；名字里带
``Changed`` 的信号是状态变化通知，随属性变化发出。

Click and drag only emit request signals; no click path writes the selection
index. The ``*Changed`` signals are state notifications and follow the property.
"""
import pytest  # noqa: F401
from qml_architecture_shared import *
from qml_architecture_shared import _source


NAVIGATION = "prismqml/PrismQML/controls/navigation/"
FILTER_BAR = "prismqml/PrismQML/controls/inputs/FilterBar/"


def _function_body(source: str, signature: str) -> str:
    """Return the text of the QML function that starts with ``signature``."""
    start = source.index(signature)
    depth = 0
    opened = False
    for offset in range(start, len(source)):
        char = source[offset]
        if char == "{":
            depth += 1
            opened = True
        elif char == "}":
            depth -= 1
            if opened and depth == 0:
                return source[start : offset + 1]
    raise AssertionError(f"功能体未闭合: {signature}")


def test_segmented_selector_pivot_delegates_never_write_current_index():
    """三个委托的点击只发 itemClicked；currentItemChanged 随索引变化发出。

    委托一旦自己写索引，调用方的内联绑定就会被命令式赋值永久打断；
    通知若仍留在 setCurrentIndex 里，绑定与回写路径就收不到它。
    """
    delegates = (
        ("_internal/SegmentedItem.qml", "segmentedControl"),
        ("_internal/SelectorBarItem.qml", "selectorBar"),
        ("_internal/PivotItem.qml", "pivotItem.host"),
    )
    for relative, host in delegates:
        source = _source(NAVIGATION + relative).read_text(encoding="utf-8")
        assert "setCurrentIndex(" not in source, relative
        assert "currentIndex =" not in source, relative
        assert f"{host}.itemClicked(index, true)" in source, relative

    entries = ("SegmentedControl.qml", "SelectorBar.qml", "Pivot.qml")
    for relative in entries:
        source = _source(NAVIGATION + relative).read_text(encoding="utf-8")
        setter = _function_body(source, "function setCurrentIndex(idx) {")
        assert "currentItemChanged(" not in setter, relative
        assert source.count("currentItemChanged(item.key)") == 1, relative
        assert "onCurrentIndexChanged:" in source, relative


def test_tab_item_never_writes_current_index():
    """TabItem 的点击与拖拽松手都只上报；TabWidget 自己回写两处。

    TabWidget 是唯一例外：内容区直接读它自己的索引，纯受控会让每个宿主都多写
    一套回写。它必须「先改索引再转发点击、先转发重排再改索引」。
    """
    tab_item = _source(NAVIGATION + "_internal/TabItem.qml").read_text(encoding="utf-8")
    assert "currentIndex =" not in tab_item
    assert "host.tabClicked(index)" in tab_item
    assert "owner.tabsReordered(from, to)" in tab_item

    tab_widget = _source(NAVIGATION + "TabWidget.qml").read_text(encoding="utf-8")
    # The Connections block owns exactly two write-backs: click then drag.
    connections = _function_body(tab_widget, "Connections {")
    assert connections.count("tabBar.setCurrentIndex(") == 2, connections
    # Click writes the index before forwarding; drag forwards before writing.
    assert connections.index("function onTabClicked") < connections.index(
        "tabBar.setCurrentIndex(index)"
    )
    assert connections.index("control.tabsReordered(from, to)") < connections.index(
        "tabBar.setCurrentIndex(to)"
    )


def test_filter_bar_content_never_writes_selection():
    """FilterBarContent 只上报请求；变化通知改由 FilterBarCore 随属性发出。

    通知的载荷必须是新值：只读镜像在同一帧内还停在旧数组，用它会让监听方
    总是读到上一次的选中集合。同时载荷要经过归一化，宿主赋 null 时不能把
    null 泄漏给监听方。
    """
    content = _source(FILTER_BAR + "_internal/FilterBarContent.qml").read_text(
        encoding="utf-8"
    )
    for forbidden in (
        "currentIndex =",
        "selectedIndices =",
        "indexChanged(",
        "selectionChanged(",
    ):
        assert forbidden not in content, forbidden
    assert "filterControl.selectionRequested(indices)" in content
    assert "filterControl.itemClicked(filterItem.index)" in content

    core = _source(FILTER_BAR + "FilterBarCore.qml").read_text(encoding="utf-8")
    assert "signal selectionRequested(var indices)" in core
    assert "onCurrentIndexChanged: indexChanged(currentIndex)" in core
    assert (
        "onSelectedIndicesChanged: selectionChanged(_normalizeIndices(selectedIndices))"
        in core
    ), "变化通知必须携带归一化后的新值"
    normalizer = _function_body(core, "function _normalizeIndices(value) {")
    assert "value === null || value === undefined" in normalizer
    assert "return []" in normalizer

    entry = _source(FILTER_BAR + "FilterBar.qml").read_text(encoding="utf-8")
    for documented in (
        "itemClicked(int index)",
        "selectionRequested(var indices)",
        "indexChanged(int index)",
        "selectionChanged(var indices)",
    ):
        assert documented in entry, documented


def test_toggle_navigation_bar_never_writes_current_index():
    """ToggleNavigationBar 的点击只发 itemClicked；FilledWindow 用内联绑定跟随窗口。

    曾经因为控件自写索引而必须用 Binding 元素兜底，那会在点击后留下背后没有
    指示器的「幽灵选中行」。改成受控型后普通内联绑定就是安全的。
    """
    bar = _source("prismqml/PrismQML/navigation/ToggleNavigationBar.qml").read_text(
        encoding="utf-8"
    )
    assert "control.currentIndex =" not in bar
    assert "control.itemClicked(pageIndex)" in bar
    # A group header has no page slot and must never switch pages.
    assert "if (pageIndex < 0) return control.toggleGroup(modelIndex)" in bar

    left_navigation = _source(
        "prismqml/PrismQML/_internal/WindowsLeftNavigation.qml"
    ).read_text(encoding="utf-8")
    assert "Binding {" not in left_navigation
    assert "currentIndex: window.currentIndex" in left_navigation
