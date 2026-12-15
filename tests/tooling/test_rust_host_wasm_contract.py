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
DEMO_CRATE = CRATE / "wasm"
DEMO_PROJECT = CRATE / "examples" / "wasm-demo"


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


def test_demo_crate_is_a_staticlib_wasm_crate():
    """The demo crate must carry `[lib] crate-type = ["staticlib"]` itself:
    Corrosion 0.5.x (pinned by cxx-qt-cmake 0.10.0) runs plain
    `cargo rustc --lib` and only imports targets whose manifest declares
    staticlib/cdylib/bin kinds, so neither an example staticlib nor an
    OVERRIDE_CRATE_TYPE (0.6.0+) can work. Package and lib names must both be
    the underscore form (CRATES matches the package name, the CMake target
    takes the lib name).
    示例 crate 必须自带 `[lib] crate-type = ["staticlib"]`：Corrosion 0.5.x
    （cxx-qt-cmake 0.10.0 锁定）只跑 `cargo rustc --lib`，且只导入 manifest
    声明 staticlib/cdylib/bin 的 target，示例 staticlib 与 OVERRIDE_CRATE_TYPE
    （0.6.0+）都不可用。包名与 lib 名都必须是下划线形式（CRATES 按包名匹配，
    CMake 目标按 lib 名命名）。"""
    cargo = (DEMO_CRATE / "Cargo.toml").read_text(encoding="utf-8")
    assert 'name = "prism_host_wasm_demo"' in cargo
    assert 'crate-type = ["staticlib"]' in cargo
    # Path dependency on the host crate: its build.rs compiles the shims and
    # the prism archive, and the links key exports the cxx-qt initializers.
    # path 依赖宿主 crate：其 build.rs 编译 shim 与 prism 归档，links 键导出
    # cxx-qt 初始化器。
    assert 'prism-host = { path = ".." }' in cargo
    # panic=abort in this workspace root's profiles: the wasm link stays on
    # the Emscripten JS-SjLj EH model (Qt's C libraries need
    # `emscripten_longjmp`), so the Rust CGUs must not reference the wasm EH
    # `__cpp_exception` tag. Profiles live here only, so prism-host's other
    # platforms keep panic=unwind.
    # 本 workspace 根的 profile 设 panic=abort：wasm 链接保持 Emscripten
    # JS-SjLj EH 模型（Qt C 库需 `emscripten_longjmp`），Rust CGU 不得引用
    # wasm EH 的 `__cpp_exception` tag。profile 只在此处，prism-host 其他
    # 平台仍 panic=unwind。
    assert '[profile.release]' in cargo
    assert 'panic = "abort"' in cargo
    build = (DEMO_CRATE / "build.rs").read_text(encoding="utf-8")
    assert "CxxQtBuilder" in build
    assert "qrc_resources" in build


def test_host_crate_exports_its_interface_for_the_demo_crate():
    """prism-host must keep `[package] links` and export its Interface, so the
    demo crate discovers its initializers through DEP_*_CXX_QT_MANIFEST_PATH
    and compiles them with +whole-archive.
    prism-host 必须保留 `[package] links` 并导出 Interface，示例 crate 才能经
    DEP_*_CXX_QT_MANIFEST_PATH 发现其初始化器并以 +whole-archive 编译。"""
    cargo = (CRATE / "Cargo.toml").read_text(encoding="utf-8")
    assert 'links = "prism_host"' in cargo
    build = (CRATE / "build.rs").read_text(encoding="utf-8")
    assert "builder.build().export();" in build


