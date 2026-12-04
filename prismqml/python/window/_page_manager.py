# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

"""PrismQML Page Manager - 页面生命周期管理

负责懒加载、页面创建、异步加载等页面管理逻辑。
从 window_core.py 抽取，作为 Mixin 注入 WindowCore。
"""

from functools import partial
import time
from typing import Any, Dict, Optional, Type

from PySide6.QtCore import QTimer, QMetaObject, Q_ARG
from PySide6.QtQuick import QQuickItem

from ..core.logger import debug, exception, warning, info
from ._managed_page_lifecycle import ManagedPageLifecycleMixin
from ._nav_slots import page_items
from ._page_layout import (
    _PAGE_SIZE_BIND_DELAY_MS,
    _PAGE_SIZE_RETRY_DELAY_MS,
    _connect_page_size_binding,
    _emit_page_size_signals,
    _live_qt_object,
    _make_page_size_binder,
    _resolve_page_layout_item,
)
from ._page_prewarm import PagePrewarmMixin
from ._page_tree_lookup import lookup_page_container


_PAGE_LOAD_RENDER_DELAY_MS = 16
_NO_PAGE_TARGET = object()


def _live_window(window: Any):
    """返回仍持有 C++ 对象的窗口，未创建或已析构时返回 None。"""
    return _live_qt_object(window)


def _resolve_async_page_instance(item: Any):
    if getattr(item, "page_getter", None):
        return item.page_getter()
    if item.page_class:
        return item.page_class()
    if item._page_instance:
        return item._page_instance
    return None


def _create_async_page_boundary(item: Any, on_page_ready) -> None:
    try:
        on_page_ready(_resolve_async_page_instance(item))
    except Exception as exc:
        exception(f"页面创建失败: {type(exc).__name__}: {exc}")
        on_page_ready(None)


def _make_page_profile(index: int):
    profile_start = time.perf_counter()
    profile_last = profile_start

    def profile(label: str):
        nonlocal profile_last
        now = time.perf_counter()
        debug(
            f"[启动剖析] PageManager._create_page[{index}] {label}: "
            f"+{int((now - profile_last) * 1000)}ms / "
            f"total {int((now - profile_start) * 1000)}ms"
        )
        profile_last = now

    return profile


def _resolve_sync_page_instance(item: Any):
    if item._page_instance is not None:
        return item._page_instance, "existing_instance"
    if getattr(item, "page_getter", None):
        page_instance = item.page_getter()
        item._page_instance = page_instance
        return page_instance, "page_getter"
    if item.page_class:
        page_instance = item.page_class()
        item._page_instance = page_instance
        return page_instance, "page_class"
    return None, None


def _has_deferred_queue(page_instance: Any):
    return (
        hasattr(page_instance, "_deferred_queue")
        and page_instance._deferred_queue
    )


def _is_managed_async_page(page_instance: Any) -> bool:
    return bool(getattr(page_instance, "_prismqml_async_page", False))


