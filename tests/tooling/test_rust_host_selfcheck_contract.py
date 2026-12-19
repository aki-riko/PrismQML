# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Rust host real-window selfcheck workflow contract. Rust 宿主真实窗口自检 CI 合同。"""

from __future__ import annotations

import re
from pathlib import Path

PROJECT_ROOT = Path(__file__).resolve().parents[2]
SELFHECK_STATE_CPP = (
    PROJECT_ROOT / "rust" / "prism-host" / "src" / "selfcheck_state.cpp"
)
THEME_MANAGER_CPP = PROJECT_ROOT / "cpp" / "src" / "ThemeManager.cpp"
WORKFLOW = PROJECT_ROOT / ".github" / "workflows" / "rust-host-selfcheck.yml"
DESKTOP_WORKFLOW = (
    PROJECT_ROOT / ".github" / "workflows" / "rust-host-desktop.yml"
)


def _text() -> str:
    return WORKFLOW.read_text(encoding="utf-8")


def test_selfcheck_runs_on_matching_pushes_and_manually():
    """The gate must run on pushes touching host-related paths, and stay dispatchable.
    门禁必须在命中宿主相关路径的推送时运行, 且保留手动触发。"""
    text = _text()
    assert re.search(r"^on:\s*$", text, re.MULTILINE)
    push_start = text.index("  push:")
    push_block = text[push_start : text.index("  workflow_dispatch:", push_start)]
    for path in (
        '"rust/**"',
        '"cpp/**"',
        '"prismqml/PrismQML/**"',
        '".github/workflows/rust-host-selfcheck.yml"',
    ):
        assert path in push_block, path
    assert "workflow_dispatch:" in text


def test_selfcheck_runs_three_attempts_with_expected_skips():
    """Every run builds the probe and requires three clean attempts.
    每次运行都构建探针, 并要求连续 3 次干净通过。"""
    text = _text()
    assert "runs-on: windows-latest" in text
    assert 'version: "6.10.3"' in text
    assert "setup-python: false" in text
    # The workflow folds this command across lines; match the folded form.
    # workflow 把该命令折行书写；按折叠形态匹配。
    assert "--example basic --example gallery --example root_probe --example file_changes" in text
    assert "--bin task_runner_probe --features selfcheck" in text
    assert 'PRISM_HOST_SELFCHECK_SKIP = "tray,models"' in text
    assert 'PRISM_HOST_SELFCHECK_SKIP_PIXELS = "1"' in text
    assert "for ($attempt = 1; $attempt -le 3; $attempt++)" in text
    assert "HOST_SELFCHECK_OK" in text
    assert "SHUTDOWN warnings=0" in text
    assert "continue-on-error" not in text


def test_windows_root_qml_selfcheck_step_runs_and_gates_on_pass():
    """The Windows gate must build and run the R5 root-QML probe and fail
    without ROOT_SELFCHECK_OK or with any FAIL check line.
    Windows 门禁必须构建并运行 R5 根 QML 探针，缺少 ROOT_SELFCHECK_OK 或出现
    任何 FAIL 检查行即失败。"""
    text = _text()
    root_start = text.index("name: Run root QML selfcheck")
    root_block = text[root_start : text.index("name: Upload selfcheck logs", root_start)]
    assert "root_probe.exe" in root_block
    assert "root-probe.out" in root_block
    assert "ROOT_SELFCHECK_OK" in root_block
    # Verdict-column match only: the bare word would hit detail text.
    # 只匹配判定列：裸词会命中明细文本。
    assert '\\sFAIL\\s' in root_block
    assert "$LASTEXITCODE -ne 0" in root_block
    assert "continue-on-error" not in root_block
    upload_block = text[text.index("name: Upload selfcheck logs") :]
    assert "root-probe.out" in upload_block


