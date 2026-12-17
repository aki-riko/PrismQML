# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""prismqml crate publishing contract. prismqml crate 发布合同。

The crate compiles C++ and QML sources that live outside its directory, so the
published package only builds if scripts/stage_rust_crate.py vendors exactly
what build.rs and cpp/CMakeLists.txt read. These tests lock that agreement.
crate 编译的 C++ 与 QML 源码在其目录之外，发布包只有在
scripts/stage_rust_crate.py 恰好内置 build.rs 与 cpp/CMakeLists.txt 读取的内容时
才能构建。本文件锁定这份约定。
"""

from __future__ import annotations

import importlib.util
import re
from pathlib import Path

PROJECT_ROOT = Path(__file__).resolve().parents[2]
CRATE = PROJECT_ROOT / "rust" / "prism-host"
CARGO_TOML = CRATE / "Cargo.toml"
BUILD_RS = CRATE / "build.rs"
CPP_CMAKE = PROJECT_ROOT / "cpp" / "CMakeLists.txt"
STAGE_SCRIPT = PROJECT_ROOT / "scripts" / "stage_rust_crate.py"
RELEASE_WORKFLOW = PROJECT_ROOT / ".github" / "workflows" / "release.yml"
DESKTOP_WORKFLOW = PROJECT_ROOT / ".github" / "workflows" / "rust-host-desktop.yml"


def _load_stage_module():
    spec = importlib.util.spec_from_file_location("stage_rust_crate", STAGE_SCRIPT)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def _job_block(workflow: Path, name: str) -> str:
    """Return the YAML block of one top-level job. 返回单个顶层 job 的 YAML 块。"""
    source = workflow.read_text(encoding="utf-8")
    match = re.search(rf"^  {re.escape(name)}:\s*$", source, re.MULTILINE)
    assert match is not None, f"job {name} is missing from {workflow}"
    tail = source[match.end():]
    next_job = re.search(r"^  [A-Za-z0-9_-]+:\s*$", tail, re.MULTILINE)
    end = match.end() + (next_job.start() if next_job else len(tail))
    return source[match.start():end]


def test_manifest_is_publishable_with_metadata():
    """crates.io rejects packages without license/description; the name is
    permanent once published. crates.io 拒收缺许可证/描述的包；名字一经发布即永久。"""
    cargo = CARGO_TOML.read_text(encoding="utf-8")
    assert re.search(r'^name = "prismqml"$', cargo, re.MULTILINE)
    assert "publish = false" not in cargo
    for key in ("description", "license", "repository", "readme"):
        assert re.search(rf"^{key} = ", cargo, re.MULTILINE), key
    assert 'license = "MIT"' in cargo
    assert '"vendor/**"' in cargo


def test_build_rs_inputs_are_all_vendored():
    """Every source tree build.rs tracks must be copied into vendor/.
    build.rs 追踪的每棵源码树都必须复制进 vendor/。"""
    build_rs = BUILD_RS.read_text(encoding="utf-8")
    block = re.search(r"const PRISM_INPUTS: &\[&str\] = &\[(.*?)\];", build_rs, re.S)
    assert block is not None
    inputs = re.findall(r'"([^"]+)"', block.group(1))
    vendored = {src for src, _ in _load_stage_module().VENDOR_TREES}
    assert inputs and set(inputs) <= vendored, set(inputs) - vendored


def test_cmake_files_read_by_prism_target_are_vendored():
    """Paths cpp/CMakeLists.txt reads for the prism target (cmake/, include/,
    third_party/, wasm/, ../prismqml) must be in the package.
    cpp/CMakeLists.txt 为 prism 目标读取的路径必须在包内。"""
    cmake = CPP_CMAKE.read_text(encoding="utf-8")
    vendored = {src for src, _ in _load_stage_module().VENDOR_TREES}
    for directory in ("cmake", "include", "third_party", "wasm"):
        assert f"${{CMAKE_CURRENT_SOURCE_DIR}}/{directory}" in cmake, directory
        assert f"cpp/{directory}" in vendored, directory
    assert "${CMAKE_CURRENT_SOURCE_DIR}/../prismqml" in cmake
    assert "prismqml/PrismQML" in vendored


def test_vendor_layout_keeps_cpp_beside_prismqml():
    """cpp/CMakeLists.txt resolves ../prismqml, so vendor/ must mirror it.
    cpp/CMakeLists.txt 解析 ../prismqml，vendor/ 必须保持同级布局。"""
    for src, dst in _load_stage_module().VENDOR_TREES:
        assert dst == f"vendor/{src}", (src, dst)


def test_build_rs_prefers_vendor_tree():
    build_rs = BUILD_RS.read_text(encoding="utf-8")
    assert 'manifest_dir.join("vendor")' in build_rs
    assert "source_root.join(input)" in build_rs
    assert 'source_root.join("cpp")' in build_rs


def test_stage_dir_stays_under_artifact_root(tmp_path):
    module = _load_stage_module()
    default = module.resolve_stage_dir({})
    assert default == PROJECT_ROOT / ".artifacts" / "rust" / "crate-stage" / "prismqml"
    override = module.resolve_stage_dir({"PRISM_ARTIFACT_ROOT": str(tmp_path)})
    assert override == tmp_path / "rust" / "crate-stage" / "prismqml"


def test_desktop_ci_verifies_the_package_builds():
    """`cargo package` compiles the staged package in isolation, which is the
    only proof the vendored tree is complete. `cargo package` 会隔离编译暂存包，
    这是 vendor 树完整的唯一证明。"""
    block = _job_block(DESKTOP_WORKFLOW, "rust_host_desktop")
    assert "scripts/stage_rust_crate.py" in block
    assert "cargo package" in block


def test_release_publishes_crate_only_on_tags():
    block = _job_block(RELEASE_WORKFLOW, "publish_crate")
    assert "if: startsWith(github.ref, 'refs/tags/v')" in block
    assert "scripts/stage_rust_crate.py" in block
    assert "cargo publish" in block
    assert "rust-lang/crates-io-auth-action@v1" in block
    assert "id-token: write" in block
    assert "environment: crates-io" in block
