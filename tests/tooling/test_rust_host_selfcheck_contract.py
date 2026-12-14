# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Rust host real-window selfcheck workflow contract. Rust 宿主真实窗口自检 CI 合同。"""

from __future__ import annotations

import re
from pathlib import Path

PROJECT_ROOT = Path(__file__).resolve().parents[2]
WORKFLOW = PROJECT_ROOT / ".github" / "workflows" / "rust-host-selfcheck.yml"
DESKTOP_WORKFLOW = (
    PROJECT_ROOT / ".github" / "workflows" / "rust-host-desktop.yml"
)


def _text() -> str:
    return WORKFLOW.read_text(encoding="utf-8")


def test_selfcheck_runs_on_matching_pushes_and_manually():
    """The gate must run on pushes touching host-related paths, and stay dispatchable.
    门禁必须在命中宿主相关路径的推送时运行, 且保留手动触发。"""
    text = _text()
    assert re.search(r"^on:\s*$", text, re.MULTILINE)
    push_start = text.index("  push:")
    push_block = text[push_start : text.index("  workflow_dispatch:", push_start)]
    for path in (
        '"rust/**"',
        '"cpp/**"',
        '"prismqml/PrismQML/**"',
        '".github/workflows/rust-host-selfcheck.yml"',
    ):
        assert path in push_block, path
    assert "workflow_dispatch:" in text


def test_selfcheck_runs_three_attempts_with_expected_skips():
    """Every run builds the probe and requires three clean attempts.
    每次运行都构建探针, 并要求连续 3 次干净通过。"""
    text = _text()
    assert "runs-on: windows-latest" in text
    assert 'version: "6.10.3"' in text
    assert "setup-python: false" in text
    assert "--example basic --features selfcheck" in text
    assert 'PRISM_HOST_SELFCHECK_SKIP = "tray,models"' in text
    assert 'PRISM_HOST_SELFCHECK_SKIP_PIXELS = "1"' in text
    assert "for ($attempt = 1; $attempt -le 3; $attempt++)" in text
    assert "HOST_SELFCHECK_OK" in text
    assert "SHUTDOWN warnings=0" in text
    assert "continue-on-error" not in text


def _desktop_text() -> str:
    return DESKTOP_WORKFLOW.read_text(encoding="utf-8")


def test_desktop_workflow_covers_linux_and_macos_with_matching_qt():
    """The desktop gate must run on ubuntu-latest and macos-26 with the same
    Qt kit as the Windows jobs; both images stay pinned.
    桌面门禁必须覆盖 ubuntu-latest 与 macos-26，且 Qt 套件与 Windows job 一致；
    两个镜像都固定。"""
    text = _desktop_text()
    assert re.search(r"^on:\s*$", text, re.MULTILINE)
    push_start = text.index("  push:")
    dispatch_start = text.index("  workflow_dispatch:", push_start)
    push_block = text[push_start : dispatch_start]
    for path in (
        '"rust/**"',
        '"cpp/**"',
        '"prismqml/PrismQML/**"',
        '".github/workflows/rust-host-desktop.yml"',
    ):
        assert path in push_block, path
    assert "workflow_dispatch:" in text
    assert "os: [ubuntu-latest, macos-26]" in text
    assert 'version: "6.10.3"' in text
    assert "modules: qtshadertools" in text
    assert "setup-python: false" in text
    assert "QMAKE" in text and "QT_HOST_PATH" in text


def test_desktop_workflow_runs_tests_and_selfcheck_with_expected_skips():
    """The desktop job must mirror the Windows build/test ladder and run the
    real-window probe with the same opt-outs plus Xvfb on Linux.
    桌面 job 必须与 Windows 相同的构建/测试阶梯，并带相同跳过项运行真实窗口
    探针；Linux 上使用 Xvfb。"""
    text = _desktop_text()
    for command in (
        "cargo build --manifest-path rust/prism-host/Cargo.toml --release",
        "cargo test --manifest-path rust/prism-host/Cargo.toml --release",
        "--features selfcheck --test models",
        "--features selfcheck --test router",
        "--features selfcheck --test config",
        "--features selfcheck --test updater_runtime",
        "--example basic --features selfcheck",
    ):
        assert command in text, command
    assert 'PRISM_HOST_SELFCHECK_SKIP="tray,models"' in text
    assert "PRISM_HOST_SELFCHECK_SKIP_PIXELS=1" in text
    assert "xvfb-run" in text
    assert "continue-on-error" not in text