def test_windows_gallery_smoke_step_runs_and_gates_on_pass():
    """The Windows gate must build and run the Rust gallery in smoke mode and
    fail without GALLERY_SMOKE_PASS.
    Windows 门禁必须构建并以冒烟模式运行 Rust 画廊, 缺少
    GALLERY_SMOKE_PASS 即失败。"""
    text = _text()
    assert '--example gallery' in text
    assert 'PRISM_GALLERY_SMOKE = "1"' in text
    assert "gallery.exe" in text
    assert "GALLERY_SMOKE_PASS" in text
    assert "gallery-smoke.out" in text
    # The gate requires exit code 0 plus both marker lines; there is no
    # signal-crash whitelist, so a crash after the markers still fails.
    # 门禁要求退出码 0 且两行标记都在；不留信号崩溃白名单，标记之后的
    # 崩溃仍会失败。
    assert "GALLERY_SHUTDOWN ok" in text
    assert "$runStatus -ne 0" in text
    assert 'throw "gallery smoke failed with exit code $runStatus"' in text


def test_windows_gallery_grab_step_asserts_nonblank_png():
    """The Windows gate must run the gallery with PRISM_GRAB and fail without
    the marker line, a zero-size PNG, or a solid-color grab.
    Windows 门禁必须以 PRISM_GRAB 运行画廊, 缺少标记行、png 尺寸为 0 或
    抓图为纯色即失败。"""
    text = _text()
    grab_start = text.index("name: Run gallery PRISM_GRAB grab smoke")
    grab_block = text[grab_start : text.index("name: Upload selfcheck logs", grab_start)]
    assert 'PRISM_GRAB = ".artifacts/rust/prism-host/gallery-grab.png"' in grab_block
    assert "gallery-grab.png" in grab_block
    assert "GALLERY_GRAB saved" in grab_block
    assert "gallery-grab.out" in grab_block
    # The solid-color check samples like the self-check's distinctColors.
    # 纯色判定与自检的 distinctColors 同口径采样。
    assert "distinct sampled colors" in grab_block
    assert "$y += 8" in grab_block and "$x += 8" in grab_block
    assert "$colors.Count -lt 2" in grab_block
    assert "continue-on-error" not in grab_block
    # The grab artifacts must be uploaded for failure diagnosis.
    # 抓图产物必须上传以便失败诊断。
    upload_block = text[text.index("name: Upload selfcheck logs") :]
    assert "gallery-grab.out" in upload_block
    assert "gallery-grab.png" in upload_block


def _desktop_text() -> str:
    return DESKTOP_WORKFLOW.read_text(encoding="utf-8")


def test_desktop_workflow_covers_linux_and_macos_with_matching_qt():
    """The desktop gate must run on ubuntu-latest and macos-26 with the same
    Qt kit as the Windows jobs; both images stay pinned.
    桌面门禁必须覆盖 ubuntu-latest 与 macos-26，且 Qt 套件与 Windows job 一致；
    两个镜像都固定。"""
    text = _desktop_text()
    assert re.search(r"^on:\s*$", text, re.MULTILINE)
    push_start = text.index("  push:")
    dispatch_start = text.index("  workflow_dispatch:", push_start)
    push_block = text[push_start : dispatch_start]
    for path in (
        '"rust/**"',
        '"cpp/**"',
        '"prismqml/PrismQML/**"',
        '".github/workflows/rust-host-desktop.yml"',
    ):
        assert path in push_block, path
    assert "workflow_dispatch:" in text
    assert "os: [ubuntu-latest, macos-26]" in text
    assert 'version: "6.10.3"' in text
    assert "modules: qtshadertools" in text
    assert "setup-python: false" in text
    assert "QMAKE" in text and "QT_HOST_PATH" in text