def test_demo_cmake_project_follows_the_link_probe_pattern():
    """The demo CMake project mirrors prism-link: cpp/ as a subproject, the
    staticlib demo crate imported through cxx_qt_import_crate, a C++ entry
    linked in, QML plugins imported with both scanner roots, and the SQL
    driver forced in.
    示例 CMake 工程仿 prism-link：cpp/ 作子工程、经 cxx_qt_import_crate 导入
    staticlib 示例 crate、链接 C++ 入口、双扫描根导入 QML 插件、强制拉入 SQL
    驱动插件。"""
    cmake = (DEMO_PROJECT / "CMakeLists.txt").read_text(encoding="utf-8")
    assert "add_subdirectory" in cmake
    assert "../../../../cpp" in cmake
    assert "cxx_qt_import_crate" in cmake
    assert '../../wasm/Cargo.toml' in cmake
    assert "CRATES prism_host_wasm_demo" in cmake
    assert "LOCKED" in cmake
    for module in (
        "Qt::Core", "Qt::Gui", "Qt::Qml", "Qt::Quick", "Qt::Svg",
        "Qt::Widgets", "Qt::Network", "Qt::Sql", "Qt::Concurrent",
        "Qt::QuickControls2", "Qt::QuickLayouts", "Qt::QuickEffects",
    ):
        assert module in cmake, module
    # Staticlibs have no main: the entry is C++ and calls wasm_demo_main.
    # staticlib 无 main：入口是 C++，调用 wasm_demo_main。
    assert "qt_add_executable(wasm_demo cpp/main.cpp)" in cmake
    # The bare rustc-link-lib=static=prism does not carry the CMake `prism`
    # target's INTERFACE (pre-js/idbfs) nor the emcc C++ stdlib (run
    # 49414192538: undefined __cpp_exception), so both are linked explicitly.
    # 裸 rustc-link-lib=static=prism 不带 CMake prism 目标的 INTERFACE
    # （pre-js/idbfs）也不带 emcc C++ 标准库（run 49414192538：undefined
    # __cpp_exception），故两者都显式链接。
    assert "target_link_libraries(wasm_demo PRIVATE" in cmake
    assert "prism\n" in cmake.replace("\r\n", "\n")
    assert "prism_host_wasm_demo\n)" in cmake.replace("\r\n", "\n")
    # em++ drives the final link. Qt's wasm binary C libraries need the
    # Emscripten JS-SjLj `emscripten_longjmp`, and Qt is built without EH
    # (QApplication::exec() unsupported with EH on), so the link stays on the
    # default JS-SjLj model — no `-fwasm-exceptions` (run 49424890891). The
    # Rust side uses panic=abort (wasm/Cargo.toml) so its CGUs do not
    # reference the wasm EH tag either.
    # em++ 驱动终链。Qt wasm binary 包的 C 库需要 Emscripten JS-SjLj 的
    # `emscripten_longjmp`，且 Qt 默认无 EH（开 EH 时 exec() 不支持），故链接
    # 保持默认 JS-SjLj 模型——不加 `-fwasm-exceptions`（run 49424890891）。
    # Rust 侧用 panic=abort（wasm/Cargo.toml）让 CGU 也不引用 wasm EH tag。
    # The final link carries no `-fwasm-exceptions` flag and no one-off
    # diagnostics (the JS-SjLj link is confirmed clean by the tag-import check
    # step in the workflow). Comments may mention `-fwasm-exceptions`, so filter
    # on non-comment lines.
    # 终链不带 `-fwasm-exceptions`，也不带一次性诊断（JS-SjLj 链接由 workflow
    # 的 tag 导入检查步确认干净）。注释可能提及 `-fwasm-exceptions`，按非注释
    # 行过滤。
    code_lines = [
        line for line in cmake.splitlines()
        if line.strip() and not line.strip().startswith("#")
    ]
    assert all("-fwasm-exceptions" not in line for line in code_lines)
    assert "--trace-symbol=__cpp_exception" not in cmake
    # Diagnostic-only --profiling-funcs link option (coordinator issue 2);
    # it must not regress to EH/diagnostic linker flags from the old rounds.
    # 仅诊断用 --profiling-funcs 链接项（协调者问题 2）；不得回流旧轮次的
    # EH/诊断链接旗标。
    assert 'target_link_options(wasm_demo PRIVATE "--profiling-funcs")' in cmake
    assert "--trace-symbol" not in cmake
    assert "QT_QML_IMPORT_SCANNER_EXTRA_ROOT_PATHS" in cmake
    # The demo QML root must be spelled out explicitly: `../qml` used to
    # resolve to examples/qml (run 49401196068).
    # demo QML 根必须明确拼写：`../qml` 曾解析到 examples/qml（run 49401196068）。
    assert "../../qml/wasm_demo/qml" in cmake
    assert "../../../../prismqml/PrismQML" in cmake
    assert "qt_import_qml_plugins(wasm_demo)" in cmake
    assert "qt_import_plugins(wasm_demo INCLUDE_BY_TYPE sqldrivers)" in cmake
    assert "prism_wasm_drop_unused_controls_styles(wasm_demo)" in cmake
    assert "-DRUST_CXX_NO_EXCEPTIONS" in cmake
    # corrosion_set_env_vars addresses imported targets by name.
    # corrosion_set_env_vars 按名寻址导入目标。
    assert "corrosion_set_env_vars(prism_host_wasm_demo" in cmake


def test_demo_entry_calls_the_rust_export():
    """The C++ entry must exist and call the staticlib's exported
    `wasm_demo_main`.
    C++ 入口必须存在并调用 staticlib 导出的 `wasm_demo_main`。"""
    main = (DEMO_PROJECT / "cpp" / "main.cpp").read_text(encoding="utf-8")
    assert 'extern "C" void wasm_demo_main();' in main
    assert "wasm_demo_main();" in main
    lib = (DEMO_CRATE / "src" / "lib.rs").read_text(encoding="utf-8")
    assert "pub extern \"C\" fn wasm_demo_main()" in lib
    assert "#[no_mangle]" in lib


def test_demo_pages_are_packed_into_demo_crate_qrc():
    """The demo page QML lives outside the cpp qrc glob, so the demo crate's
    build.rs must pack it into its own qrc with the alias the demo resolves.
    demo 页面 QML 在 cpp qrc glob 之外，示例 crate 的 build.rs 必须把它打进
    自己的 qrc，并使用示例解析的 alias。"""
    build = (DEMO_CRATE / "build.rs").read_text(encoding="utf-8")
    assert "qrc_resources" in build
    assert "RustHostWasmHome.qml" in build
    assert "RustHostWasmSecond.qml" in build
    assert "qt/qml/PrismQML/wasm_demo/qml/pages/" in build


