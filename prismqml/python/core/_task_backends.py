# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Qt execution backends for callable tasks. 可调用任务的 Qt 执行后端。"""

import threading
from typing import Any, Optional

from PySide6.QtCore import (
    QMetaObject,
    QObject,
    QRunnable,
    QThread,
    Qt,
    Signal,
    Slot,
)

from ._task_execution import _emit_task_signal
from ._task_pool import TaskThreadPool


class _PoolRunnable(QRunnable):
    """Run one task in a caller-selected QThreadPool. 在指定线程池运行单个任务。"""

    def __init__(
        self,
        execution: Any,
        events: QObject,
        control: Any,
        pool: TaskThreadPool,
    ) -> None:
        super().__init__()
        self._execution = execution
        self._events = events
        self._control = control
        self._pool = pool
        # Non-auto-delete is required for safe QThreadPool.tryTake() use.
        # 安全使用 QThreadPool.tryTake() 必须关闭自动删除以规避 ABA 问题。
        self.setAutoDelete(False)

    def start(self, priority: int) -> None:
        """Queue the runnable with a priority. 按优先级提交到队列。"""
        self._pool._start_task(self, priority)

    def try_start(self) -> bool:
        """Start only when a worker thread is available. 仅在线程可用时启动。"""
        return self._pool._try_start_task(self)

    def run(self) -> None:
        execution = self._execution
        events = self._events
        control = self._control
        pool = self._pool
        if execution is None or events is None or control is None or pool is None:
            return
        pool._mark_task_started(self)
        try:
            execution.run()
        finally:
            try:
                _emit_task_signal(events, "backend_stopped")
            finally:
                try:
                    control.mark_backend_stopped()
                finally:
                    execution.release_events_later()

    def request_cancel(self) -> None:
        """Remove queued work when possible, otherwise stay cooperative. 优先移除排队任务。"""
        self._cancel_queued(request_control=False)

    def cancel_from_pool_clear(self) -> None:
        """Settle queued work removed by TaskThreadPool.clear(). 结算由线程池清理的排队任务。"""
        self._cancel_queued(request_control=True)

    def _cancel_queued(self, request_control: bool) -> None:
        pool = self._pool
        execution = self._execution
        control = self._control
        events = self._events
        if pool is None or execution is None or control is None or events is None:
            return
        if not pool._try_take_task(self):
            return
        if request_control:
            control.request_cancel()
        execution.cancel_before_start()
        try:
            _emit_task_signal(events, "backend_stopped")
        finally:
            try:
                control.mark_backend_stopped()
            finally:
                execution.release_events_later()

    def wait(self, timeout_ms: Optional[int]) -> bool:
        """Wait until the pool callable has returned. 等待线程池任务返回。"""
        return self._control.wait_for_backend(timeout_ms)

    def is_finished(self) -> bool:
        """Report whether the pool callable has finished. 线程池任务是否已结束。"""
        control = self._control
        if control is None:
            return True
        return control.wait_for_backend(0)

    def release(self) -> None:
        """Drop retained Python objects after execution stops. 后端停止后释放 Python 对象。"""
        self._execution = None
        self._events = None
        self._control = None
        self._pool = None


class _TaskWorker(QObject):
    """Internal worker-object adapter for QThread. QThread 内部 worker 适配器。"""

    finished = Signal()

    def __init__(self, execution: Any, control: Any) -> None:
        super().__init__()
        self._execution = execution
        self._control = control

    @Slot()
    def execute(self) -> None:
        try:
            self._execution.run()
        finally:
            try:
                # Mark the backend stopped from a real Python frame, never from Qt's
                # signal stack. 在真实的 Python 栈上标记后端停止, 绝不在 Qt 的信号栈里。
                #
                # ``QThread::finished`` used to be connected to the plain Python method
                # ``control.mark_backend_stopped`` with ``DirectConnection``. That runs a
                # Python slot *inside C++ signal delivery on the worker thread*, so Qt had
                # to request the GIL while it still held its own connection locks. The Qt
                # thread meanwhile held the GIL inside ``signal.connect()`` and waited for
                # those same locks: a lock-order inversion that deadlocked the process.
                # The captured CI backtraces are exactly that pair -- the main thread
                # parked in ``QObject.connect`` (``task_runner.py:159 _connect_events``)
                # plus one more thread with ``<no Python frame>`` waiting for the GIL.
                # 曾经把 ``QThread::finished`` 以 ``DirectConnection`` 接到纯 Python 方法
                # ``control.mark_backend_stopped``: 那会在**工作线程的 C++ 信号派发栈内**
                # 执行 Python 槽, Qt 于是不得不在仍持有自身连接锁时申请 GIL。与此同时主线程
                # 正持有 GIL 停在 ``signal.connect()`` 内等待同一把锁——锁序反转, 直接死锁
                # 进程。CI 捕获的两份栈正是这一对: 主线程停在 ``QObject.connect``
                # (``task_runner.py:159 _connect_events``), 另一线程 ``<no Python frame>``
                # 在等 GIL。
                self._control.mark_backend_stopped()
            finally:
                self.finished.emit()


