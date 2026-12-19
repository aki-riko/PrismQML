// coding: utf-8
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// PrismQML C++ 宿主 - Windows A/B 更新槽解析实现
// 镜像 python/core/update_slots.py
#include "UpdateSlots_p.h"

#include <QDir>
#include <QElapsedTimer>
#include <QFile>
#include <QFileInfo>
#include <QLoggingCategory>
#include <QProcess>
#include <QStringList>
#include <QThread>
#include <QTimer>

#ifdef Q_OS_WIN
#  ifndef WIN32_LEAN_AND_MEAN
#    define WIN32_LEAN_AND_MEAN
#  endif
#  include <windows.h>
#  include <shellapi.h>
#endif

namespace prism {
namespace update_slots {

Q_LOGGING_CATEGORY(lcUpdateSlots, "prism.updateslots", QtWarningMsg);

// ==================== Pure rules 纯规则 ====================

QString normalizeSlot(QString value) {
    value = value.trimmed().toUpper();
    return (value == QLatin1String("A") || value == QLatin1String("B")) ? value
                                                                        : QString();
}

static QString resolveExecutablePath(const QString &executablePath) {
    // Mirrors Python's Path(executable or sys.executable).resolve(strict=False):
    // an empty argument falls back to the running executable. Callers pass
    // argv[0], so the path is already concrete here; an empty string stays
    // empty and every rule below returns empty for it.
    // 镜像 Python 的 Path(executable or sys.executable).resolve(strict=False)：
    // 空参数本应回退到当前运行的可执行文件；调用方传入 argv[0]，路径在此已具体，
    // 空字符串保持为空，下方各规则对其一律返回空。
    return executablePath.isEmpty()
               ? QString()
               : QFileInfo(executablePath).absoluteFilePath();
}

// The directory containing one absolute file path. QFileInfo::absolutePath
// understands both separators, which Windows backslash paths require.
// 一个绝对文件路径所在目录。QFileInfo::absolutePath 同时理解两种分隔符，
// Windows 反斜杠路径需要它。
static QString parentDirectory(const QString &filePath) {
    return QFileInfo(filePath).absolutePath();
}

QString currentUpdateSlot(const QString &executablePath) {
    const QFileInfo info(resolveExecutablePath(executablePath));
    // QDir::dirName handles both separators, so Windows backslash paths work.
    // QDir::dirName 同时处理两种分隔符，Windows 反斜杠路径因此可用。
    QString slot = QDir(info.absolutePath()).dirName();
    if (slot.startsWith(QStringLiteral("slot-"), Qt::CaseInsensitive))
        slot.remove(0, 5);
    else
        slot.clear();
    return normalizeSlot(slot);
}

QString updateRoot(const QString &executablePath) {
    const QString slot = currentUpdateSlot(executablePath);
    if (slot.isEmpty())
        return QString();
    // The executable sits inside slot-a/slot-b; the shared root is two levels
    // up (mirrors Python's path.parent.parent).
    // 可执行文件位于 slot-a/slot-b 内；共享根在两级之上（镜像 Python 的
    // path.parent.parent）。
    const QString slotDirectory = parentDirectory(resolveExecutablePath(executablePath));
    return parentDirectory(slotDirectory);
}

QString slotStatePath(const QString &executablePath) {
    const QString root = updateRoot(executablePath);
    return root.isEmpty() ? QString()
                          : QDir(root).filePath(QString::fromLatin1(kSlotStateFilename));
}

QString executableForSlot(const QString &slot, const QString &executablePath) {
    const QString normalized = normalizeSlot(slot);
    const QString root = updateRoot(executablePath);
    if (normalized.isEmpty() || root.isEmpty())
        return QString();
    const QString relative = QStringLiteral("slot-%1/%2")
                                 .arg(normalized.toLower(),
                                      QFileInfo(resolveExecutablePath(executablePath))
                                          .fileName());
    return QDir(root).filePath(relative);
}

QString oppositeSlot(const QString &slot) {
    const QString normalized = normalizeSlot(slot);
    if (normalized == QLatin1String("A"))
        return QStringLiteral("B");
    return normalized == QLatin1String("B") ? QStringLiteral("A") : QString();
}

// Decode one bytes buffer into text, mirroring Python's read_launch_slot:
// UTF-16 when the content starts with a BOM or carries NULs in its first 32
// bytes, UTF-8 (with optional BOM) otherwise.
// 把一段字节解码为文本，镜像 Python 的 read_launch_slot：内容以 BOM 开头或前
// 32 字节含 NUL 时按 UTF-16，否则按 UTF-8（可带 BOM）。
static QString decodeSlotText(const QByteArray &raw) {
    const bool looksUtf16 =
        (raw.size() >= 2 && raw.at(0) == '\xff' && raw.at(1) == '\xfe') ||
        (raw.size() >= 2 && raw.at(0) == '\xfe' && raw.at(1) == '\xff');
    int nulScan = qMin(32, raw.size());
    bool hasNul = false;
    for (int i = 0; i < nulScan; ++i) {
        if (raw.at(i) == '\0') {
            hasNul = true;
            break;
        }
    }
    if (looksUtf16 || hasNul) {
        const QByteArray body = looksUtf16 ? raw.mid(2) : raw;
        return QString::fromUtf16(
            reinterpret_cast<const char16_t *>(body.constData()),
            static_cast<int>(body.size() / 2));
    }
    return QString::fromUtf8(raw.constData(), raw.size());
}

QString readLaunchSlot(const QString &executablePath) {
    const QString statePath = slotStatePath(executablePath);
    if (statePath.isEmpty())
        return QString();
    QFile file(statePath);
    if (!file.open(QIODevice::ReadOnly)) {
        qCWarning(lcUpdateSlots) << "[UpdaterSlots] 读取槽位状态失败:" << statePath;
        return QString();
    }
    const QByteArray raw = file.readAll();
    file.close();
    const QString text = decodeSlotText(raw);
    if (text.isEmpty())
        return QString();
    // Minimal INI section/key scan for [Slots] LaunchSlot=<value>, matching
    // configparser.get("Slots", "LaunchSlot") without a new dependency.
    // 针对 [Slots] LaunchSlot=<value> 的最小 INI 段/键扫描，对应
    // configparser.get("Slots", "LaunchSlot")，不新增依赖。
    const QStringList lines = text.split(QLatin1Char('\n'));
    bool inSlotsSection = false;
    for (const QString &line : lines) {
        const QString trimmed = line.trimmed();
        if (trimmed.startsWith(QLatin1Char('['))) {
            inSlotsSection =
                trimmed.compare(QLatin1String("[Slots]"), Qt::CaseInsensitive) == 0;
            continue;
        }
        if (!inSlotsSection)
            continue;
        const int eq = trimmed.indexOf(QLatin1Char('='));
        if (eq <= 0)
            continue;
        const QString key = trimmed.left(eq).trimmed();
        if (key.compare(QLatin1String("LaunchSlot"), Qt::CaseInsensitive) != 0)
            continue;
        QString value = trimmed.mid(eq + 1).trimmed();
        value.remove(QChar(QLatin1Char('"')));  // configparser 同样去引号 (configparser strips surrounding quotes too).
        return normalizeSlot(value);
    }
    return QString();
}

#ifdef Q_OS_WIN
bool startSlotExecutable(const QString &targetPath, const QStringList &arguments) {
    QProcess process;
    process.setProgram(targetPath);
    process.setArguments(arguments);
    process.setWorkingDirectory(QFileInfo(targetPath).absolutePath());
    process.setCreateProcessArgumentsModifier([](QProcess::CreateProcessArguments *args) {
        args->flags |= DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP;
        args->inheritHandles = true;  // close_fds=True
    });
    if (!process.startDetached()) {
        qCWarning(lcUpdateSlots) << "[UpdaterSlots] 启动目标槽失败:" << targetPath;
        return false;
    }
    return true;
}
#else
bool startSlotExecutable(const QString &, const QStringList &) { return false; }
#endif

bool redirectToActiveUpdateSlot(const QStringList &arguments,
                                const QString &argv0Path) {
#ifndef Q_OS_WIN
    (void)arguments;
    (void)argv0Path;
    return false;
#else
    const QString executable = argv0Path;
    const QString current = currentUpdateSlot(executable);
    const QString target = readLaunchSlot(executable);
    if (current.isEmpty() || target.isEmpty() || target == current)
        return false;
    const QString targetExecutable = executableForSlot(target, executable);
    if (targetExecutable.isEmpty() || !QFileInfo(targetExecutable).isFile()) {
        qCWarning(lcUpdateSlots) << "[UpdaterSlots] 目标槽可执行文件不存在:"
                                 << targetExecutable;
        return false;
    }
    if (!startSlotExecutable(targetExecutable, arguments))
        return false;
    qCInfo(lcUpdateSlots) << "[UpdaterSlots] 已从 slot-" << current.toLower()
                          << "切换到 slot-" << target.toLower();
    return true;
#endif
}

// ==================== Preparation observer 准备观察器 ====================

Preparation::Preparation(QObject *parent)
    : QObject(parent), m_timer(new QTimer(this)) {
    m_timer->setInterval(kPreparationPollMs);
    connect(m_timer, &QTimer::timeout, this, &Preparation::poll);
}

Preparation::~Preparation() = default;

bool Preparation::defaultLaunch(const QString &path, const QStringList &args) {
#ifdef Q_OS_WIN
    const std::wstring file = path.toStdWString();
    const std::wstring params = args.join(QLatin1Char(' ')).toStdWString();
    HINSTANCE ret = ShellExecuteW(nullptr, L"open", file.c_str(),
                                  params.empty() ? nullptr : params.c_str(),
                                  nullptr, SW_SHOWNORMAL);
    if (reinterpret_cast<INT_PTR>(ret) <= 32) {
        qCWarning(lcUpdateSlots) << "[Updater] 启动安装包失败(ShellExecute 返回"
                                 << reinterpret_cast<INT_PTR>(ret) << "):" << path;
        return false;
    }
    return true;
#elif defined(Q_OS_IOS) || defined(Q_OS_ANDROID) || defined(Q_OS_WASM)
    Q_UNUSED(path);
    Q_UNUSED(args);
    return false;
#else
    // Mirrors Python's launch_detached_installer fallback on POSIX.
    // 镜像 Python 在 POSIX 上回退的 launch_detached_installer。
    if (!QProcess::startDetached(path, args)) {
        qCWarning(lcUpdateSlots) << "[Updater] 启动安装包失败:" << path;
        return false;
    }
    return true;
#endif
}

bool Preparation::stage(const QString &installerPath, const QString &silentArgs,
                        const QString &executablePath) {
#ifndef Q_OS_WIN
    (void)installerPath;
    (void)silentArgs;
    (void)executablePath;
#else
    if (m_preparing || m_nextLaunchPrepared) {
        qCWarning(lcUpdateSlots) << "[Updater] 双槽更新不可重复启动或当前平台不受支持";
        return false;
    }
    if (installerPath.isEmpty() || !QFileInfo(installerPath).isFile()) {
        qCWarning(lcUpdateSlots) << "[Updater] 安装包不存在:" << installerPath;
        return false;
    }
    const QString currentSlot = currentUpdateSlot(executablePath);
    const QString targetSlot = oppositeSlot(currentSlot);
    if (currentSlot.isEmpty() || targetSlot.isEmpty()) {
        qCWarning(lcUpdateSlots) << "[Updater] 当前可执行文件不在 slot-a/slot-b 中";
        return false;
    }
    // Split silent args and replace any caller-supplied /PRISMCURRENTSLOT=
    // with the current slot, mirroring Python's _installer_arguments.
    // 拆分静默参数并把调用方提供的 /PRISMCURRENTSLOT= 替换为当前槽，镜像
    // Python 的 _installer_arguments。
    QStringList arguments;
    const QString trimmed = silentArgs.trimmed();
    if (!trimmed.isEmpty()) {
        for (const QString &argument :
             trimmed.split(QLatin1Char(' '), Qt::SkipEmptyParts)) {
            if (!argument.toUpper().startsWith(QLatin1String("/PRISMCURRENTSLOT=")))
                arguments << argument;
        }
    }
    arguments << QStringLiteral("/PRISMCURRENTSLOT=%1").arg(currentSlot);
    if (!m_launcher(installerPath, arguments))
        return false;
    m_preparing = true;
    m_targetSlot = targetSlot;
    m_executablePath = executablePath;
    m_clock.restart();
    m_timer->start();
    qCInfo(lcUpdateSlots) << "[Updater] 已在后台准备 slot-" << targetSlot.toLower()
                          << ",当前进程继续运行";
    return true;
#endif
    // Non-Windows platforms have no A/B slots (mirrors Python's stage guard).
    // 非 Windows 平台没有 A/B 槽（镜像 Python 的 stage 守卫）。
    return false;
}

void Preparation::poll() {
#ifndef Q_OS_WIN
    m_timer->stop();
    return;
#else
    if (!m_preparing) {
        m_timer->stop();
        return;
    }
    const QString targetExecutable =
        executableForSlot(m_targetSlot, m_executablePath);
    const bool ready = readLaunchSlot(m_executablePath) == m_targetSlot &&
                       !targetExecutable.isEmpty() &&
                       QFileInfo(targetExecutable).isFile();
    if (ready) {
        m_preparing = false;
        m_nextLaunchPrepared = true;
        m_timer->stop();
        qCInfo(lcUpdateSlots) << "[Updater] 双槽安装完成,下次启动将切换到新版";
        emit finished();
    } else if (m_clock.elapsed() >= kPreparationTimeoutMs) {
        m_preparing = false;
        m_timer->stop();
        qCWarning(lcUpdateSlots) << "[Updater] 双槽安装等待超时";
        emit failed(QStringLiteral("后台安装未在规定时间内完成"));
    }
#endif
}

}  // namespace update_slots
}  // namespace prism