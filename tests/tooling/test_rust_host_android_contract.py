# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

"""Rust host Android APK workflow contract (plain-text parsing only).
Rust 宿主 Android APK 工作流合同（仅纯文本解析）。

Plain text parsing keeps this test dependency-free: PyYAML exists on the
dev machine but not on every CI runner (see
test_maintenance_scripts.py for the same rule).
纯文本解析让本测试零依赖：开发机有 PyYAML，CI runner 不一定有
（同 test_maintenance_scripts.py 的规则）。"""

from __future__ import annotations

from pathlib import Path

PROJECT_ROOT = Path(__file__).resolve().parents[2]
WORKFLOW = PROJECT_ROOT / ".github" / "workflows" / "rust-host-android.yml"
BUILD_RS = PROJECT_ROOT / "rust" / "prism-host" / "build.rs"
CMAKE_MODULE = (
    PROJECT_ROOT / "rust" / "prism-host" / "cmake" / "PrismRustAndroid.cmake"
)
CMAKE_ENTRY = (
    PROJECT_ROOT / "rust" / "prism-host" / "cmake" / "android" / "CMakeLists.txt"
)
WRAPPER_CPP = (
    PROJECT_ROOT / "rust" / "prism-host" / "src" / "prism_host_android_main.cpp"
)
PROBE_RS = PROJECT_ROOT / "rust" / "prism-host" / "src" / "android_probe.rs"
PROBE_BIN_RS = (
    PROJECT_ROOT / "rust" / "prism-host" / "src" / "bin" / "android_probe.rs"
)
LIB_RS = PROJECT_ROOT / "rust" / "prism-host" / "src" / "lib.rs"
PROBE_SHIM = PROJECT_ROOT / "rust" / "prism-host" / "src" / "prism_host_shim.cpp"
HOST_CARGO = PROJECT_ROOT / "rust" / "prism-host" / "Cargo.toml"
PAGE_QML = (
    PROJECT_ROOT / "rust" / "prism-host" / "qml" / "AndroidProbePage.qml"
)


def _read(path: Path) -> str:
    """Read one source file as UTF-8. 以 UTF-8 读取单个源文件。"""
    return path.read_text(encoding="utf-8")


def test_workflow_triggers_and_jobs():
    """Dispatch + push paths, and the emulator action usage.
    触发器与 job 配置；模拟器动作按官方 README 用法。"""
    source = _read(WORKFLOW)
    assert "workflow_dispatch:" in source
    for trigger_path in (
        '"rust/prism-host/**"',
        '"cpp/**"',
        '"prismqml/PrismQML/**"',
        '".github/workflows/rust-host-android.yml"',
    ):
        assert trigger_path in source
    assert "runs-on: ubuntu-latest" in source
    # setup-java must pin temurin 17 like the build-all.yml android job
    # (Gradle 8.14.3's Groovy rejects the runner default JDK 25:
    # "Unsupported class file major version 69", CI run 49527045701).
    # setup-java 必须与 build-all.yml android job 同样钉 temurin 17
    # （Gradle 8.14.3 的 Groovy 拒绝 runner 默认 JDK 25）。
    assert "actions/setup-java@v4" in source
    assert 'distribution: temurin' in source
    assert 'java-version: "17"' in source
    assert "targets: ${{ matrix.rust-target }}" in source
    assert "reactivecircus/android-emulator-runner@v2" in source
    assert "api-level: 34" in source
    # The matrix runs the emulator only on the x86_64 leg; arm64-v8a is the
    # real-device artifact (built only).
    # matrix 只在 x86_64 分支跑模拟器；arm64-v8a 是真机产物（只构建）。
    assert "run-on-emulator: true" in source
    assert "run-on-emulator: false" in source
    assert 'if: matrix.run-on-emulator' in source
    # arch must be pinned: API 34 has no x86 system image (CI run
    # 49531385892), the runner is x86_64 with KVM.
    # arch 必须钉住：API 34 无 x86 系统镜像（CI run 49531385892），
    # runner 是带 KVM 的 x86_64。
    assert "arch: x86_64" in source
    # The APK is launched through adb, and the gate reads the check lines.
    # The emulator script lives in one file because the action splits the
    # inline script line by line (CI run 49535064130).
    # APK 经 adb 启动，门禁判读检查行。模拟器脚本放进单文件：action 把内联
    # script 按行拆开（CI run 49535064130）。
    assert "adb install" in source
    # The package name is read from the APK (aapt2 dump packagename, with
    # an aapt dump badging fallback); the manifest path never existed
    # (CI run 49750262130).
    # 包名从 APK 读（aapt2 dump packagename，退回 aapt dump badging）；
    # manifest 路径从来不存在（CI run 49750262130）。
    assert "aapt2" in source and "dump packagename" in source
    assert "dump badging" in source
    # No sed against a manifest path anymore (the comment quotes the old
    # failing path, so assert on the command, not the string).
    # 不再有对 manifest 路径的 sed（注释引用了旧失败路径，故断言命令而非字符串）。
    assert "sed -n 's/.*package=" not in source
    assert "pm list packages" in source
    # Forensics run unconditionally before the assertions (CI run
    # 49760226323: no RUST_HOST_ANDROID line within 120 s).
    # 取证段在断言前无条件运行（CI run 49760226323：120 秒内无
    # RUST_HOST_ANDROID 行）。
    assert "pidof" in source
    assert "-b crash" in source
    assert "mResumedActivity|topResumedActivity" in source
    # Full logcat is saved as an artifact and scanned for chatty/identical
    # line-dropping markers (CI run 49784815456).
    # 全量 logcat 存 artifact 并扫 chatty/identical 丢行标记
    # （CI run 49784815456）。
    assert "logcat -d -v threadtime" in source
    assert "chatty" in source
    # Post-build evidence: the generated manifest's lib_name and the
    # androiddeployqt .so names (CI run 49760226323 follow-up).
    # 构建后证据：生成 manifest 的 lib_name 与 androiddeployqt 的 so 名字
    # （CI run 49760226323 后续）。
    assert "grep -n lib_name" in source
    assert "android-build/libs" in source
    # Post-build evidence of the QML scan roots (CI run 49774462507:
    # module "QtQuick.Window" is not installed).
    # 构建后证据：QML 扫描根（CI run 49774462507：module "QtQuick.Window"
    # is not installed）。
    assert "qml-root-path" in source
    assert "qml-import-paths" in source
    # The release APK is unsigned; the x86_64 emulator leg signs it with a
    # one-off debug keystore under RUNNER_TEMP (CI-only test key, never
    # committed or cached) and verifies the certificate.
    # release APK 无签名；x86_64 模拟器分支用 RUNNER_TEMP 下的一次性 debug
    # keystore 签名（CI 临时测试密钥，不提交不缓存）并 verify 证书。
    assert "apksigner" in source and " sign " in source
    assert "verify --print-certs" in source
    assert "keytool -genkeypair" in source
    assert 'KS="$RUNNER_TEMP/' in source
    assert "zipalign" in source
    assert 'script: bash "$RUNNER_TEMP/run_probe.sh"' in source
    assert "run_probe.sh" in source
    assert "check=app result=OK" in source
    assert "check=qml result=OK" in source
    assert "check=window result=OK" in source
    assert "check=summary result=OK total=4 passed=4" in source


