// coding: utf-8
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// PrismQML C++ Windows A/B 更新槽规则测试 (镜像 python/core/update_slots.py 合同)。

#include <QCoreApplication>
#include <QDir>
#include <QElapsedTimer>
#include <QFile>
#include <QTemporaryDir>
#include <QThread>
#include <QUuid>

#define private public
#include "prism/Updater.h"
#undef private
#include "UpdateSlots_p.h"

#include "TestProcess.h"

static int g_failed = 0;
#define CHECK(cond, name) do { \
    if (cond) qInfo() << "  PASS:" << name; \
    else { qCritical() << "  FAIL:" << name; std::fprintf(stderr, "FAIL: %s\n", name); ++g_failed; } \
} while (0)

using namespace prism;

namespace {

QString slotExecutable(const QString &root, const QString &slot) {
    return QDir(root).filePath(QStringLiteral("slot-%1/prism-app.exe")
                                   .arg(slot.toLower()));
}

void writeLaunchSlot(const QString &root, const QString &value,
                     bool utf16 = false) {
    QFile file(QDir(root).filePath(QStringLiteral("prism-update-slot.ini")));
    CHECK(file.open(QIODevice::WriteOnly), "state file opens");
    const QByteArray body =
        QStringLiteral("[Slots]\nLaunchSlot=%1\n")
            .arg(value)
            .toUtf8();
    if (utf16) {
        // Write UTF-16LE with a leading BOM by hand: the reader under test
        // detects the BOM and decodes 16-bit units, so only the byte layout
        // matters here.
        // 手工写出带前导 BOM 的 UTF-16LE：被测读取方按 BOM 识别并解码 16 位
        // 单元，因此这里只需字节布局正确。
        QByteArray wide;
        wide.append('\xff');
        wide.append('\xfe');
        for (char character : body) {
            const auto unit = static_cast<quint16>(static_cast<quint8>(character));
            wide.append(static_cast<char>(unit & 0xff));
            wide.append(static_cast<char>(unit >> 8));
        }
        (void) file.write(wide);
    } else {
        (void) file.write(body);
    }
    file.close();
}

struct LaunchRecord {
    QString path;
    QStringList arguments;
};

// Test launcher recording its call instead of running ShellExecuteW.
// 记录调用而不运行 ShellExecuteW 的测试启动器。
LaunchRecord g_lastLaunch;
bool testLauncher(const QString &path, const QStringList &args) {
    g_lastLaunch = {path, args};
    return true;
}

void testPureRules() {
    const QTemporaryDir dir;
    CHECK(dir.isValid(), "temp dir valid");
    const QString root = dir.path();
    const QString exeA = slotExecutable(root, "a");
    QDir().mkpath(QFileInfo(exeA).absolutePath());
    {
        QFile file(exeA);
        CHECK(file.open(QIODevice::WriteOnly), "slot-a executable created");
        (void) file.write("x");
        file.close();
    }

    // currentUpdateSlot reads the parent directory name.
    // currentUpdateSlot 读取父目录名。
    CHECK(update_slots::currentUpdateSlot(exeA) == QLatin1String("A"),
          "currentUpdateSlot reads slot-a");
    CHECK(update_slots::updateRoot(exeA) == QDir(root).absolutePath(),
          "updateRoot is two levels up");
    CHECK(update_slots::slotStatePath(exeA) ==
              QDir(root).filePath(QStringLiteral("prism-update-slot.ini")),
          "slotStatePath names the ini");
    // An executable outside any slot yields empty everywhere.
    // 不在任何槽内的可执行文件各规则一律返回空。
    const QString loose = QDir(root).filePath(QStringLiteral("app.exe"));
    CHECK(update_slots::currentUpdateSlot(loose).isEmpty(),
          "loose executable has no slot");
    CHECK(update_slots::updateRoot(loose).isEmpty(), "loose executable no root");
    CHECK(update_slots::executableForSlot(QStringLiteral("B"), loose).isEmpty(),
          "executableForSlot without root is empty");

    // executableForSlot builds slot-b/<name> under the shared root.
    // executableForSlot 在共享根下构造 slot-b/<名称>。
    CHECK(update_slots::executableForSlot(QStringLiteral("b"), exeA) ==
              slotExecutable(root, "b"),
          "executableForSlot maps to the opposite slot");

    // oppositeSlot / normalizeSlot.
    CHECK(update_slots::oppositeSlot(QStringLiteral("a")) ==
              QLatin1String("B"),
          "oppositeSlot a->B");
    CHECK(update_slots::normalizeSlot(QStringLiteral(" b ")) ==
              QLatin1String("B"),
          "normalizeSlot trims and uppercases");
    CHECK(update_slots::normalizeSlot(QStringLiteral("C")).isEmpty(),
          "normalizeSlot rejects unknown slots");

    // readLaunchSlot parses the installer-written ini (UTF-8 and UTF-16 BOM).
    // readLaunchSlot 解析安装器写入的 ini（UTF-8 与带 BOM 的 UTF-16）。
    writeLaunchSlot(root, QStringLiteral("B"));
    CHECK(update_slots::readLaunchSlot(exeA) == QLatin1String("B"),
          "readLaunchSlot parses utf-8 ini");
    writeLaunchSlot(root, QStringLiteral("A"), /*utf16=*/true);
    CHECK(update_slots::readLaunchSlot(exeA) == QLatin1String("A"),
          "readLaunchSlot parses utf-16 BOM ini");
    {
        QFile garbage(QDir(root).filePath(QStringLiteral("prism-update-slot.ini")));
        (void) garbage.open(QIODevice::WriteOnly);
        (void) garbage.write("not an ini at all");
        garbage.close();
        CHECK(update_slots::readLaunchSlot(exeA).isEmpty(),
              "readLaunchSlot ignores malformed content");
    }
    QFile::remove(QDir(root).filePath(QStringLiteral("prism-update-slot.ini")));
    CHECK(update_slots::readLaunchSlot(exeA).isEmpty(),
          "readLaunchSlot without state file is empty");
}

void testStagingRules() {
    const QTemporaryDir dir;
    CHECK(dir.isValid(), "staging temp dir valid");
    const QString root = dir.path();
    const QString exeA = slotExecutable(root, "a");
    QDir().mkpath(QFileInfo(exeA).absolutePath());
    {
        QFile file(exeA);
        (void) file.open(QIODevice::WriteOnly);
        (void) file.write("x");
        file.close();
    }
    const QString installer = QDir(root).filePath(QStringLiteral("setup.exe"));
    {
        QFile file(installer);
        (void) file.open(QIODevice::WriteOnly);
        (void) file.write("x");
        file.close();
    }

    // A missing installer is rejected before anything launches.
    // 安装包缺失时在任何启动前被拒绝。
    {
        update_slots::Preparation preparation;
        g_lastLaunch = {};
        CHECK(!preparation.stage(QDir(root).filePath(QStringLiteral("no.exe")),
                                 QString(), exeA),
              "stage rejects a missing installer");
        CHECK(g_lastLaunch.path.isEmpty(), "missing installer never launches");
    }

#ifndef Q_OS_WIN
    // Non-Windows platforms reject staging with a warning (Python parity).
    // 非 Windows 平台告警并拒绝暂存（与 Python 一致）。
    {
        update_slots::Preparation preparation;
        CHECK(!preparation.stage(installer, QString(), exeA),
              "non-windows stage always fails");
    }
#else
    // Staging from an executable outside a slot warns and fails.
    // 位于槽外的可执行文件告警并失败。
    {
        update_slots::Preparation preparation;
        const QString loose = QDir(root).filePath(QStringLiteral("app.exe"));
        CHECK(!preparation.stage(installer, QString(), loose),
              "stage outside slot fails");
    }

    // A successful stage launches the installer once with the current slot
    // appended (any caller-supplied /PRISMCURRENTSLOT= replaced), then reports
    // finished once the state file flips to the target slot and its
    // executable exists.
    // 成功暂存启动安装包一次并附上当前槽参数（替换调用方给的
    // /PRISMCURRENTSLOT=），随后在状态文件翻到目标槽且其可执行文件存在后报告完成。
    {
        update_slots::Preparation preparation;
        preparation.setUpdaterLaunch(&testLauncher);
        int finishedHits = 0;
        QObject::connect(&preparation, &update_slots::Preparation::finished,
                         [&]() { ++finishedHits; });
        g_lastLaunch = {};
        CHECK(preparation.stage(installer, QStringLiteral("/S /PRISMCURRENTSLOT=X /QUIET"),
                                exeA),
              "stage launches from slot-a");
        CHECK(g_lastLaunch.path == installer, "installer launched by path");
        CHECK(g_lastLaunch.arguments ==
                  (QStringList{QStringLiteral("/S"), QStringLiteral("/QUIET"),
                               QStringLiteral("/PRISMCURRENTSLOT=A")}),
              "stage replaces PRISMCURRENTSLOT and appends current slot");

        // Not ready yet: no finished signal while polling continues.
        // 尚未就绪：轮询期间不发出完成信号。
        QElapsedTimer timer;
        timer.start();
        while (finishedHits == 0 && timer.elapsed() < 2000) {
            QCoreApplication::processEvents(QEventLoop::AllEvents, 50);
            QThread::msleep(20);
        }
        CHECK(finishedHits == 0, "no finished signal before state flips");

        // Flip the state file and create the target executable.
        // 翻转状态文件并创建目标槽可执行文件。
        const QString exeB = slotExecutable(root, "b");
        QDir().mkpath(QFileInfo(exeB).absolutePath());
        QFile exeFile(exeB);
        (void) exeFile.open(QIODevice::WriteOnly);
        (void) exeFile.write("y");
        exeFile.close();
        writeLaunchSlot(root, QStringLiteral("B"));
        QElapsedTimer waitTimer;
        waitTimer.start();
        while (finishedHits == 0 && waitTimer.elapsed() < 3000) {
            QCoreApplication::processEvents(QEventLoop::AllEvents, 50);
            QThread::msleep(20);
        }
        CHECK(finishedHits == 1, "finished fires once the target slot is ready");

        // Re-staging after success is refused (mirrors Python's guard).
        // 成功后再次暂存被拒绝（镜像 Python 的守卫）。
        CHECK(!preparation.stage(installer, QString(), exeA),
              "re-stage after success fails");
    }
#endif
}

void testUpdaterStrategyWiring() {
    Updater updater(QStringLiteral("owner/name"), QStringLiteral("1.0.0"));
    CHECK(updater.installStrategy() == QLatin1String("in_place"),
          "default strategy is in_place");
    updater.setInstallStrategy(QStringLiteral("dual_slot"));
    CHECK(updater.installStrategy() == QLatin1String("dual_slot"),
          "setInstallStrategy accepts dual_slot");
    CHECK(updater.m_slotPreparation != nullptr,
          "dual_slot creates the preparation observer");
    updater.setInstallStrategy(QStringLiteral("nonsense"));
    CHECK(updater.installStrategy() == QLatin1String("in_place"),
          "invalid strategy falls back to in_place");
    CHECK(updater.m_slotPreparation == nullptr,
          "fallback clears the observer");
    CHECK(validateInstallStrategy(QStringLiteral("DUAL_SLOT")) == false,
          "validateInstallStrategy is case sensitive like Python");
    CHECK(validateInstallStrategy(QStringLiteral("in_place")),
          "validateInstallStrategy accepts in_place");
}

} // namespace

int main(int argc, char *argv[]) {
    if (!prism::test::configureNonInteractiveProcess())
        return 2;
    QCoreApplication app(argc, argv);
    testPureRules();
    testStagingRules();
    testUpdaterStrategyWiring();
    qInfo() << (g_failed == 0 ? "ALL PASSED" : "FAILED") << g_failed;
    return g_failed == 0 ? 0 : 1;
}