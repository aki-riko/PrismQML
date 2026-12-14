# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

"""真实 QML 元对象边界下的 ConfigManager 离散值合同。"""

import json

import pytest

from PySide6.QtCore import QCoreApplication, QEvent, QEventLoop, QTimer, QUrl
from PySide6.QtQml import QQmlComponent, QQmlEngine, QQmlExpression

from prismqml.python.config.config_manager import ConfigManager


_BRIDGE_QML = b"""
import QtQml
QtObject {
    function setDpi(value) { ConfigManager.setDpiScale(value) }
    function setWindow(value) { ConfigManager.setWindowType(value) }
}
"""


def _pump(milliseconds=20):
    loop = QEventLoop()
    QTimer.singleShot(milliseconds, loop.quit)
    loop.exec()


@pytest.fixture
def qml_config_bridge(qapp, tmp_path):
    original = ConfigManager._instance
    ConfigManager._instance = None
    manager = ConfigManager(str(tmp_path / "app.json"))
    engine = QQmlEngine()
    bridge = None
    try:
        engine.rootContext().setContextProperty("ConfigManager", manager)
        component = QQmlComponent(engine)
        component.setData(_BRIDGE_QML, QUrl("inline:config-manager-contract.qml"))
        for _ in range(50):
            if component.status() != QQmlComponent.Status.Loading:
                break
            _pump()
        assert component.status() == QQmlComponent.Status.Ready, [
            error.toString() for error in component.errors()
        ]
        bridge = component.create()
        assert bridge is not None, [error.toString() for error in component.errors()]
        yield manager, bridge, tmp_path / "app.json"
    finally:
        if bridge is not None:
            bridge.deleteLater()
        assert manager.waitForPersistence(5000)
        engine.clearComponentCache()
        engine.deleteLater()
        QCoreApplication.sendPostedEvents(None, QEvent.Type.DeferredDelete)
        qapp.processEvents()
        ConfigManager._instance = original


def _evaluate(bridge, source):
    expression = QQmlExpression(
        QQmlEngine.contextForObject(bridge), bridge, source
    )
    result = expression.evaluate()
    assert not expression.hasError(), expression.error().toString()
    if isinstance(result, tuple):
        result, is_undefined = result
        if is_undefined:
            return None
    return result.toVariant() if hasattr(result, "toVariant") else result


def _spy_persistence(manager, monkeypatch):
    calls = []
    original = manager.cfg._write_mapping_file

    def persist(file_path, mapping):
        calls.append(mapping)
        return original(file_path, mapping)

    monkeypatch.setattr(manager.cfg, "_write_mapping_file", persist)
    return calls


def _wait_persistence(manager):
    assert manager.waitForPersistence(5000)


def test_qml_reads_exact_runtime_options(qml_config_bridge):
    _manager, bridge, _path = qml_config_bridge

    assert _evaluate(bridge, "ConfigManager.dpiScaleOptions") == [
        0,
        100,
        125,
        150,
        175,
        200,
    ]
    assert _evaluate(bridge, "ConfigManager.windowTypeOptions") == [0, 1, 2, 3]


@pytest.mark.parametrize(
    "expression",
    [
        "setDpi(true)",
        "setDpi(125.75)",
        "setDpi(String(100))",
        "setDpi([175])",
        "setDpi(NaN)",
        "setDpi(Infinity)",
    ],
)
def test_qml_dpi_setter_rejects_values_before_numeric_conversion(
    qml_config_bridge, monkeypatch, expression
):
    manager, bridge, path = qml_config_bridge
    manager.setDpiScale(150)
    _wait_persistence(manager)
    baseline = path.read_bytes()
    persist_calls = _spy_persistence(manager, monkeypatch)
    dpi_changes = []
    config_changes = []
    manager.dpiScaleChanged.connect(lambda: dpi_changes.append(True))
    manager.configChanged.connect(lambda: config_changes.append(True))

    _evaluate(bridge, expression)

    assert manager.dpiScale == 150
    assert path.read_bytes() == baseline
    assert persist_calls == []
    assert dpi_changes == []
    assert config_changes == []


