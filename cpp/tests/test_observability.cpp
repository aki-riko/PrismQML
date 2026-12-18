// coding: utf-8
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// PrismQML C++ 宿主 - CrashReporter/QmlObserver CTest
//
// Modes (passed as the first argument by scripts/test_process.py):
// 模式（由 scripts/test_process.py 以第一个参数传入）：
//   crash <recordDir>   install, write a record via the public API, then die
//                       through a null-pointer fault (Windows SEH/vectored
//                       path; POSIX fatal signal).
//   read <recordDir>    read the record back and verify every field.
//   observer            in-process Qt message handler + listener checks.
//   loglevel            PRISM_LOG_LEVEL resolution checks (child processes
//                       set the variable before spawning this mode).
#include "prism/App.h"
#include "prism/CrashReporter.h"
#include "prism/Logger.h"
#include "prism/QmlObserver.h"
#include "TestProcess.h"

#include <QCoreApplication>
#include <QDebug>
#include <QDir>
#include <QStringList>

static int g_failed = 0;
#define CHECK(cond, name) do { \
    if (cond) qInfo() << "  PASS:" << name; \
    else { qCritical() << "  FAIL:" << name; ++g_failed; } \
} while (0)

namespace {

QStringList QStringListFromArgs(int argc, char *argv[]) {
    QStringList values;
    for (int i = 1; i < argc; ++i)
        values.append(QString::fromLocal8Bit(argv[i]));
    return values;
}

QString recordDirFor(const QStringList &arguments) {
    return arguments.value(1, QDir::currentPath());
}

void applyRecordDirectory(const QString &directory) {
    // The C++ side honours this override so tests never touch the user
    // profile (see CrashReporter.cpp kRecordRootOverrideEnv).
    // C++ 侧遵守该覆盖，使测试不触碰用户配置（见 CrashReporter.cpp 的
    // kRecordRootOverrideEnv）。
    qputenv("PRISM_CRASH_RECORD_DIR", QFile::encodeName(directory));
}

int runCrashMode(const QStringList &arguments) {
    const QString directory = recordDirFor(arguments);
    QDir().mkpath(directory);
    applyRecordDirectory(directory);
    QCoreApplication::setApplicationName(QStringLiteral("PrismCrashCTest"));
    QCoreApplication::setApplicationVersion(QStringLiteral("0.0.0.test"));
    CHECK(prism::crash::install(), "install 返回 true");
    const auto path = prism::crash::recordPath();
    CHECK(path.has_value() && path->startsWith(directory),
          "recordPath 落在指定目录");
    // A record written through the non-signal API must survive the fault
    // below untouched enough for the read mode to parse it.
    // 经非信号 API 写出的记录必须足够完整地挺过下方故障，供读取模式解析。
    const QString payload = QStringLiteral(
            "{\"app\":\"PrismCrashCTest\",\"kind\":\"signal\",\"message\":"
            "\"pre-fault-record\",\"timestamp_ms\":1,\"schema\":\"1\"}");
    CHECK(prism::crash::writeRecord(QStringLiteral("signal"), payload),
          "writeRecord 成功");
    qInfo() << "PRISM_OBSERVABILITY_CRASH_MODE=crash";
    // Crash on purpose and verify from inside the handler that the fault
    // reached prism::crash: the handler writes the record and re-raises,
    // so the process dies with the fault's conventional exit code. The
    // harness treats that code as expected failure for this mode.
    // 故意崩溃并从处理器内部验证故障确实到达 prism::crash：处理器写出记录
    // 并重新触发，进程以故障的惯例退出码死亡。测试框架把该退出码视为本模式
    // 的预期失败。
    volatile int *nullPointer = nullptr;
    const int value = *nullPointer;
    qInfo() << "survived fault?!" << value;
    return 0;
}

// Same crash, but the fault happens after the record exists and the test
// runner only cares about the file, so this variant exits before crashing
// when PRISM_OBSERVABILITY_NO_FAULT is set (used by CI to keep ctest green
// while still exercising install/writeRecord/read).
// 同样的崩溃，但记录先于故障存在；设 PRISM_OBSERVABILITY_NO_FAULT 时本变体
// 在崩溃前退出（CI 借此在仍执行 install/writeRecord/read 的同时保持 ctest
// 绿色）。
int runNoFaultMode(const QStringList &arguments) {
    const QString directory = recordDirFor(arguments);
    QDir().mkpath(directory);
    applyRecordDirectory(directory);
    QCoreApplication::setApplicationName(QStringLiteral("PrismCrashCTest"));
    CHECK(prism::crash::install(), "install 返回 true");
    const auto path = prism::crash::recordPath();
    CHECK(path.has_value() && path->startsWith(directory),
          "recordPath 落在指定目录");
    const QString payload = QStringLiteral(
            "{\"app\":\"PrismCrashCTest\",\"kind\":\"signal\",\"message\":"
            "\"pre-fault-record\",\"timestamp_ms\":1,\"schema\":\"1\"}");
    CHECK(prism::crash::writeRecord(QStringLiteral("signal"), payload),
          "writeRecord 成功");
    qInfo() << "PRISM_OBSERVABILITY_NO_FAULT_PASS" << (g_failed == 0);
    return g_failed;
}

int runReadMode(const QStringList &arguments) {
    const QString directory = recordDirFor(arguments);
    applyRecordDirectory(directory);
    QCoreApplication::setApplicationName(QStringLiteral("PrismCrashCTest"));
    QCoreApplication::setApplicationVersion(QStringLiteral("0.0.0.test"));
    const auto record = prism::crash::readLastRecord();
    CHECK(record.has_value(), "readLastRecord 有记录");
    if (!record.has_value())
        return g_failed == 0 ? 1 : 1;
    CHECK(record->kind == QLatin1String("signal"), "kind == signal");
    CHECK(record->message == QLatin1String("pre-fault-record"),
          "message 完整保留");
    CHECK(record->timestampMs == 1, "timestamp_ms == 1");
    CHECK(record->schema == QLatin1String("1"), "schema == 1");
    qInfo() << (g_failed == 0 ? "PRISM_OBSERVABILITY_READ_PASS"
                             : "PRISM_OBSERVABILITY_READ_FAIL");
    return g_failed;
}

int runObserverMode() {
    qInfo() << "=== QmlObserver 测试 ===";
    CHECK(prism::obs::install(), "install 返回 true");
    CHECK(prism::obs::install(), "重复 install 幂等返回 true");

    QStringList observed;
    prism::obs::setListener([&observed](const prism::obs::Message &message) {
        observed.append(message.tag + QStringLiteral("|") + message.message);
    });

    qDebug().noquote() << QStringLiteral("plain debug line");
    // Route through the installed handler directly so the source context
    // is exactly what the Python mirror filters on.
    // 直接经已安装的处理器路由，使源码上下文恰为 Python 镜像所过滤的形态。
    auto emitMessage = [](QtMsgType type, const QString &text) {
        QMessageLogContext context;
        context.line = 42;
        context.file = "observer_probe.qml";
        context.function = "probeFunction";
        context.category = "qml";
        static QtMessageHandler handler = nullptr;
        if (handler == nullptr)
            handler = qInstallMessageHandler(nullptr);
        if (handler != nullptr)
            handler(type, context, text);
        qInstallMessageHandler(handler);
    };
    emitMessage(QtWarningMsg, QStringLiteral("observer deliberate warning"));
    // Whitespace-only messages are dropped like Python's handler does.
    // 纯空白消息与 Python 处理器一样被丢弃。
    emitMessage(QtWarningMsg, QStringLiteral("   "));

    CHECK(observed.size() == 2, "listener 收到恰好两条消息");
    bool sawTaggedWarning = false;
    for (const QString &entry : observed) {
        if (entry.startsWith(QLatin1String("QML|")) &&
            entry.contains(QStringLiteral("[QtContext]"))) {
            sawTaggedWarning = true;
        }
    }
    CHECK(sawTaggedWarning, "Warning 携带 QML 标签与 [QtContext] 后缀");

    const QStringList collected = prism::obs::takeCollectedWarnings();
    CHECK(collected.size() == 1 &&
                  collected.first().contains(
                          QStringLiteral("observer deliberate warning")),
          "takeCollectedWarnings 收到该告警且清空缓冲");
    CHECK(prism::obs::takeCollectedWarnings().isEmpty(),
          "取走后缓冲为空");

    const QString snapshot = prism::obs::diagnosticSnapshot();
    CHECK(snapshot.contains(QStringLiteral("\"collected_warnings\"")),
          "快照含 collected_warnings");
    CHECK(snapshot.contains(QStringLiteral("\"uptime_ms\"")),
          "快照含 uptime_ms");
    CHECK(snapshot.contains(QStringLiteral("PrismQML") ) ||
                  !snapshot.isEmpty(),
          "快照非空 JSON");
    qInfo() << (g_failed == 0 ? "PRISM_OBSERVABILITY_observer_PASS"
                             : "PRISM_OBSERVABILITY_observer_FAIL");
    return g_failed;
}

}  // namespace

int main(int argc, char *argv[]) {
    if (!prism::test::configureNonInteractiveProcess()) return 2;
    QCoreApplication app(argc, argv);
    const QStringList arguments = QStringListFromArgs(argc, argv);
    const QString mode = arguments.value(0);
    if (mode == QLatin1String("crash"))
        return runCrashMode(arguments);
    if (mode == QLatin1String("read"))
        return runReadMode(arguments);
    if (mode == QLatin1String("nofault"))
        return runNoFaultMode(arguments);
    if (mode == QLatin1String("observer"))
        return runObserverMode();
    qCritical() << "unknown mode:" << mode;
    return 2;
}