def test_workflow_file_is_standalone():
    """The workflow is its own file; build-all.yml is not modified by it.
    工作流独立成文件；不依赖 build-all.yml。"""
    source = _read(WORKFLOW)
    assert "uses: ./" not in source
    assert "jobs:" in source and "android-apk:" in source


def test_qt_and_sdk_environment_are_wired():
    """Both Qt kits, the SDK/NDK roots and the shared path layout.
    两个 Qt kit、SDK/NDK 根与共享路径结构。"""
    source = _read(WORKFLOW)
    assert 'version: "${{ env.QT_VERSION }}"' in source
    assert "host: all_os" in source
    assert "target: android" in source
    assert "arch: ${{ matrix.qt-arch }}" in source
    assert "qt-arch: android_arm64_v8a" in source
    assert "qt-arch: android_x86_64" in source
    assert "-S rust/prism-host/cmake/android" in source
    assert "-DPRISM_ANDROID_ABI=" in source
    assert "QT_ANDROID_ABIS=${{ matrix.abi }}" in source
    assert "--target prism_host_android_make_apk" in source


def test_emulator_script_greps_all_checks():
    """The in-emulator script asserts every check line individually.
    模拟器脚本逐条断言每个检查行。"""
    source = _read(WORKFLOW)
    for check in (
        "check=app result=OK",
        "check=qml result=OK",
        "check=window result=OK",
        "check=page result=OK",
        "check=summary result=OK total=4 passed=4",
    ):
        # Asserted once inside the emulator script.
        # 模拟器脚本内断言一次。
        assert source.count(check) == 1, check
    assert "logcat -d -s RUST_HOST_ANDROID" in source


def test_build_rs_android_branch_pinned():
    """The android branch keeps the probe page pinned and compiles the entry
    wrapper; windows/ios branches stay untouched, and no MSVC-only link-arg
    leaks in (rustc-link-arg never applies to a staticlib).
    android 分支钉住探针页并编译入口包装器；windows/ios 分支不动，且不得混入
    MSVC 专属 link-arg（rustc-link-arg 对 staticlib 本就不生效）。"""
    source = _read(BUILD_RS)
    assert 'const ANDROID_PROBE_QML: &str = "qml/AndroidProbePage.qml";' in source
    assert "src/bin/android_probe.rs" in source
    assert "prism_host_android_main.cpp" in source
    # MSVC-only syntax must not leak in; the comment documents why no
    # link-arg is emitted at all.
    # MSVC 专属语法不得混入；注释说明了为何根本不发 link-arg。
    assert "println!(\"cargo:rustc-link-arg=/nodefaultlib:prism\")" not in source