@pytest.mark.parametrize(
    "expression",
    [
        "setWindow(true)",
        "setWindow(1.75)",
        "setWindow(String(0))",
        "setWindow([1])",
        "setWindow(4)",
        "setWindow(NaN)",
        "setWindow(Infinity)",
    ],
)
def test_qml_window_type_setter_rejects_non_contract_values(
    qml_config_bridge, monkeypatch, expression
):
    manager, bridge, path = qml_config_bridge
    manager.setWindowType(2)
    _wait_persistence(manager)
    baseline = path.read_bytes()
    persist_calls = _spy_persistence(manager, monkeypatch)
    window_changes = []
    config_changes = []
    manager.windowTypeChanged.connect(lambda: window_changes.append(True))
    manager.configChanged.connect(lambda: config_changes.append(True))

    _evaluate(bridge, expression)

    assert manager.windowType == 2
    assert path.read_bytes() == baseline
    assert persist_calls == []
    assert window_changes == []
    assert config_changes == []


@pytest.mark.parametrize("scale", [0, 100, 125, 150, 175, 200])
def test_qml_legal_dpi_candidates_commit_once(qml_config_bridge, scale):
    manager, bridge, path = qml_config_bridge
    baseline = 100 if scale != 100 else 125
    manager.setDpiScale(baseline)
    _wait_persistence(manager)
    dpi_changes = []
    config_changes = []
    manager.dpiScaleChanged.connect(lambda: dpi_changes.append(True))
    manager.configChanged.connect(lambda: config_changes.append(True))

    _evaluate(bridge, f"setDpi({scale})")
    _wait_persistence(manager)

    assert manager.dpiScale == scale
    assert json.loads(path.read_text(encoding="utf-8"))["Window"]["DpiScale"] == scale
    assert dpi_changes == [True]
    assert config_changes == [True]


@pytest.mark.parametrize("window_type", [0, 1, 2, 3])
def test_qml_legal_window_types_commit_once(qml_config_bridge, window_type):
    manager, bridge, path = qml_config_bridge
    baseline = (window_type + 1) % 4
    manager.setWindowType(baseline)
    _wait_persistence(manager)
    window_changes = []
    config_changes = []
    manager.windowTypeChanged.connect(lambda: window_changes.append(True))
    manager.configChanged.connect(lambda: config_changes.append(True))

    _evaluate(bridge, f"setWindow({window_type})")
    _wait_persistence(manager)

    assert manager.windowType == window_type
    assert json.loads(path.read_text(encoding="utf-8"))["Window"][
        "WindowType"
    ] == window_type
    assert window_changes == [True]
    assert config_changes == [True]


