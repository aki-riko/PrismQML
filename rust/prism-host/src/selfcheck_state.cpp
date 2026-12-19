// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

// Self-check counters and message handler. Split from selfcheck.cpp to keep
// each file under 700 lines; behavior is unchanged.
// 自检计数器与消息处理器。从 selfcheck.cpp 拆出以保证单文件不超过 700 行；
// 行为不变。

#include "selfcheck_state.h"

#include <QDir>
#include <QFile>
#include <QMutex>
#include <QMutexLocker>
#include <QString>
#include <QTextStream>
#include <QtGlobal>

#include <cstdio>
#include <cstddef>

std::atomic<int> g_warningCount = 0;
std::atomic<int> g_deviceLostCount = 0;
int g_bottomHits = 0;
int g_captionHits = 0;
int g_currentPageHits = 0;
int g_currentPageIndex = -1;
int g_closingIgnoreHits = 0;
int g_closingAllowHits = 0;
int g_pauseHits = 0;
int g_resumeHits = 0;
int g_trayActivatedHits = 0;
int g_trayMessageClickedHits = 0;
int g_trayActionHits = 0;
int g_trayAboutToShowHits = 0;

namespace {

QtMessageHandler g_previousHandler = nullptr;
QMutex g_warningLogMutex;
QString g_warningLogPath;
int g_warningSeq = 0;
int g_warningPhase = 0;

const char *warningPhaseName(int phase) {
    switch (phase) {
    case 0:
        return "before_selfcheck_done";
    case 1:
        return "after_selfcheck_ok";
    case 2:
        return "app_drop";
    default:
        return "unknown";
    }
}

const char *warningTypeName(QtMsgType type) {
    switch (type) {
    case QtDebugMsg:
        return "debug";
    case QtInfoMsg:
        return "info";
    case QtWarningMsg:
        return "warning";
    case QtCriticalMsg:
        return "critical";
    case QtFatalMsg:
        return "fatal";
    }
    return "unknown";
}

void appendWarningLog(QtMsgType type, const QMessageLogContext &context,
                      const QString &message) {
    QMutexLocker locker(&g_warningLogMutex);
    if (g_warningLogPath.isEmpty())
        return;
    QFile file(g_warningLogPath);
    if (!file.open(QIODevice::Append | QIODevice::Text))
        return;
    QTextStream out(&file);
    out << ++g_warningSeq << '\t' << warningPhaseName(g_warningPhase) << '\t'
        << warningTypeName(type) << '\t'
        << (context.category ? context.category : "") << '\t'
        << (context.file ? context.file : "") << ':' << context.line << '\t'
        << message << '\n';
}

// Narrow maintainer-approved exemption: only the macOS CoreText font-alias
// warning caused by QML passing the whole font-family chain as ONE family
// name (qquickvaluetypes.cpp:1080 -> qfont.cpp:848; macOS-only implementation
// in qcoretextfontdatabase.mm:232-278). Everything else still fails, on every
// platform. 维护者批准的窄豁免: 仅 macOS CoreText 字体别名告警, 由 QML 把
// 整条字体链当成一个族名引起; 其他告警一律照常判失败。
bool isExemptFontAliasWarning(const QMessageLogContext &context,
                              const QString &message) {
#ifdef Q_OS_MACOS
    const QByteArray category =
        context.category ? QByteArray(context.category) : QByteArray();
    return category == QByteArrayLiteral("qt.qpa.fonts")
        && message.startsWith(QLatin1String("Populating font family aliases took"))
        && message.contains(QLatin1String("Replace uses of missing font family"));
#else
    Q_UNUSED(context);
    Q_UNUSED(message);
    return false;
#endif
}

void countingMessageHandler(QtMsgType type, const QMessageLogContext &context,
                            const QString &message) {
    if (type != QtDebugMsg && type != QtInfoMsg) {
        if (isExemptFontAliasWarning(context, message)) {
            // Visible exemption: not counted, but printed with its raw text.
            // 豁免可见: 不计数, 但连同原始消息一起打印。
            std::printf("CHECK font alias warning EXEMPT "
                        "reason=macos_qml_font_family_whole_string\n");
            std::printf("EXEMPT_WARNING %s\n",
                        message.toLocal8Bit().constData());
            std::fflush(stdout);
        } else {
            ++g_warningCount;
            appendWarningLog(type, context, message);
        }
    }
    if (message.contains(QLatin1String("device lost"), Qt::CaseInsensitive) ||
        message.contains(QLatin1String("DXGI_ERROR_DEVICE_REMOVED"),
                         Qt::CaseInsensitive)) {
        ++g_deviceLostCount;
    }
    if (g_previousHandler)
        g_previousHandler(type, context, message);
    else
        std::fprintf(stderr, "%s\n", message.toLocal8Bit().constData());
}

}  // namespace

