# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""List WebAssembly section sizes without external tools. 无外部工具列出 wasm 段大小。"""

from __future__ import annotations

import sys
from pathlib import Path

SECTION_NAMES = {
    0: "custom",
    1: "type",
    2: "import",
    3: "function",
    4: "table",
    5: "memory",
    6: "global",
    7: "export",
    8: "start",
    9: "element",
    10: "code",
    11: "data",
    12: "data_count",
    13: "tag",
}


def read_varuint(data: bytes, offset: int) -> tuple[int, int]:
    result = 0
    shift = 0
    while offset < len(data):
        byte = data[offset]
        offset += 1
        result |= (byte & 0x7F) << shift
        if not byte & 0x80:
            return result, offset
        shift += 7
    raise ValueError("truncated LEB128")


def section_name(section_id: int, payload: bytes) -> str:
    name = SECTION_NAMES.get(section_id, f"id{section_id}")
    if section_id == 0:
        try:
            length, offset = read_varuint(payload, 0)
            custom = payload[offset : offset + length].decode("utf-8", "replace")
            return f"custom:{custom}"
        except ValueError:
            return "custom:?"
    return name


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: wasm_sections.py <file.wasm>", file=sys.stderr)
        return 2
    path = Path(sys.argv[1])
    data = path.read_bytes()
    if len(data) < 8 or data[:4] != b"\0asm":
        print(f"SECTIONS_FAIL not_a_wasm {path}", file=sys.stderr)
        return 1
    offset = 8
    rows: list[tuple[str, int]] = []
    while offset < len(data):
        section_id = data[offset]
        offset += 1
        size, offset = read_varuint(data, offset)
        payload = data[offset : offset + size]
        name = section_name(section_id, payload)
        rows.append((name, size))
        offset += size
    total = sum(size for _, size in rows)
    print(f"WASM_SECTIONS file={path} total_payload={total}")
    for name, size in sorted(rows, key=lambda row: row[1], reverse=True):
        print(f"WASM_SECTION name={name} size={size}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
