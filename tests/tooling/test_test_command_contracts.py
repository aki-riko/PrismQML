# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Automated test command boundary contracts. 自动测试命令边界契约。"""

from __future__ import annotations

import ast
import re
from pathlib import Path

import pytest

from scripts import run_test_shards


PROJECT_ROOT = Path(__file__).resolve().parents[2]
MANUAL_VISIBLE_ENTRYPOINTS = {
    Path("scripts/fps_probe.py"),
    Path("scripts/run_with_fps.py"),
    Path("tests/qml/bench_skin_frames.py"),
    Path("tests/test_window_buttons.py"),
}
PYTHON_BASENAME_PATTERN = (
    r"(?:python(?:3(?:\.\d+)?)?(?:\.exe)?|py(?:\.exe)?)"
)
PYTHON_EXECUTABLE_PATTERN = (
    rf"(?:[\"'](?:[^\"']*/)?{PYTHON_BASENAME_PATTERN}[\"']"
    rf"|(?:[^\s`\"']+/)?{PYTHON_BASENAME_PATTERN})"
)
PYTEST_COMMAND_PATTERN = re.compile(
    rf"(?<![\w.-]){PYTHON_EXECUTABLE_PATTERN}"
    r"\s+(?:-X\s+\S+\s+)?-m\s+pytest\b",
    re.IGNORECASE,
)
PYTHON_LAUNCHER_PATTERN = re.compile(
    rf"(?<![\w.-]){PYTHON_EXECUTABLE_PATTERN}(?=\s|$)",
    re.IGNORECASE,
)
BARE_PYTEST_COMMAND_PATTERN = re.compile(
    r"^\s*(?:(?:[-*+>]|\d+\.)?\s*[`$]?\s*|(?:用法|usage)\s*:\s*)"
    r"(pytest(?:\.exe)?\b)"
    r"(?=\s*(?:`?\s*$|--?[\w-]|(?:tests?|\.{1,2})(?:/|\\)|[^\s`]+\.py\b))",
    re.IGNORECASE,
)
TEST_SCRIPT_PATTERN = re.compile(
    r"(?P<path>(?:cpp/)?tests/[A-Za-z0-9_./-]+\.py)\b",
    re.IGNORECASE,
)
COMMAND_SEPARATOR_PATTERN = re.compile(r"\s*(?:&&|\|\||;)\s*")
WORKFLOW_BLOCK_STYLES = {"|", "|-", "|+", ">", ">-", ">+"}
RUNNER_SCRIPT_PATTERN = (
    r"(?:[\"'`][^\"'`]*scripts/test_process\.py[\"'`]"
    r"|[^\s\"'`]*scripts/test_process\.py)"
)
RUNNER_PREFIX_PATTERN = re.compile(
    rf"^\s*(?:(?:[-*+>]|\d+\.)?\s*[`$]?\s*|(?:用法|usage)\s*:\s*)"
    rf"{PYTHON_EXECUTABLE_PATTERN}"
    rf"\s+(?:-X\s+\S+\s+)?{RUNNER_SCRIPT_PATTERN}.*(?<!\S)--\s*$",
    re.IGNORECASE,
)


def _automated_test_documents() -> tuple[Path, ...]:
    candidates = {PROJECT_ROOT / "AGENTS.md"}
    candidates.update(PROJECT_ROOT.glob("README*.md"))
    candidates.update((PROJECT_ROOT / "docs").rglob("*.md"))
    candidates.update((PROJECT_ROOT / "cpp").glob("README*.md"))
    return tuple(path.relative_to(PROJECT_ROOT) for path in sorted(candidates))


def _automated_child_starts(segment: str) -> list[int]:
    starts = [match.start() for match in PYTEST_COMMAND_PATTERN.finditer(segment)]
    bare_pytest = BARE_PYTEST_COMMAND_PATTERN.match(segment)
    if bare_pytest is not None:
        starts.append(bare_pytest.start(1))
    for script_match in TEST_SCRIPT_PATTERN.finditer(segment):
        relative = Path(script_match.group("path"))
        if relative in MANUAL_VISIBLE_ENTRYPOINTS:
            continue
        launchers = list(
            PYTHON_LAUNCHER_PATTERN.finditer(segment, 0, script_match.start())
        )
        if launchers:
            starts.append(launchers[-1].start())
    return sorted(set(starts))


def _runner_precedes_child(segment: str, child_start: int) -> bool:
    return RUNNER_PREFIX_PATTERN.match(segment[:child_start]) is not None