class PageManagerMixin(PagePrewarmMixin, ManagedPageLifecycleMixin):
    """页面管理器 Mixin，提供懒加载和页面生命周期管理"""

    # ==================== 懒加载管理（统一入口） ====================
    # Lazy loading is fully managed by Python side
    # QML side only provides animation and UI rendering
    # 懒加载完全由Python侧管理，QML侧只负责动画和UI渲染

    def _ensure_page_created(self, index: int):
        """确保指定索引的页面已创建（同步）"""
        if not self._admit_page_creation(index):
            return False
        if index not in self._pages:
            return self._create_page(index) is not False
        return True

    def _create_page(self, index: int):
        """创建页面内容"""
        if not self._admit_page_creation(index):
            return False
        profile = _make_page_profile(index)
        item, page_container = self._resolve_sync_page_target(index, profile)
        if item is _NO_PAGE_TARGET:
            return
        page_instance, page_source = _resolve_sync_page_instance(item)
        if page_source is None:
            profile("无页面构建器")
            return
        profile(f"创建页面实例 ({page_source})")
        self._attach_sync_page_content(
            index, page_instance, page_container, profile
        )
        self._finalize_sync_page(index, item, page_instance, profile)

    def _admit_page_creation(self, index: int) -> bool:
        if not self._startup_page_creation_blocked(index):
            return True
        warning(
            f"启动阶段拒绝预建非当前页 index={index}; "
            "请使用 prewarmPage() 排入低优先级队列"
        )
        return False

    def _resolve_sync_page_target(self, index: int, profile):
        # `index` is a page slot, so group headers must be skipped rather than
        # consumed. Top items own slots 0..N-1 and bottom items continue after.
        # index 是页面槽位, 因此分组头要被跳过而不是占用。顶部项持有 0..N-1,
        # 底部项接着往下排。
        top_items = page_items(self._nav_items)
        all_items = top_items + page_items(self._bottom_nav_items)
        if index >= len(all_items):
            profile("索引越界")
            return _NO_PAGE_TARGET, None
        item = all_items[index]
        if _live_window(self._window) is None:
            profile("窗口未创建")
            return _NO_PAGE_TARGET, None
        page_container = self._find_child_by_name(f"page_{index}")
        profile("查找页面容器")
        if page_container is None:
            warning(f"未找到页面容器: page_{index}")
            return _NO_PAGE_TARGET, None
        return item, page_container

    def _attach_sync_page_content(
        self, index, page_instance, page_container, profile
    ):
        # 与异步路径一致：Shiboken 包装器在 C++ 对象被析构后仍为真值，`if page_item:`
        # 挡不住。先判 None 保持既有 warning 文案，再判存活覆盖「已 delete」新场景。
        raw_page_item = _resolve_page_layout_item(page_instance)
        if not raw_page_item:
            warning(f"[_create_page] page_{index} _qml_item 为 None!")
            return
        page_item = _live_qt_object(raw_page_item)
        container = _live_qt_object(page_container)
        if page_item is None or container is None:
            warning(f"[_create_page] page_{index} 已析构, 跳过内容挂载")
            return
        page_item.setParentItem(container)
        profile("setParentItem")
        bind_size = _make_page_size_binder(
            page_instance, container, False
        )
        profile("导入 shiboken")
        _connect_page_size_binding(
            container,
            bind_size,
            (_PAGE_SIZE_BIND_DELAY_MS,),
            QTimer.singleShot,
        )
        profile("绑定尺寸信号")

    def _finalize_sync_page(self, index, item, page_instance, profile):
        self._pages[index] = page_instance
        info(f"创建页面: {item.text}")
        profile("登记页面实例")
        if _is_managed_async_page(page_instance):
            self._start_managed_async_page(
                index, item, page_instance, finish_loading=False
            )
            profile("启动异步 QML 页面")
            return
        if _has_deferred_queue(page_instance):
            profile("发现 deferred queue")
            self._mark_page_load_started(index)
            on_complete = partial(
                self._on_sync_batch_complete, index, page_instance
            )
            page_instance.startBatchCreation(on_complete=on_complete)
            profile("启动 deferred queue")
            return
        profile("无 deferred queue")
        self._complete_sync_page(index, page_instance)

    def _on_sync_batch_complete(self, index, page_instance):
        """Publish only after deferred content completes. 延迟内容完成后再发布页面。"""
        self._complete_sync_page(index, page_instance)

    def _complete_sync_page(self, index, page_instance):
        """Mark the page renderable and release guards. 标记页面可渲染并解除门禁。"""
        if _resolve_page_layout_item(page_instance) is not None:
            self._mark_python_page_ready(index)
        self._mark_page_load_finished(index)
        if self._is_page_prewarming(index):
            promoted = self._foreground_page_load_index == index
            self._finish_page_prewarm(index)
            if promoted:
                self._finish_loading_and_switch(index)
        elif index == getattr(self, "_startup_page_index", None):
            self._complete_startup_page_guard(index)

    def _mark_python_page_ready(self, index: int) -> None:
        """Tell the generated QML stack that a Python page is renderable."""
        window = _live_window(self._window)
        if window is None:
            return
        try:
            QMetaObject.invokeMethod(
                window,
                "_markPythonPageReady",
                Q_ARG("QVariant", index),
            )
        except RuntimeError as exc:
            exception(
                "Python 页面就绪通知失败: "
                f"{type(exc).__name__}: {exc}"
            )

    def _find_child_by_name(self, name: str) -> Optional[QQuickItem]:
        """根据 objectName 查找子项，并缓存稳定窗口树中的页面容器。"""
        if _live_window(self._window) is None:
            return None
        return lookup_page_container(self, name)

    def _on_nav_changed(self, index: int):
        """导航项切换回调（QML触发）"""
        self._request_page_navigation(index)

    def _request_page_navigation(
        self, index: int, *, switch_immediately: bool = False
    ) -> None:
        """Apply latest-target navigation semantics. 应用最新目标导航语义。"""
        self._current_index = index
        self._discard_page_prewarm(index)

        prewarming = self._is_page_prewarming(index)
        loading = self._is_page_load_in_flight(index)
        if prewarming or loading:
            self._resume_in_flight_page_navigation(
                index, prewarming, switch_immediately
            )
        elif self._lazy_loading and index not in self._pages:
            self._start_new_page_navigation(index, switch_immediately)
        else:
            self._complete_ready_page_navigation(index)

        self.currentIndexChanged.emit(index)

    def _resume_in_flight_page_navigation(
        self, index: int, prewarming: bool, switch_immediately: bool
    ) -> None:
        if switch_immediately and not prewarming:
            self._switch_to_index(index)
        if self._foreground_page_load_index != index:
            self._mark_foreground_page_load_started(index)
            self._start_loading_overlay(index)

    def _start_new_page_navigation(
        self, index: int, switch_immediately: bool
    ) -> None:
        if switch_immediately:
            self._switch_to_index(index)
        self._start_async_page_load(index)

    def _complete_ready_page_navigation(self, index: int) -> None:
        if self._foreground_page_load_index is not None:
            self._finish_loading()
        self._switch_to_index(index)

    def _switch_to_index(self, index: int):
        """触发QML侧页面切换"""
        try:
            window = _live_window(self._window)
            if window is None:
                # Skip is correct; the traceback keeps it observable. 跳过是对的, traceback 让它可观测。
                raise RuntimeError("窗口已析构, 跳过页面切换")
            QMetaObject.invokeMethod(
                window, "navigateTo", Q_ARG("QVariant", index)
            )
        except RuntimeError as exc:
            exception(f"页面切换失败: {type(exc).__name__}: {exc}")

    def _start_async_page_load(self, index: int):
        """收紧圆圈后异步创建目标页，并在其就绪时完成切换。"""
        self._current_index = index
        self._mark_page_load_started(index)
        self._mark_foreground_page_load_started(index)
        collapse_finished = self._python_lazy_collapse_signal()
        if collapse_finished is None:
            self._start_loading_overlay(index)
        item, page_container = self._resolve_async_page_target(index)
        if item is _NO_PAGE_TARGET:
            if collapse_finished is not None:
                self._start_loading_overlay(index)
            self._mark_page_load_finished(index)
            if self._is_active_foreground_target(index):
                self._finish_loading()
            return
        on_page_ready = partial(
            self._on_async_page_ready, index, item, page_container
        )
        if collapse_finished is None:
            self._schedule_async_page_creation(item, on_page_ready)
        else:
            self._schedule_async_page_creation_after_collapse(
                index, item, on_page_ready, collapse_finished
            )
            self._start_loading_overlay(index)

    def _resolve_async_page_target(self, index: int):
        # Same page-slot view as the sync path: group headers hold no slot.
        # 与同步路径同一口径: 分组头不占页面槽位。
        all_items = page_items(self._nav_items) + page_items(self._bottom_nav_items)
        if index >= len(all_items):
            return _NO_PAGE_TARGET, None
        item = all_items[index]
        page_container = self._find_child_by_name(f"page_{index}")
        has_loader = (
            item.page_class is not None
            or getattr(item, "page_getter", None) is not None
            or item._page_instance is not None
        )
        if page_container is None or not has_loader:
            return _NO_PAGE_TARGET, None
        return item, page_container

    def _on_async_page_ready(
        self, index, item, page_container, page_instance
    ):
        if page_instance is None:
            self._mark_page_load_finished(index)
            if self._is_active_foreground_target(index):
                self._finish_loading()
            return
        item._page_instance = page_instance
        self._attach_async_page_content(page_instance, page_container)
        self._finalize_async_page(index, item, page_instance)

    def _attach_async_page_content(self, page_instance, page_container):
        page_item = _live_qt_object(_resolve_page_layout_item(page_instance))
        container = _live_qt_object(page_container)
        if page_item is None or container is None:
            return
        page_item.setParentItem(container)
        bind_size = _make_page_size_binder(page_instance, container, True)
        _connect_page_size_binding(
            container,
            bind_size,
            (_PAGE_SIZE_BIND_DELAY_MS, _PAGE_SIZE_RETRY_DELAY_MS),
            QTimer.singleShot,
        )
        if _has_deferred_queue(page_instance):
            page_item.setOpacity(0)

    def _finalize_async_page(self, index, item, page_instance):
        self._pages[index] = page_instance
        info(f"异步创建页面: {item.text}")
        if _is_managed_async_page(page_instance):
            self._start_managed_async_page(index, item, page_instance)
            return
        if _has_deferred_queue(page_instance):
            on_complete = partial(
                self._on_async_batch_complete, index, page_instance
            )
            page_instance.startBatchCreation(on_complete=on_complete)
            return
        self._mark_python_page_ready(index)
        self._mark_page_load_finished(index)
        self._finish_loading_and_switch(index)

    def _on_async_batch_complete(self, index, page_instance):
        if self._pages.get(index) is not page_instance:
            return
        page_item = _live_qt_object(page_instance._qml_item)
        if page_item is not None:
            page_item.setOpacity(1)
        self._mark_python_page_ready(index)
        self._mark_page_load_finished(index)
        self._finish_loading_and_switch(index)

    def _log_managed_page_exception(self, message: str) -> None:
        exception(message)

    def _log_managed_page_warning(self, message: str) -> None:
        warning(message)

    def _schedule_async_page_creation(self, item, on_page_ready):
        create_page = partial(_create_async_page_boundary, item, on_page_ready)
        QTimer.singleShot(_PAGE_LOAD_RENDER_DELAY_MS, create_page)

    def _python_lazy_collapse_signal(self):
        """Return the Python-mode collapse signal when the host exposes it."""
        if self._window is None:
            return None
        try:
            stack = self._window.property("stackedWidget")
        except (AttributeError, RuntimeError):
            return None
        return getattr(stack, "pythonLazyCollapseFinished", None)

    def _schedule_async_page_creation_after_collapse(
        self, index, item, on_page_ready, collapse_finished
    ):
        """Wait for the cover animation before creating a Python page.

        等待收紧动画完成后再创建 Python 页面。

        QML object incubation still runs on the GUI thread. Starting it while
        the circle transition is collapsing can therefore freeze the running
        animation, even when the nested Loader is marked asynchronous. The
        Python page mode exposes the collapse-finished signal specifically for
        this boundary; older/lightweight hosts retain the one-frame fallback.
        Python 页面模式专门通过收紧完成信号提供这个边界；旧版或轻量宿主继续
        使用一帧延迟回退路径。
        """
        def on_collapse_finished(collapsed_index):
            if collapsed_index != index:
                return
            try:
                collapse_finished.disconnect(on_collapse_finished)
            except (AttributeError, RuntimeError, TypeError):
                pass
            if not self._is_active_foreground_target(index):
                self._mark_page_load_finished(index)
                return
            self._schedule_async_page_creation(item, on_page_ready)

        collapse_finished.connect(on_collapse_finished)

    def _start_loading_overlay(self, index: int) -> None:
        try:
            window = _live_window(self._window)
            if window is None:
                # Same contract as _switch_to_index. 与 _switch_to_index 同一契约。
                raise RuntimeError("窗口已析构, 跳过 loading 启动")
            QMetaObject.invokeMethod(
                window, "_startPythonLoading", Q_ARG("QVariant", index)
            )
        except RuntimeError as exc:
            exception(
                "页面 loading 启动方法不可用: "
                f"{type(exc).__name__}: {exc}"
            )

    def _finish_loading_and_switch(self, index: int):
        """完成加载并切换到目标页面"""
        if not self._is_active_foreground_target(index):
            return
        self._finish_loading()
        self._switch_to_index(index)

    def _is_active_foreground_target(self, index: int) -> bool:
        return (
            self._foreground_page_load_index == index
            and self._current_index == index
        )

    def _finish_loading(self):
        """完成加载，隐藏loading动画"""
        self._mark_foreground_page_load_finished()
        try:
            window = _live_window(self._window)
            if window is None:
                # Same contract as the other boundaries. 与另两处同一契约。
                raise RuntimeError(
                    '窗口已析构, 跳过 "_finishPythonLoading" 调用'
                )
            QMetaObject.invokeMethod(window, "_finishPythonLoading")
        except RuntimeError as exc:
            # Method may not exist, ignore 方法可能不存在
            exception(
                "页面 loading 结束方法不可用: "
                f"{type(exc).__name__}: {exc}"
            )
