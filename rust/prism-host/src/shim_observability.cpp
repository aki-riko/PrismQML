// coding: utf-8
// Copyright 2026 aki-riko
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

using Record = prism::crash::Record;

// ==================== Crash reporting 崩溃上报 ====================

bool prism_crash_install(int max_reports, int max_age_days, long long max_size_mb) {
    prism::crash::Options options;
    options.maxReports = max_reports;
    options.maxAgeDays = max_age_days;
    options.maxSizeMb = max_size_mb;
    return prism::crash::install(options);
}

namespace {

// Copy a QString into a caller buffer as NUL-terminated UTF-8 and store the
// byte count. Returns false when the buffer is too small (field stays empty).
// 把 QString 以 NUL 结尾的 UTF-8 复制进调用方缓冲并存字节数。缓冲过小返回
// false（该字段保持空）。
bool copyToBuffer(const QString &value, char *buffer, size_t capacity) {
    if (buffer == nullptr || capacity == 0)
        return value.isEmpty();
    const QByteArray utf8 = value.toUtf8();
    if (static_cast<size_t>(utf8.size()) + 1 > capacity) {
        buffer[0] = '\0';
        return false;
    }
    std::memcpy(buffer, utf8.constData(), static_cast<size_t>(utf8.size()) + 1);
    return true;
}

// Join a QStringList with newlines into a malloc'd buffer; the caller frees
// it through prism_host_free_string.
// 用换行把 QStringList 连接为 malloc 缓冲；调用方经 prism_host_free_string
// 释放。
char *joinLines(const QStringList &values, size_t *length) {
    *length = 0;
    const QString joined = values.join(QLatin1Char('\n'));
    const QByteArray utf8 = joined.toUtf8();
    char *result = static_cast<char *>(std::malloc(static_cast<size_t>(utf8.size()) + 1));
    if (result == nullptr)
        return nullptr;
    std::memcpy(result, utf8.constData(), static_cast<size_t>(utf8.size()) + 1);
    *length = static_cast<size_t>(utf8.size());
    return result;
}

}  // namespace

extern "C" bool prism_host_crash_read_last(PrismCrashRecordOut *out) {
    if (out == nullptr)
        return false;
    const auto record = prism::crash::readLastRecord();
    if (!record.has_value())
        return false;
    const Record &source = *record;
    // Always initialise every scalar so a partially failed copy cannot be
    // read as garbage.
    // 始终初始化每个标量，使部分失败的复制不会被读作垃圾值。
    if (out->signal_number != nullptr)
        *out->signal_number = source.signalNumber;
    if (out->signal_code != nullptr)
        *out->signal_code = source.signalCode;
    if (out->exception_code != nullptr)
        *out->exception_code = source.exceptionCode;
    if (out->address != nullptr)
        *out->address = source.address;
    if (out->pid != nullptr)
        *out->pid = source.pid;
    if (out->tid != nullptr)
        *out->tid = source.tid;
    if (out->timestamp_ms != nullptr)
        *out->timestamp_ms = source.timestampMs;
    if (out->uptime_ms != nullptr)
        *out->uptime_ms = source.uptimeMs;
    copyToBuffer(source.kind, out->kind, out->kind_cap);
    copyToBuffer(source.message, out->message, out->message_cap);
    copyToBuffer(source.location, out->location, out->location_cap);
    copyToBuffer(source.app, out->app, out->app_cap);
    copyToBuffer(source.appVersion, out->app_version, out->app_version_cap);
    copyToBuffer(source.threadName, out->thread_name, out->thread_name_cap);
    copyToBuffer(source.timestampIso, out->timestamp_iso, out->timestamp_iso_cap);
    if (out->backtrace_out != nullptr)
        *out->backtrace_out = joinLines(source.backtrace, out->backtrace_len);
    if (out->qml_warnings_out != nullptr)
        *out->qml_warnings_out = joinLines(source.qmlWarnings, out->qml_warnings_len);
    return true;
}

extern "C" void prism_host_free_string(char *text) {
    std::free(text);
}

bool prism_crash_write_record(const QString &kind, const QString &json_text) {
    return prism::crash::writeRecord(kind, json_text);
}

extern "C" bool prism_host_crash_write_record(const char *kind, const char *json_text) {
    if (kind == nullptr || json_text == nullptr)
        return false;
    return prism::crash::writeRecord(QString::fromUtf8(kind),
                                     QString::fromUtf8(json_text));
}

QString prism_host_crash_record_path() {
    const auto path = prism::crash::recordPath();
    return path.value_or(QString());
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

QString prism_host_obs_collect_for_record() {
    return prism::obs::takeCollectedWarnings().join(QLatin1Char('\n'));
}

QStringList prism_host_obs_take_collected_warnings() {
    return prism::obs::takeCollectedWarnings();
}

QString prism_host_obs_diagnostic_snapshot() {
    return prism::obs::diagnosticSnapshot();
}