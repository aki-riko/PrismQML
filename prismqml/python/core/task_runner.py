# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Callable-based Qt background tasks. 基于可调用对象的 Qt 后台任务。"""

import math
import threading
import time
from typing import Any, Callable, Dict, Optional, Tuple

from PySide6.QtCore import (
    QCoreApplication,
    QObject,
    QTimer,
    Qt,
    Signal,
    Slot,
)

from .logger import exception
from . import _task_exit_guard as _exit_guard
from .utils import is_app_thread
from ._task_execution import (
    _CURRENT_TASK,
    _TaskControl,
    _TaskEvents,
    _TaskExecution,
    _emit_task_signal,
    TaskContext,
    current_task,
)
from ._task_pool import TaskThreadPool, global_task_pool
from . import _task_registry as _registry
from ._task_types import (
    _TaskOutcome,
    PoolSubmitPolicy,
    PoolTaskOptions,
    TaskCancelledError,
    TaskFailure,
    TaskRejectedError,
    TaskShutdownReport,
    TaskShutdownTimeoutError,
    TaskState,
)
from ._weak_relay import WeakMethodRelay


_BACKEND_RELEASE_RETRY_MS = 1


class TaskHandle(QObject):
    """Signals and control surface for one background task. 单个后台任务的信号与控制面。"""

    started = Signal()
    progress = Signal("QVariant")
    succeeded = Signal("QVariant")
    failed = Signal("QVariant")
    cancelled = Signal()
    finished = Signal()
    # Emitted once the handle actually left the runner's retention set, strictly later
    # than ``finished``. 句柄真正离开 runner 保留集合后发射, 严格晚于 ``finished``。
    backendReleased = Signal()
    state_changed = Signal("QVariant")

    def __init__(self, control: _TaskControl) -> None:
        super().__init__()
        self._control = control
        self._state = TaskState.PENDING
        self._result = None
        self._failure = None
        self._waited_outcome = None
        self._waited_outcome_lock = threading.Lock()
        self._backend = None
        self._backend_lock = threading.RLock()
        self._backend_stopped = False
        self._backend_release_scheduled = False
        # Keep the bridge alive until the backend drops it, even if the public
        # handle is destroyed while work is still running.
        # 句柄提前销毁时仍由后端持有桥，直到后台工作真正结束。
        self._events = _TaskEvents(QCoreApplication.instance())
        events = self._events
        self._context = TaskContext(
            control,
            lambda value: _emit_task_signal(events, "progress", value),
        )
        self._connect_events()
        handle_id = id(self)
        self.destroyed.connect(
            lambda _object=None: control.run_when_backend_stops(
                lambda: _release_handle_id(handle_id)
            )
        )

    @property
    def state(self) -> TaskState:
        """Return the published or explicitly waited state. 返回已发布或已等待的状态。"""
        outcome = self._get_waited_outcome()
        if outcome is not None:
            return outcome.state
        return self._state

    @property
    def result(self) -> Any:
        """Return the successful result, otherwise None. 返回成功结果，否则返回 None。"""
        outcome = self._get_waited_outcome()
        if outcome is not None and outcome.state is TaskState.SUCCEEDED:
            return outcome.payload
        return self._result

    @property
    def failure(self) -> Optional[TaskFailure]:
        """Return structured failure details, otherwise None. 返回结构化失败信息，否则返回 None。"""
        outcome = self._get_waited_outcome()
        if outcome is not None and outcome.state is TaskState.FAILED:
            return outcome.payload
        return self._failure

    @property
    def cancel_requested(self) -> bool:
        """Return whether cooperative cancellation was requested. 返回是否已请求协作取消。"""
        return self._context.cancel_requested

    def cancel(self) -> bool:
        """Request cooperative cancellation once. 请求一次协作取消。"""
        requested = self._context._request_cancel()
        backend = self._backend
        if requested and backend is not None:
            backend.request_cancel()
        return requested

    def wait(self, timeout_ms: Optional[int] = None) -> bool:
        """Wait for backend stop and expose its outcome. 等待后端停止并公开结果。"""
        _validate_timeout_ms(timeout_ms, "Task wait timeout")
        with self._backend_lock:
            if self._backend is None:
                stopped = self._control.wait_for_backend(timeout_ms)
            else:
                stopped = self._backend.wait(timeout_ms)
            if stopped:
                self._cache_waited_outcome()
                self._release_backend()
        return stopped

    def _get_waited_outcome(self) -> Optional[_TaskOutcome]:
        with self._waited_outcome_lock:
            return self._waited_outcome

    def _cache_waited_outcome(self) -> None:
        outcome = self._control.outcome()
        if outcome is None:
            return
        with self._waited_outcome_lock:
            self._waited_outcome = outcome

    def _connect_events(self) -> None:
        queued = Qt.ConnectionType.QueuedConnection
        # 槽必须是不持有宿主的弱引用中继（信号名与 _relay_* 方法一一对应）：
        # Qt 会强引用已连接的 Python 可调用对象，直接连接 bound method 会让
        # TaskHandle 在 Nuitka 产物中永远无法回收，详见 _weak_relay 的说明。
        for signal_name in ("started", "progress", "settled", "backend_stopped"):
            signal = getattr(self._events, signal_name)
            signal.connect(WeakMethodRelay(self, f"_relay_{signal_name}"), queued)

    @Slot()
    def _relay_started(self) -> None:
        self._publish_state(TaskState.RUNNING)
        self.started.emit()

    @Slot(object)
    def _relay_progress(self, value: Any) -> None:
        self.progress.emit(value)

    @Slot(object, object)
    def _relay_settled(self, state: TaskState, payload: Any) -> None:
        if state is TaskState.SUCCEEDED:
            self._result = payload
        elif state is TaskState.FAILED:
            self._failure = payload
        self._publish_state(state)
        if state is TaskState.SUCCEEDED:
            self.succeeded.emit(payload)
        elif state is TaskState.FAILED:
            self.failed.emit(payload)
        else:
            self.cancelled.emit()
        self.finished.emit()
        self._release_if_stopped()

    @Slot()
    def _relay_backend_stopped(self) -> None:
        self._backend_stopped = True
        self._release_if_stopped()

    def _publish_state(self, state: TaskState) -> None:
        self._state = state
        self.state_changed.emit(state)

    def _release_if_stopped(self) -> None:
        terminal = self._state in TaskState.terminal_states()
        if self._backend_stopped and terminal and not self._backend_release_scheduled:
            self._backend_release_scheduled = True
            # Release inline from this queued relay: the Qt thread is current and the
            # backend is known stopped. Queuing it again let a nested wait loop quit first
            # and strand the handle, with its four signal connections, for later.
            # 在本次排队中继里直接释放: 当前就是 Qt 线程且后端已知停止。若再排一次队,
            # 嵌套等待循环可能先退出, 句柄连同四个信号连接就被滞留到之后。
            self._release_backend()

    def _release_backend(self) -> None:
        with self._backend_lock:
            backend = self._backend
            if backend is None:
                return
            if not backend.wait(0):
                # Retry until the join completes, keeping the guard raised so no second
                # chain starts; abandoning the last queued retry leaked the handle.
                # 一直重试到 join 完成; 期间保持该标志以免另起一条链; 丢掉最后一次排队重试
                # 会让句柄泄漏。
                QTimer.singleShot(
                    _BACKEND_RELEASE_RETRY_MS,
                    WeakMethodRelay(self, "_release_backend"),
                )
                return
            backend.release()
            self._backend = None
            _release_handle(self)
            # Waiter wakes on the real release, so ``waitForPersistence`` never has to
            # fall back to its timeout.
            # 等待方在真正释放时被唤醒, ``waitForPersistence`` 便无需退化成超时兜底。
            self.backendReleased.emit()

    def _discard_unstarted_backend(self) -> None:
        with self._backend_lock:
            backend = self._backend
            if backend is not None:
                backend.release()
                self._backend = None
            _release_handle(self)


