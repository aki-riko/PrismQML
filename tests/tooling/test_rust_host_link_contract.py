# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

"""Keep the Rust host link interface aligned with the C++ prism target.
保持 Rust 宿主链接接口与 C++ prism 目标一致。"""

from __future__ import annotations

import re
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
CMAKE_FILE = REPO_ROOT / "cpp" / "CMakeLists.txt"
BUILD_RS = REPO_ROOT / "rust" / "prism-host" / "build.rs"

_TARGET_LINK = re.compile(r"target_link_libraries\(\s*prism\b(.*?)\)", re.S)
_QT_MODULE = re.compile(r"Qt6?::(\w+)")
_BARE_NAME = re.compile(r"(?<![\w:])([A-Za-z_][A-Za-z0-9_]*)")
_KEYWORDS = frozenset(("PUBLIC", "PRIVATE", "INTERFACE"))


def _read(path: Path) -> str:
    """Read one source file as UTF-8. 以 UTF-8 读取单个源文件。"""
    return path.read_text(encoding="utf-8")


def _cmake_link_contract(text: str) -> tuple[set[str], set[str]]:
    """Return the Qt modules and system libs prism links publicly.
    返回 prism 公开链接的 Qt 模块与系统库。"""
    modules: set[str] = set()
    system_libs: set[str] = set()
    for match in _TARGET_LINK.finditer(text):
        body = match.group(1)
        modules.update(_QT_MODULE.findall(body))
        without_qt = _QT_MODULE.sub(" ", body)
        for name in _BARE_NAME.findall(without_qt):
            if name not in _KEYWORDS:
                system_libs.add(name)
    return modules, system_libs


def _rust_string_array(text: str, name: str) -> set[str]:
    """Read one `const NAME: &[&str]` array from build.rs.
    从 build.rs 读取一个 `const NAME: &[&str]` 数组。"""
    match = re.search(rf"const {name}: &\[&str\] = &\[(.*?)\];", text, re.S)
    assert match is not None, f"{name} not found in {BUILD_RS}"
    return set(re.findall(r'"([^"]+)"', match.group(1)))


def test_prism_qt_modules_match_rust_host() -> None:
    """Every Qt module prism links must be declared by the Rust build.
    prism 链接的每个 Qt 模块都必须由 Rust 构建声明。"""
    cmake_modules, _ = _cmake_link_contract(_read(CMAKE_FILE))
    rust_modules = _rust_string_array(_read(BUILD_RS), "PRISM_QT_MODULES")
    assert cmake_modules, "no Qt modules found in cpp/CMakeLists.txt"
    assert rust_modules, "PRISM_QT_MODULES is empty"
    assert rust_modules == cmake_modules, (
        "Rust host Qt modules drifted from cpp/CMakeLists.txt: "
        f"missing={sorted(cmake_modules - rust_modules)} "
        f"extra={sorted(rust_modules - cmake_modules)}"
    )


def test_prism_system_libs_match_rust_host() -> None:
    """Every Win32 system lib prism links must be declared by the Rust build.
    prism 链接的每个 Win32 系统库都必须由 Rust 构建声明。"""
    _, cmake_libs = _cmake_link_contract(_read(CMAKE_FILE))
    rust_libs = _rust_string_array(_read(BUILD_RS), "PRISM_SYSTEM_LIBS")
    assert rust_libs, "PRISM_SYSTEM_LIBS is empty"
    assert rust_libs == cmake_libs, (
        "Rust host system libs drifted from cpp/CMakeLists.txt: "
        f"missing={sorted(cmake_libs - rust_libs)} "
        f"extra={sorted(rust_libs - cmake_libs)}"
    )
