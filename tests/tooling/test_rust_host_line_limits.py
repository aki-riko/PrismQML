# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Rust host source line limits. Rust 宿主源文件行数上限。"""

from __future__ import annotations

from pathlib import Path

PROJECT_ROOT = Path(__file__).resolve().parents[2]
CRATE_ROOT = PROJECT_ROOT / "rust" / "prism-host"
# AGENTS.md 5.1: 700 lines is the hard limit. Rust sources have no data-file
# exceptions, so every .rs/.cpp file under the crate must comply. The whole
# crate is scanned, not only src/, so examples, tests and build.rs stay covered.
# AGENTS.md 5.1: 700 行是硬上限。Rust 源文件没有数据文件例外，crate 下所有
# .rs/.cpp 都必须满足。扫描整个 crate 而不只是 src/，让 examples、tests 与
# build.rs 同样受约束。
HARD_LIMIT = 700
TRACKED_SUFFIXES = {".rs", ".cpp"}
SKIPPED_DIRS = {"target", ".artifacts"}


def _iter_sources():
    for path in sorted(CRATE_ROOT.rglob("*")):
        if not path.is_file() or path.suffix not in TRACKED_SUFFIXES:
            continue
        if any(part in SKIPPED_DIRS for part in path.relative_to(CRATE_ROOT).parts):
            continue
        yield path


def test_rust_host_sources_stay_within_hard_limit():
    violations = []
    for path in _iter_sources():
        lines = path.read_text(encoding="utf-8").count("\n") + 1
        if lines > HARD_LIMIT:
            violations.append(f"{path.relative_to(PROJECT_ROOT).as_posix()}: {lines}")
    assert violations == [], violations