def test_desktop_workflow_runs_tests_and_selfcheck_with_expected_skips():
    """The desktop job must mirror the Windows build/test ladder and run the
    real-window probe with the same opt-outs plus Xvfb on Linux.
    桌面 job 必须与 Windows 相同的构建/测试阶梯，并带相同跳过项运行真实窗口
    探针；Linux 上使用 Xvfb。"""
    text = _desktop_text()
    for command in (
        "cargo build --manifest-path rust/prism-host/Cargo.toml --release",
        "cargo test --manifest-path rust/prism-host/Cargo.toml --release",
        "--features selfcheck --test models",
        "--features selfcheck --test router",
        "--features selfcheck --test config",
        "--features selfcheck --test updater_runtime",
        "--example basic --example gallery --example root_probe --example file_changes --features selfcheck",
    ):
        assert command in text, command
    assert 'PRISM_HOST_SELFCHECK_SKIP="tray,models"' in text
    assert "PRISM_HOST_SELFCHECK_SKIP_PIXELS=1" in text
    assert "xvfb-run" in text
    assert "continue-on-error" not in text


def test_desktop_gallery_smoke_step_runs_under_xvfb_and_gates_on_pass():
    """The desktop gate must run the gallery smoke under xvfb-run on Linux
    (and directly on macOS), gated on GALLERY_SMOKE_PASS.
    桌面门禁必须在 Linux 上经 xvfb-run 运行画廊冒烟（macOS 直接运行），
    以 GALLERY_SMOKE_PASS 判定。"""
    text = _desktop_text()
    assert "PRISM_GALLERY_SMOKE=1" in text
    assert "examples/gallery" in text
    assert "GALLERY_SMOKE_PASS" in text
    gallery_start = text.index("name: Run gallery smoke")
    gallery_block = text[
        gallery_start : text.index("name: Upload selfcheck logs", gallery_start)
    ]
    assert "xvfb-run" in gallery_block
    # The gate requires exit code 0 plus both marker lines; there is no
    # signal-crash whitelist, so a crash after the markers still fails.
    # 门禁要求退出码 0 且两行标记都在；不留信号崩溃白名单，标记之后的
    # 崩溃仍会失败。
    assert "PIPESTATUS" in gallery_block
    assert "GALLERY_SHUTDOWN ok" in gallery_block
    assert "139|134" not in gallery_block
    assert 'exit 1' in gallery_block
    # Linux-only forensics: loop up to 10 gdb reruns until a crash is caught,
    # run a separate C++ prism_gallery control under the same xvfb, then read
    # any core written by the main smoke or the control experiments. Cores use
    # /tmp/core.%e.%p and are matched by executable comm (%e).
    # Linux 专属取证: 先最多循环 10 次 gdb 重跑直到抓到崩溃, 另一步在同一 xvfb 下
    # 运行 C++ prism_gallery 对照, 最后读取主冒烟或对照实验写出的 core。
    # core 名用 /tmp/core.%e.%p 并按可执行名 comm(%e) 匹配。
    assert "Capture teardown core" in text
    assert "ulimit -c unlimited" in text
    assert "CORE_PRESENT" in text
    assert "ATTEMPT" in text and "result=crash" in text
    assert "EVIDENCE_SUMMARY" in text
    assert "C++ gallery control experiment" in text
    assert "CPP_CONTROL_SUMMARY" in text
    assert "--target prism_gallery" in text
    # The reporting loops and the core readout all run under always() and end
    # with exit 0 so they never decide the job — samples and any failing-run core
    # must not depend on the main step's outcome. The core readout sits after the
    # control experiments so their cores are read too.
    # 报告循环与 core 读取都用 always() 且以 exit 0 收尾, 不影响 job 结论——
    # 样本与失败 run 的 core 不得依赖主步骤成败; core 读取放在对照实验之后, 才能
    # 读到它们产生的 core。
    report_start = text.index("name: Teardown comparison")
    report_block = text[report_start : text.index("name: C++ gallery control", report_start)]
    assert "if: always() && runner.os == 'Linux'" in report_block
    assert "ulimit -c unlimited" in report_block
    assert "GOBACK_ONLY_SUMMARY" in report_block
    assert "exit 0" in report_block
    cpp_start = text.index("name: C++ gallery control")
    cpp_block = text[cpp_start : text.index("name: Capture teardown core", cpp_start)]
    assert "if: always() && runner.os == 'Linux'" in cpp_block
    assert "ulimit -c unlimited" in cpp_block
    assert "if xvfb-run" in cpp_block
    assert "CPP_CONTROL_SUMMARY" in cpp_block
    assert "exit 0" in cpp_block
    core_start = text.index("name: Capture teardown core")
    core_block = text[core_start : text.index("name: Upload selfcheck logs", core_start)]
    assert "if: always() && runner.os == 'Linux'" in core_block
    assert "exit 0" in core_block
    assert "CORE_PRESENT" in core_block
    assert '"$binary" "$core"' in core_block
    # Core pattern uses %e (executable comm) and both crashing executables are
    # matched: Rust gallery example and C++ prism_gallery control.
    # core pattern 用 %e(可执行名), 两个可能崩溃的可执行都匹配: Rust gallery 示例与
    # C++ prism_gallery 对照。
    assert "/tmp/core.%e.%p" in text
    assert "/tmp/core.gallery.*" in core_block
    assert "/tmp/core.prism_gallery.*" in core_block
    assert ".artifacts/rust/target/release/examples/gallery" in core_block
    assert ".artifacts/cpp/gallery-control/prism_gallery" in core_block
    # The C++ control exits through its own GOBACK path (no kill), and the
    # Rust side has a symmetric 0→2→5-only mode so page counts match.
    # C++ 对照走自己的 GOBACK 退出路径（不 kill）; Rust 侧有对称的
    # 0→2→5-only 模式, 页数与 C++ 一致。
    assert "PRISM_GALLERY_TEST_GOBACK=1" in text
    assert "PRISM_GALLERY_SMOKE_GOBACK_ONLY=1" in text
    assert "GOBACK_ONLY_SUMMARY" in text