def _logical_command_lines(source: str) -> list[tuple[int, str]]:
    commands = []
    parts = []
    start_line = 1
    for line_number, line in enumerate(source.splitlines(), start=1):
        if not parts:
            start_line = line_number
        continued = line.rstrip().endswith(("\\", "`"))
        parts.append(line.rstrip()[:-1] if continued else line)
        if continued:
            continue
        commands.append((start_line, " ".join(part.strip() for part in parts)))
        parts = []
    if parts:
        commands.append((start_line, " ".join(part.strip() for part in parts)))
    return commands


def _unprotected_commands_in_source(
    source: str,
    label: str,
    line_offset: int = 0,
    join_continuations: bool = False,
) -> list[str]:
    failures = []
    lines = (
        _logical_command_lines(source)
        if join_continuations
        else list(enumerate(source.splitlines(), start=1))
    )
    for line_number, line in lines:
        normalized = line.replace("\\", "/")
        for segment in COMMAND_SEPARATOR_PATTERN.split(normalized):
            child_starts = _automated_child_starts(segment)
            if any(not _runner_precedes_child(segment, start) for start in child_starts):
                actual_line = line_number + line_offset
                failures.append(f"{label}:{actual_line}: {line.strip()}")
                break
    return failures


def _unprotected_documented_test_commands() -> list[str]:
    failures = []
    for relative in _automated_test_documents():
        source = (PROJECT_ROOT / relative).read_text(encoding="utf-8")
        failures.extend(_unprotected_commands_in_source(source, relative.as_posix()))
    return failures


def _indent_width(line: str) -> int:
    return len(line) - len(line.lstrip())


def _workflow_scalar(
    lines: list[str], index: int, indent: int, body: str
) -> tuple[str, int]:
    is_block = body in WORKFLOW_BLOCK_STYLES
    parts = [] if is_block else [body]
    folded = body.startswith(">")
    while index < len(lines):
        line = lines[index]
        if not line.strip():
            if not is_block:
                break
            parts.append("")
            index += 1
            continue
        if _indent_width(line) <= indent:
            break
        if not is_block and not parts[-1].rstrip().endswith(("\\", "`")):
            break
        parts.append(line.strip())
        index += 1
    separator = " " if folded else "\n"
    return separator.join(parts), index


def _workflow_test_command_blocks(source: str) -> list[tuple[int, str]]:
    lines = source.splitlines()
    commands = []
    index = 0
    pattern = re.compile(
        r"^(?P<indent>\s*)(?:-\s+)?"
        r"(?:run|[A-Z][A-Z0-9_]*TEST_COMMAND):\s*(?P<body>.*)$"
    )
    while index < len(lines):
        key_line = index + 1
        match = pattern.match(lines[index])
        index += 1
        if match is None:
            continue
        command, index = _workflow_scalar(
            lines, index, len(match.group("indent")), match.group("body").strip()
        )
        body = match.group("body").strip()
        start_line = key_line + 1 if body in WORKFLOW_BLOCK_STYLES else key_line
        commands.append((start_line, command))
    return commands


def _workflow_test_commands(source: str) -> list[str]:
    return [command for _line, command in _workflow_test_command_blocks(source)]


def _unprotected_workflow_test_commands() -> list[str]:
    failures = []
    workflow_root = PROJECT_ROOT / ".github" / "workflows"
    for path in sorted((*workflow_root.glob("*.yml"), *workflow_root.glob("*.yaml"))):
        relative = path.relative_to(PROJECT_ROOT).as_posix()
        source = path.read_text(encoding="utf-8")
        for start_line, command in _workflow_test_command_blocks(source):
            failures.extend(
                _unprotected_commands_in_source(
                    command,
                    relative,
                    line_offset=start_line - 1,
                    join_continuations=True,
                )
            )
    return failures


def _usage_docstrings() -> list[tuple[Path, str]]:
    results = []
    roots = (PROJECT_ROOT / "scripts", PROJECT_ROOT / "tests", PROJECT_ROOT / "cpp" / "tests")
    for root in roots:
        for path in sorted(root.rglob("*.py")):
            relative = path.relative_to(PROJECT_ROOT)
            if relative in MANUAL_VISIBLE_ENTRYPOINTS:
                continue
            source = path.read_text(encoding="utf-8")
            docstring = ast.get_docstring(ast.parse(source), clean=False) or ""
            if re.search(r"(?im)^(?:用法|usage)\s*:", docstring):
                results.append((relative, docstring))
    return results


def test_documented_automated_test_commands_use_process_runner():
    assert _unprotected_documented_test_commands() == []


