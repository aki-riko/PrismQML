# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Wasm build productization contract. WASM 构建产品化合同。"""

from __future__ import annotations

import re
from pathlib import Path

PROJECT_ROOT = Path(__file__).resolve().parents[2]
CPP_CMAKE = PROJECT_ROOT / "cpp" / "CMakeLists.txt"
PRISM_WASM = PROJECT_ROOT / "cpp" / "cmake" / "PrismWasm.cmake"
PROBE_CMAKE = PROJECT_ROOT / "rust" / "prism-wasm-probe" / "prism-link" / "CMakeLists.txt"
WORKFLOW = PROJECT_ROOT / ".github" / "workflows" / "rust-host-wasm-probe.yml"


def test_rcc_compression_is_wasm_only():
    """Wasm qrc builds skip rcc compression; other platforms keep --no-zstd.
    wasm 的 qrc 不做 rcc 压缩; 其它平台保持 --no-zstd。"""
    source = CPP_CMAKE.read_text(encoding="utf-8")
    function = source[source.index("function(prism_attach_generated_qrc") :]
    function = function[: function.index("endfunction()")]
    assert "--no-compress" in function
    assert "--no-zstd" in function
    assert "EMSCRIPTEN OR CMAKE_SYSTEM_NAME STREQUAL \"Emscripten\"" in function


def test_prism_wasm_helper_is_exposed_and_installed():
    """The helper is included, installed and re-included from prismConfig.
    辅助函数被 include、install, 并在 prismConfig 中再次 include。"""
    assert PRISM_WASM.exists()
    helper = PRISM_WASM.read_text(encoding="utf-8")
    assert "function(prism_wasm_drop_unused_controls_styles target)" in helper
    for style in ("material", "universal", "fusion", "imagine", "fluentwinui3"):
        assert style in helper
    assert "particlesplugin" not in helper

    source = CPP_CMAKE.read_text(encoding="utf-8")
    assert 'include("${CMAKE_CURRENT_SOURCE_DIR}/cmake/PrismWasm.cmake")' in source
    assert (
        'install(FILES "${CMAKE_CURRENT_SOURCE_DIR}/cmake/PrismWasm.cmake"' in source
    )
    assert "PrismWasm.cmake" in source[source.index("prismConfig.cmake.in") :]


def _helper_style_pattern(helper: str) -> str:
    """Return the MATCHES pattern the helper uses for style plugin targets.
    返回辅助函数匹配样式插件目标的 MATCHES 正则。"""
    match = re.search(r'MATCHES\s*\n\s*"([^"]+)"', helper)
    assert match, "未找到样式插件匹配式"
    return match.group(1)


def test_helper_drops_style_and_impl_plugins_but_keeps_basic():
    """Both the QStyle and QML impl plugins of non-Basic styles are dropped.
    非 Basic 样式的 QStyle 插件与 QML impl 插件都要移除。"""
    helper = PRISM_WASM.read_text(encoding="utf-8")
    pattern = _helper_style_pattern(helper)
    styles = ("material", "universal", "fusion", "imagine", "fluentwinui3")

    dropped = [
        f"Qt6::qtquickcontrols2{style}{suffix}plugin"
        for style in styles
        for suffix in ("style", "styleimpl")
    ]
    kept = [
        "Qt6::qtquickcontrols2plugin",
        "Qt6::qtquickcontrols2basicstyleplugin",
        "Qt6::qtquickcontrols2basicstyleimplplugin",
        "Qt6::qtquickcontrols2implplugin",
        "Qt6::qtquicktemplates2plugin",
    ]
    for target in dropped:
        assert re.search(pattern, target.lower()), f"未匹配到应移除目标: {target}"
    for target in kept:
        assert not re.search(pattern, target.lower()), f"误匹配到应保留目标: {target}"


def test_workflow_gates_surviving_style_impl_symbols():
    """CI fails if non-Basic style impl resources return to the final wasm.
    若非 Basic 样式 impl 资源重新进入最终 wasm, CI 直接失败。"""
    workflow = WORKFLOW.read_text(encoding="utf-8")
    assert "WASM_STYLE_SYMBOLS result=FAIL" in workflow
    for marker in (
        "qInitResources_(QuickControls2",
        "qmlcache_QuickControls2",
        "qtquickcontrols2imaginestyleimplplugin_shaders",
        "qt_plugin_instance_QtQuickControls2",
        "QmlCacheGeneratedCode",
    ):
        assert marker in workflow


def test_probe_uses_product_helper_and_has_no_private_variants():
    """The probe calls the product helper and no longer carries style/flag variants.
    探针调用产品辅助函数, 不再自带样式/编译选项变体。"""
    probe = PROBE_CMAKE.read_text(encoding="utf-8")
    assert "prism_wasm_drop_unused_controls_styles(prism_wasm_link_probe)" in probe
    for leftover in (
        "PRISM_WASM_EXCLUDE_STYLES",
        "PRISM_WASM_EXCLUDE_IMAGEFORMATS",
        "PRISM_WASM_LINK_OPTIONS",
        "nostyles: dropping",
    ):
        assert leftover not in probe


def _step_blocks(workflow: str) -> list[str]:
    """Split workflow steps without a YAML dependency.
    不依赖 YAML 库按步骤切分 workflow。"""
    import re

    starts = [match.start() for match in re.finditer(r"(?m)^\s*- name:", workflow)]
    return [
        workflow[start:end]
        for start, end in zip(starts, [*starts[1:], len(workflow)])
    ]


def _block_scalar(block: str, key: str) -> str:
    """Return the indented body of `key: |` in a workflow step block.
    取步骤块中 `key: |` 的缩进正文。"""
    lines = block.splitlines()
    for index, line in enumerate(lines):
        if line.strip() == f"{key}: |":
            indent = len(line) - len(line.lstrip())
            body = []
            for body_line in lines[index + 1 :]:
                if body_line.strip() and (
                    len(body_line) - len(body_line.lstrip()) <= indent
                ):
                    break
                body.append(body_line.strip())
            return "\n".join(body)
    return ""


def test_uploaded_artifacts_are_produced_by_a_step():
    """Every uploaded wasm artifact is written by some run step.
    每个上传的 wasm 产物都有某一步骤实际生成。"""
    workflow = WORKFLOW.read_text(encoding="utf-8")
    uploaded: list[str] = []
    run_scripts: list[str] = []
    for block in _step_blocks(workflow):
        uses = next(
            (
                line.split(":", 1)[1].strip()
                for line in block.splitlines()
                if line.strip().startswith("uses:")
            ),
            "",
        )
        if uses.startswith("actions/upload-artifact"):
            uploaded.extend(
                line
                for line in _block_scalar(block, "path").splitlines()
                if line
            )
        run_scripts.append(_block_scalar(block, "run"))
    produced = "\n".join(run_scripts)
    missing = []
    for path in uploaded:
        directory = path.split("*")[0].rstrip("/")
        if directory not in produced and path not in produced:
            missing.append(path)
    assert uploaded, "未解析到 upload-artifact 路径"
    assert not missing, f"上传但无步骤生成: {missing}"
    assert "PARTICLES_SYMBOLS" in produced


def test_wasm_workflow_tracks_cpp_and_has_no_variant_step():
    """Pushes touching cpp/ trigger the probe; the one-off variant step is gone.
    命中 cpp/ 的推送触发探针; 一次性变体步骤已删除。"""
    workflow = WORKFLOW.read_text(encoding="utf-8")
    assert '"cpp/**"' in workflow
    assert "Stage 4 size variants" not in workflow
    assert "measure_variant" not in workflow