def test_cmake_module_links_rust_staticlib():
    """The module builds the staticlib with cargo and links it through
    qt_add_executable; the archive name matches the cargo default.
    模块用 cargo 编 staticlib 并经 qt_add_executable 链接；归档名与 cargo
    默认一致。"""
    source = _read(CMAKE_MODULE)
    assert "cargo rustc" in source
    assert "--crate-type staticlib" in source
    # The target triple is derived from PRISM_ANDROID_ABI (parameterized).
    # 目标 triple 由 PRISM_ANDROID_ABI 推出（参数化）。
    assert "--target ${_prism_android_rust_triple}" in source
    assert 'set(_prism_android_rust_triple "aarch64-linux-android")' in source
    assert 'set(_prism_android_rust_triple "x86_64-linux-android")' in source
    assert "PRISM_ANDROID_ABI" in source
    assert "qt_add_executable(prism_host_android" in source
    assert "prism_host_android_main.cpp" in source
    assert "libprism_host.a" in source
    assert "CARGO_TARGET_DIR" in source
    assert "add_dependencies(prism_host_android prism_host_android_rust)" in source
    # The QML scan root must include cpp/demo (reusing _imports.qml), and
    # the probe page must be attached to the executable target (the prism
    # archive inside the cargo staticlib never reaches the final link).
    # QML 扫描根必须包含 cpp/demo（复用 _imports.qml）；探针页必须挂到可执行
    # 目标（cargo staticlib 里的 prism 归档到不了最终链接）。
    assert "QT_QML_IMPORT_SCANNER_EXTRA_ROOT_PATHS" in source
    assert "${_prism_cpp_dir}/demo" in source
    assert "qt_add_resources(prism_host_android" in source
    # iOS-proven form: PREFIX "/qt/qml" + absolute BASE/FILES, no alias
    # property (CI run 49789353995: the alias never matched).
    # iOS 已验证写法：PREFIX "/qt/qml" + 绝对 BASE/FILES，无 alias 属性
    # （CI run 49789353995：alias 从未对上）。
    assert 'PREFIX "/qt/qml"' in source
    # The comment quotes the removed commands; assert on their call form.
    # 注释引用了被删的命令；断言其调用形态。
    assert "set_source_files_properties(" not in source
    assert "file(RELATIVE_PATH" not in source


def test_cmake_entry_includes_module():
    """The standalone entry lives under cmake/android and includes the module.
    独立入口位于 cmake/android 并 include 模块。"""
    source = _read(CMAKE_ENTRY)
    assert "project(prism_host_android" in source
    assert 'include("${CMAKE_CURRENT_LIST_DIR}/../PrismRustAndroid.cmake")' in source


def test_wrapper_exports_entry_and_logcat_handler():
    """The wrapper exports main (the literal symbol Qt's Android plugin
    dlsym's) and forwards Qt messages to logcat under the PrismQML tag; it
    calls prism_app_main.
    包装器导出 main（Qt Android 插件 dlsym 的字面符号）、以 PrismQML tag
    转发 Qt 消息，并调用 prism_app_main。"""
    source = _read(WRAPPER_CPP)
    assert 'extern "C" int prism_app_main();' in source
    assert 'extern "C" int main(int argc, char *argv[])' in source
    # No named-entry declaration anymore (the comment quotes the old name).
    # 不再有具名入口声明（注释引用了旧名字）。
    assert 'extern "C" int prism_host_android_main' not in source
    assert "qInstallMessageHandler" in source
    assert '"PrismQML"' in source
    # Multi-line messages are split and written line by line (CI run
    # 49780639019: the page-load reason line was hidden).
    # 多行消息按行拆开写入（CI run 49780639019：页面加载失败的原因行被吞）。
    assert "msg.split" in source


def test_probe_rs_emits_required_checks():
    """The probe binary emits the four check lines and the page URL.
    探针二进制输出四个检查行与页面 URL。"""
    source = _read(PROBE_RS)
    assert 'check_names() -> [&\'static str; CHECK_TOTAL]' in source
    assert '"app", "qml", "window"' in source
    assert "check=summary" in source
    assert 'const PAGE_QML_URL: &str = "qrc:/qt/qml/AndroidProbePage.qml";' in source
    assert "prism_app_main" in source


def test_page_qml_uses_prismqml_module():
    """The page imports PrismQML and lives under the qrc alias prefix.
    页面 import PrismQML，且位于 qrc alias 前缀下。"""
    source = _read(PAGE_QML)
    assert "import PrismQML as Fluent" in source
    assert "Fluent.Enums" in source
    assert "Fluent.Button" in source