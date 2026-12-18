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

// ==================== Panic frame capture panic 帧捕获 ====================

// Windows returns zero on purpose: x64 MSVC omits frame pointers and no
// full CFI walk is available here, so panic frames stay empty rather than
// pretending precision. The minidump carries the authoritative stack; the
// event text keeps payload, location and thread identity either way.
// POSIX keeps the classic frame-pointer walk. Capacity is caller-bounded.
// Windows 刻意返回零：x64 MSVC 无帧指针且此处没有完整 CFI 遍历，故 panic 帧
// 留空而不假装精确。minidump 携带权威栈；事件文本无论如何保留 payload、位置
// 与线程身份。POSIX 保留惯例帧指针遍历。容量由调用方限定。
extern "C" int prism_capture_panic_frames(void **frames, int capacity) {
    if (frames == nullptr || capacity <= 0)
        return 0;
#if defined(_WIN32)
    // Scan the stack region for plausible code addresses instead of asking
    // for one: the MSVC intrinsic is a pure builtin whose declared form is
    // unusable here, and inline asm does not compile under clang-cl either.
    // Best effort by design - the minidump carries the authoritative stack.
    // 扫描栈区域寻找可信的代码地址而非索取单个：MSVC 内建是纯内建且其声明形态在
    // 此处不可用，内联汇编在 clang-cl 下也不编译。设计上尽力而为——minidump
    // 携带权威栈。
    MEMORY_BASIC_INFORMATION region{};
    if (VirtualQuery(&_probeAnchor, &region, sizeof(region)) == 0)
        return 0;
    const auto limit = reinterpret_cast<long long>(region.BaseAddress)
            + static_cast<long long>(region.RegionSize)
            - static_cast<long long>(capacity)
                      * static_cast<long long>(sizeof(void *))
            - static_cast<long long>(sizeof(unsigned long long));
    unsigned long long cursor = reinterpret_cast<unsigned long long>(&region);
    int written = 0;
    while (cursor < static_cast<unsigned long long>(limit)
            && written < capacity) {
        const auto candidate =
                *reinterpret_cast<unsigned long long *>(cursor);
        MEMORY_BASIC_INFORMATION probe{};
        if (candidate != 0
                && VirtualQuery(reinterpret_cast<void *>(candidate), &probe,
                                sizeof(probe)) != 0
                && probe.State == MEM_COMMIT
                && !(probe.Protect & (PAGE_NOACCESS | PAGE_GUARD))) {
            frames[written++] = reinterpret_cast<void *>(candidate);
        }
        cursor += sizeof(void *);
    }
    return written;
#else
    // The classic frame-pointer walk; both gcc and clang accept this asm.
    // 惯例帧指针遍历；gcc 与 clang 都接受这段汇编。
    void **frame = nullptr;
    __asm__ volatile("mov %0, %%rbp" : "=r"(frame));
    int written = 0;
    while (written < capacity && frame != nullptr
            && reinterpret_cast<unsigned long long>(frame)
                 > reinterpret_cast<unsigned long long>(&frame)) {
        void *next = *frame;
        if (next == nullptr)
            break;
        frames[written++] = frame[1];
        frame = next;
    }
    return written;
#endif
}
// Raw C ABI entry for the Rust panic hook: cxx cannot express unit pointers,
// so the facade crosses through this extern "C" overload.
// Rust panic hook 用的裸 C ABI 入口：cxx 无法表达单位指针，门面经此
// extern "C" 重载跨越。
extern "C" void prism_host_capture_panic_event_and_abort(
        const char *text, size_t text_len, void *const *frames, int frame_count) {
    const QString textValue = QString::fromUtf8(text, static_cast<qsizetype>(text_len));
    prism::crash::capturePanicEventAndAbort(textValue, const_cast<void **>(frames),
                                            frame_count);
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