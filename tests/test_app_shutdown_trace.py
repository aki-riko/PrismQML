# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""App shutdown timing trace contracts. App 退出分段计时契约。

A stuck shutdown wait must still log its own duration before the failure is
raised, and a normal fast exit must stay quiet at the default INFO level.
卡住的退出等待在抛出失败前必须先记下自己的耗时；正常的快速退出在默认 INFO
级别下必须保持安静。
"""

from types import SimpleNamespace

import pytest

from prismqml.python import runtime as runtime_module
from prismqml.python.core import logger as logger_module
from prismqml.python.core import task_runner as task_runner_module
from prismqml.python.core.task_runner import TaskShutdownReport, TaskShutdownTimeoutError
from prismqml.python.window import app as app_module


class _Clock:
    """Monotonic clock advanced by the code under test. 由被测代码推进的单调时钟。"""

    def __init__(self) -> None:
        self.now = 100.0

    def __call__(self) -> float:
        return self.now


class _ConfigManager:
    def __init__(self, clock: _Clock, persisted: bool, stall_s: float) -> None:
        self._clock = clock
        self._persisted = persisted
        self._stall_s = stall_s

    def waitForPersistence(self, _timeout_ms) -> bool:
        self._clock.now += self._stall_s
        return self._persisted


def _owner():
    return SimpleNamespace(_fast_splash=None, _task_shutdown_timeout_ms=20)


@pytest.fixture
def shutdown_logs(monkeypatch):
    clock = _Clock()
    records = []
    monkeypatch.setattr(app_module.time, "monotonic", clock)
    for level in ("debug", "info", "warning"):
        monkeypatch.setattr(
            logger_module,
            level,
            lambda message, tag=None, _level=level: records.append((_level, message)),
        )
    return clock, records


def test_failed_persistence_wait_logs_slow_step_before_raising(monkeypatch, shutdown_logs):
    clock, records = shutdown_logs
    monkeypatch.setattr(
        runtime_module,
        "get_config_manager",
        lambda: _ConfigManager(clock, persisted=False, stall_s=0.5),
    )

    with pytest.raises(RuntimeError, match="配置持久化在应用关闭前未完成"):
        app_module._shutdown_app_runtime(_owner())

    assert ("warning", "[App退出] 阶段 'waitForPersistence' 耗时 500ms") in records


def test_incomplete_task_shutdown_logs_slow_step_before_raising(monkeypatch, shutdown_logs):
    clock, records = shutdown_logs
    monkeypatch.setattr(
        runtime_module,
        "get_config_manager",
        lambda: _ConfigManager(clock, persisted=True, stall_s=0.0),
    )
    report = TaskShutdownReport(requested_count=1, stopped_count=0, pending=(object(),))

    def stalled_shutdown_tasks(_timeout_ms):
        clock.now += 0.75
        return report

    monkeypatch.setattr(task_runner_module, "shutdown_tasks", stalled_shutdown_tasks)

    with pytest.raises(TaskShutdownTimeoutError) as caught:
        app_module._shutdown_app_runtime(_owner())

    assert caught.value.report is report
    assert ("warning", "[App退出] 阶段 'shutdown_tasks' 耗时 750ms") in records


def test_fast_total_is_debug_and_slow_total_is_warning(shutdown_logs):
    clock, records = shutdown_logs

    fast = app_module._ShutdownTrace()
    clock.now += 0.01
    fast.finish()
    slow = app_module._ShutdownTrace()
    clock.now += app_module._ShutdownTrace.SLOW_STEP_MS / 1000
    slow.finish()

    assert records == [
        ("debug", "[App退出] 运行时释放总耗时 10ms"),
        ("warning", "[App退出] 运行时释放总耗时 200ms"),
    ]


def test_shutdown_trace_labels_name_the_real_steps():
    """Labels must name what the step does. 阶段标签必须对应真实动作。"""
    import inspect

    source = inspect.getsource(app_module._shutdown_app_runtime)

    assert 'trace.step("delete QML windows")' in source
    assert 'trace.step("reset_qml_engine")' in source
    assert "erase QML widgets" not in source
    assert "bindings set engine" not in source
