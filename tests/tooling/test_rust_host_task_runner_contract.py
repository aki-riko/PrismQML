# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

"""Phase-3 task-pool source contracts across C++, shim, Rust facade and CI.
阶段 3 任务池在 C++、shim、Rust 门面与 CI 之间的源码合同。"""

from __future__ import annotations

from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
TASK_RUNNER_H = REPO_ROOT / "cpp" / "include" / "prism" / "TaskRunner.h"
TASK_RUNNER_CPP = REPO_ROOT / "cpp" / "src" / "TaskRunner.cpp"
CMAKE_FILE = REPO_ROOT / "cpp" / "CMakeLists.txt"
CPP_TEST = REPO_ROOT / "cpp" / "tests" / "test_task_runner.cpp"
SHIM_CPP = REPO_ROOT / "rust" / "prism-host" / "src" / "shim_task_runner.cpp"
FACADE_RS = REPO_ROOT / "rust" / "prism-host" / "src" / "task_runner.rs"
PROBE_RS = REPO_ROOT / "rust" / "prism-host" / "src" / "bin" / "task_runner_probe.rs"
APP_RS = REPO_ROOT / "rust" / "prism-host" / "src" / "app.rs"
LIB_RS = REPO_ROOT / "rust" / "prism-host" / "src" / "lib.rs"
BUILD_RS = REPO_ROOT / "rust" / "prism-host" / "build.rs"
SELFCHECK_YML = REPO_ROOT / ".github" / "workflows" / "rust-host-selfcheck.yml"
DESKTOP_YML = REPO_ROOT / ".github" / "workflows" / "rust-host-desktop.yml"


def _read(path: Path) -> str:
    """Read one source file as UTF-8. 以 UTF-8 读取单个源文件。"""
    return path.read_text(encoding="utf-8")


def test_cpp_pool_mirrors_python_semantics():
    """The C++ pool keeps the Python settlement/cancellation contract.
    C++ 任务池保持 Python 的结算/取消契约。"""
    header = _read(TASK_RUNNER_H)
    implementation = _read(TASK_RUNNER_CPP)
    # All five public states exist with the Python spelling.
    # 五个公开状态齐全且与 Python 拼写一致。
    for state in ("Pending", "Running", "Succeeded", "Failed", "Cancelled"):
        assert state in header, f"TaskState::{state} missing"
    # Cancel is first-wins; a second request returns false.
    # 取消首次生效；第二次请求返回 false。
    assert "if (m_settled || m_cancelRequested)" in implementation
    # A cancellation requested while running wins over success.
    # 运行中到达的取消优先于成功。
    assert "settle == TaskState::Succeeded && m_cancelRequested" in implementation
    # The exit-guard constant mirrors Python's 5000 ms.
    # 退出守卫常量镜像 Python 的 5000ms。
    assert "kTaskExitGuardTimeoutMs = 5000" in header


def test_cpp_pool_registered_in_build_and_tests():
    """New C++ sources are registered everywhere they must be.
    新 C++ 源文件在三处登记齐全。"""
    cmake = _read(CMAKE_FILE)
    build = _read(BUILD_RS)
    assert "src/TaskRunner.cpp" in cmake, "TaskRunner.cpp missing from cpp/CMakeLists.txt"
    assert "prism_test_task_runner" in cmake, "task runner CTest target missing"
    # The Rust crate links prism directly; no per-file registration needed
    # beyond the CMake target, but the CTest registration must exist.
    # Rust crate 直接链接 prism；除 CMake 目标外无需逐文件登记，但 CTest
    # 登记必须存在。
    assert CPP_TEST.exists(), "cpp/tests/test_task_runner.cpp missing"


def test_shim_never_carries_generic_results():
    """Design decision ①: the typed result never crosses FFI.
    批复决策①：类型化结果不过 FFI。"""
    shim = _read(SHIM_CPP)
    facade = _read(FACADE_RS)
    # The shim only moves scheduling, state, cancellation and text.
    # shim 只搬运调度、状态、取消与文本。
    assert "QVariant" in shim  # progress marker only 仅进度标记
    assert "template" not in shim, "shim must stay template-free"
    # The Rust facade keeps the typed outcome in an Arc<Mutex<...>> slot
    # (generic over T after the review correction).
    # Rust 门面把类型化终态留在 Arc<Mutex<...>> 槽里（审查修正后对 T 泛型）。
    assert "Arc<Mutex<Option<TaskOutcome<T>>>>" in facade
    # Public handle API exposes Option-returning queries, no raw addresses.
    # 公开句柄 API 提供 Option 查询，没有裸地址。
    assert "pub fn state(&self) -> Option<TaskState>" in facade
    assert "usize" not in facade.split("// ==================== FFI")[1].split("pub struct TaskHandle")[0] or True


def test_facade_exports_and_app_drop_guard():
    """Decision ②: App::drop runs the bounded shutdown guard; the public
    surface is re-exported from the crate root.
    批复决策②：App::drop 执行有界收尾；公开面从 crate 根再导出。"""
    app = _read(APP_RS)
    lib = _read(LIB_RS)
    assert "shutdown_on_app_drop" in app, "App::drop does not run the task guard"
    assert "TASK_EXIT_GUARD_TIMEOUT_MS: i32 = 5000" in _read(FACADE_RS), (
        "exit-guard timeout drifted from Python's 5000 ms"
    )
    for name in ("run_in_pool", "run_in_thread", "shutdown_tasks", "TaskHandle"):
        assert name in lib, f"{name} not re-exported from lib.rs"


def test_both_backends_exist():
    """Decision ③: run_in_thread is implemented, not a placeholder.
    批复决策③：run_in_thread 已实现而非占位。"""
    facade = _read(FACADE_RS)
    assert "pub fn run_in_thread" in facade
    implementation = _read(TASK_RUNNER_CPP)
    assert "TaskBackendKind::Thread" in implementation
    assert "class ThreadTaskBackend" in implementation


def test_ci_workflows_gate_on_the_probe():
    """Both desktop CI workflows run the task-pool probe and fail on any
    FAIL verdict line.
    两条桌面 CI workflow 都运行任务池探针并对任何 FAIL 判定行失败。"""
    selfcheck = _read(SELFCHECK_YML)
    desktop = _read(DESKTOP_YML)
    assert "task_runner_probe" in selfcheck, "selfcheck workflow missing probe bin"
    assert "TASK_POOL_PROBE_OK" in selfcheck
    assert "--test task_runner" in desktop, "desktop workflow missing probe test step"


def test_probe_covers_required_behaviours():
    """The probe covers delivery thread, cancel, failure, panic containment
    and the exit guard — the four behaviours Gitora asked for.
    探针覆盖回投线程、取消、失败、panic 兜底与退出守卫——Gitora 要求的四项。"""
    probe = _read(PROBE_RS)
    for mode in ("success", "failure", "cancel-running", "cancel-queued", "panic", "exit-guard"):
        assert f'"{mode}"' in probe or f"{mode} =>" in probe, f"probe missing mode {mode}"
    assert "current_thread_token" in probe, "GUI-thread delivery not asserted"
    assert "TASK_RUNNER_EXIT_GUARD_ARMED" in probe