# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Three-host WindowHelper contract: every QML call must exist in C++ and Python.
三宿主 WindowHelper 合同: QML 调用的每个方法必须在 C++ 与 Python 宿主都存在。"""

from __future__ import annotations

import re
from pathlib import Path

PROJECT_ROOT = Path(__file__).resolve().parents[2]
QML_ROOT = PROJECT_ROOT / "prismqml" / "PrismQML"
PYTHON_HELPER = PROJECT_ROOT / "prismqml" / "python" / "core" / "window_helper.py"
CPP_HEADER = PROJECT_ROOT / "cpp" / "include" / "prism" / "WindowHelper.h"

# Deliberate platform differences, each with a reason. The gate requires an
# empty list today; entries must name a method QML still calls.
# 有意的平台差异, 逐条写明原因; 当前应为空; 条目必须对应 QML 仍在调用的方法。
ALLOWLIST: dict[str, str] = {}

CALL_RE = re.compile(r"WindowHelper\.([A-Za-z_][A-Za-z0-9_]*)\(")


def _strip_comments(source: str) -> str:
    source = re.sub(r"/\*.*?\*/", "", source, flags=re.DOTALL)
    return re.sub(r"//[^\n]*", "", source)


def _qml_called_methods() -> set[str]:
    methods: set[str] = set()
    for path in QML_ROOT.rglob("*.qml"):
        methods.update(CALL_RE.findall(_strip_comments(path.read_text(encoding="utf-8"))))
    return methods


def _python_public_methods() -> set[str]:
    source = _strip_comments(PYTHON_HELPER.read_text(encoding="utf-8"))
    class_start = source.index("class WindowHelper")
    class_source = source[class_start:]
    return {
        match.group(1)
        for match in re.finditer(r"^    def ([A-Za-z][A-Za-z0-9_]*)\(.*$", class_source, re.MULTILINE)
    }


def _cpp_public_slots() -> set[str]:
    source = _strip_comments(CPP_HEADER.read_text(encoding="utf-8"))
    start = source.index("public slots:")
    end = source.index("\npublic:", start + 1)
    slots = source[start:end]
    return set(re.findall(r"\b([A-Za-z_][A-Za-z0-9_]*)\s*\(", slots))


def test_every_qml_window_helper_call_exists_in_both_hosts():
    """Each QML WindowHelper call must be a slot in C++ and a public method in Python.
    QML 中每个 WindowHelper 调用都必须是 C++ slot 与 Python 公开方法。"""
    called = _qml_called_methods()
    assert called, "no WindowHelper calls found; the scanner is probably broken"
    missing_cpp = sorted(called - _cpp_public_slots() - ALLOWLIST.keys())
    missing_python = sorted(called - _python_public_methods() - ALLOWLIST.keys())
    assert missing_cpp == [], (
        "WindowHelper calls missing from C++ WindowHelper.h public slots: "
        f"{missing_cpp}"
    )
    assert missing_python == [], (
        "WindowHelper calls missing from Python window_helper.py: "
        f"{missing_python}"
    )


def test_allowlist_is_empty_and_documented():
    """Platform differences must be empty now and carry a reason when added.
    平台差异当前应为空; 将来加入时必须写明原因。"""
    assert ALLOWLIST == {}, ALLOWLIST
    for method, reason in ALLOWLIST.items():
        assert reason.strip(), method
        assert method in _qml_called_methods(), f"stale allowlist entry: {method}"