def test_host_crate_no_longer_carries_demo_artifacts():
    """The demo moved out of prism-host: no example registration, no qrc
    packing and no rerun tracking for the demo sources remain there.
    示例已迁出 prism-host：那里不再残留示例注册、qrc 打包与示例源的重建追踪。"""
    cargo = (CRATE / "Cargo.toml").read_text(encoding="utf-8")
    assert 'name = "wasm_demo"' not in cargo
    build = (CRATE / "build.rs").read_text(encoding="utf-8")
    assert "wasm_demo" not in build
    assert "qrc_resources" not in build


def test_browser_gate_waits_after_overall_and_fails_on_keywords():
    """The browser gate must not exit the moment `check=overall` appears:
    run_report prints it from inside the navigate_to callback, before exec,
    and both observed crashes (WaitForMoreEvents qFatal -> Aborted) happen
    afterwards. The gate must (1) wait a stability window after overall,
    (2) fail on any of Aborted/RuntimeError/panicked/PAGEERROR/
    QEventLoop::WaitForMoreEvents for the whole run, (3) check page
    liveness via the wasm_shell.html exit markers (#qtstatus text
    'Application exit' / re-shown #qtspinner), (4) save a screenshot into
    the artifact, and (5) close the browser in exactly one place.
    浏览器门禁不得一见到 check=overall 就退出：run_report 在 navigate_to
    回调内（exec 之前）打印它，两轮实测的崩溃（WaitForMoreEvents qFatal ->
    Aborted）都发生在其后。门禁必须①overall 后等稳定期，②全程对
    Aborted/RuntimeError/panicked/PAGEERROR/QEventLoop::WaitForMoreEvents
    任一关键词判失败，③经 wasm_shell.html 退出标记（#qtstatus 写
    'Application exit' / #qtspinner 重新显示）判断页面存活，④截图进
    artifact，⑤收尾只在一处关浏览器。"""
    workflow = WORKFLOW.read_text(encoding="utf-8")
    blocks = _step_blocks(workflow)
    gate_blocks = [b for b in blocks if "browser-run.cjs" in b]
    assert len(gate_blocks) == 1, gate_blocks
    gate = gate_blocks[0]
    # (1) Stability window after overall.
    # ① overall 之后的稳定期。
    assert "setTimeout(r, 10000)" in gate
    # (2) The full failure keyword list, scanned across the whole run.
    # ② 完整失败关键词清单，全程扫描。
    for word in (
        '"Aborted"',
        '"RuntimeError"',
        '"panicked"',
        '"PAGEERROR"',
        '"QEventLoop::WaitForMoreEvents"',
    ):
        assert word in gate, word
    # (3) Liveness via the wasm_shell.html exit markers (not an invented
    # selector): #qtstatus holds 'Application exit', #qtspinner is re-shown.
    # ③ 用 wasm_shell.html 的真实退出标记判存活（非自造选择器）：
    # #qtstatus 写 'Application exit'，#qtspinner 被重新显示。
    assert '#qtstatus' in gate
    assert "Application exit" in gate
    assert "#qtspinner" in gate
    # (4) Screenshot saved into the artifact.
    # ④ 截图进 artifact。
    assert "page.screenshot" in gate
    assert "browser-final.png" in workflow
    # (5) Exactly one browser.close() shutdown path: no close().then(
    # process.exit) racing the main loop.
    # ⑤ 只有一处收尾：不得再有 close().then(process.exit) 与主循环竞争。
    assert "browser.close().then" not in gate
    assert gate.count("await browser.close()") == 1
    # (6) Log writes are synchronous: process.exit() does not flush a write
    # stream, so a createWriteStream would lose the trailing GATE_FAIL /
    # LIVENESS lines and the shell-side grep double-check would pass on an
    # incomplete log.
    # ⑥ 日志写入必须同步：process.exit 不刷写流，createWriteStream 会丢掉
    # 尾部 GATE_FAIL / LIVENESS 行，shell 侧 grep 双重检查会在不完整日志上
    # 静默通过。
    assert "appendFileSync" in gate
    assert "createWriteStream" not in gate
    # (7) The liveness verdict must actually use spinnerVisible, not just
    # print it: the rc decision references it (wasm_shell.html's showUi hides
    # the spinner on the normal onLoaded path, so a visible spinner only
    # happens on exit).
    # ⑦ 存活判定必须真正使用 spinnerVisible 而非只打印：rc 判定引用它
    # （wasm_shell.html 的 showUi 在正常 onLoaded 路径上隐藏 spinner，
    # spinner 可见只会发生在退出时）。
    assert "spinnerVisible" in gate
    verdict = gate[gate.index("let rc = 0"):]
    assert "spinnerVisible" in verdict
    assert "livenessError" in verdict
    # The artifact step ships the console log and the screenshot.
    # artifact 步骤上传控制台日志与截图。
    artifact_blocks = [b for b in blocks if "upload-artifact" in b]
    assert len(artifact_blocks) == 1, artifact_blocks
    assert "browser-console.log" in artifact_blocks[0]
    assert "browser-final.png" in artifact_blocks[0]