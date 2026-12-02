# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Regression tests for the pytest item watchdog. pytest 用例看门狗回归测试。

背景：pytest 自带的 ``faulthandler_timeout`` 在 Windows 上无法终止深陷 Qt 事件循环的
用例，分片门禁曾两次在该状态下耗满 1200 秒外层预算。看门狗必须在预算内以退出码 70
结束，并且不能干扰正常用例。
"""

from __future__ import annotations

import os
import subprocess
import sys
import time
from pathlib import Path

import pytest

from scripts._test_support.pytest_item_watchdog import (
    TEST_ITEM_TIMEOUT_EXIT_CODE,
    _ItemWatchdog,
)


REPO_ROOT = Path(__file__).resolve().parents[2]
RUNNER = REPO_ROOT / "scripts" / "test_process.py"
WATCHDOG_PLUGIN = "scripts/_test_support/pytest_item_watchdog.py"


def _run_case(tmp_path: Path, body: str, watchdog_seconds: float, outer: int) -> tuple[int, float]:
    case = tmp_path / f"test_generated_{watchdog_seconds:g}.py"
    case.write_text(body, encoding="utf-8")
    environment = dict(os.environ)
    environment["PRISM_ITEM_WATCHDOG_SECONDS"] = f"{watchdog_seconds:g}"
    command = [
        sys.executable,
        str(RUNNER),
        "--qt-platform",
        "offscreen",
        "--timeout",
        str(outer),
        "--",
        sys.executable,
        "-m",
        "pytest",
        str(case),
        "-q",
        "--rootdir",
        str(REPO_ROOT),
        "-c",
        str(REPO_ROOT / "pyproject.toml"),
    ]
    started = time.monotonic()
    completed = subprocess.run(
        command,
        cwd=str(REPO_ROOT),
        env=environment,
        capture_output=True,
        text=True,
        timeout=outer + 120,
    )
    return completed.returncode, time.monotonic() - started


def test_watchdog_class_rearms_and_disarms():
    """The deadline must be replaceable without leaving stale threads. 期限可替换且不留旧线程。"""
    watchdog = _ItemWatchdog()
    watchdog.arm("tests/sample.py::test_one", 30)
    watchdog.arm("tests/sample.py::test_two", 30)
    watchdog.disarm()
    assert watchdog._thread is None


def test_watchdog_disarm_is_idempotent():
    """Disarming twice must stay safe. 重复解除必须安全。"""
    watchdog = _ItemWatchdog()
    watchdog.disarm()
    watchdog.disarm()
    assert watchdog._thread is None


def test_watchdog_aborts_item_blocked_in_event_loop(tmp_path):
    """A stranded Qt event loop must exit with the watchdog code, not the outer budget.

    深陷 Qt 事件循环的用例必须以看门狗退出码结束, 而不是耗满外层预算。
    """
    body = (
        "from PySide6.QtCore import QCoreApplication, QTimer\n"
        "\n"
        "def test_blocks_forever_in_event_loop():\n"
        "    app = QCoreApplication.instance() or QCoreApplication([])\n"
        "    heartbeat = QTimer()\n"
        "    heartbeat.setInterval(50)\n"
        "    heartbeat.timeout.connect(lambda: None)\n"
        "    heartbeat.start()\n"
        "    app.exec()\n"
    )
    watchdog_seconds = 5.0
    outer = 90
    code, elapsed = _run_case(tmp_path, body, watchdog_seconds, outer)
    assert code == TEST_ITEM_TIMEOUT_EXIT_CODE, code
    # Must fail near its own deadline, not the outer shard budget.
    assert elapsed < outer, elapsed


def test_watchdog_leaves_healthy_tests_alone(tmp_path):
    """Normal items must pass and keep exit code 0. 正常用例必须通过且退出码为 0。"""
    body = "def test_passes():\n    assert True\n"
    code, _elapsed = _run_case(tmp_path, body, 30.0, 90)
    assert code == 0, code


def test_watchdog_plugin_is_registered():
    """The plugin must be loaded through addopts. 插件必须经 addopts 加载。"""
    config = (REPO_ROOT / "pyproject.toml").read_text(encoding="utf-8")
    assert WATCHDOG_PLUGIN not in config
    assert "scripts._test_support.pytest_item_watchdog" in config
