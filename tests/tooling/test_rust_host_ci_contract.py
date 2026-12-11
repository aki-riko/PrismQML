# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Rust host CI contract. Rust 宿主 CI 合同。"""

from __future__ import annotations

import re
from pathlib import Path

PROJECT_ROOT = Path(__file__).resolve().parents[2]
WORKFLOW = PROJECT_ROOT / ".github" / "workflows" / "build-all.yml"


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
    versions = {
        tuple(int(part) for part in match.split("."))
        for match in re.findall(r'version: "([0-9]+(?:\.[0-9]+)+)"', block)
    }
    assert versions, "iOS job must install Qt"
    if min(versions) < (6, 11, 1):
        assert "QTBUG-145239" in block
        patch_at = block.index("__builtin_arm_yield")
        build_at = block.index(
            "cargo build --manifest-path rust/prism-host/Cargo.toml --release"
        )
        assert patch_at < build_at, "the qyieldcpu patch must run before the build"
