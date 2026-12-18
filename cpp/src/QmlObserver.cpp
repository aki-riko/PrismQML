// coding: utf-8
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// PrismQML C++ 宿主 - QmlObserver 实现 (镜像 Python core/logger.py 的
// _create_qt_message_handler / install_qt_message_handler)。
#include "prism/QmlObserver.h"

#include "prism/Logger.h"

#include <QCoreApplication>
#include <QDateTime>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QSysInfo>
#include <QThread>

#include <deque>
#include <mutex>

namespace prism {
namespace obs {

namespace {

// Mirrors Python's constants 镜像 Python 常量。
constexpr int kContextTextLimit = 240;
constexpr size_t kBreadcrumbCapacity = 32;
constexpr size_t kBreadcrumbReplayLimit = 12;
constexpr size_t kCollectedWarningCapacity = 32;
const QStringList kBreadcrumbPrefixes = {
        QStringLiteral("[懒加载诊断]"), QStringLiteral("[启动剖析]")};
// Known transient platform noise 已知瞬态平台噪声。
const QString kIgnoredCategory = QStringLiteral("qt.qpa.mime");
const QString kIgnoredMessage = QStringLiteral("Retrying to obtain clipboard.");

std::mutex g_mutex;
Listener g_listener;
bool g_installed = false;
long long g_startEpochMs = 0;
std::deque<QString> g_breadcrumbs;
std::deque<QString> g_collectedWarnings;
qint64 g_breadcrumbVersion = 0;
qint64 g_replayedVersion = -1;

// QMessageLogContext stores its fields as char pointers; nullptr/empty map
// to Python's "<unknown>" placeholder.
// QMessageLogContext 的字段是 char 指针；nullptr/空映射为 Python 的
// "<unknown>" 占位符。
QString shortenContextValue(const char *value) {
    const QString source = value != nullptr ? QString::fromUtf8(value) : QString();
    QString text = source.isEmpty() ? QStringLiteral("<unknown>") : source;
    text.replace(QLatin1Char('\0'), QStringLiteral("\\0"));
    if (text.size() <= kContextTextLimit)
        return text;
    return text.left(kContextTextLimit) + QStringLiteral("...");
}

QString contextText(const QMessageLogContext &ctx) {
    return QStringLiteral("[QtContext] category=%1 file=%2 line=%3 function=%4")
            .arg(shortenContextValue(ctx.category),
                 shortenContextValue(ctx.file),
                 QString::number(ctx.line),
                 shortenContextValue(ctx.function));
}

QString tagForCategory(const QMessageLogContext &ctx) {
    const QString category = ctx.category != nullptr
            ? QString::fromLatin1(ctx.category).toLower()
            : QStringLiteral("qml");
    if (category == QLatin1String("js"))
        return QStringLiteral("QML:JS");
    if (category == QLatin1String("qml") || category == QLatin1String("default"))
        return QStringLiteral("QML");
    return QStringLiteral("QML:%1").arg(category.toUpper());
}

// Detect a QML warning that contains only its source location, mirroring
// Python's _is_qt_source_location_only_message.
// 识别只含源码位置的 QML 警告，镜像 Python 的
// _is_qt_source_location_only_message。
bool isSourceLocationOnly(const QMessageLogContext &ctx, const QString &message) {
    if (ctx.file == nullptr || ctx.file[0] == '\0' || ctx.line <= 0)
        return false;
    const QString prefix =
            QStringLiteral("%1:%2:").arg(QString::fromLatin1(ctx.file)).arg(ctx.line);
    if (!message.startsWith(prefix))
        return false;
    const QString rest = message.mid(prefix.size());
    const int separator = rest.indexOf(QLatin1Char(':'));
    if (separator <= 0)
        return false;
    const QString column = rest.left(separator);
    for (const QChar c : column) {
        if (!c.isDigit())
            return false;
    }
    return rest.mid(separator + 1).trimmed().isEmpty();
}

int mappedSeverity(QtMsgType type) {
    switch (type) {
        case QtDebugMsg:    return static_cast<int>(Severity::Debug);
        case QtInfoMsg:     return static_cast<int>(Severity::Info);
        case QtWarningMsg:  return static_cast<int>(Severity::Warning);
        case QtCriticalMsg: return static_cast<int>(Severity::Error);
        case QtFatalMsg:    return static_cast<int>(Severity::Error);
    }
    return static_cast<int>(Severity::Info);
}

void logAtSeverity(int severity, const QString &tag, const QString &message) {
    switch (static_cast<Severity>(severity)) {
        case Severity::Debug:   log::debug(message, tag); break;
        case Severity::Info:    log::info(message, tag); break;
        case Severity::Warning: log::warning(message, tag); break;
        case Severity::Error:   log::error(message, tag); break;
    }
}

long long currentEpochMs() {
    return QDateTime::currentMSecsSinceEpoch();
}

// The previously installed handler is chained: installing this observer
// must not silence Qt's own debug/assert output that downstream tools may
// rely on (observed: abort() diagnostics vanished once the observer took
// over the single global slot).
// 链式保留先前的处理器：安装本观测器不得静默下游工具可能依赖的 Qt 自身
// 调试/断言输出（实测：观测器接管唯一全局槽后 abort() 的诊断消失）。
QtMessageHandler g_previousHandler = nullptr;

void qtMessageHandler(QtMsgType type, const QMessageLogContext &ctx,
                      const QString &message) {
    // unique_lock: the listener dispatch below releases the lock early.
    // unique_lock：下方 listener 派发会提前释放锁。
    std::unique_lock<std::mutex> guard(g_mutex);
    const QString stripped = message.trimmed();
    if (stripped.isEmpty())
        return;
    const QString category = ctx.category != nullptr
            ? QString::fromLatin1(ctx.category).toLower() : QString();
    if (category == kIgnoredCategory && stripped == kIgnoredMessage)
        return;
    if (isSourceLocationOnly(ctx, stripped))
        return;
    const int severity = mappedSeverity(type);
    const QString tag = tagForCategory(ctx);

    bool breadcrumbHit = false;
    for (const QString &prefix : kBreadcrumbPrefixes) {
        if (stripped.startsWith(prefix)) {
            breadcrumbHit = true;
            break;
        }
    }
    if (breadcrumbHit) {
        g_breadcrumbs.push_back(stripped);
        while (g_breadcrumbs.size() > kBreadcrumbCapacity)
            g_breadcrumbs.pop_front();
        ++g_breadcrumbVersion;
    }

    QString rendered = stripped;
    if (severity >= static_cast<int>(Severity::Warning)) {
        rendered += QLatin1Char(' ');
        rendered += contextText(ctx);
        g_collectedWarnings.push_back(rendered);
        while (g_collectedWarnings.size() > kCollectedWarningCapacity)
            g_collectedWarnings.pop_front();
    }

    Message out;
    out.severity = static_cast<Severity>(severity);
    out.tag = tag;
    out.message = rendered;
    out.category = category;
    out.file = ctx.file != nullptr ? QString::fromLatin1(ctx.file) : QString();
    out.line = ctx.line;
    out.function = ctx.function != nullptr ? QString::fromLatin1(ctx.function)
                                           : QString();
    // Dispatch without holding g_mutex: the Rust listener callback may call
    // back into the public API (takeCollectedWarnings/diagnosticSnapshot),
    // which re-acquires the same non-recursive mutex and would otherwise
    // deadlock the message handler (observed as an instant 0xE0000008 exit
    // inside console.warn during QML load).
    // 派发时不持 g_mutex：Rust listener 回调可能调用公开 API
    // （takeCollectedWarnings/diagnosticSnapshot），后者重入同一非递归互斥
    // 量，否则消息处理器会死锁（实测：QML 加载期间 console.warn 立即以
    // 0xE0000008 退出）。
    const Listener listenerCopy = g_listener;
    guard.unlock();
    if (listenerCopy)
        listenerCopy(out);
    guard.lock();

    logAtSeverity(severity, tag, rendered);

    // Replay recent breadcrumbs as DEBUG after every Warning+ once per
    // breadcrumb change, mirroring Python's QML诊断回放 block.
    // 每条面包屑变化后的首个 Warning+ 之后以 DEBUG 回放最近面包屑，
    // 镜像 Python 的 QML诊断回放 块。
    if (severity >= static_cast<int>(Severity::Warning) && !g_breadcrumbs.empty() &&
        g_replayedVersion != g_breadcrumbVersion) {
        const qsizetype count = qMin<qsizetype>(
                static_cast<qsizetype>(g_breadcrumbs.size()),
                static_cast<qsizetype>(kBreadcrumbReplayLimit));
        const auto begin = g_breadcrumbs.end() - count;
        for (qsizetype position = 0; position < count; ++position) {
            logAtSeverity(static_cast<int>(Severity::Debug),
                          QStringLiteral("QML:BREADCRUMB"),
                          QStringLiteral("[QML诊断回放 %1/%2] %3")
                                  .arg(position + 1)
                                  .arg(count)
                                  .arg(*(begin + position)));
        }
        g_replayedVersion = g_breadcrumbVersion;
    }
    if (g_previousHandler != nullptr)
        g_previousHandler(type, ctx, message);
}

}  // namespace

bool install() {
    std::lock_guard<std::mutex> guard(g_mutex);
    if (g_installed) {
        log::warning(QStringLiteral("[QmlObserver] 已安装，忽略重复调用"),
                     QStringLiteral("Logger"));
        return true;
    }
    g_startEpochMs = currentEpochMs();
    g_previousHandler = qInstallMessageHandler(qtMessageHandler);
    g_installed = true;
    return true;
}

void setListener(Listener listener) {
    std::lock_guard<std::mutex> guard(g_mutex);
    g_listener = std::move(listener);
}

QStringList takeCollectedWarnings() {
    std::lock_guard<std::mutex> guard(g_mutex);
    QStringList warnings;
    warnings.reserve(static_cast<int>(g_collectedWarnings.size()));
    for (const QString &warning : g_collectedWarnings)
        warnings.append(warning);
    g_collectedWarnings.clear();
    return warnings;
}

QString diagnosticSnapshot() {
    std::lock_guard<std::mutex> guard(g_mutex);
    QJsonObject root;
    root.insert(QStringLiteral("schema"), 1);
    root.insert(QStringLiteral("app"), QCoreApplication::applicationName());
    root.insert(QStringLiteral("app_version"),
               QCoreApplication::applicationVersion());
    root.insert(QStringLiteral("log_level"),
               static_cast<int>(prism::log::resolveLevel()));
    root.insert(QStringLiteral("observer_installed"), g_installed);
    QJsonArray warnings;
    for (const QString &warning : g_collectedWarnings)
        warnings.append(warning);
    root.insert(QStringLiteral("collected_warnings"), warnings);
    QJsonArray breadcrumbs;
    for (const QString &breadcrumb : g_breadcrumbs)
        breadcrumbs.append(breadcrumb);
    root.insert(QStringLiteral("breadcrumbs"), breadcrumbs);
    root.insert(QStringLiteral("uptime_ms"), g_startEpochMs > 0
            ? currentEpochMs() - g_startEpochMs : 0LL);
    QJsonObject platform;
    platform.insert(QStringLiteral("os"), QSysInfo::prettyProductName());
    platform.insert(QStringLiteral("cpu"), QSysInfo::currentCpuArchitecture());
    root.insert(QStringLiteral("platform"), platform);
    // Intentionally absent: environment values and filesystem paths. The
    // snapshot stays free of user data beyond the message/breadcrumb text
    // itself; only level names, counts and the platform name are exposed.
    // 有意不含：环境变量值与文件路径。快照除消息/面包屑文本本身外不带用户
    // 数据；仅暴露级别名、计数与平台名。
    root.insert(QStringLiteral("snapshot_scope"), QStringLiteral("levels_counts_platform"));
    return QString::fromUtf8(
            QJsonDocument(root).toJson(QJsonDocument::Indented));
}

}  // namespace obs
}  // namespace prism