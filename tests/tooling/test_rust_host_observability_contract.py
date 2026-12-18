# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

"""Stage-4 observability contract: the C++ authority, its registration in all
three build entry points, and the Rust facade surface must stay in place.
阶段 4 观测合同：C++ 权威实现、它在三处构建入口的登记，以及 Rust 门面面
必须保持在位。"""

from __future__ import annotations

from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
CRASH_H = REPO_ROOT / "cpp" / "include" / "prism" / "CrashReporter.h"
OBSERVER_H = REPO_ROOT / "cpp" / "include" / "prism" / "QmlObserver.h"
LOGGER_H = REPO_ROOT / "cpp" / "include" / "prism" / "Logger.h"
CMAKE_FILE = REPO_ROOT / "cpp" / "CMakeLists.txt"
BUILD_RS = REPO_ROOT / "rust" / "prism-host" / "build.rs"
SHIM_CPP = (
    REPO_ROOT / "rust" / "prism-host" / "src" / "shim_observability.cpp"
)
OBSERVABILITY_RS = (
    REPO_ROOT / "rust" / "prism-host" / "src" / "observability.rs"
)
LIB_RS = REPO_ROOT / "rust" / "prism-host" / "src" / "lib.rs"


def _read(path: Path) -> str:
    """Read one source file as UTF-8. 以 UTF-8 读取单个源文件。"""
    return path.read_text(encoding="utf-8")


def test_cpp_authority_surface_exists():
    """The C++ headers must keep the documented API surface.
    C++ 头文件必须保留文档化的 API 面。"""
    crash_header = _read(CRASH_H)
    for symbol in (
        "struct Options",
        "struct Record",
        "recordDirectory()",
        "recordPath()",
        "readLastRecord()",
        "writeRecord(",
        "install(const Options &options",
    ):
        assert symbol in crash_header, symbol
    observer_header = _read(OBSERVER_H)
    for symbol in (
        "enum class Severity",
        "struct Message",
        "using Listener",
        "bool install()",
        "setListener(",
        "takeCollectedWarnings()",
        "diagnosticSnapshot()",
    ):
        assert symbol in observer_header, symbol
    logger_header = _read(LOGGER_H)
    assert "resolveLevel(" in logger_header, "Logger.h resolveLevel"


def test_new_sources_registered_in_all_build_entry_points():
    """CrashReporter/QmlObserver/test_observability must appear in the CMake
    source list and the crate's shim compilation, matching the rule that new
    C++ files register in CMakeLists + build.rs (+ vendor set via git).
    CrashReporter/QmlObserver/test_observability 必须出现在 CMake 源列表与
    crate 的 shim 编译中；新 C++ 文件按规则在 CMakeLists 与 build.rs（+ 经
    git 的 vendor 集合）登记。"""
    cmake = _read(CMAKE_FILE)
    for entry in (
        "src/CrashReporter.cpp",
        "src/QmlObserver.cpp",
        "include/prism/CrashReporter.h",
        "include/prism/QmlObserver.h",
        "tests/test_observability.cpp",
        "dbghelp",
    ):
        assert entry in cmake, entry
    build_rs = _read(BUILD_RS)
    assert "src/shim_observability.cpp" in build_rs, "build.rs shim registration"
    assert "src/bridge_observability.rs" in build_rs, "build.rs bridge registration"


def test_rust_facade_exports_public_api():
    """lib.rs must re-export the whole observability surface, and the module
    must not leak raw addresses into the safe API.
    lib.rs 必须完整再导出观见面；安全 API 不得泄漏裸地址。"""
    lib = _read(LIB_RS)
    for symbol in (
        "install_crash_reporter",
        "install_panic_hook",
        "install_qml_warning_listener",
        "last_crash_record",
        "collected_warnings",
        "current_log_level",
        "diagnostic_snapshot",
        "set_log_level",
    ):
        assert symbol in lib, symbol
    facade = _read(OBSERVABILITY_RS)
    assert "pub fn install_crash_reporter(options: CrashOptions)" in facade
    assert "pub fn last_crash_record() -> Option<CrashRecord>" in facade
    # The safe API signatures must not contain usize.
    # 安全 API 签名不得包含 usize。
    for line in facade.splitlines():
        stripped = line.strip()
        if stripped.startswith("pub fn "):
            assert "usize" not in stripped, stripped


def test_shim_implements_declared_facades():
    """Every facade the Rust raw_ffi/bridge blocks declares must have a
    definition somewhere in the crate's shim translation units (the log-level
    facade lives in shim_services.cpp next to the other log facades).
    Rust raw_ffi/bridge 块声明的每个门面都必须在 crate 的某个 shim 翻译单元
    中有定义（日志级别门面与其余日志门面同在 shim_services.cpp）。"""
    shim = _read(SHIM_CPP) + _read(
        REPO_ROOT / "rust" / "prism-host" / "src" / "shim_services.cpp"
    )
    for symbol in (
        "prism_crash_install",
        "prism_host_crash_read_last",
        "prism_host_free_string",
        "prism_host_crash_write_record",
        "prism_host_crash_record_path",
        "prism_obs_set_listener",
        "prism_host_obs_collect_for_record",
        "prism_host_obs_take_collected_warnings",
        "prism_host_obs_diagnostic_snapshot",
        "prism_host_log_resolve_level",
    ):
        assert symbol in shim, symbol


def test_record_directory_override_is_test_only():
    """PRISM_CRASH_RECORD_DIR is the probe-suite override; production keeps
    QStandardPaths' AppLocalDataLocation.
    PRISM_CRASH_RECORD_DIR 是探针套件覆盖；生产保持 QStandardPaths 的
    AppLocalDataLocation。"""
    reporter = (REPO_ROOT / "cpp" / "src" / "CrashReporter.cpp").read_text(
        encoding="utf-8"
    )
    assert "PRISM_CRASH_RECORD_DIR" in reporter
    assert "AppLocalDataLocation" in reporter