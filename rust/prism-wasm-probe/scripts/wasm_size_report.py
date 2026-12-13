# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Attribute wasm code size to symbols and probe qrc-like data segments.

Code size attribution reads the section/import/code tables directly and joins
function bodies with Emscripten's `--emit-symbol-map` output. The symbol map
format is `<function index>:<name>` (binaryen `--print-function-map`), so names
are matched by function index, never by address.
wasm 体积归因: 直接解析 import/code 段, 用
`--emit-symbol-map` 的 `<函数索引>:<名字>` 关联函数体大小; 不按地址差估算。
"""

from __future__ import annotations

import re
import subprocess
import sys
from collections import defaultdict
from pathlib import Path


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


def read_sections(data: bytes) -> list[tuple[int, bytes]]:
    offset = 8
    sections: list[tuple[int, bytes]] = []
    while offset < len(data):
        section_id = data[offset]
        offset += 1
        size, offset = read_varuint(data, offset)
        sections.append((section_id, data[offset : offset + size]))
        offset += size
    return sections


def skip_expr(data: bytes, offset: int) -> int:
    """Skip one constant expression; i32.const offsets end with 0x0b."""
    if offset < len(data) and data[offset] == 0x41:
        _, offset = read_varuint(data, offset + 1)
        if offset < len(data) and data[offset] == 0x0B:
            return offset + 1
    # Fallback: scan for the first end opcode.
    while offset < len(data):
        if data[offset] == 0x0B:
            return offset + 1
        offset += 1
    raise ValueError("unterminated expression")


def parse_import_function_count(section: bytes) -> int:
    count, offset = read_varuint(section, 0)
    functions = 0
    for _ in range(count):
        length, offset = read_varuint(section, offset)
        offset += length
        length, offset = read_varuint(section, offset)
        offset += length
        kind = section[offset]
        offset += 1
        if kind == 0x00:
            _, offset = read_varuint(section, offset)
            functions += 1
        elif kind == 0x01:
            offset += 1
        elif kind == 0x02:
            _, offset = read_varuint(section, offset)
            offset += 1
        elif kind == 0x03:
            offset += 2
        elif kind == 0x04:
            _, offset = read_varuint(section, offset)
    return functions


def parse_code_sizes(section: bytes) -> list[int]:
    count, offset = read_varuint(section, 0)
    sizes: list[int] = []
    for _ in range(count):
        size, offset = read_varuint(section, offset)
        sizes.append(size)
        offset += size
    return sizes


def parse_data_segments(section: bytes) -> list[bytes]:
    count, offset = read_varuint(section, 0)
    segments: list[bytes] = []
    for _ in range(count):
        flags, offset = read_varuint(section, offset)
        if flags == 0:
            offset = skip_expr(section, offset)
        elif flags == 2:
            _, offset = read_varuint(section, offset)
            offset = skip_expr(section, offset)
        size, offset = read_varuint(section, offset)
        segments.append(section[offset : offset + size])
        offset += size
    return segments


def parse_symbol_map(path: Path) -> dict[int, str]:
    symbols: dict[int, str] = {}
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        if ":" not in line:
            continue
        index_text, name = line.split(":", 1)
        try:
            index = int(index_text.strip())
        except ValueError:
            try:
                index = int(index_text.strip(), 16)
            except ValueError:
                continue
        symbols[index] = name.strip()
    return symbols


def demangle(names: list[str], cxxfilt: str | None) -> dict[str, str]:
    if not cxxfilt:
        return {}
    try:
        proc = subprocess.run(
            [cxxfilt],
            input="\n".join(names),
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            check=False,
        )
        output = [line for line in proc.stdout.splitlines()]
        if len(output) == len(names):
            return dict(zip(names, output))
    except OSError as error:
        print(f"DEMANGLE_FAIL {error}", file=sys.stderr)
    return {}


CATEGORY_PATTERNS = (
    ("QQuickFluentWinUI3", ("FluentWinUI3",)),
    ("QQuickMaterial", ("QQuickMaterial",)),
    ("QQuickUniversal", ("QQuickUniversal",)),
    ("QQuickFusion", ("QQuickFusion",)),
    ("QQuickImagine", ("QQuickImagine",)),
    ("QQuickBasic", ("QQuickBasic",)),
    ("QQuickControls2", ("QQuickControls2", "QQuickStyle")),
    ("QQuickTemplates", ("QQuickTemplates", "QQuickTemplate")),
    ("QQuickParticles", ("QQuickParticle", "ParticleSystem")),
    ("QQuick", ("QQuick",)),
    ("QtQuick", ("QtQuick",)),
    ("QQml", ("QQml",)),
    ("QV4", ("QV4",)),
    ("prism", ("5prism", "prism::")),
    ("rust_cxx", ("rust::", "cxxbridge", "core::", "alloc::", "_ZN4core",
                  "_ZN5alloc")),
)


def classify(name: str) -> str:
    for category, needles in CATEGORY_PATTERNS:
        if any(needle in name for needle in needles):
            return category
    if name.startswith("Q") or "_ZN2Q" in name or "QString" in name:
        return "QtCore"
    if name.startswith(("_Z", "ZN")) and "prism" in name:
        return "prism"
    return "other"


def main() -> int:
    args = [arg for arg in sys.argv[1:] if not arg.startswith("--")]
    cxxfilt = None
    for index, arg in enumerate(sys.argv):
        if arg == "--cxxfilt" and index + 1 < len(sys.argv):
            cxxfilt = sys.argv[index + 1]
    if len(args) < 2:
        print("usage: wasm_size_report.py <wasm> <symbols> [--cxxfilt <path>]",
              file=sys.stderr)
        return 2
    wasm_path = Path(args[0])
    symbols_path = Path(args[1])
    if not wasm_path.exists():
        print(f"SIZE_REPORT_FAIL missing_wasm {wasm_path}", file=sys.stderr)
        return 1
    if not symbols_path.exists():
        print(f"SIZE_REPORT_FAIL missing_symbols {symbols_path}", file=sys.stderr)
        return 1

    data = wasm_path.read_bytes()
    sections = read_sections(data)
    import_functions = 0
    code_sizes: list[int] = []
    data_segments: list[bytes] = []
    for section_id, payload in sections:
        if section_id == 2:
            import_functions = parse_import_function_count(payload)
        elif section_id == 10:
            code_sizes = parse_code_sizes(payload)
        elif section_id == 11:
            data_segments = parse_data_segments(payload)

    symbols = parse_symbol_map(symbols_path)
    bodies = len(code_sizes)
    total = sum(code_sizes)
    mapping = "absolute"
    if len(symbols) == bodies:
        mapping = "relative"
    elif len(symbols) < bodies:
        mapping = "partial"

    names: list[str] = []
    for body_index in range(bodies):
        symbol_index = body_index if mapping == "relative" else body_index + import_functions
        names.append(symbols.get(symbol_index, ""))
    demangled = demangle(sorted({name for name in names if name}), cxxfilt)

    by_category: dict[str, int] = defaultdict(int)
    top: list[tuple[int, str]] = []
    for body_index, size in enumerate(code_sizes):
        raw = names[body_index]
        pretty = demangled.get(raw, raw)
        by_category[classify(raw or pretty)] += size
        top.append((size, pretty or f"<body {body_index}>"))

    sum_categories = sum(by_category.values())
    diff_pct = 0.0 if total == 0 else abs(sum_categories - total) / total * 100
    print(f"SIZE_REPORT code_bodies={bodies} import_functions={import_functions} "
          f"symbols={len(symbols)} mapping={mapping} code_body_bytes={total} "
          f"sum_categories={sum_categories} diff_pct={diff_pct:.3f}")
    for category, size in sorted(by_category.items(), key=lambda item: item[1],
                                 reverse=True):
        pct = 0.0 if total == 0 else size / total * 100
        print(f"CATEGORY name={category} bytes={size} pct={pct:.2f}")
    for size, name in sorted(top, reverse=True)[:30]:
        print(f"TOP size={size} name={name}")

    data_total = sum(len(segment) for segment in data_segments)
    qrc_markers = (b"qrc:/qt/qml", b"PrismQML/", b"qmldir", b"qt/qml")
    qrc_like = sum(
        len(segment)
        for segment in data_segments
        if any(marker in segment for marker in qrc_markers)
    )
    print(f"DATASEG segments={len(data_segments)} total={data_total} "
          f"qrc_like_bytes={qrc_like} "
          f"note=qrc_like_is_heuristic_string_match")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
