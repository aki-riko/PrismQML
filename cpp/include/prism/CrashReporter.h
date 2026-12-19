// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// PrismQML C++ 宿主 - 崩溃上报（动态加载固定版本 sentry-native 运行时）。
#ifndef PRISM_CRASH_REPORTER_H
#define PRISM_CRASH_REPORTER_H

#include <QString>

namespace prism {
namespace crash {

// Install options. Defaults mirror Python's DEFAULT_MAX_* constants in
// prismqml/python/core/crash_reporter.py.
// 安装选项。默认值镜像 Python crash_reporter.py 的 DEFAULT_MAX_* 常量。
struct Options {
    // Cap cached reports by count / age (days) / total size (MB).
    // 按份数 / 天数 / 总大小（MB）限制缓存报告。
    int maxReports = 20;
    int maxAgeDays = 30;
    // int, not long long: cxx-qt emits std::int32_t for i32 on every target;
    // a 64-bit field here made Android clang reject the generated bridge
    // ("long" vs "long long" mismatch at the third parameter).
    // int 而非 long long：cxx-qt 在所有目标上为 i32 生成 std::int32_t；
    // 此处用 64 位字段会让 Android clang 拒绝生成的桥接代码
    // （第三个参数处 "long" 与 "long long" 不匹配）。
    int maxSizeMb = 200;
};

// Resolve the per-application dump directory, or an empty string when the
// application is unnamed or uses a shared fallback name (python/pythonw and
// the program-name fallbacks), mirroring Python's default_database_dir().
// 解析应用专属转储目录；未命名或共用回退名（python/pythonw 及程序名回退）时
// 返回空串，镜像 Python 的 default_database_dir()。
QString databaseDirectory();

// Directory convention for the pinned sentry runtime, reported to the stage-5
// packaging template: `<exe directory>/crash/` on Windows/Linux, and
// `Contents/Frameworks/crash/` inside a macOS .app bundle (the executable
// lives in Contents/MacOS/, two levels up). The test-only override is
// PRISM_CRASH_RUNTIME_DIR, mirroring Python.
// 固定版本 sentry 运行时的目录约定（供阶段 5 打包模板使用）：Windows/Linux
// 为 `<可执行文件目录>/crash/`；macOS .app 内为 `Contents/Frameworks/crash/`
// （可执行文件在 Contents/MacOS/，向上两级）。测试覆盖用 PRISM_CRASH_RUNTIME_DIR，
// 与 Python 一致。
QString runtimeDirectory();

// Load the pinned sentry runtime dynamically (LoadLibraryW / dlopen) and start
// the out-of-process Crashpad handler. Behaviour mirrors install_crash_reporter()
// in prismqml/python/core/crash_reporter.py line by line: database directory
// rule, interpreter/fallback-name rejection, 20/30/200 limits, cache_keep =
// SENTRY_CACHE_KEEP_ALWAYS, auto_session_tracking off, sentry_close at exit,
// and supported platforms only (Windows/Linux/macOS; Android/iOS/WASM return
// false). Missing runtime files log a warning and return false, matching
// Python. Repeated calls are idempotent and return true.
// 动态加载固定版本 sentry 运行时（LoadLibraryW / dlopen）并启动进程外
// Crashpad handler。行为逐条对齐 Python crash_reporter.py 的
// install_crash_reporter()：数据库目录规则、解释器/回退名拒绝、20/30/200
// 限额、cache_keep=SENTRY_CACHE_KEEP_ALWAYS、关闭自动会话跟踪、退出时
// sentry_close、仅支持 Windows/Linux/macOS（Android/iOS/WASM 直接 false）。
// 运行时文件缺失时记日志并返回 false，与 Python 一致。重复调用幂等返回 true。
bool install(const Options &options = Options());

// Capture a Rust panic as one sentry event and abort() so the out-of-process
// handler produces a minidump. `text` carries the complete report (payload,
// location, thread identity and the std::backtrace output captured on the Rust
// side); no frame walk happens here. When the reporter is not installed the
// capture is skipped but abort() still runs, honouring the documented contract.
// Only Windows/Linux/macOS have a packaged runtime; other platforms skip
// capturing and still abort (documented gap).
// 把一次 Rust panic 捕获为一条 sentry 事件后 abort()，使进程外 handler 产出
// minidump。`text` 携带完整报告（payload、位置、线程身份与 Rust 侧捕获的
// std::backtrace 输出）；此处不做栈遍历。上报器缺席时跳过捕获但仍 abort，
// 履行文档化契约。仅 Windows/Linux/macOS 有打包运行时；其余平台跳过捕获仍
// abort（已记录的缺口）。
void capturePanicEventAndAbort(const QString &text);

// Resolve one exported symbol of the loaded sentry runtime; nullptr when no
// runtime is loaded. Internal helper for the capture path above.
// 解析已加载 sentry 运行时的一个导出符号；无运行时时为 nullptr。上方位捕获
// 路径的内部助手。
void *resolveRuntimeSymbol(const char *name);

}  // namespace crash
}  // namespace prism

#endif  // PRISM_CRASH_REPORTER_H