def test_desktop_root_qml_selfcheck_step_runs_under_xvfb_and_gates_on_pass():
    """The desktop gate must run the R5 root-QML probe under xvfb-run on Linux
    (directly on macOS), gated on ROOT_SELFCHECK_OK with no FAIL check line.
    桌面门禁必须在 Linux 上经 xvfb-run 运行 R5 根 QML 探针（macOS 直接运行），
    以 ROOT_SELFCHECK_OK 判定且不得出现 FAIL 检查行。"""
    text = _desktop_text()
    assert "examples/root_probe" in text
    root_start = text.index("name: Run root QML selfcheck")
    root_block = text[root_start : text.index("name: Teardown comparison", root_start)]
    assert "xvfb-run" in root_block
    assert "ROOT_SELFCHECK_OK" in root_block
    # Verdict-column match only: the bare word would hit detail text.
    # 只匹配判定列：裸词会命中明细文本。
    assert "[[:space:]]FAIL[[:space:]]" in root_block
    assert "PIPESTATUS" in root_block
    assert "exit 1" in root_block
    assert "continue-on-error" not in root_block


def test_macos_font_alias_warning_exemption_is_narrow():
    """The exemption must live only inside a Q_OS_MACOS branch and must match
    both the category and the two message fragments; every other warning still
    fails. 豁免只存在于 Q_OS_MACOS 分支, 且同时匹配 category 与两段消息文本;
    其他告警照常判失败。"""
    text = SELFHECK_STATE_CPP.read_text(encoding="utf-8")
    start = text.index("bool isExemptFontAliasWarning(")
    end = text.index("void countingMessageHandler(")
    body = text[start:end]
    assert "#ifdef Q_OS_MACOS" in body
    assert body.index("#ifdef Q_OS_MACOS") < body.index('QByteArrayLiteral("qt.qpa.fonts")')
    assert 'QByteArrayLiteral("qt.qpa.fonts")' in body
    assert 'startsWith(QLatin1String("Populating font family aliases took"))' in body
    assert 'contains(QLatin1String("Replace uses of missing font family"))' in body
    # The non-macOS branch must not exempt anything.
    # 非 macOS 分支不得豁免任何告警。
    else_branch = body[body.index("#else") :]
    assert "return false;" in else_branch
    assert "qt.qpa.fonts" not in else_branch
    # The exemption must be visible: an EXEMPT line plus the raw message.
    # 豁免必须可见: EXEMPT 行加原始消息。
    assert "CHECK font alias warning EXEMPT" in text
    assert "EXEMPT_WARNING" in text