def test_automated_test_usage_docstrings_use_process_runner():
    failures = []
    for relative, docstring in _usage_docstrings():
        failures.extend(
            _unprotected_commands_in_source(docstring, relative.as_posix())
        )
    assert failures == []


def test_ci_automated_test_commands_use_process_runner():
    assert _unprotected_workflow_test_commands() == []


@pytest.mark.parametrize(
    (
        "relative",
        "timeout_reference",
        "serial_timeout_reference",
        "supervisor_timeout_reference",
        "timeout_seconds",
        "serial_timeout_seconds",
        "supervisor_timeout_seconds",
    ),
    (
        (
            Path(".github/workflows/build-all.yml"),
            "$env:PRISM_FULL_PYTEST_TIMEOUT_SECONDS",
            "$env:PRISM_SERIAL_RUNTIME_TIMEOUT_SECONDS",
            "$env:PRISM_FULL_PYTEST_SUPERVISOR_TIMEOUT_SECONDS",
            1200,
            900,
            1500,
        ),
        (
            Path(".github/workflows/release.yml"),
            "$PRISM_FULL_PYTEST_TIMEOUT_SECONDS",
            "$PRISM_SERIAL_RUNTIME_TIMEOUT_SECONDS",
            "$PRISM_FULL_PYTEST_SUPERVISOR_TIMEOUT_SECONDS",
            1200,
            900,
            1500,
        ),
    ),
)
def test_ci_full_python_gates_have_current_timeout_budget(
    relative: Path,
    timeout_reference: str,
    serial_timeout_reference: str,
    supervisor_timeout_reference: str,
    timeout_seconds: int,
    serial_timeout_seconds: int,
    supervisor_timeout_seconds: int,
):
    """Shard timeouts must expire before the outer runner timeout."""
    source = (PROJECT_ROOT / relative).read_text(encoding="utf-8")

    assert f'PRISM_FULL_PYTEST_TIMEOUT_SECONDS: "{timeout_seconds}"' in source
    assert (
        "PRISM_SERIAL_RUNTIME_TIMEOUT_SECONDS: "
        f'"{serial_timeout_seconds}"'
    ) in source
    assert (
        "PRISM_FULL_PYTEST_SUPERVISOR_TIMEOUT_SECONDS: "
        f'"{supervisor_timeout_seconds}"'
    ) in source
    assert f"--timeout {supervisor_timeout_reference} --" in source
    assert f"--timeout {timeout_reference}" in source
    assert f"--serial-timeout {serial_timeout_reference}" in source
    assert f"--supervisor-timeout {supervisor_timeout_reference}" in source


def test_build_all_linux_gate_keeps_the_setup_python_interpreter():
    source = (PROJECT_ROOT / ".github" / "workflows" / "build-all.yml").read_text(
        encoding="utf-8"
    )
    linux_gate = source.split("python_quality_linux:", 1)[1].split(
        "  # ==================== 桌面三平台", 1
    )[0]

    assert 'python-version: "3.12"' in linux_gate
    assert "setup-python: false" in linux_gate


def test_build_all_source_gates_keep_the_source_install_contract():
    source = (PROJECT_ROOT / ".github" / "workflows" / "build-all.yml").read_text(
        encoding="utf-8"
    )
    assert source.count('python -m pip install --disable-pip-version-check -e ".[dev]"') == 2
    assert source.count("PYTHONPATH: ${{ github.workspace }}") == 2


def test_ci_runs_the_device_pixel_ratio_gate_on_every_python_gate():
    """The dpr gate must run wherever the full offscreen suite runs.

    在运行完整 offscreen 套件的每个门禁处都必须运行 dpr 门禁。
    """
    release = (PROJECT_ROOT / ".github" / "workflows" / "release.yml").read_text(
        encoding="utf-8"
    )
    build_all = (PROJECT_ROOT / ".github" / "workflows" / "build-all.yml").read_text(
        encoding="utf-8"
    )
    # The offscreen ratio is 1.0, so a suite that only runs offscreen cannot see
    # fractional-pixel defects. Every full-suite gate must therefore also run the gate.
    # offscreen 比例为 1.0, 因此只跑 offscreen 的套件看不到小数像素缺陷。每个全量门禁都
    # 必须同时运行该门禁。
    assert release.count("scripts/device_pixel_ratio_gate.py") == 1
    # Windows and Linux source gates each need one.
    # Windows 与 Linux 源门禁各需一处。
    assert build_all.count("scripts/device_pixel_ratio_gate.py") == 2


