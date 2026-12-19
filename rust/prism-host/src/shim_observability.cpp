// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// Rust 宿主观测入口的 C++ shim: prism::crash / prism::obs 门面。
// C++ shim for the Rust host's observability entry points: facades over
// prism::crash and prism::obs.

#include "prism_host_shim.h"

#include "prism/CrashReporter.h"
#include "prism/QmlObserver.h"

#include <QString>
#include <QStringList>

#include <atomic>
#include <cstdlib>
#include <cstdio>
#include <cstring>

#if defined(_WIN32)
// VirtualQuery scans the stack region for candidate code addresses.
// VirtualQuery 扫描栈区域寻找候选代码地址。
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
// intrin.h must follow windows.h: WIN32_LEAN_AND_MEAN
// suppresses its transitive include, and without the declaration the
// intrinsic resolves to something unusable as void**.
// intrin.h 必须跟在 windows.h 之后：WIN32_LEAN_AND_MEAN 抑制了它的传递包含，
// 缺声明时该内建函数解析出的类型无法用作 void**。
#include <intrin.h>
#endif

// ==================== Crash reporting 崩溃上报 ====================

namespace {

// Mirrors prism::crash::install()'s internal idempotence flag so the panic
// hook can ask "is the sentry runtime active?" without Qt strings.
// 镜像 prism::crash::install() 内部的幂等标志，使 panic hook 能在不用 Qt
// 字符串的情况下询问"sentry 运行时是否已启用"。
std::atomic<bool> g_crash_installed{false};

// Stack-scan anchor: its own slot marks the committed region to scan.
// 栈扫描锚点：它自己的槽位标记待扫描的已提交区域。
int _probeAnchor = 0;


}  // namespace

extern "C" bool prism_crash_is_installed() {
    return g_crash_installed.load(std::memory_order_relaxed);
}

// Declared cxx facade symbol: installs and records the active flag so the
// panic hook can query installation state without Qt strings.
// 声明的 cxx 门面符号：安装并记录启用标志，使 panic hook 能在不用 Qt 字符串
// 的情况下查询安装状态。
bool prism_crash_install(int max_reports, int max_age_days,
                         long long max_size_mb) {
    prism::crash::Options options;
    options.maxReports = max_reports;
    options.maxAgeDays = max_age_days;
    options.maxSizeMb = max_size_mb;
    const bool installed = prism::crash::install(options);
    if (installed)
        g_crash_installed.store(true, std::memory_order_relaxed);
    return installed;
}

// ==================== Panic event entry panic 事件入口 ====================

// The backtrace travels inside `text`, captured by the Rust side through
// std::backtrace (unwind tables, symbolised, portable across every target).
// No stack walk happens on the C++ side any more.
// 栈回溯随 `text` 传递，由 Rust 侧经 std::backtrace 捕获（走 unwind 表、已符号
// 化、全目标可移植）。C++ 侧不再做任何栈遍历。
extern "C" void prism_host_capture_panic_event_and_abort(
        const char *text, size_t text_len) {
    const QString textValue =
            QString::fromUtf8(text, static_cast<qsizetype>(text_len));
    prism::crash::capturePanicEventAndAbort(textValue);
}

QString prism_host_crash_runtime_dir() {
    return prism::crash::runtimeDirectory();
}

QString prism_host_crash_database_dir() {
    return prism::crash::databaseDirectory();
}

// ==================== QML observer 观测器 ====================

namespace {

// One atomic slot holds the process-wide listener. The handler may run on
// any thread that emits Qt messages, while installs happen on the event-loop
// thread; a relaxed atomic pointer swap makes the handover race-free without
// a lock (the previous callback stays valid because Rust leaks its trampoline
// state, see observability.rs).
// 单个原子槽保存进程级 listener。处理器可能运行在任何发出 Qt 消息的线程，
// 而安装在事件循环线程；relaxed 原子指针交换使交接无竞态且无需锁（旧回调
// 始终有效，因为 Rust 侧泄漏其 trampoline 状态，见 observability.rs）。
using ObsCallback = void (*)(int, const QString &, const QString &,
                             const QString &, const QString &, int,
                             const QString &);
std::atomic<ObsCallback> g_obs_callback{nullptr};

void dispatchObsMessage(const prism::obs::Message &message) {
    const ObsCallback callback = g_obs_callback.load(std::memory_order_relaxed);
    if (callback != nullptr)
        callback(static_cast<int>(message.severity), message.tag,
                 message.message, message.category, message.file,
                 message.line, message.function);
}

}  // namespace

// C-linkage entry declared in prism_host_shim.h; the raw-pointer parameter
// is reinterpreted to the internal QString-based callback type. The Rust
// trampoline passes exactly this signature (see prism_rust_obs_trampoline).
// prism_host_shim.h 声明的 C 链接入口；裸指针参数重解释为内部基于 QString
// 的回调类型。Rust trampoline 传入的正是该签名（见 prism_rust_obs_trampoline）。
extern "C" void prism_obs_set_listener(
        void (*callback)(int, const char *, const char *, const char *,
                         const char *, int, const char *)) {
    g_obs_callback.store(reinterpret_cast<ObsCallback>(callback),
                         std::memory_order_relaxed);
    prism::obs::setListener([](const prism::obs::Message &message) {
        dispatchObsMessage(message);
    });
    prism::obs::install();
}

QStringList prism_host_obs_take_collected_warnings() {
    return prism::obs::takeCollectedWarnings();
}

QString prism_host_obs_diagnostic_snapshot() {
    return prism::obs::diagnosticSnapshot();
}