def test_theme_manager_font_family_chain_is_untouched():
    """The maintainer decision keeps the product font chain unchanged: the
    exemption is test-only. 维护者决定保持产品字体链不变: 豁免只在测试侧。"""
    text = THEME_MANAGER_CPP.read_text(encoding="utf-8")
    start = text.index("static const char *kFontFamily =")
    chain = text[start : text.index("static const char *kFontMonospace", start)]
    for fragment in (
        "Segoe UI Variable",
        "Segoe UI",
        "-apple-system",
        "PingFang SC",
        "Roboto",
        "Noto Sans CJK SC",
        "Microsoft YaHei UI",
        "sans-serif",
    ):
        assert fragment in chain, fragment


def test_file_changes_probe_is_wired_into_both_gates():
    """Stage-5 list-model probe must be built and run by both gates.
    阶段 5 列表模型探针必须被两条门禁构建并运行。"""
    for workflow in (WORKFLOW, DESKTOP_WORKFLOW):
        text = workflow.read_text(encoding="utf-8")
        assert "--example file_changes" in text or "examples/file_changes" in text, workflow
        assert "FILE_CHANGES_PROBE_OK" in text, workflow
        # The probe reads its QML page through PRISMQML_QML_DIR; without it
        # the window shell resolves the compile-time source tree instead.
        # 探针经 PRISMQML_QML_DIR 读取 QML 页面；缺失时窗口壳会解析编译期源码树。
        assert "PRISMQML_QML_DIR" in text, workflow


def test_list_model_sources_are_registered_in_build_rs():
    """The generic list model's C++ files must be compiled through cc and its
    header through moc; an unregistered file links but never runs.
    通用列表模型的 C++ 文件必须经 cc 编译、头文件经 moc；未登记的文件能链接
    却永远不会运行。"""
    build_rs = (
        PROJECT_ROOT / "rust" / "prism-host" / "build.rs"
    ).read_text(encoding="utf-8")
    assert 'cc.file("src/shim_listmodel.cpp");' in build_rs
    assert 'builder.cpp_file(manifest_dir.join("src/list_model_backend.h"));' in build_rs
    assert "cargo:rerun-if-changed=src/shim_listmodel.cpp" in build_rs
    assert "cargo:rerun-if-changed=src/list_model_backend.h" in build_rs


def test_packaging_templates_exist_for_all_three_platforms():
    """Downstream copies packaging/ and edits only app name, icon and version;
    all three platform scripts plus their shared helper must ship.
    下游拷贝 packaging/ 后只改应用名、图标与版本；三平台脚本与共享助手必须齐备。"""
    packaging = PROJECT_ROOT / "rust" / "prism-host" / "packaging"
    for relative in (
        "package_common.sh",
        "windows/build_win.ps1",
        "windows/installer.iss",
        "macos/build_mac.sh",
        "linux/build_linux.sh",
        "README.md",
    ):
        assert (packaging / relative).is_file(), relative


def test_package_workflow_uploads_without_publishing():
    """The package workflow builds installers on three platforms, uploads
    them as artifacts and never publishes a release.
    打包 workflow 在三平台构建安装包、上传 artifact 且从不发布 release。"""
    workflow = (
        PROJECT_ROOT / ".github" / "workflows" / "rust-host-package.yml"
    ).read_text(encoding="utf-8")
    assert "windows-latest, macos-26, ubuntu-latest" in workflow
    assert "actions/upload-artifact@v4" in workflow
    assert "if-no-files-found: error" in workflow
    assert "GALLERY_GRAB saved" in workflow
    # No publish step: the crate release stays in release.yml.
    # 无发布步骤：crate 发布仍留在 release.yml。
    assert "cargo publish" not in workflow
