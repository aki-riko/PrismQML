# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

"""Navigation page slots. 导航页面槽位。

Group headers are navigation rows that own no page. Keeping the page-slot view
separate from the raw navigation list is what lets callers insert a header
without renumbering every page after it.
分组头是不持有页面的导航行。把「页面槽位视图」与原始导航列表分开, 调用方插入
表头时就不会重编号它之后的任何页面。
"""

from typing import Any, List, Sequence


def is_group_item(item: Any) -> bool:
    """Whether a navigation item is a page-less group header. 判断是否为无页面的分组头。"""
    return bool(getattr(item, "is_group", False))


def page_items(items: Sequence[Any]) -> List[Any]:
    """Page-bearing items in order; page index is the position in this list.

    按序返回携带页面的项; 页面索引就是它在本列表中的位置。
    """
    return [item for item in items if not is_group_item(item)]


def page_count(items: Sequence[Any]) -> int:
    """Number of page-bearing rows. 携带页面的行数。"""
    return len(page_items(items))


def page_index_for_model_index(items: Sequence[Any], model_index: int) -> int:
    """Page slot for a model index, or -1 for group headers. 模型下标对应的页面槽位。"""
    if model_index < 0 or model_index >= len(items):
        return -1
    if is_group_item(items[model_index]):
        return -1
    page = 0
    for index in range(model_index):
        if not is_group_item(items[index]):
            page += 1
    return page


def model_index_for_page_index(items: Sequence[Any], page_index: int) -> int:
    """Model index for a page slot, or -1 when out of range. 页面槽位对应的模型下标。"""
    if page_index < 0:
        return -1
    page = 0
    for index, item in enumerate(items):
        if is_group_item(item):
            continue
        if page == page_index:
            return index
        page += 1
    return -1
