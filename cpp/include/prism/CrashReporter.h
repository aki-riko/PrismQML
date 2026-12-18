// coding: utf-8
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// PrismQML C++ 宿主 - CrashReporter 崩溃上报器 (镜像 Python core/crash_reporter.py
// 的目录规则与限额语义; 记录格式由本库定义, 是唯一权威实现,
// Python/Rust/C++ 三宿主产出同格式记录)。
#pragma once

#include <optional>
#include <QString>
#include <QStringList>

namespace prism {
namespace crash {

// Install options 安装选项。
struct Options {
    // Cap stored records by count / age (days) / total size (MB).
    // Defaults mirror Python's DEFAULT_MAX_* constants.
    // 按份数 / 天数 / 总大小（MB）限制保留记录。默认镜像 Python 的 DEFAULT_MAX_*。
    int maxReports = 20;
    int maxAgeDays = 30;
    long long maxSizeMb = 200;
};

// One parsed crash record read back from disk 从磁盘读回的一份崩溃记录。
struct Record {
    QString schema;                 // Record schema version 记录结构版本
    QString app;                    // Application name 应用名
    QString appVersion;             // Application version 应用版本
    QString kind;                   // rust_panic|seh|signal|abort 崩溃种类
    QString message;                // Panic payload / SEH description 消息文本
    QString location;               // file:line (panic only) 源码位置（仅 panic）
    int signalNumber = 0;           // POSIX signal number (0 = n/a) POSIX 信号编号
    int signalCode = 0;             // si_code (0 = n/a) 信号代码
    long long exceptionCode = 0;    // Windows SEH exception code 异常码
    long long address = 0;          // Fault address or PC 故障地址或指令指针
    QString threadName;             // Crashing thread name 崩溃线程名
    long long pid = 0;              // Process id 进程号
    long long tid = 0;              // Thread id 线程号
    long long timestampMs = 0;      // Epoch milliseconds 纪元毫秒
    QString timestampIso;           // Local ISO-8601 timestamp 本地 ISO 时间戳
    long long uptimeMs = 0;         // Uptime in milliseconds 启动至今毫秒
    QStringList backtrace;          // Best-effort frames 尽力捕获的栈帧
    QStringList qmlWarnings;        // Collected QML warnings at crash time 崩溃时收集的告警
};

// Directory holding crash records; mirrors Python's
// QStandardPaths AppLocalDataLocation + "/crash". Empty when no writable
// location exists. 崩溃记录目录；镜像 Python 的 AppLocalDataLocation + "/crash"。
// 无可写位置时为空。
QString recordDirectory();

// Path of the single crash record file ("crash.json"); nullopt when the
// application has no distinct name. 唯一崩溃记录文件（"crash.json"）路径；
// 应用无专属名字时为 nullopt。
std::optional<QString> recordPath();

// Read back the last crash record; nullopt when absent or unreadable.
// 读回上次崩溃记录；不存在或不可读时为 nullopt。
std::optional<Record> readLastRecord();

// Write a crash record produced outside a signal handler (e.g. the Rust
// panic hook). The text must already be JSON with the documented schema.
// Returns false on invalid input or I/O failure.
// 写入信号处理器之外产生的崩溃记录（如 Rust panic hook）。文本须为符合上述
// 结构的 JSON。输入非法或 I/O 失败返回 false。
bool writeRecord(const QString &kind, const QString &jsonText);

// Install the process-wide crash handler. Explicit call only; a second call
// logs a warning and returns true (mirrors Python's idempotent install).
// Installs SetUnhandledExceptionFilter on Windows and sigaction for
// SIGSEGV/SIGBUS/SIGFPE/SIGILL/SIGABRT on POSIX (Android/iOS included).
// The handler path is async-signal-safe: raw Win32/POSIX file calls with a
// fixed stack buffer, no malloc and no locks.
// 安装进程级崩溃处理器。仅显式调用生效；重复调用告警并返回 true
// （镜像 Python 幂等安装）。Windows 装 SetUnhandledExceptionFilter，POSIX
// （含 Android/iOS）对 SIGSEGV/SIGBUS/SIGFPE/SIGILL/SIGABRT 装 sigaction。
// 处理器路径 async-signal-safe：裸 Win32/POSIX 文件调用 + 固定栈缓冲，
// 无 malloc、无锁。
bool install(const Options &options = Options());

}  // namespace crash
}  // namespace prism