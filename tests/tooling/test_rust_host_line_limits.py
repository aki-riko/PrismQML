# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Rust host source line limits. Rust 宿主源文件行数上限。"""

from __future__ import annotations

from pathlib import Path

PROJECT_ROOT = Path(__file__).resolve().parents[2]
SOURCE_ROOT = PROJECT_ROOT / "rust" / "prism-host" / "src"
# AGENTS.md 5.1: 700 lines is the hard limit. Rust sources have no data-file
# exceptions, so every .rs/.cpp file under the crate source tree must comply.
# AGENTS.md 5.1: 700 行是硬上限。Rust 源文件没有数据文件例外，crate 源目录下
# 所有 .rs/.cpp 都必须满足。
HARD_LIMIT = 700
TRACKED_SUFFIXES = {".rs", ".cpp"}


def test_rust_host_sources_stay_within_hard_limit():
    violations = []
    for path in sorted(SOURCE_ROOT.rglob("*")):
        if path.suffix not in TRACKED_SUFFIXES or not path.is_file():
            continue
        lines = path.read_text(encoding="utf-8").count("\n") + 1
        if lines > HARD_LIMIT:
            violations.append(f"{path.relative_to(PROJECT_ROOT).as_posix()}: {lines}")
    assert violations == [], violations