def test_nested_qt_runtime_matrix_is_isolated_after_parallel_shards():
    shards = run_test_shards._shards()
    python_qml, tooling, serial_phase, nested_entrypoints = (
        run_test_shards._execution_phases(shards)
    )
    serial = [shard for shard in shards if shard[0].startswith("serial-runtime-")]
    expected = {
        path.relative_to(PROJECT_ROOT).as_posix()
        for root in (
            PROJECT_ROOT / "tests",
            PROJECT_ROOT / "tests" / "qml",
            PROJECT_ROOT / "tests" / "tooling",
        )
        for path in root.glob("test_*.py")
    }
    actual = [path for _name, paths in shards for path in paths]

    assert len(actual) == len(set(actual))
    assert set(actual) == expected
    # Two QML shards keep at most four Qt processes in the first phase. Four QML shards
    # plus two Python shards cost whole shards to Qt connection-lock contention in both
    # the v0.8.0.4 and 0.8.1.0 gates; see run_test_shards.SHARD_LAYOUT.
    # 两个 QML 分片让第一阶段最多只有四个 Qt 进程。四个 QML 分片加两个 Python 分片曾让
    # v0.8.0.4 与 0.8.1.0 门禁因 Qt 连接锁竞争整片丢失; 详见 run_test_shards.SHARD_LAYOUT。
    assert len([name for name, _paths in shards if name.startswith("qml-")]) == 2
    assert serial == [
        (
            'serial-runtime-1',
            ('tests/test_task_runner.py',),
        ),
        (
            'serial-runtime-2',
            ('tests/qml/test_icon_renderer_layer_lifecycle.py',),
        ),
        (
            'serial-runtime-3',
            ('tests/qml/test_layout_container_conventions.py',),
        ),
        (
            'serial-runtime-4',
            ('tests/qml/test_vintage_ticket_component_state_matrix.py',),
        ),
        (
            'serial-runtime-5',
            ('tests/qml/test_vintage_ticket_button_state_matrix.py',),
        ),
        (
            'serial-runtime-6',
            ('tests/qml/test_neumorphism_remaining_surfaces.py',),
        ),
        (
            'serial-runtime-7',
            ('tests/qml/test_timeline_conventions.py',),
        ),
        (
            'serial-runtime-8',
            ('tests/qml/test_effects_page_matrix_controls.py',),
        ),
        (
            'serial-runtime-9',
            ('tests/qml/test_hyperlink_cursor_contracts.py',),
        ),
        (
            'serial-runtime-10',
            ('tests/qml/test_navigation_icon_layer_lifecycle.py',),
        ),
        (
            'serial-runtime-11',
            ('tests/qml/test_window_icon_provider_paths.py',),
        ),
        (
            'serial-runtime-12',
            ('tests/qml/test_drop_zone_conventions.py',),
        ),
        (
            'serial-runtime-13',
            ('tests/qml/test_input_folder_drop.py',),
        ),
        (
            'serial-runtime-14',
            ('tests/qml/test_vintage_ticket_extended_surfaces.py',),
        ),
        (
            'serial-runtime-15',
            ('tests/qml/test_timeline_overshoot_relayout.py',),
        ),
    ]
    assert nested_entrypoints == (
        (
            "nested-entrypoint-1",
            ("tests/tooling/test_headless_test_entrypoints.py",),
        ),
    )
    assert all(
        name.startswith(("python-", "qml-")) for name, _paths in python_qml
    )
    assert all(name.startswith("tooling-") for name, _paths in tooling)
    assert all(
        name.startswith("serial-runtime-") for name, _paths in serial_phase
    )
    assert all(
        name.startswith("nested-entrypoint-")
        for name, _paths in nested_entrypoints
    )


def test_release_linux_wheel_probe_provisions_openssl3_runtime():
    """Linux wheel probe must match Qt's OpenSSL runtime.

    Linux wheel 探测必须匹配 Qt 所需的 OpenSSL 运行时。
    """
    source = (PROJECT_ROOT / ".github/workflows/release.yml").read_text(
        encoding="utf-8"
    )

    assert 'dnf install -y "$PRISM_EPEL_RELEASE_RPM"' in source
    assert "dnf install -y openssl3-libs" in source
    assert "PRISM_EPEL_RELEASE_RPM=https://" in source


