# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Rust host CI contract. Rust 宿主 CI 合同。"""

from __future__ import annotations

import os
import re
import shutil
import subprocess
from pathlib import Path

import pytest

PROJECT_ROOT = Path(__file__).resolve().parents[2]
WORKFLOW = PROJECT_ROOT / ".github" / "workflows" / "build-all.yml"
FIXTURES = PROJECT_ROOT / "tests" / "fixtures"
YIELD_PATCH_BEGIN = "# BEGIN qyieldcpu-patch"
YIELD_PATCH_END = "# END qyieldcpu-patch"


def _job_block(name: str) -> str:
    """Return the YAML block of one top-level job. 返回单个顶层 job 的 YAML 块。"""
    source = WORKFLOW.read_text(encoding="utf-8")
    match = re.search(rf"^  {re.escape(name)}:\s*$", source, re.MULTILINE)
    assert match is not None, f"job {name} is missing from {WORKFLOW}"
    tail = source[match.end() :]
    next_job = re.search(r"^  [A-Za-z0-9_-]+:\s*$", tail, re.MULTILINE)
    end = match.end() + (next_job.start() if next_job else len(tail))
    return source[match.start() : end]


def test_rust_host_job_is_windows_only_with_shared_qt():
    """The Rust host is Windows-only and reuses the desktop Qt version.
    Rust 宿主只支持 Windows, 并复用 desktop 的 Qt 版本。"""
    block = _job_block("rust_host")
    assert "runs-on: windows-latest" in block
    assert "matrix:" not in block
    assert "ubuntu" not in block
    assert "macos" not in block
    # Same Qt version/modules and no setup-python override as the desktop job.
    # 与 desktop 相同: Qt 版本/模块一致, 且不覆盖 setup-python。
    assert 'version: "6.10.3"' in block
    assert "modules: qtshadertools" in block
    assert "setup-python: false" in block
    assert "ilammy/msvc-dev-cmd@v1" in block
    for variable in ("QT_HOST_PATH", "QMAKE", "CMAKE_BUILD_PARALLEL_LEVEL"):
        assert variable in block
    assert "hashFiles('rust/prism-host/Cargo.lock')" in block


def test_rust_host_job_builds_tests_and_link_gate():
    """The job must build, run all default tests, the model test and the link gate.
    该 job 必须构建、跑默认测试、模型测试与链接门禁。"""
    block = _job_block("rust_host")
    for command in (
        "cargo build --manifest-path rust/prism-host/Cargo.toml --release",
        "cargo test --manifest-path rust/prism-host/Cargo.toml --release",
        "--features selfcheck --test models",
        "--features selfcheck --test router",
        "--features selfcheck --test config",
        "--features selfcheck --test updater_runtime",
        "--example basic --features selfcheck",
        "python scripts/test_process.py",
        "tests/tooling/test_rust_host_link_contract.py",
    ):
        assert command in block, command
    assert "continue-on-error" not in block


def test_rust_host_job_does_not_run_the_real_window_probe():
    """The real-window probe needs a visible desktop and stays local.
    真实窗口探针需要可见桌面, 只在本地运行。"""
    block = _job_block("rust_host")
    assert not re.search(r"basic\.exe", block)


def test_ios_job_carries_qtbug_145239_fix_for_the_rust_build():
    """Qt before 6.11.1 needs the upstream qyieldcpu.h fix before cc-rs compiles
    Qt headers on macOS 26.4+ SDKs; drop the patch once CI Qt reaches 6.11.1.
    Qt 6.11.1 之前需要在 cc-rs 编译 Qt 头前应用 qyieldcpu.h 上游修复; CI 的 Qt
    升到 6.11.1 后即可移除该补丁。"""
    block = _job_block("ios")
    if not _ios_needs_yield_patch(block):
        return
    assert "QTBUG-145239" in block
    # The guard must test the first branch: the pristine header already has
    # the later "#elif __has_builtin(__builtin_arm_yield)" line, so matching
    # that text would skip the patch on an unpatched file.
    # 守卫必须只判断第一个分支: 原始头文件本来就含后面的
    # "#elif __has_builtin(__builtin_arm_yield)", 匹配它会让未打补丁的文件跳过.
    assert "grep -q '^#if __has_builtin(__builtin_arm_yield)'" in block
    for pattern in (
        "^#if __has_builtin(__builtin_arm_yield)",
        "^#elif __has_builtin(__builtin_arm_yield)",
        "^#if __has_builtin(__yield)",
    ):
        assert f"grep -c '{pattern}'" in block, pattern
    patch_at = block.index(YIELD_PATCH_BEGIN)
    build_at = block.index(
        "cargo build --manifest-path rust/prism-host/Cargo.toml --release"
    )
    assert patch_at < build_at, "the qyieldcpu patch must run before the build"


def _ios_qt_versions(block: str) -> set[tuple[int, ...]]:
    return {
        tuple(int(part) for part in match.split("."))
        for match in re.findall(r'version: "([0-9]+(?:\.[0-9]+)+)"', block)
    }


def _ios_needs_yield_patch(block: str) -> bool:
    versions = _ios_qt_versions(block)
    assert versions, "iOS job must install Qt"
    return min(versions) < (6, 11, 1)


def _qyield_patch_shell(block: str) -> str:
    """Return the CI patch shell, exactly as the workflow runs it.
    返回 workflow 实际执行的打补丁 shell。"""
    start = block.index(YIELD_PATCH_BEGIN) + len(YIELD_PATCH_BEGIN)
    end = block.index(YIELD_PATCH_END)
    lines = (line.strip() for line in block[start:end].splitlines())
    return "\n".join(line for line in lines if line) + "\n"


def _normalized_text(path: Path) -> str:
    return path.read_text(encoding="utf-8").replace("\r\n", "\n")


def test_ios_qyieldcpu_patch_output_matches_qt_6_11_1(tmp_path):
    """Run the real CI patch shell on a pristine 6.10.3 excerpt and require the
    output to equal Qt 6.11.1; a second run must stay unchanged (idempotent).
    用原始 6.10.3 片段实际执行 CI 补丁脚本, 结果必须等于 Qt 6.11.1;
    再执行一次必须保持不变(幂等)。"""
    block = _job_block("ios")
    if not _ios_needs_yield_patch(block):
        pytest.skip("CI Qt already ships the QTBUG-145239 fix")
    bash = shutil.which("bash")
    assert bash is not None, "bash is required to execute the CI patch shell"

    target = tmp_path / "qyieldcpu.h"
    source = FIXTURES / "qyieldcpu-qt-6.10.3-excerpt.h"
    expected = _normalized_text(FIXTURES / "qyieldcpu-qt-6.11.1-excerpt.h")
    target.write_bytes(source.read_bytes())
    script = tmp_path / "patch.sh"
    script.write_text(_qyield_patch_shell(block), encoding="utf-8", newline="\n")
    env = {**os.environ, "QYIELD": target.as_posix()}

    def run_patch() -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [bash, "-e", script.as_posix()],
            env=env,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            check=False,
        )

    first = run_patch()
    assert first.returncode == 0, first.stderr
    assert _normalized_text(target) == expected

    second = run_patch()
    assert second.returncode == 0, second.stderr
    assert _normalized_text(target) == expected
