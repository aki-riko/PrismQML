# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Hard watchdog for pytest items that outlive their timeout. 用例超时硬看门狗。

pytest 自带的 ``faulthandler_timeout`` 只能保证“转储堆栈”，无法保证“进程退出”：
``faulthandler.dump_traceback_later(exit=True)`` 的终止动作要在看门狗线程里跑到，
而 Windows 上主线程深陷 Qt 事件循环 / QObject 连接锁时，该线程拿不到执行机会，
进程于是静默撑到分片外层的 1200s 超时（v0.8.0.4 与 0.8.1.0 门禁各出现过一次）。

本插件在独立的 Python 线程里用 ``Event.wait`` 计时。该线程一旦到期就调用
``os._exit``，不经过解释器收尾，也不依赖 faulthandler 的退出路径，因此即使主线程
永久阻塞在 C++ 调用里，分片也会在预算内以确定的退出码结束并留下堆栈。

退出码 ``TEST_ITEM_TIMEOUT_EXIT_CODE``(70) 与分片外层超时(124)区分开，
便于分辨“用例卡死”与“分片整体超时”。
"""

from __future__ import annotations

import faulthandler
import os
import sys
import threading

import pytest


# Distinct from the shard supervisor's timeout so logs separate the two causes.
# 与分片 supervisor 的超时区分, 便于日志分辨两种原因。
TEST_ITEM_TIMEOUT_EXIT_CODE = 70
_DEFAULT_TIMEOUT_SECONDS = 300.0
_ENV_TIMEOUT = "PRISM_ITEM_WATCHDOG_SECONDS"


class _ItemWatchdog:
    """Per-item deadline enforced from a daemon thread. 由守护线程执行的逐用例期限。"""

    def __init__(self) -> None:
        self._lock = threading.Lock()
        self._cancel = threading.Event()
        self._thread: threading.Thread | None = None
        self._nodeid: str | None = None

    def arm(self, nodeid: str, timeout: float) -> None:
        """Start counting down for one test item. 为单个用例开始倒计时。"""
        self.disarm()
        cancel = threading.Event()
        thread = threading.Thread(
            target=self._run,
            args=(nodeid, timeout, cancel),
            name="prism-item-watchdog",
            daemon=True,
        )
        with self._lock:
            self._cancel = cancel
            self._thread = thread
            self._nodeid = nodeid
        thread.start()

    def disarm(self) -> None:
        """Stop the current countdown without exiting. 结束当前倒计时且不退出。"""
        with self._lock:
            cancel, thread = self._cancel, self._thread
            self._thread = None
            self._nodeid = None
        cancel.set()
        if thread is not None:
            thread.join(timeout=5)

    def _run(self, nodeid: str, timeout: float, cancel: threading.Event) -> None:
        if cancel.wait(timeout):
            return
        # Dump before exiting so the stranded frame is still recorded even though the
        # faulthandler watchdog was unable to terminate the process itself.
        # 退出前先转储, 即使 faulthandler 看门狗未能终止进程, 搁浅的调用帧仍被记录。
        try:
            faulthandler.dump_traceback(file=sys.stderr)
        except (OSError, ValueError):
            pass
        sys.stderr.write(
            f"\n[item-watchdog] '{nodeid}' exceeded {timeout:g}s; "
            f"forcing exit {TEST_ITEM_TIMEOUT_EXIT_CODE}\n"
        )
        sys.stderr.flush()
        os._exit(TEST_ITEM_TIMEOUT_EXIT_CODE)


_WATCHDOG = _ItemWatchdog()


def _timeout_seconds(config: pytest.Config) -> float:
    configured = os.environ.get(_ENV_TIMEOUT)
    if configured:
        try:
            value = float(configured)
        except ValueError:
            value = 0.0
        if value > 0:
            return value
    return float(config.getini("faulthandler_timeout") or _DEFAULT_TIMEOUT_SECONDS)


@pytest.hookimpl(wrapper=True, tryfirst=True)
def pytest_runtest_protocol(item: pytest.Item):
    timeout = _timeout_seconds(item.config)
    if timeout <= 0:
        return (yield)
    _WATCHDOG.arm(item.nodeid, timeout)
    try:
        return (yield)
    finally:
        _WATCHDOG.disarm()


@pytest.hookimpl(tryfirst=True)
def pytest_enter_pdb() -> None:
    """Never fire while a debugger is attached. 进入调试器时不再触发。"""
    _WATCHDOG.disarm()