_retain_handle = _registry.retain_handle
_release_handle = _registry.release_handle
_release_handle_id = _registry.release_handle_id
_active_handles = _registry.active_handles


def _validate_timeout_ms(timeout_ms: Optional[int], label: str) -> None:
    if timeout_ms is None:
        return
    if isinstance(timeout_ms, bool) or not isinstance(timeout_ms, int):
        raise TypeError(f"{label} must be an int or None")
    if timeout_ms < 0:
        raise ValueError(f"{label} must be non-negative or None")


def _remaining_timeout_ms(deadline: Optional[float]) -> Optional[int]:
    if deadline is None:
        return None
    return max(0, math.ceil((deadline - time.monotonic()) * 1000))


def _create_task(
    function: Callable[..., Any],
    args: Tuple[Any, ...],
    kwargs: Dict[str, Any],
) -> Tuple[TaskHandle, _TaskExecution]:
    app = QCoreApplication.instance()
    if app is None:
        raise RuntimeError("A QCoreApplication is required before starting a task")
    if not is_app_thread():
        raise RuntimeError(
            "Background tasks must be started from the Qt application thread"
        )
    _exit_guard.ensure_installed(shutdown_tasks)
    if not callable(function):
        raise TypeError("Background task function must be callable")
    control = _TaskControl()
    handle = TaskHandle(control)
    execution = _TaskExecution(function, args, kwargs, handle._context, handle._events)
    _retain_handle(handle)
    return handle, execution


