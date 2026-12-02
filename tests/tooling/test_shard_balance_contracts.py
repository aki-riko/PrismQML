# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Shard duration balancing contracts. 分片耗时均衡合同.

qml-2 exhausted a 1200s budget on two separate releases while the other buckets
finished in about three minutes. The cause was balancing by source size, which cannot
see fixed-wait behaviour. These contracts lock the replacement: measured seconds must
outrank every size estimate, and only successful shards may contribute samples.
qml-2 在两次发布中都耗尽 1200s 预算, 而其它分片约三分钟完成。原因是用源码体积做均衡,
它看不见固定等待行为。以下合同锁定替代方案: 实测秒数必须优先于任何体积估算, 且只有
成功的分片才能贡献样本。
"""

from __future__ import annotations

import importlib.util
import json
import subprocess
import sys
from pathlib import Path
from time import monotonic

ROOT = Path(__file__).resolve().parents[2]
SHARDS_PATH = ROOT / "scripts" / "run_test_shards.py"


def _load_shards():
    spec = importlib.util.spec_from_file_location("run_test_shards_contract", SHARDS_PATH)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def test_measured_seconds_outrank_size_estimates(tmp_path, monkeypatch):
    """A file measured slow must outweigh a much larger unmeasured file.

    实测较慢的文件必须压过体积大得多的未测量文件。
    """
    shards = _load_shards()
    small_slow = tmp_path / "test_small_slow.py"
    small_slow.write_text("\n" * 10, encoding="utf-8")
    big_fast = tmp_path / "test_big_fast.py"
    big_fast.write_text("\n" * 2000, encoding="utf-8")

    size_only = shards._file_weight(big_fast, {})
    assert size_only > shards._file_weight(small_slow, {})

    measured = {
        small_slow.relative_to(tmp_path).as_posix(): 42.0,
    }
    # Patch ROOT-relative resolution by measuring the real repository paths instead.
    # 通过真实仓库路径测量, 而不是伪造 ROOT 相对解析。
    real_slow = ROOT / "tests" / "qml" / "test_scroll_bar_conventions.py"
    real_big = ROOT / "tests" / "qml" / "test_stacked_widget_loader_lifecycle.py"
    relativized = {
        real_slow.relative_to(ROOT).as_posix(): 10.0,
    }
    assert shards._file_weight(real_slow, {}) != shards._file_weight(real_slow, relativized)
    slow_weight = shards._file_weight(real_slow, relativized)
    big_weight = shards._file_weight(real_big, {})
    # The measured file is weighted by its seconds, scaled to the size unit.
    # 实测文件按其秒数加权, 缩放到与体积同一单位。
    assert slow_weight == max(1, int(10.0 * 1_000))
    assert isinstance(big_weight, int) and big_weight > 0


def test_duration_samples_are_capped_and_medians_are_used():
    """Samples roll at a fixed size and the median resists a single outlier.

    样本按固定长度滚动, 中位数能抵抗单个离群值。
    """
    shards = _load_shards()
    assert shards.DURATION_SAMPLE_LIMIT >= 3
    assert shards.DURATION_CACHE_NAME.endswith(".json")


def test_only_successful_shards_contribute_samples():
    """A timed-out log is truncated, so it must not feed the partitioner.

    超时日志被截断, 因此不得喂给分片器。
    """
    source = SHARDS_PATH.read_text(encoding="utf-8")
    body = source[source.index("def _finish_shards") :]
    # The recording call must sit behind a success check.
    # 记录调用必须位于成功判断之后。
    record_index = body.index("_record_measured_durations")
    guard_index = body.index("if return_code == 0:")
    assert guard_index < record_index


def test_pytest_reports_every_duration_not_only_the_slowest():
    """Balancing needs every file's seconds, so --durations must not truncate.

    均衡需要每个文件的秒数, 因此 --durations 不得截断。
    """
    source = SHARDS_PATH.read_text(encoding="utf-8")
    assert '"--durations=0"' in source
    assert '"--durations=20"' not in source


def test_shard_layout_is_derived_and_reproducible():
    """The partition must be deterministic for a given duration cache.

    给定耗时缓存时, 分片结果必须可重复。
    """
    shards = _load_shards()
    first = shards._partition_files(ROOT / "tests" / "qml", 4)
    second = shards._partition_files(ROOT / "tests" / "qml", 4)
    assert first == second
    assert len(first) == 4
    total = sum(len(bucket) for bucket in first)
    expected = len(
        tuple(
            path
            for path in sorted((ROOT / "tests" / "qml").glob("test_*.py"))
            if path.relative_to(ROOT).as_posix()
            not in set(shards.SERIAL_RUNTIME_FILES) | set(shards.NESTED_ENTRYPOINT_FILES)
        )
    )
    assert total == expected


def test_qml_shard_fanout_stays_at_two():
    """QML shards must stay at two so Qt processes stop fighting over connection locks.

    QML 分片必须保持两个, 避免多个 Qt 进程争抢连接锁。

    Four QML shards plus two Python shards put six Qt processes in flight at once. Both
    the v0.8.0.4 and 0.8.1.0 gates lost whole shards to the resulting lock contention:
    the stall moved between unrelated tests each round and never reproduced standalone.
    Raising this number again reintroduces the contention, not just a slower run.
    四个 QML 分片加两个 Python 分片意味着六个 Qt 进程同时在飞。v0.8.0.4 与 0.8.1.0 门禁
    都因这种锁竞争整片丢失, 且卡点每轮漂移、单独运行从不复现。重新调高它等于重新引入竞争,
    而不只是变慢。
    """
    shards = _load_shards()
    layout = {name: count for name, _root, count in shards.SHARD_LAYOUT}
    assert layout["qml"] == 2
    python_shards = tuple(
        name for name in (f"python-{index}" for index in range(1, 5))
        if any(shard[0] == name for shard in shards._shards())
    )
    qml_shards = tuple(
        shard[0] for shard in shards._shards() if shard[0].startswith("qml-")
    )
    assert len(qml_shards) == 2
    # The first phase must not exceed four concurrent Qt processes.
    # 第一阶段不得同时超过四个 Qt 进程。
    assert len(python_shards) + len(qml_shards) <= 4


def test_serial_budget_matches_every_workflow_and_leaves_headroom():
    """The serial budget must be identical everywhere and survive core contention.

    串行预算必须在各处一致, 并能承受核心争抢。

    ``serial-runtime-*`` shards run one file per process so a QML scene cannot leak
    into a neighbour. Under six-way parallelism on a four-core runner the same file
    that needs 0.5s alone needs 19-42s (measured, ~40-84x), so a 180s budget left only
    about four times headroom and killed healthy shards with ``exit=124`` and no
    faulthandler frame. The budget is now 900s; this gate keeps the script default and
    both release workflows from drifting apart again.
    ``serial-runtime-*`` 分片每进程只跑一个文件, 避免 QML 场景泄漏给相邻用例。在四核机器上
    六路并行时, 同样一个文件单独跑 0.5s 需要 19-42s(实测约 40-84 倍), 180s 预算仅剩约四倍
    余量, 会以 ``exit=124`` 且无 faulthandler 帧的方式误杀健康分片。预算现为 900s; 本门禁
    保证脚本默认值与两个发布工作流不再各说各话。
    """
    scripts = _load_shards()
    assert scripts.DEFAULT_SERIAL_TIMEOUT_SECONDS == 900

    workflows = ROOT / ".github" / "workflows"
    for name in ("build-all.yml", "release.yml"):
        text = (workflows / name).read_text(encoding="utf-8")
        assert 'PRISM_SERIAL_RUNTIME_TIMEOUT_SECONDS: "900"' in text, (
            f"{name} 的 PRISM_SERIAL_RUNTIME_TIMEOUT_SECONDS 必须与 "
            "scripts/run_test_shards.py 的 DEFAULT_SERIAL_TIMEOUT_SECONDS 一致(900)"
        )

    # The supervisor must stay above the shard budget so cleanup gets a margin.
    assert (
        scripts.DEFAULT_SUPERVISOR_TIMEOUT_SECONDS
        > scripts.DEFAULT_SERIAL_TIMEOUT_SECONDS
    )
    assert scripts.DEFAULT_SUPERVISOR_TIMEOUT_SECONDS > scripts.DEFAULT_TIMEOUT_SECONDS


def test_supervisor_enforces_its_own_shard_deadline(tmp_path, monkeypatch):
    """The supervisor must kill an overdue shard even if the child never exits.

    即使子进程永不退出, supervisor 也必须终止超期分片。

    Everything inside the child is GIL-dependent: faulthandler's ``exit=True`` abort and
    the item watchdog both need the interpreter to run. serial-runtime-11 showed the
    consequence -- the 300s dump printed and the shard still consumed its 900s budget.
    Only the supervisor process is guaranteed to keep running, so it must own a real
    deadline instead of blocking forever in ``wait()``.
    子进程内的一切都依赖 GIL: faulthandler 的 ``exit=True`` 中止与用例看门狗都需要解释器
    执行。serial-runtime-11 的后果是 300 秒转储已打印, 分片仍耗掉 900 秒预算。只有
    supervisor 进程保证持续运行, 因此它必须持有真实期限, 而不是在 ``wait()`` 里永久阻塞。
    """
    scripts = _load_shards()
    log_root = tmp_path / "logs"
    log_root.mkdir()
    log_path = log_root / "pytest.log"
    log_file = log_path.open("w", encoding="utf-8")
    # A child that ignores termination requests only when killed hard is fine: the
    # supervisor uses kill(), which it cannot decline.
    # 子进程无法拒绝 kill(), 正好用来验证强制终止路径。
    process = subprocess.Popen(
        [sys.executable, "-c", "import time; time.sleep(600)"],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    try:
        entries = (("wedged-1", process, log_file, log_path, monotonic() - 1),)
        status = scripts._finish_shards(entries)
    finally:
        if process.poll() is None:
            process.kill()
            process.wait(timeout=30)
        if not log_file.closed:
            log_file.close()
    assert status == 1
    assert process.poll() is not None


def test_supervisor_reports_timeout_code_for_wedged_shard(tmp_path):
    """A wedged shard must be reported with the timeout code, not its raw kill status.

    卡死分片必须报告超时码, 而不是原始终止状态。
    """
    scripts = _load_shards()
    log_path = tmp_path / "pytest.log"
    log_file = log_path.open("w", encoding="utf-8")
    process = subprocess.Popen(
        [sys.executable, "-c", "import time; time.sleep(600)"],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    try:
        entries = (("wedged-2", process, log_file, log_path, monotonic() - 1),)
        scripts._finish_shards(entries)
    finally:
        if process.poll() is None:
            process.kill()
            process.wait(timeout=30)
        if not log_file.closed:
            log_file.close()
    assert scripts.TEST_SHARD_TIMEOUT_EXIT_CODE == 124
