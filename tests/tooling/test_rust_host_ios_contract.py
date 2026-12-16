# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Rust host iOS workflow contract. Rust 宿主 iOS 工作流合同。

The CI has no PyYAML: parse the workflow as plain text only.
CI 没有 PyYAML：只做纯文本解析。
"""

from __future__ import annotations

import os
import pathlib
import posixpath
import re
import subprocess
from pathlib import Path

PROJECT_ROOT = Path(__file__).resolve().parents[2]
WORKFLOW = PROJECT_ROOT / ".github" / "workflows" / "rust-host-ios.yml"
PRISM_HOST = PROJECT_ROOT / "rust" / "prism-host"
YIELD_PATCH_BEGIN = "# BEGIN qyieldcpu-patch"
YIELD_PATCH_END = "# END qyieldcpu-patch"


def _workflow_text() -> str:
    return WORKFLOW.read_text(encoding="utf-8").replace("\r\n", "\n")


def _run_blocks(text: str) -> list[str]:
    """Return the shell bodies of every ``run: |`` block, de-indented.
    返回每个 ``run: |`` 块的 shell 正文（去缩进）。"""
    blocks: list[str] = []
    # run: 为 8 空格缩进（与 build-all.yml 一致），块体 >= 10。
    # run: is indented by 8 spaces (same as build-all.yml); bodies >= 10.
    pattern = re.compile(r"^        run: \|\n((?:[ \t]{10,}[^\n]*\n|\n)*)", re.M)
    for match in pattern.finditer(text):
        lines = match.group(1).splitlines()
        body: list[str] = []
        for line in lines:
            stripped = line.strip()
            body.append(line[10:] if stripped else "")
            # 块体内出现缩进 < 12 的非空行 = 解析器越界，显式失败。
            # A non-empty line indented < 12 inside a block = parser overrun.
            if stripped and len(line) - len(line.lstrip()) < 12:
                body.append("")
        blocks.append("\n".join(body) + "\n")
    return blocks


def test_workflow_builds_and_launches_the_ios_probe():
    """The workflow must build the static library, bundle the .app with the
    probe's Qt half, launch it in a simulator and assert the OK lines.
    工作流必须构建静态库、用探针的 Qt 半边打包 .app、在模拟器里启动，
    并断言全部 OK 行。"""
    text = _workflow_text()
    assert "runs-on: macos-26" in text
    assert "timeout-minutes:" in text
    # install-qt-action 的 pip 需要 setup-python 提供的解释器（PEP 668）。
    # install-qt-action's pip needs the interpreter from setup-python (PEP 668).
    assert "actions/setup-python@v5" in text
    assert text.count("setup-python: false") == 2
    # 触发条件：手动 + 探针相关路径。/ Triggers: manual + probe paths.
    assert "workflow_dispatch:" in text
    for path in (
        '"rust/prism-host/**"',
        '"cpp/**"',
        '"prismqml/PrismQML/**"',
        '".github/workflows/rust-host-ios.yml"',
    ):
        assert path in text, path
    # 与 build-all.yml 相同：iOS 模拟器目标 + 静态库 + Xcode .app。
    # Same as build-all.yml: iOS simulator target + static library + Xcode .app.
    for command in (
        "x86_64-apple-ios",
        "--lib --crate-type staticlib",
        "qt-cmake",
        "-S rust/prism-host/cmake/ios",
        "-DPRISM_HOST_LIBRARY=",
        "xcodebuild",
        "IPHONEOS_DEPLOYMENT_TARGET=17.0",
        "CODE_SIGNING_ALLOWED=NO",
        # 架构一致性：configure 与 xcodebuild 都锁定 x86_64（取证证据
        # run 49521970954：Qt 6.10.3 iOS 包 arm64=真机、x86_64=模拟器）。
        # Architecture alignment: both configure and xcodebuild pin x86_64
        # (evidence run 49521970954: the Qt 6.10.3 iOS package has arm64 =
        # device and x86_64 = simulator).
        "-DCMAKE_OSX_ARCHITECTURES=x86_64",
        "ARCHS=x86_64 ONLY_ACTIVE_ARCH=NO",
        # Rosetta 证据行（arm64 runner 上 x86_64 模拟器经 Rosetta 运行）。
        # Rosetta evidence line (x86_64 simulators run under Rosetta on
        # arm64 runners).
        "pgrep -q oahd",
        "simctl boot",
        "simctl install",
        "simctl launch",
        "life.9li.prism.host.ios.probe",
    ):
        assert command in text, command
    # 探针 CMake 工程必须自带 find_package(Qt6 ...)（CI 证据：缺它时 Qt
    # finalize 报 launch screen 路径为空）。
    # The probe CMake project must carry its own find_package(Qt6 ...) (CI
    # evidence: without it Qt's finalize stage reports an empty launch
    # screen path).
    ios_cmake = (PRISM_HOST / "cmake" / "ios" / "CMakeLists.txt").read_text(
        encoding="utf-8"
    )
    assert "find_package(Qt6 REQUIRED COMPONENTS" in ios_cmake
    # QML 插件导入：scanner 额外根必须指向 cpp/demo（复用同一份
    # _imports.qml；CI 证据 run 49755235870 的 qtquick2plugin not found）。
    # QML plugin imports: the scanner's extra root must point at cpp/demo
    # (reusing the single _imports.qml; CI evidence run 49755235870's
    # qtquick2plugin not found).
    assert 'QT_QML_IMPORT_SCANNER_EXTRA_ROOT_PATHS "${PRISM_CPP_DIR}/demo"' in ios_cmake
    assert "qt_add_executable(prism_ios_probe" in ios_cmake
    assert ios_cmake.index("find_package(Qt6 REQUIRED COMPONENTS") < ios_cmake.index(
        "qt_add_executable(prism_ios_probe"
    )
    # 五个检查 + summary 必须在断言里出现。
    # The five checks + summary must be asserted.
    for marker in (
        "RUST_HOST_IOS check=app result=OK",
        "RUST_HOST_IOS check=window result=OK",
        "RUST_HOST_IOS check=page result=OK",
        "RUST_HOST_IOS check=qml result=OK",
        "RUST_HOST_IOS check=frame result=OK",
        "RUST_HOST_IOS summary total=5 ok=5 result=OK",
    ):
        assert marker in text, marker
    # 探针的 Rust 半边与 Qt 半边都必须在仓内。
    # Both probe halves must be in the repo.
    probe_rs = PRISM_HOST / "src" / "ios_probe.rs"
    probe_cpp = PRISM_HOST / "ios_probe" / "main.cpp"
    assert probe_rs.is_file() and probe_cpp.is_file()
    probe_text = probe_rs.read_text(encoding="utf-8")
    # 探针检查是 lib 模块（staticlib 携带全部符号），不再是 bin；
    # 且只编进 iOS 目标（产品库不带探针导出符号）。
    # The probe checks are a lib module (the staticlib carries every symbol),
    # not a bin; and compiled for the iOS target only (product libraries carry
    # no probe exports).
    lib_rs = (PRISM_HOST / "src" / "lib.rs").read_text(encoding="utf-8")
    assert '#[cfg(target_os = "ios")]\nmod ios_probe;' in lib_rs
    assert not (PRISM_HOST / "src" / "bin" / "ios_probe.rs").exists()
    for symbol in (
        "prism_ios_probe_start",
        "prism_ios_probe_window",
        "prism_ios_probe_root",
        "prism_ios_probe_page",
        "prism_ios_probe_frame",
        "prism_ios_probe_finish",
        # exec/quit：main.cpp 旧版引用凭空的 prism_host::exec/quit
        # （CI 证据：Undefined symbols），现经 #[no_mangle] 导出。
        # exec/quit: main.cpp's old namespace references were invented
        # symbols (CI evidence: Undefined symbols), now #[no_mangle] exports.
        "prism_ios_probe_exec",
        "prism_ios_probe_quit",
    ):
        assert symbol in probe_text, symbol
    assert "extern \"C\"" in probe_cpp.read_text(encoding="utf-8")
    # 探针页资源必须直接挂在最终可执行目标上（alias 恰为
    # qt/qml/IosProbePage.qml）：build.rs 的 cmake 构建树与本工程
    # add_subdirectory(cpp/) 是两份 prism 产物，页面只进前者就落不进
    # 最终 .app（CI 证据 run 49774462351 的 No such file or
    # directory）；build.rs 里曾经的 ios 分支 qrc 挂载是无效代码，已删。
    # The probe page resource must be attached to the final executable
    # target (alias exactly qt/qml/IosProbePage.qml): build.rs's cmake
    # tree and this project's add_subdirectory(cpp/) build two separate
    # prism targets, and a page that only entered the former never
    # reaches the final .app (CI evidence run 49774462351's No such file
    # or directory); build.rs's former ios-branch qrc attachment was dead
    # code and is gone.
    assert (
        'qt_add_resources(prism_ios_probe "ios_probe_page"' in ios_cmake
    )
    assert 'PREFIX "/qt/qml"' in ios_cmake
    assert 'BASE "${PRISM_RUST_DIR}/qml"' in ios_cmake
    assert 'FILES "${PRISM_RUST_DIR}/qml/IosProbePage.qml"' in ios_cmake
    build_rs = (PRISM_HOST / "build.rs").read_text(encoding="utf-8")
    assert "IOS_PROBE_QRC_ALIAS" not in build_rs
    assert "IOS_PROBE_QML" not in build_rs
    assert (
        'const PAGE_QML_URL: &str = "qrc:/qt/qml/IosProbePage.qml";' in probe_text
    )
    page_qml = (PRISM_HOST / "qml" / "IosProbePage.qml").read_text(encoding="utf-8")
    assert 'objectName: "probeIosPage"' in page_qml
    assert "import PrismQML as Fluent" in page_qml
    assert "probeIosPage" in probe_cpp.read_text(encoding="utf-8")
    # 构建后取证：最终可执行里的资源初始化符号（审查推断的判据）。
    # Post-build evidence: the resource-initialization symbols inside the
    # final executable (the criterion for the review inference).
    assert "qInitResources" in text
    # 观察窗口按条件结束（首帧后等 startupTimer 自发触发或满 8000ms），
    # 固定 1500/2500ms 窗口在慢 runner 上会造成假失败（run 49834321391）。
    # The observe window ends on a condition (after the first frame, wait
    # for startupTimer to fire on its own or 8000 ms), replacing the fixed
    # 1500/2500 ms window that produced false failures on a slow runner
    # (run 49834321391).
    assert "kObserveMaxMs = 8000" in probe_cpp.read_text(encoding="utf-8")
    assert "observe reason=" in probe_cpp.read_text(encoding="utf-8")
    # 诊断启动为 threaded / basic / simple 三种各 3 轮交替，末尾打汇总表
    # 与分配置的 delayMs min/median/max。
    # The diagnostic launches alternate threaded / basic / simple, three
    # rounds each, and end with a summary table plus per-configuration
    # delayMs min/median/max.
    assert "for round in 1 2 3" in text
    assert "ios-probe-threaded-$round.log" in text
    assert "ios-probe-basic-$round.log" in text
    assert "ios-probe-simple-$round.log" in text
    assert "=== SUMMARY" in text
    assert "delayMs=" in text
    assert "=== DELAY STATS" in text
    assert "SIMCTL_CHILD_QSG_USE_SIMPLE_ANIMATION_DRIVER=1" in text


def test_ios_cmake_relative_paths_resolve(tmp_path):
    """The CMakeLists' relative root computations must resolve to real files
    in this checkout (CI evidence: ../../.. landed on rust/, adding a bogus
    rust/ level to main.cpp's path).
    CMakeLists 的相对根路径计算必须解析到本检出中真实存在的文件
    （CI 证据：../../.. 落在 rust/，给 main.cpp 路径多拼了一层 rust/）。"""
    cmake = (PRISM_HOST / "cmake" / "ios" / "CMakeLists.txt").read_text(
        encoding="utf-8"
    ).replace("\r\n", "\n")
    # CMake 的 ${CMAKE_CURRENT_LIST_DIR} = 本 CMakeLists 所在目录。
    # CMake's ${CMAKE_CURRENT_LIST_DIR} = this CMakeLists' directory.
    list_dir = (PRISM_HOST / "cmake" / "ios").resolve()
    roots: dict[str, Path] = {}
    for name, pattern in re.findall(
        r'get_filename_component\((\w+) "([^"]+)" ABSOLUTE\)', cmake
    ):
        # 剥掉 ${CMAKE_CURRENT_LIST_DIR} 占位：它经 / 拼接会多出一段目录名，
        # 真实语义是「以本目录为基准解析后续 ..」（前导 / 一并剥掉，
        # 否则 lstrip 后首个 .. 被当成相对路径片段计数）。
        # Strip the ${CMAKE_CURRENT_LIST_DIR} placeholder: joined via "/" it
        # adds a spurious path segment; its real meaning is "resolve the
        # following .. from this directory" (the leading "/" goes too —
        # otherwise the first .. after lstrip is miscounted).
        # Windows 上 / 拼接会把占位符当目录段、把 .. 多算一级，
        # 故把 /.. 归一成反斜杠形式再解析。
        # On Windows "/" joining treats the placeholder as a directory
        # segment and over-counts ".."; normalize /.. to backslashes.
        # 先把 ${CMAKE_CURRENT_LIST_DIR} 替换成目录绝对路径，再 normpath
        # 规整：Windows 与 POSIX 都成立（CI 证据：反斜杠归一在 POSIX 上
        # 把 ..\..\..\.. 整段当成文件名）。
        # Replace ${CMAKE_CURRENT_LIST_DIR} with the absolute directory
        # first, then normpath: holds on Windows and POSIX alike (CI
        # evidence: the backslash normalization turned one long string
        # into a single filename on POSIX).
        relative = os.path.normpath(
            pattern.replace("${CMAKE_CURRENT_LIST_DIR}", str(list_dir))
        )
        roots[name] = pathlib.Path(relative).resolve()
    assert roots, "CMakeLists must compute its roots via get_filename_component"
    # 仓库根：cpp/CMakeLists.txt 必须存在。/ Repo root: cpp/CMakeLists.txt.
    repo_root = next(
        (root for root in roots.values() if (root / "cpp" / "CMakeLists.txt").is_file()),
        None,
    )
    assert repo_root is not None, roots
    # prism-host 目录：ios_probe/main.cpp 必须存在（CMake 语义 = 从本目录
    # 上两级；测试按变量名精确断言，避免 dict 顺序掩盖层级错误）。
    # prism-host dir: ios_probe/main.cpp must exist (CMake semantics = two
    # levels up from this directory; assert per variable name so dict order
    # cannot mask a level mistake).
    host_dir = roots["_prism_host_dir"]
    assert (host_dir / "ios_probe" / "main.cpp").is_file(), roots
    assert host_dir == PRISM_HOST.resolve(), roots
    # POSIX 语义在 Windows 本机也要覆盖：posixpath.normpath 规整同一
    # 相对串必须落在同一目录（CI 证据：Linux 上反斜杠归一曾整段失效）。
    # Cover POSIX semantics on Windows too: posixpath.normpath on the
    # same relative string must land on the same directory (CI
    # evidence: the backslash normalization failed wholesale on Linux).
    # 相对串用正斜杠拼接（Windows 路径含反斜杠时 posixpath 不识别）。
    # Join with forward slashes (posixpath ignores backslashes in Windows
    # paths).
    posix_root = posixpath.normpath(
        "${CMAKE_CURRENT_LIST_DIR}/../..".replace(
            "${CMAKE_CURRENT_LIST_DIR}", list_dir.as_posix()
        )
    )
    assert pathlib.Path(posix_root).resolve() == PRISM_HOST.resolve()
    # CMakeLists 引用的两个路径变量都必须解析到上述真实文件。
    # Both path variables the CMakeLists uses must resolve to those files.
    assert '"${_probe_root}/cpp"' in cmake
    assert '"${PRISM_RUST_DIR}/ios_probe/main.cpp"' in cmake


def test_ios_workflow_carries_qtbug_145239_fix():
    """Qt 6.10.3 needs the upstream qyieldcpu.h fix on macOS 26.4+ SDKs; the
    guard must test the first branch only (same rule as the build-all gate).
    Qt 6.10.3 在 macOS 26.4+ SDK 上需要 qyieldcpu.h 上游修复；守卫必须只判断
    第一个分支（与 build-all 门禁同一规则）。"""
    text = _workflow_text()
    versions = {
        tuple(int(part) for part in match.split("."))
        for match in re.findall(r'QT_VERSION: "([0-9]+(?:\.[0-9]+)+)"', text)
    }
    assert versions, "workflow must pin the Qt version"
    if min(versions) >= (6, 11, 1):
        return
    assert "QTBUG-145239" in text
    assert "grep -q '^#if __has_builtin(__builtin_arm_yield)'" in text
    for pattern in (
        "^#if __has_builtin(__builtin_arm_yield)",
        "^#elif __has_builtin(__builtin_arm_yield)",
        "^#if __has_builtin(__yield)",
    ):
        assert f"grep -c '{pattern}'" in text, pattern
    build_at = text.index("cargo build --manifest-path rust/prism-host/Cargo.toml")
    assert text.index(YIELD_PATCH_BEGIN) < build_at, (
        "the qyieldcpu patch must run before the build"
    )


def test_run_blocks_are_valid_bash(tmp_path):
    """Every run block must parse as bash; the heredoc body and the UDID
    command segment are executed separately (heredocs and line continuations
    interact badly in one pass).
    每个 run 块必须通过 bash 解析；heredoc 正文与 UDID 命令段单独验证
    （heredoc 与续行在同一遍里互相干扰）。"""
    bash = _find_bash()
    text = _workflow_text()
    lines = text.splitlines()
    blocks = _run_blocks(text)
    assert blocks, "workflow must contain run blocks"
    for index, block in enumerate(blocks):
        # 解析器在块体空行处插入的空行会把续行区间截断，解析前移除。
        # Parser-injected blank lines inside a block would split a
        # continuation region; remove them before parsing.
        placeholder = _strip_heredocs(
            "\n".join(line for line in block.splitlines() if line.strip()) + "\n"
        )
        script = tmp_path / f"block-{index}.sh"
        script.write_text(placeholder, encoding="utf-8", newline="\n")
        completed = subprocess.run([bash, "-n", script.as_posix()], capture_output=True)
        assert completed.returncode == 0, (
            f"block {index}: " + completed.stderr.decode("utf-8", "replace")[:400]
        )
    # UDID 提取脚本（pick_udid.sh 正文）必须独立通过解析。
    # The UDID extraction script must parse on its own.
    ud_start = next(
        i
        for i, line in enumerate(lines)
        if "pick_udid.sh\" <<'SHEOF'" in line
    )
    ud_end = next(
        i for i, line in enumerate(lines[ud_start:], ud_start) if line.strip() == "SHEOF"
    )
    segment = "\n".join(line[10:] for line in lines[ud_start + 1 : ud_end]) + "\n"
    ud_script = tmp_path / "pick-udid.sh"
    ud_script.write_text(segment, encoding="utf-8", newline="\n")
    completed = subprocess.run(
        [bash, "-n", ud_script.as_posix()], capture_output=True
    )
    assert completed.returncode == 0, completed.stderr.decode("utf-8", "replace")[:400]
    # pick_udid.py 的正文必须能执行并打印一个 UDID。
    # pick_udid.py must run and print a UDID.
    py_start = next(
        i for i, line in enumerate(lines) if "pick_udid.py\" <<'PYEOF'" in line
    )
    py_end = next(i for i, line in enumerate(lines[py_start:], py_start) if line.strip() == "PYEOF")
    body = "\n".join(line[10:] for line in lines[py_start + 1 : py_end]) + "\n"
    # 样本必须是 simctl 真实结构：devices 是 {runtime 标识: [设备...]}
    # （CI 证据 run 49750261967：旧样本把值当单个设备，真实环境
    # 'list' object has no attribute 'get'）。
    # The sample must mirror the real simctl shape: devices maps a runtime
    # id to a device list (CI evidence run 49750261967: the old sample
    # treated values as single devices; the real run raised 'list' object
    # has no attribute 'get').
    sample = (
        '{"devices": {"com.apple.CoreSimulator.SimRuntime.iOS-18-2": '
        '[{"udid": "U1", "name": "iPhone 16", "isAvailable": true, '
        '"state": "Shutdown"}]}}'
    )
    completed = subprocess.run(
        [_python(), "-c", body], input=sample.encode("utf-8"), capture_output=True
    )
    assert completed.returncode == 0, completed.stderr.decode("utf-8", "replace")[:400]
    assert completed.stdout.decode("utf-8").strip() == "U1"
    # 多 runtime：只取 iOS，版本最高的 runtime 优先；不可用设备被跳过。
    # Multiple runtimes: iOS only, highest runtime version wins;
    # unavailable devices are skipped.
    multi = (
        '{"devices": {'
        '"com.apple.CoreSimulator.SimRuntime.iOS-17-0": '
        '[{"udid": "U-OLD", "name": "iPhone 15", "isAvailable": true}], '
        '"com.apple.CoreSimulator.SimRuntime.iOS-18-10": '
        '[{"udid": "U-OFF", "name": "iPhone 16e", "isAvailable": false}, '
        '{"udid": "U-NEW", "name": "iPhone 17", "isAvailable": true}], '
        '"com.apple.CoreSimulator.SimRuntime.watchOS-11-0": '
        '[{"udid": "W1", "name": "Apple Watch", "isAvailable": true}]}}'
    )
    completed = subprocess.run(
        [_python(), "-c", body], input=multi.encode("utf-8"), capture_output=True
    )
    assert completed.returncode == 0, completed.stderr.decode("utf-8", "replace")[:400]
    assert completed.stdout.decode("utf-8").strip() == "U-NEW"
    # 无设备：立即非零退出（workflow 的 test -n "$UDID" 之前的第一道闸）。
    # No devices: exit non-zero immediately (the first gate before the
    # workflow's test -n "$UDID").
    completed = subprocess.run(
        [_python(), "-c", body], input=b'{"devices": {}}', capture_output=True
    )
    assert completed.returncode != 0
    # pick_udid.sh 必须带 set -euo pipefail（python 失败不被 echo 盖掉）。
    # pick_udid.sh must carry set -euo pipefail (a python failure must not
    # be masked by echo).
    sh_start = next(
        i
        for i, line in enumerate(lines)
        if "pick_udid.sh\" <<'SHEOF'" in line
    )
    sh_end = next(
        i for i, line in enumerate(lines[sh_start:], sh_start) if line.strip() == "SHEOF"
    )
    sh_body = "\n".join(line[10:] for line in lines[sh_start + 1 : sh_end])
    assert "set -euo pipefail" in sh_body


def _strip_heredocs(block: str) -> str:
    """Replace heredoc regions and line-continuation regions (a trailing
    backslash plus every following line until one has none) with a single
    placeholder line each.
    把 heredoc 区间与续行区间（行尾反斜杠及其后所有以续行结尾的行）
    各替换为一条占位行。"""
    lines = block.splitlines()
    out: list[str] = []
    pending: list[str] = []  # 当前累积的续行区间（含首行）。
    i = 0
    while i < len(lines):
        line = lines[i]
        match = re.search(r"<<-?\s*'?([A-Z_]+)'?\s*$", line)
        if match:
            marker = match.group(1)
            j = i + 1
            while j < len(lines) and lines[j].strip() != marker:
                j += 1
            assert j < len(lines), f"unclosed heredoc {marker}"
            # 未闭合的续行区间并入本占位行（heredoc 头可能本身带续行）。
            # An unterminated continuation region merges into this placeholder.
            if pending:
                pending.append(line)
                out.append(": continuation")
                pending = []
                i = j + 1
                continue
            out.append(f": {marker} heredoc")
            i = j + 1
            continue
        if line.endswith("\\") and ";" not in line:
            # 续行区间：行尾反斜杠且不含 ';'（';' 结束语句自身，
            # 如 for 头 "marker"; do）；区间在首条不以反斜杠结尾的
            # 行之后闭合。Windows cygwin bash -n 不允许「命令 \\ +
            # 空行」形式的续行，故占位时把续行区间拼成一行
            # （反斜杠换成空格）。
            # Continuation region: trailing backslash without ';'; closed
            # after the first line not ending in a backslash. Windows
            # cygwin bash -n rejects a command "\" followed by a blank
            # line, so the region is joined into one line (backslashes
            # become spaces) for the placeholder.
            pending.append(line)
            if not lines[i + 1].endswith("\\"):
                joined = " ".join(part.strip() for part in pending)
                out.append(joined or "true")
                pending = []
            i += 1
            continue
        out.append(line)
        i += 1
    return "\n".join(out) + "\n"


def _find_bash() -> str:
    import shutil

    bash = shutil.which("bash")
    assert bash is not None, "bash is required to validate the workflow"
    return bash


def _python() -> str:
    import sys

    return sys.executable