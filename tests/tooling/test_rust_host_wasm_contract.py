# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Rust host WASM demo contract. Rust 宿主 WASM 示例合同。

Plain-text parsing only: CI has no PyYAML, so the workflow is split with regex
like test_wasm_build_contract.py does.
纯文本解析：CI 没有 PyYAML，workflow 按 test_wasm_build_contract.py 的方式用
正则切分。"""

from __future__ import annotations

import re
from pathlib import Path

PROJECT_ROOT = Path(__file__).resolve().parents[2]
WORKFLOW = PROJECT_ROOT / ".github" / "workflows" / "rust-host-wasm.yml"
CRATE = PROJECT_ROOT / "rust" / "prism-host"


def _step_blocks(workflow: str) -> list[str]:
    """Split workflow steps without a YAML dependency.
    不依赖 YAML 库按步骤切分 workflow。"""
    starts = [match.start() for match in re.finditer(r"(?m)^\s*- name:", workflow)]
    return [
        workflow[start:end]
        for start, end in zip(starts, [*starts[1:], len(workflow)])
    ]


def test_workflow_tracks_demo_sources_and_triggers():
    """The workflow fires on dispatch and on pushes touching the demo's inputs,
    and never replaces the probe workflow or Build All.
    workflow 在手动触发、以及推送触及示例输入时运行，且不取代探针工作流与
    Build All。"""
    workflow = WORKFLOW.read_text(encoding="utf-8")
    assert "workflow_dispatch:" in workflow
    for pattern in (
        '"rust/prism-host/**"',
        '"cpp/**"',
        '"prismqml/PrismQML/**"',
        '".github/workflows/rust-host-wasm.yml"',
    ):
        assert pattern in workflow, pattern
    # wasm32-unknown-emscripten and the pinned Emscripten version the probe uses.
    # 与探针一致的 wasm32-unknown-emscripten 目标与固定 Emscripten 版本。
    assert "targets: wasm32-unknown-emscripten" in workflow
    assert 'EMSDK_VERSION: "4.0.7"' in workflow
    assert 'version: "6.10.3"' in workflow
    assert "arch: wasm_singlethread" in workflow


def test_workflow_builds_the_demo_example_and_uploads_artifacts():
    """The build step must final-link the wasm demo through qt-cmake (the Qt
    wasm INTERFACE_LINK_OPTIONS only travel via the CMake path) with the wasm
    qmake passed, and the artifact step must ship the html/js/wasm outputs
    plus logs.
    构建步骤必须经 qt-cmake 终链 wasm 示例（Qt wasm 的
    INTERFACE_LINK_OPTIONS 只经 CMake 路径传播）并传入 wasm qmake；产物步骤
    必须上传 html/js/wasm 与日志。"""
    workflow = WORKFLOW.read_text(encoding="utf-8")
    assert '"$QT_WASM/bin/qt-cmake"' in workflow
    assert "-S rust/prism-host/examples/wasm-demo" in workflow
    assert "-DCMAKE_BUILD_TYPE=Release" in workflow
    assert '-DQT_HOST_PATH="$QT_HOST"' in workflow
    assert '-DPRISM_WASM_QMAKE="$QT_WASM/bin/qmake"' in workflow
    assert "cmake --build" in workflow
    # The direct cargo final link is what dropped the emscripten symbols.
    # cargo+emcc 直链正是丢掉 emscripten 符号的原因。
    assert "--example wasm_demo" not in workflow
    blocks = _step_blocks(workflow)
    artifact_blocks = [b for b in blocks if "upload-artifact" in b]
    assert len(artifact_blocks) == 1, artifact_blocks
    paths = artifact_blocks[0]
    for output in ("wasm_demo.html", "wasm_demo.js", "wasm_demo.wasm"):
        assert output in paths, output
    assert "build.log" in paths


def test_demo_cmake_project_follows_the_link_probe_pattern():
    """The demo CMake project mirrors prism-link: cpp/ as a subproject, the
    staticlib example imported through cxx_qt_import_crate, QML plugins
    imported with both scanner roots, and the SQL driver forced in.
    示例 CMake 工程仿 prism-link：cpp/ 作子工程、经 cxx_qt_import_crate 导入
    staticlib 示例、双扫描根导入 QML 插件、强制拉入 SQL 驱动插件。"""
    cmake = (CRATE / "examples" / "wasm-demo" / "CMakeLists.txt").read_text(
        encoding="utf-8"
    )
    assert "add_subdirectory" in cmake
    assert "../../../../cpp" in cmake
    assert "cxx_qt_import_crate" in cmake
    assert "CRATES prism-host wasm_demo" in cmake
    assert "LOCKED" in cmake
    for module in (
        "Qt::Core", "Qt::Gui", "Qt::Qml", "Qt::Quick", "Qt::Svg",
        "Qt::Widgets", "Qt::Network", "Qt::Sql", "Qt::Concurrent",
        "Qt::QuickControls2", "Qt::QuickLayouts", "Qt::QuickEffects",
    ):
        assert module in cmake, module
    assert "qt_add_executable(wasm_demo)" in cmake
    assert "target_link_libraries(wasm_demo PRIVATE prism-host_wasm_demo)" in cmake
    assert "QT_QML_IMPORT_SCANNER_EXTRA_ROOT_PATHS" in cmake
    assert "../../../../prismqml/PrismQML" in cmake
    assert "qt_import_qml_plugins(wasm_demo)" in cmake
    assert "qt_import_plugins(wasm_demo INCLUDE_BY_TYPE sqldrivers)" in cmake
    assert "prism_wasm_drop_unused_controls_styles(wasm_demo)" in cmake
    assert "-DRUST_CXX_NO_EXCEPTIONS" in cmake


def test_demo_pages_are_packed_into_crate_qrc():
    """The demo page QML lives outside the cpp qrc glob, so build.rs must pack
    it into the crate's own qrc with the alias the example resolves.
    demo 页面 QML 在 cpp qrc glob 之外，build.rs 必须把它打进 crate 自己的 qrc，
    并使用示例解析的 alias。"""
    build = (CRATE / "build.rs").read_text(encoding="utf-8")
    assert "qrc_resources" in build
    assert "RustHostWasmHome.qml" in build
    assert "RustHostWasmSecond.qml" in build
    assert "qt/qml/PrismQML/wasm_demo/qml/pages/" in build


def test_example_is_registered_without_feature_gate():
    """The example has no feature gate: it is a plain Rust example registered
    only in Cargo.toml (build.rs tracks its sources for rebuilds but never
    registers it into a cxx-qt bridge), and it builds as a staticlib so the
    CMake final link can consume it.
    示例无 feature 门禁：它是纯 Rust 示例，只在 Cargo.toml 注册（build.rs 仅
    追踪其源用于重建，不注册进 cxx-qt bridge），且以 staticlib 构建供 CMake
    终链消费。"""
    cargo = (CRATE / "Cargo.toml").read_text(encoding="utf-8")
    # Blocks run to the start of the *next* section header, so filter on the
    # header lines themselves and include the body up to the next header.
    # 块按「下一个节头起始」切分，因此用节头行过滤并取到下一节头之前的正文。
    # Split on section headers, keeping each chunk up to the next header.
    # A lookahead keeps the `[` of the next header in the current chunk, so
    # the chunk body excludes it without the bracket eating array values.
    # 按节头切分，每块保留到下一节头之前。前瞻把下一节头的 `[` 留在当前块
    # 内，块体即可不含该括号，也不会把数组值里的 `[` 当节头。
    chunks = re.findall(r"(?ms)^\[[^\]]+\](?:(?!^\[).)*", cargo)
    demo_blocks = [
        chunk for chunk in chunks
        if chunk.startswith("[[example]]") and 'name = "wasm_demo"' in chunk
    ]
    assert len(demo_blocks) == 1, demo_blocks
    assert "required-features" not in demo_blocks[0]
    assert 'crate-type = ["staticlib"]' in demo_blocks[0]
    build = (CRATE / "build.rs").read_text(encoding="utf-8")
    assert 'rerun-if-changed=examples/wasm_demo.rs' in build
    assert '.file("examples/wasm_demo.rs")' not in build