def test_release_python_compatibility_matrix_blocks_publish():
    """Published abi3 wheel must pass every supported Python minor.

    发布的 abi3 wheel 必须通过全部受支持 Python 小版本。
    """
    source = (PROJECT_ROOT / ".github/workflows/release.yml").read_text(
        encoding="utf-8"
    )

    assert (
        'python-version: ["3.9", "3.10", "3.11", "3.12", "3.13", "3.14"]'
        in source
    )
    assert "name: wheels-ubuntu-latest" in source
    assert "probe_all_components.py\" --installed" in source
    assert (
        "needs: [quality_gate, build_wheels, python_compatibility, build_sdist]"
        in source
    )


@pytest.mark.parametrize(
    "source",
    (
        "steps:\n  - run: python -m pytest -q\n",
        "steps:\n  - run: |\n      python \\\n        -m pytest -q\n",
        "steps:\n  - run: |\n      echo before\n\n      python -m pytest -q\n",
        "env:\n  CIBW_TEST_COMMAND: >-\n    python -m pytest -q\n",
    ),
)
def test_workflow_guard_rejects_unprotected_command_fields(source: str):
    commands = _workflow_test_commands(source)
    assert commands
    assert any(
        _unprotected_commands_in_source(
            command, "synthetic", join_continuations=True
        )
        for command in commands
    )


def test_workflow_guard_reports_yaml_source_line():
    source = (
        "name: synthetic\nsteps:\n  - run: |\n"
        "      echo before\n\n      python -m pytest -q\n"
    )
    start_line, command = _workflow_test_command_blocks(source)[0]
    failures = _unprotected_commands_in_source(
        command,
        "synthetic",
        line_offset=start_line - 1,
        join_continuations=True,
    )

    assert failures == ["synthetic:6: python -m pytest -q"]


def test_workflow_guard_preserves_line_after_continuation():
    source = (
        "steps:\n  - run: |\n      echo before \\\n"
        "        continued\n      python -m pytest -q\n"
    )
    start_line, command = _workflow_test_command_blocks(source)[0]
    failures = _unprotected_commands_in_source(
        command,
        "synthetic",
        line_offset=start_line - 1,
        join_continuations=True,
    )

    assert failures == ["synthetic:5: python -m pytest -q"]


@pytest.mark.parametrize(
    "command",
    (
        "python -m pytest  # runner: scripts/test_process.py",
        "python3 -m pytest tests/test_core.py",
        "py -m pytest -q",
        "pytest -q",
        "python tests/qml/probe_all_components.py",
        "python scripts/test_process.py -- python -m pytest; python -m pytest",
        "python scripts/test_process.py python -m pytest",
        "echo scripts/test_process.py -- python -m pytest",
        "echo python scripts/test_process.py -- python -m pytest",
    ),
)
def test_command_guard_rejects_unprotected_forms(command: str):
    assert _unprotected_commands_in_source(command, "synthetic")


def test_command_guard_allows_protected_and_manual_forms():
    source = (
        "python scripts/test_process.py --qt-platform offscreen -- "
        "python -m pytest\n"
        "python tests/qml/bench_skin_frames.py"
    )
    assert _unprotected_commands_in_source(source, "synthetic") == []


def _assert_cpp_test_targets_use_registration_helper(content: str) -> None:
    targets = re.findall(
        r"qt_add_executable\(\s*(prism_test_[A-Za-z0-9_]+)", content
    )
    assert targets
    for target in targets:
        registration = re.compile(
            rf"prism_add_cpp_test\(\s*{re.escape(target)}\s+{re.escape(target)}\b"
        )
        assert registration.search(content), f"unprotected CTest target: {target}"


def test_cpp_tests_are_registered_through_process_runner():
    content = (PROJECT_ROOT / "cpp" / "CMakeLists.txt").read_text(encoding="utf-8")
    function_match = re.search(
        r"function\(prism_add_cpp_test\b(?P<body>.*?)endfunction\(\)",
        content,
        re.DOTALL,
    )
    assert function_match is not None
    function_body = function_match.group("body")
    assert function_body.count("${PRISM_TEST_PROCESS_RUNNER}") == 2
    assert 'PATH=$<TARGET_FILE_DIR:Qt6::Core>' in function_body

    add_test_blocks = re.findall(r"\badd_test\s*\((.*?)\)", content, re.DOTALL)
    assert add_test_blocks
    assert all(
        "${PRISM_TEST_PROCESS_RUNNER}" in block for block in add_test_blocks
    )

    _assert_cpp_test_targets_use_registration_helper(content)

    assert re.search(
        r'COMMAND\s+"\$<TARGET_FILE:prism_test_[A-Za-z0-9_]+>"', content
    ) is None