void prism_host_set_warning_log_dir(const QString &artifactDir) {
    QMutexLocker locker(&g_warningLogMutex);
    g_warningLogPath = QDir(artifactDir).filePath(QStringLiteral("warnings.log"));
    g_warningSeq = 0;
    g_warningPhase = 0;
    QFile::remove(g_warningLogPath);
}

void prism_host_set_warning_phase(int phase) {
    QMutexLocker locker(&g_warningLogMutex);
    g_warningPhase = phase;
}

void prism_host_dump_warning_log(const QString &artifactDir, int expectedCount) {
    QFile file(QDir(artifactDir).filePath(QStringLiteral("warnings.log")));
    if (!file.open(QIODevice::ReadOnly | QIODevice::Text)) {
        std::printf("WARNING_LOG_DUMP count=%d file_missing\n", expectedCount);
        std::fflush(stdout);
        return;
    }
    QTextStream in(&file);
    int printed = 0;
    while (!in.atEnd()) {
        // Print the whole record with its byte length so a runner-side
        // truncation stays visible instead of silently cutting the message.
        // 打印整条记录及其字节长度, 让 runner 侧的截断可见而不是悄悄切掉消息。
        const QString line = in.readLine();
        const QByteArray utf8 = line.toUtf8();
        std::printf("WARNING_LOG len=%zu %s\n",
                    static_cast<std::size_t>(utf8.size()),
                    utf8.constData());
        ++printed;
    }
    std::printf("WARNING_LOG_DUMP count=%d printed=%d\n", expectedCount, printed);
    std::fflush(stdout);
}

void prism_host_install_message_handler() {
    g_previousHandler = qInstallMessageHandler(countingMessageHandler);
}

void prism_host_reset_callback_counters() {
    g_bottomHits = 0;
    g_captionHits = 0;
    g_currentPageHits = 0;
    g_currentPageIndex = -1;
    g_closingIgnoreHits = 0;
    g_closingAllowHits = 0;
    g_pauseHits = 0;
    g_resumeHits = 0;
    g_trayActivatedHits = 0;
    g_trayMessageClickedHits = 0;
    g_trayActionHits = 0;
    g_trayAboutToShowHits = 0;
    g_deviceLostCount = 0;
}

int prism_host_device_lost_count() { return g_deviceLostCount.load(); }

// Called by the example's Rust callbacks; the counters are read by the checks.
// 由示例的 Rust 回调调用；计数器由各项检查读取。
void prism_host_callback_hit(int kind, int value) {
    switch (kind) {
    case 0:
        ++g_bottomHits;
        break;
    case 1:
        ++g_captionHits;
        break;
    case 2:
        ++g_closingIgnoreHits;
        break;
    case 3:
        ++g_closingAllowHits;
        break;
    case 4:
        ++g_pauseHits;
        break;
    case 5:
        ++g_resumeHits;
        break;
    case 6:
        ++g_trayActivatedHits;
        break;
    case 7:
        ++g_trayMessageClickedHits;
        break;
    case 8:
        ++g_trayActionHits;
        break;
    case 9:
        ++g_currentPageHits;
        g_currentPageIndex = value;
        break;
    case 10:
        ++g_trayAboutToShowHits;
        break;
    default:
        break;
    }
}

int prism_host_callback_count(int kind) {
    switch (kind) {
    case 0:
        return g_bottomHits;
    case 1:
        return g_captionHits;
    case 2:
        return g_closingIgnoreHits;
    case 3:
        return g_closingAllowHits;
    case 4:
        return g_pauseHits;
    case 5:
        return g_resumeHits;
    case 6:
        return g_trayActivatedHits;
    case 7:
        return g_trayMessageClickedHits;
    case 8:
        return g_trayActionHits;
    case 9:
        return g_currentPageHits;
    case 10:
        return g_trayAboutToShowHits;
    default:
        return 0;
    }
}

int prism_host_warning_count() { return g_warningCount.load(); }

void prism_host_print_graphics_backend_info(int graphicsApi) {
    // Enum values per Qt 6.10.3 qsgrendererinterface.h:16 (that header has no
    // GraphicsApiName; mapped locally). 枚举值对照 Qt 6.10.3
    // qsgrendererinterface.h:16（无 GraphicsApiName，本地映射）。
    static const char *const kGraphicsApiNames[] = {
        "unknown", "software", "openvg", "opengl", "direct3d11", "vulkan",
        "metal", "null", "direct3d12"};
    std::printf("CHECK %-28s INFO  api=%d %s (platform default)\n",
                "graphics backend (informational)", graphicsApi,
                graphicsApi >= 0 && graphicsApi <= 8
                    ? kGraphicsApiNames[graphicsApi]
                    : "other");
    std::fflush(stdout);
}
