# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Retention set for live task handles. 存活任务句柄的保留集合。

``TaskHandle`` must stay reachable until its backend thread has really stopped,
otherwise the native ``QThread`` can be destroyed while still running. That retention
lives here so the retention policy is one small, independently testable module instead of
state spread through the public task API.

``TaskHandle`` 必须保持可达, 直到它的后端线程真正停止, 否则原生 ``QThread`` 可能在仍运行
时被销毁。该保留逻辑集中在这里, 让保留策略成为一个独立、小而可测的模块, 而不是散落在公开
任务 API 中的状态。
"""

import threading
from typing import Any, Dict, Tuple

__all__ = [
    "active_handles",
    "release_handle",
    "release_handle_id",
    "retain_handle",
]

_LOCK = threading.Lock()
_HANDLES: Dict[int, Any] = {}


def retain_handle(handle: Any) -> None:
    """Keep one handle reachable until it releases itself. 保留句柄直到其自行释放。"""
    with _LOCK:
        _HANDLES[id(handle)] = handle


def release_handle(handle: Any) -> None:
    """Drop one handle from retention. 从保留集合中移除一个句柄。"""
    release_handle_id(id(handle))


def release_handle_id(handle_id: int) -> None:
    """Drop one handle by identity, for late callbacks. 按身份移除, 供延迟回调使用。

    ``TaskHandle.destroyed`` may fire after the Python object is unreachable, so the
    identity is captured at creation time and only the id crosses the boundary.
    ``TaskHandle.destroyed`` 可能在 Python 对象已不可达后触发, 因此在创建时捕获身份, 只有
    该 id 跨过边界。
    """
    with _LOCK:
        _HANDLES.pop(handle_id, None)


def active_handles() -> Tuple[Any, ...]:
    """Return a snapshot of retained handles. 返回保留句柄的快照。"""
    with _LOCK:
        return tuple(_HANDLES.values())
