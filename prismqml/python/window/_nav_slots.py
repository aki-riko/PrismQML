# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

"""Navigation rows and page slots. 导航行与页面槽位。

Group headers are navigation rows that own no page. Keeping the page-slot view
separate from the raw navigation list is what lets callers insert a header
without renumbering every page after it. Row registration lives here too, so
pages and group headers are stamped and appended by one code path.
分组头是不持有页面的导航行。把「页面槽位视图」与原始导航列表分开, 调用方插入
表头时就不会重编号它之后的任何页面。导航行的登记也放在这里, 页面项与分组头
由同一条路径写入元数据并追加。
"""

from typing import Any, List, Optional, Sequence

from ..core.logger import warning


def is_group_item(item: Any) -> bool:
    """Whether a navigation item is a page-less group header. 判断是否为无页面的分组头。"""
    return bool(getattr(item, "is_group", False))


def _bottom_row_parent(item: Any, parent: str, is_group: bool) -> Optional[str]:
    """Parent for a bottom row, or None when the row must be rejected.

    The bottom bar renders a flat list, so, as in the C++ host, a bottom group
    header is rejected and a bottom `parent` is dropped, each with a warning.
    底部栏只呈现扁平列表, 因此与 C++ 宿主一致: 底部分组头被拒绝, 底部 `parent` 被丢弃,
    两者都输出警告。返回 None 表示拒绝该行。
    """
    if is_group:
        warning(f"addGroup 只支持顶部导航, 已忽略底部分组头: {item.text}")
        return None
    if parent:
        warning(f"底部导航项不支持分组, 已忽略 {item.text} 的 parent: {parent}")
    return ""


def register_navigation_item(
    owner: Any,
    item: Any,
    position: str,
    selected_icon: str = "",
    selectable: bool = True,
    visible: bool = True,
    parent: str = "",
    *,
    is_group: bool = False,
) -> int:
    """Stamp row metadata, append to the top or bottom list, return the local index.

    写入导航行元数据, 追加到顶部或底部列表, 并返回该列表内的局部索引;
    底部分组头被拒绝时返回 -1。
    """
    if position == "bottom":
        parent = _bottom_row_parent(item, parent, is_group)
        if parent is None:
            return -1
    item.selected_icon = selected_icon
    item.selectable = selectable
    item.visible = bool(visible)
    item.parent_key = parent or ""
    item.is_group = is_group
    items = owner._bottom_nav_items if position == "bottom" else owner._nav_items
    items.append(item)
    return len(items) - 1


def page_items(items: Sequence[Any]) -> List[Any]:
    """Page-bearing items in order; page index is the position in this list.

    按序返回携带页面的项; 页面索引就是它在本列表中的位置。
    """
    return [item for item in items if not is_group_item(item)]


def page_count(items: Sequence[Any]) -> int:
    """Number of page-bearing rows. 携带页面的行数。"""
    return len(page_items(items))


def all_page_items(top: Sequence[Any], bottom: Sequence[Any]) -> List[Any]:
    """Window-wide page slots: top pages own 0..N-1, bottom pages continue after.

    全窗口页面槽位: 顶部页面持有 0..N-1, 底部页面接着往下排; 分组头被跳过而不占位。
    """
    return page_items(top) + page_items(bottom)


def has_page_source(item: Any) -> bool:
    """Whether a row can produce a page (class, factory or instance). 行是否能产出页面。"""
    return (
        item.page_class is not None
        or getattr(item, "page_getter", None) is not None
        or item._page_instance is not None
    )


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
