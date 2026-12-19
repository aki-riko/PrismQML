// coding: utf-8
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// PrismQML C++ 宿主 - Logger 实现 (镜像 Python core/logger.py)
#include "prism/Logger.h"

#include <QDateTime>
#include <QTextStream>
#include <QtGlobal>
#include <cstdio>

namespace prism {
namespace log {

namespace {
// 引擎默认级别 INFO, 与 Python DEFAULT_LOG_LEVEL 一致 (AGENTS.md 4.7 铁律)。
// Engine default INFO, matching Python's DEFAULT_LOG_LEVEL (AGENTS.md 4.7).
Level g_level = Level::Info;

// ANSI 颜色 (镜像 Python Colors)
const char *kReset = "\033[0m";
const char *levelColor(Level lv) {
    switch (lv) {
        case Level::Debug:   return "\033[36m";  // cyan
        case Level::Info:    return "\033[32m";  // green
        case Level::Warning: return "\033[33m";  // yellow
        case Level::Error:   return "\033[31m";  // red
    }
    return "";
}
const char *levelName(Level lv) {
    switch (lv) {
        case Level::Debug:   return "DEBUG";
        case Level::Info:    return "INFO";
        case Level::Warning: return "WARN";
        case Level::Error:   return "ERROR";
    }
    return "";
}

void emitLog(Level lv, const QString &msg, const QString &tag) {
    if (static_cast<int>(lv) < static_cast<int>(g_level))
        return;
    const QString ts = QDateTime::currentDateTime().toString(QStringLiteral("HH:mm:ss"));
    const QString tagPart = tag.isEmpty() ? QString() : QStringLiteral("[%1] ").arg(tag);
    // 输出到 stderr (与 Qt 默认一致), 带颜色
    fprintf(stderr, "%s%s %-5s%s %s%s\n",
            levelColor(lv), ts.toUtf8().constData(), levelName(lv), kReset,
            (tagPart + msg).toUtf8().constData(), "");
    fflush(stderr);
}
}  // namespace

void debug(const QString &msg, const QString &tag)   { emitLog(Level::Debug, msg, tag); }
void info(const QString &msg, const QString &tag)    { emitLog(Level::Info, msg, tag); }
void warning(const QString &msg, const QString &tag) { emitLog(Level::Warning, msg, tag); }
void error(const QString &msg, const QString &tag)   { emitLog(Level::Error, msg, tag); }
void exception(const QString &msg, const QString &tag) { emitLog(Level::Error, msg, tag); }

void setLevel(Level level) { g_level = level; }

// 环境变量选择默认级别的环境变量名 (镜像 Python LOG_LEVEL_ENV)。
// Name of the environment variable selecting the default level (mirrors
// Python's LOG_LEVEL_ENV).
const char kLogLevelEnv[] = "PRISM_LOG_LEVEL";

Level resolveLevel(int explicitLevel) {
    if (explicitLevel >= 0 && explicitLevel <= static_cast<int>(Level::Error))
        return static_cast<Level>(explicitLevel);
    QByteArray raw = qgetenv(kLogLevelEnv).trimmed();
    if (raw.isEmpty())
        return Level::Info;
    const QByteArray upper = raw.toUpper();
    if (upper == "DEBUG" || upper == "0")
        return Level::Debug;
    if (upper == "INFO" || upper == "1")
        return Level::Info;
    if (upper == "WARNING" || upper == "WARN" || upper == "2")
        return Level::Warning;
    if (upper == "ERROR" || upper == "3")
        return Level::Error;
    warning(QStringLiteral("Invalid %1=%2, falling back to INFO")
                    .arg(QString::fromLatin1(kLogLevelEnv), QString::fromUtf8(raw)),
            QStringLiteral("Logger"));
    return Level::Info;
}

// Qt 消息处理: 把 QML/Qt 日志映射到统一格式 (镜像 install_qt_message_handler)
static void qtMessageHandler(QtMsgType type, const QMessageLogContext &ctx, const QString &message) {
    QString tag = QStringLiteral("Qt");
    if (ctx.category && qstrcmp(ctx.category, "default") != 0)
        tag = QString::fromUtf8(ctx.category);
    switch (type) {
        case QtDebugMsg:    debug(message, tag); break;
        case QtInfoMsg:     info(message, tag); break;
        case QtWarningMsg:  warning(message, tag); break;
        case QtCriticalMsg: error(message, tag); break;
        case QtFatalMsg:    error(message, tag); break;
    }
}

void installQtMessageHandler() {
    qInstallMessageHandler(qtMessageHandler);
}

}  // namespace log
}  // namespace prism
