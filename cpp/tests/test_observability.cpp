// coding: utf-8
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// PrismQML C++ 宿主 - CrashReporter/QmlObserver CTest
//
// Modes (passed as the first argument by scripts/test_process.py):
// 模式（由 scripts/test_process.py 以第一个参数传入）：
//   read <databaseDir>  verify the database directory exists and report
//                       its file count (the dump may still be pending).
//                       The genuine fault-death path lives in the Rust
//                       integration suite (tests/observability.rs).
//   observer            in-process Qt message handler + listener checks.
// The runtime files must be staged beforehand with
// scripts/build_crash_runtime.py and PRISM_CRASH_RUNTIME_DIR exported to
// point at them.
// 运行时文件须预先经 scripts/build_crash_runtime.py 暂存，并以
// PRISM_CRASH_RUNTIME_DIR 指向它们。
#include "prism/App.h"
#include "prism/CrashReporter.h"
#include "prism/Logger.h"
#include "prism/QmlObserver.h"
#include "TestProcess.h"

#include <QCoreApplication>
#include <QDebug>
#include <QDir>
#include <QStringList>
#include <cstdio>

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

QString runtimeDirFor(const QStringList &arguments) {
    return arguments.value(1);
}

void applyRuntimeOverride(const QString &directory) {
    // Mirror Python's RUNTIME_DIR_ENV override so tests never depend on
    // the executable-side default layout (see CrashReporter.cpp).
    // 镜像 Python 的 RUNTIME_DIR_ENV 覆盖，使测试不依赖可执行文件侧默认布局
    // （见 CrashReporter.cpp）。
    qputenv("PRISM_CRASH_RUNTIME_DIR", QFile::encodeName(directory));
}

// Verify the database directory resolves and report its file count. The
// dump lands asynchronously, so zero files is reported but not failed here;
// the Rust integration suite owns the polling assertion.
// 验证数据库目录可解析并报告文件数。转储异步落盘，故此处零文件只报告不判
// 失败；轮询断言由 Rust 集成套件负责。
int runReadMode(const QStringList &arguments) {
    const QString database = arguments.value(1);
    QDir dir(database);
    CHECK(dir.exists(), "数据库目录存在");
    // Print on stdout as well: ctest harnesses read markers from stdout and
    // qInfo may be filtered before any handler is installed.
    // 同时向 stdout 打印：ctest 框架从 stdout 读标记，且任何处理器安装前
    // qInfo 可能被过滤。
    std::printf("PRISM_OBSERVABILITY_READ_DB_EXISTS=%d\n", dir.exists() ? 1 : 0);
    std::fflush(stdout);
    qInfo() << "PRISM_OBSERVABILITY_READ_FILES=" << dir.entryList(QDir::Files).size()
             << "SUBDIRS=" << dir.entryList(QDir::Dirs | QDir::NoDotAndDotDot).size();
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

    if (mode == QLatin1String("read"))
        return runReadMode(arguments);

    if (mode == QLatin1String("observer"))
        return runObserverMode();
    qCritical() << "unknown mode:" << mode;
    return 2;
}