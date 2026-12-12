# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Approximate per-prefix symbol sizes from an Emscripten symbol map.
从 Emscripten 符号映射近似统计各前缀的符号占用。

The symbol map only gives addresses; sizes are estimated as the distance to the
next symbol after sorting. Treat the numbers as relative weights, not exact
bytes. 符号映射只有地址; 按排序后的相邻地址差估算大小, 只作相对权重。
"""

from __future__ import annotations

import re
import sys
from collections import defaultdict
from pathlib import Path

LINE_RE = re.compile(
    r"^\s*(?:(?P<addr1>(?:0x)?[0-9a-fA-F]{3,})\s*[: ]\s*(?P<name1>\S+)"
    r"|(?P<name2>\S+)\s*[: ]\s*(?P<addr2>(?:0x)?[0-9a-fA-F]{3,}))\s*$"
)

PREFIXES = (
    "QQuickControls2",
    "QQuickMaterial",
    "QQuickUniversal",
    "QQuickFusion",
    "QQuickImagine",
    "QQuickBasic",
    "QtQuickControls",
    "QQuick",
    "QtQuick",
    "prism",
    "cxx_qt",
    "rust",
)


def prefix_for(name: str) -> str:
    for prefix in PREFIXES:
        if name.startswith(prefix):
            return prefix
    return "other"


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: wasm_symbol_top.py <file.symbols>", file=sys.stderr)
        return 2
    path = Path(sys.argv[1])
    if not path.exists():
        print(f"SYMBOLS_FAIL missing {path}", file=sys.stderr)
        return 1
    entries: list[tuple[int, str]] = []
    unparsed = 0
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        match = LINE_RE.match(line)
        if not match:
            if line.strip():
                unparsed += 1
            continue
        addr_text = match.group("addr1") or match.group("addr2")
        name = match.group("name1") or match.group("name2")
        try:
            address = int(addr_text, 16)
        except ValueError:
            unparsed += 1
            continue
        entries.append((address, name))
    if not entries:
        print(f"SYMBOLS_FAIL no_entries file={path} unparsed={unparsed}", file=sys.stderr)
        return 1

    entries.sort()
    by_prefix: dict[str, int] = defaultdict(int)
    top_symbols: list[tuple[int, str]] = []
    for index, (address, name) in enumerate(entries):
        next_address = entries[index + 1][0] if index + 1 < len(entries) else address
        size = max(0, next_address - address)
        by_prefix[prefix_for(name)] += size
        top_symbols.append((size, name))

    print(f"SYMBOLS file={path} entries={len(entries)} unparsed={unparsed} "
          "size_estimate=address_delta")
    for prefix, size in sorted(by_prefix.items(), key=lambda item: item[1],
                               reverse=True):
        print(f"SYMBOL_PREFIX name={prefix} size={size}")
    for size, name in sorted(top_symbols, reverse=True)[:30]:
        print(f"SYMBOL_TOP size={size} name={name}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