def test_finish_persistence_defers_the_continuation_out_of_signal_delivery(
    qml_config_bridge,
):
    """Finishing one write must not launch the next one on the spot.

    一次写盘完成时不得就地启动下一次。

    ``_finish_persistence`` is reached from ``TaskHandle.finished``. Launching the next
    snapshot inline constructed a fresh ``TaskHandle`` in that signal delivery and
    connected its bridge signals there; the real deadlock stack captured during a CI
    shard timeout was exactly::

        task_runner.py:158 _connect_events
        task_runner.py:82  TaskHandle.__init__
        task_runner.py:352 run_in_thread
        config_manager.py:325 _launch_persistence
        config_manager.py:309 _start_next_persistence
        config_manager.py:359 _finish_persistence

    The continuation is now queued on the Qt thread, so a launch must never happen
    inside ``_finish_persistence`` itself. This drives that state directly so the
    contract does not depend on write timing.
    ``_finish_persistence`` 由 ``TaskHandle.finished`` 进入。就地启动下一次快照会在该信号派发
    中新建 ``TaskHandle`` 并在其中连接桥接信号; CI 分片超时时捕获的真实死锁栈正是上面这段。
    续跑现已排队到 Qt 线程, 因此 ``_finish_persistence`` 自身内部绝不允许发生启动。本用例直接
    构造该状态, 使合同不依赖写盘时序。
    """
    manager, _bridge, _path = qml_config_bridge

    class _FakeHandle:
        failure = None

    manager._active_persistence = (_FakeHandle(), None, None, None, None)
    manager._pending_updates.append(
        (manager._cfg.dpi_scale, 150, None, None)
    )

    launches_inside_finish = []
    original_launch = manager._launch_persistence
    depth = {"inside": False}

    def record_launch(update, after_commit, after_failure):
        if depth["inside"]:
            launches_inside_finish.append(update[1])
        return original_launch(update, after_commit, after_failure)

    manager._launch_persistence = record_launch

    depth["inside"] = True
    try:
        manager._finish_persistence()
    finally:
        depth["inside"] = False

    assert launches_inside_finish == [], (
        "续跑不得在 _finish_persistence 内就地启动写盘(即任务信号派发过程中): "
        + repr(launches_inside_finish)
    )
    assert manager._persistence_launch_scheduled is True, (
        "续跑必须被排队到 Qt 线程, 而不是就地执行"
    )


@pytest.mark.parametrize("repeat", range(60))
def test_repeated_commits_release_every_task_handle(qml_config_bridge, repeat):
    """Each committed write must leave no live task handle behind.

    每次提交都必须不留下存活的 task 句柄。

    ``waitForPersistence`` used to return as soon as ``persistencePending`` turned
    false, which happens when the task *signal* arrives -- strictly earlier than the
    ``QThread`` stopping. The next commit then connected four fresh signals while the
    previous handle was still alive. On a loaded runner those overlapping connects
    accumulated and the Qt thread blocked inside ``QObject.connect``; the captured CI
    stack was ``task_runner.py:159 _connect_events`` reached from
    ``config_manager.py:327 _launch_persistence``, with a second thread showing
    ``<no Python frame>`` while waiting for the GIL.
    ``waitForPersistence`` 曾经在 ``persistencePending`` 变假时立即返回, 而那一刻只是任务
    **信号**到达, 严格早于 ``QThread`` 停止。下一次提交便在上一个句柄仍存活时再连接四个
    信号。在负载高的 runner 上这些重叠连接会累积, Qt 线程最终阻塞在 ``QObject.connect``
    内; CI 捕获的栈正是 ``task_runner.py:159 _connect_events`` ←
    ``config_manager.py:327 _launch_persistence``, 另一线程在等 GIL 时显示
    ``<no Python frame>``。

    The loop is parametrized inside ONE process on purpose: a shell loop that restarts
    the runner repeatedly cannot reproduce the accumulation, because each process starts
    with an empty ``_ACTIVE_HANDLES``.
    这里的循环刻意在**单个进程内**参数化: 反复重启 runner 的 shell 循环复现不了累积效应,
    因为每个进程的 ``_ACTIVE_HANDLES`` 都是空的。
    """
    manager, bridge, path = qml_config_bridge
    scale = (0, 100, 125, 150, 175, 200)[repeat % 6]
    baseline = 100 if scale != 100 else 125

    manager.setDpiScale(baseline)
    assert manager.waitForPersistence(5000)
    _evaluate(bridge, f"setDpi({scale})")
    assert manager.waitForPersistence(5000)

    assert manager.dpiScale == scale
    assert json.loads(path.read_text(encoding="utf-8"))["Window"]["DpiScale"] == scale
    # The contract: this write's own handle must be gone once the wait settled. Only
    # handles this manager launched are considered, so a neighbouring test's teardown
    # cannot make this assertion lie.
    # 契约是: 本次写盘自己的句柄在等待安定后必须已释放。只统计本管理器启动的句柄, 以免相邻
    # 用例的收尾让这条断言失真。
    assert manager._active_persistence is None
    assert manager._persistence_launch_scheduled is False
    assert not manager.persistencePending
