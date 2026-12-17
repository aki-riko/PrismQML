# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Stage the prismqml Rust crate for `cargo package` / `cargo publish`.

The crate's build.rs compiles the C++ prism library from cpp/ and embeds the
PrismQML QML module from prismqml/PrismQML. Both live outside the crate
directory, and cargo only packages files under it, so this script copies the
crate plus those two trees (as vendor/cpp and vendor/prismqml/PrismQML) into
<artifact root>/rust/crate-stage/prismqml. build.rs prefers vendor/ when it
exists. Only git-tracked files are copied, so local build output never leaks
into the package.

为 `cargo package` / `cargo publish` 组装 prismqml Rust crate。build.rs 从 cpp/
编译 C++ prism 库，并内嵌 prismqml/PrismQML 的 QML 模块；二者都在 crate 目录
之外，而 cargo 只打包 crate 目录下的文件。本脚本把 crate 与这两棵树（放到
vendor/cpp 与 vendor/prismqml/PrismQML）复制到
<产物根>/rust/crate-stage/prismqml；build.rs 在 vendor/ 存在时优先使用它。
只复制 git 跟踪的文件，本地构建产物不会混入发布包。
"""

import argparse
import logging
import os
import shutil
import subprocess
import sys
from pathlib import Path
from typing import List, Mapping, Optional, Sequence


logger = logging.getLogger("prismqml.crate_stage")
REPO_ROOT = Path(__file__).resolve().parents[1]
ARTIFACT_ROOT_ENV = "PRISM_ARTIFACT_ROOT"
CRATE_DIR = "rust/prism-host"
# Vendored trees: repository path -> path inside the staged crate. cpp/ keeps
# its sibling prismqml/ so cpp/CMakeLists.txt's ../prismqml still resolves.
# 内置源码树：仓库路径 -> 暂存 crate 内路径。cpp/ 与 prismqml/ 保持同级，
# cpp/CMakeLists.txt 的 ../prismqml 照常解析。
VENDOR_TREES = (
    ("cpp/CMakeLists.txt", "vendor/cpp/CMakeLists.txt"),
    ("cpp/cmake", "vendor/cpp/cmake"),
    ("cpp/include", "vendor/cpp/include"),
    ("cpp/src", "vendor/cpp/src"),
    ("cpp/third_party", "vendor/cpp/third_party"),
    ("cpp/wasm", "vendor/cpp/wasm"),
    ("prismqml/PrismQML", "vendor/prismqml/PrismQML"),
)
LICENSE_FILE = ("LICENSE", "LICENSE")


def resolve_stage_dir(environ: Optional[Mapping[str, str]] = None) -> Path:
    """Return the staged crate directory, honouring PRISM_ARTIFACT_ROOT.
    返回暂存 crate 目录，遵循 PRISM_ARTIFACT_ROOT。"""
    env = os.environ if environ is None else environ
    configured = env.get(ARTIFACT_ROOT_ENV)
    artifact_root = Path(configured) if configured else REPO_ROOT / ".artifacts"
    return artifact_root / "rust" / "crate-stage" / "prismqml"


def tracked_files(paths: Sequence[str]) -> List[str]:
    """List git-tracked files under the given repository paths.
    列出给定仓库路径下 git 跟踪的文件。"""
    result = subprocess.run(
        ["git", "-C", str(REPO_ROOT), "ls-files", "-z", "--", *paths],
        check=True, capture_output=True,
    )
    return [p for p in result.stdout.decode("utf-8").split("\0") if p]


def copy_mapped(source_prefix: str, target_prefix: str, stage: Path) -> int:
    """Copy tracked files under source_prefix to stage/target_prefix.
    把 source_prefix 下的跟踪文件复制到 stage/target_prefix。"""
    files = tracked_files([source_prefix])
    if not files:
        raise FileNotFoundError(f"no tracked files under {source_prefix}")
    for rel in files:
        suffix = rel[len(source_prefix):].lstrip("/")
        target = stage / target_prefix / suffix if suffix else stage / target_prefix
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(REPO_ROOT / rel, target)
    return len(files)


def stage(stage_dir: Path) -> None:
    """Rebuild the staged crate from scratch. 从零重建暂存 crate。"""
    if stage_dir.exists():
        shutil.rmtree(stage_dir)
    stage_dir.mkdir(parents=True)
    crate_count = copy_mapped(CRATE_DIR, "", stage_dir)
    vendor_count = sum(copy_mapped(src, dst, stage_dir) for src, dst in VENDOR_TREES)
    copy_mapped(*LICENSE_FILE, stage_dir)
    logger.info(
        "staged %s: %d crate files, %d vendored files",
        stage_dir, crate_count, vendor_count,
    )


def parse_args(argv: Optional[Sequence[str]] = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--print-dir", action="store_true",
        help="print the staged crate directory after staging 暂存后打印目录",
    )
    return parser.parse_args(argv)


def main(argv: Optional[Sequence[str]] = None) -> int:
    args = parse_args(argv)
    logging.basicConfig(level=logging.INFO, format="%(levelname)s %(message)s")
    stage_dir = resolve_stage_dir()
    try:
        stage(stage_dir)
    except (OSError, subprocess.CalledProcessError) as exc:
        logger.error("staging failed: %s", exc)
        return 1
    if args.print_dir:
        sys.stdout.write(f"{stage_dir}\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
