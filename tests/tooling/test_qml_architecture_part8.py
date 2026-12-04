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
