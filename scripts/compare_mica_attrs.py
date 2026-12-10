# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

"""Compare Rust and Python host DWM attributes for Mica consistency.
比较 Rust 与 Python 宿主的 DWM 属性，作为 Mica 一致性的主证据。"""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path


def main() -> int:
    if len(sys.argv) != 3:
        print("usage: compare_mica_attrs.py <rust-selfcheck-log> <python-meta-json>")
        return 2
    rust_log = Path(sys.argv[1])
    python_meta = Path(sys.argv[2])
    text = rust_log.read_text(encoding="utf-8", errors="replace")
    rust = dict(re.findall(r"MICA_ATTR (\w+) (-?\d+)", text))
    meta = json.loads(python_meta.read_text(encoding="utf-8"))
    python = {name: str(value) for name, value in meta["attributes"].items()}

    print(f"rust   {rust}")
    print(f"python {python}")
    names = sorted(set(rust) | set(python))
    ok = bool(rust)
    for name in names:
        same = rust.get(name) == python.get(name)
        ok = ok and same
        print(f"{name:8s} rust={rust.get(name)} python={python.get(name)} "
              f"{'OK' if same else 'DIFF'}")
    print("MICA_ATTR_COMPARE", "PASS" if ok else "FAIL")
    if "MICA_PIXEL_SKIPPED" in text:
        print("MICA_PIXEL UNVERIFIED foreground_unavailable")
    else:
        print("MICA_PIXEL see selfcheck log and captures")
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