def _start_pool_backend(
    handle: TaskHandle,
    execution: _TaskExecution,
    options: PoolTaskOptions,
    pool: TaskThreadPool,
) -> None:
    from ._task_backends import _PoolRunnable

    try:
        backend = _PoolRunnable(execution, handle._events, handle._control, pool)
        handle._backend = backend
        if options.submit_policy is PoolSubmitPolicy.REQUIRE_AVAILABLE:
            if backend.try_start():
                return
            execution.release_events_later()
            handle._discard_unstarted_backend()
            raise TaskRejectedError("No QThreadPool worker thread is available")
        backend.start(options.priority)
    except TaskRejectedError:
        raise
    except Exception as caught:
        execution.release_events_later()
        handle._discard_unstarted_backend()
        exception(
            f"QThreadPool task submission failed: {type(caught).__name__}: {caught}"
        )
        raise


def _start_thread_backend(handle: TaskHandle, execution: _TaskExecution) -> None:
    from ._task_backends import _ThreadBackend

    try:
        backend = _ThreadBackend(execution, handle, handle._control)
        handle._backend = backend
        backend.start()
    except Exception as caught:
        execution.release_events_later()
        handle._discard_unstarted_backend()
        exception(f"QThread task startup failed: {type(caught).__name__}: {caught}")
        raise


def run_in_pool(
    function: Callable[..., Any],
    /,
    *args: Any,
    task_options: Optional[PoolTaskOptions] = None,
    **kwargs: Any,
) -> TaskHandle:
    """Run a callable on a configured Qt thread pool. 在配置的 Qt 线程池运行调用。"""
    if task_options is None:
        task_options = PoolTaskOptions()
    elif not isinstance(task_options, PoolTaskOptions):
        raise TypeError("task_options must be a PoolTaskOptions or None")
    pool = (
        task_options.pool
        if task_options.pool is not None
        else global_task_pool()
    )
    handle, execution = _create_task(function, args, kwargs)
    _start_pool_backend(handle, execution, task_options, pool)
    return handle


def run_in_thread(
    function: Callable[..., Any], /, *args: Any, **kwargs: Any
) -> TaskHandle:
    """Run a callable on one dedicated QThread. 在独立 QThread 中运行可调用对象。"""
    handle, execution = _create_task(function, args, kwargs)
    _start_thread_backend(handle, execution)
    return handle


def shutdown_tasks(timeout_ms: Optional[int] = None) -> TaskShutdownReport:
    """Cancel active tasks and wait up to one shared deadline. 取消任务并等待统一截止时间。"""
    app = QCoreApplication.instance()
    if app is None:
        raise RuntimeError("A QCoreApplication is required before shutting down tasks")
    if not is_app_thread():
        raise RuntimeError("shutdown_tasks() must be called from the Qt application thread")
    _validate_timeout_ms(timeout_ms, "Task shutdown timeout")
    handles = _active_handles()
    for handle in handles:
        handle.cancel()
    deadline = None
    if timeout_ms is not None:
        deadline = time.monotonic() + timeout_ms / 1000
    stopped_count = 0
    pending = []
    for handle in handles:
        if handle.wait(_remaining_timeout_ms(deadline)):
            stopped_count += 1
        else:
            pending.append(handle)
    return TaskShutdownReport(len(handles), stopped_count, tuple(pending))

__all__ = [
    "PoolSubmitPolicy",
    "PoolTaskOptions",
    "TaskCancelledError",
    "TaskContext",
    "TaskFailure",
    "TaskHandle",
    "TaskRejectedError",
    "TaskShutdownReport",
    "TaskShutdownTimeoutError",
    "TaskState",
    "TaskThreadPool",
    "current_task",
    "global_task_pool",
    "run_in_pool",
    "run_in_thread",
    "shutdown_tasks",
]