class _ThreadBackend:
    """Own one QThread and its worker. 持有一个 QThread 及其 worker。"""

    def __init__(self, execution: Any, handle: QObject, control: Any) -> None:
        self._thread = QThread(handle)
        self._worker = _TaskWorker(execution, control)
        self._execution = execution
        self._lifecycle_lock = threading.Lock()
        self._worker.moveToThread(self._thread)
        # Do NOT connect ``QThread.started`` to the worker; ``start()`` queues the call.
        # The worker is destroyed on its own thread, and ``~QObject`` calls the sender's
        # virtual ``disconnectNotify`` for every incoming connection while it still holds
        # ``signalSlotLock(worker)``. The sender is the Python-wrapped ``QThread``, so
        # PySide requests the GIL there. Qt's 131 lock buckets are shared by address, so
        # a Qt-thread ``connect()`` that holds the GIL on any object in the same bucket
        # deadlocks (CI run 47631345655 at ``config_manager.py:177``).
        # 不要把 ``QThread.started`` 连到 worker, 改由 ``start()`` 排队调用。worker 在自己的
        # 线程上销毁, ``~QObject`` 在仍持有 ``signalSlotLock(worker)`` 时, 会对每条入向连接
        # 调用发送方的虚函数 ``disconnectNotify``; 发送方是 Python 包装的 ``QThread``,
        # PySide 便在那里申请 GIL。Qt 的 131 把锁按地址共享, Qt 线程持有 GIL 对同桶任意对象
        # 的 ``connect()`` 就会死锁(CI run 47631345655, ``config_manager.py:177``)。
        self._worker.finished.connect(
            self._thread.quit,
            Qt.ConnectionType.DirectConnection,
        )
        self._worker.finished.connect(self._worker.deleteLater)
        # Do NOT connect ``control.mark_backend_stopped`` here. It is plain Python, and a
        # ``DirectConnection`` from ``QThread::finished`` would run it inside C++ signal
        # delivery on the worker thread while Qt holds its connection locks, forcing a
        # GIL request there. ``_TaskWorker.execute`` already marks the backend stopped
        # from a real Python frame, so no cross-thread GIL hand-off is needed.
        # 不要在这里连接 ``control.mark_backend_stopped``: 它是纯 Python 方法, 而以
        # ``DirectConnection`` 从 ``QThread::finished`` 连接会让它在工作线程的 C++ 信号
        # 派发栈内执行(此时 Qt 仍持有连接锁), 从而在那里申请 GIL。``_TaskWorker.execute``
        # 已在真实的 Python 栈上标记后端停止, 因此不需要任何跨线程 GIL 交接。
        self._thread.finished.connect(
            handle._relay_backend_stopped,
            Qt.ConnectionType.QueuedConnection,
        )

    def start(self) -> None:
        """Start the dedicated thread. 启动独立线程。"""
        # Delivered by the new thread's event loop; leaves the worker no sender.
        # 由新线程的事件循环投递, worker 因此没有任何发送方。
        QMetaObject.invokeMethod(
            self._worker, "execute", Qt.ConnectionType.QueuedConnection
        )
        self._thread.start()

    def request_cancel(self) -> None:
        """Request cooperative QThread interruption. 请求协作式 QThread 中断。"""
        with self._lifecycle_lock:
            thread = self._thread
            if thread is not None:
                thread.requestInterruption()

    def wait(self, timeout_ms: Optional[int]) -> bool:
        """Wait for QThread.run() to return completely. 等待 QThread.run() 完全返回。"""
        thread = self._thread
        if thread is None:
            return True
        if timeout_ms is None:
            return thread.wait()
        return thread.wait(timeout_ms)

    def is_finished(self) -> bool:
        """Report whether the native thread has already finished. 原生线程是否已结束。"""
        thread = self._thread
        return thread is None or thread.isFinished()

    def release(self) -> None:
        """Drop retained Python objects after execution stops. 后端停止后释放 Python 对象。"""
        with self._lifecycle_lock:
            execution = self._execution
            self._execution = None
            self._worker = None
            self._thread = None
            if execution is not None:
                # The bridge must be destroyed on the Qt thread, and only after every
                # queued relay has been delivered. ``release()`` runs from
                # ``TaskHandle._release_backend``, which is itself queued behind the
                # relays, so this is that exact point. Destroying it from the worker
                # instead raced the still-queued relays: a flushed DeferredDelete could
                # drop ``settled``/``backend_stopped``, so ``TaskHandle.finished`` never
                # arrived and the persistence queue stayed pending forever.
                # 事件桥必须在 Qt 线程上、且在所有排队中继派发完毕之后销毁。``release()``
                # 由 ``TaskHandle._release_backend`` 调用, 而它本身就排在那些中继之后, 正是
                # 这个时刻。若改在工作线程销毁则会与仍排队的那些中继竞争: 一次
                # DeferredDelete 冲刷就可能丢弃 ``settled``/``backend_stopped``, 使
                # ``TaskHandle.finished`` 永不送达, 持久化队列便永远处于 pending。
                execution.release_events_later()
