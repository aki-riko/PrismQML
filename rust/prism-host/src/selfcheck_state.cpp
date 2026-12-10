// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

// Self-check counters and message handler. Split from selfcheck.cpp to keep
// each file under 700 lines; behavior is unchanged.
// 自检计数器与消息处理器。从 selfcheck.cpp 拆出以保证单文件不超过 700 行；
// 行为不变。

#include "selfcheck_state.h"

#include <QString>
#include <QtGlobal>

#include <cstdio>

int g_warningCount = 0;
int g_deviceLostCount = 0;
int g_bottomHits = 0;
int g_captionHits = 0;
int g_closingIgnoreHits = 0;
int g_closingAllowHits = 0;
int g_pauseHits = 0;
int g_resumeHits = 0;
int g_trayActivatedHits = 0;
int g_trayMessageClickedHits = 0;
int g_trayActionHits = 0;

namespace {

QtMessageHandler g_previousHandler = nullptr;

void countingMessageHandler(QtMsgType type, const QMessageLogContext &context,
                            const QString &message) {
    if (type != QtDebugMsg && type != QtInfoMsg)
        ++g_warningCount;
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

void prism_host_install_message_handler() {
    g_previousHandler = qInstallMessageHandler(countingMessageHandler);
}

void prism_host_reset_callback_counters() {
    g_bottomHits = 0;
    g_captionHits = 0;
    g_closingIgnoreHits = 0;
    g_closingAllowHits = 0;
    g_pauseHits = 0;
    g_resumeHits = 0;
    g_trayActivatedHits = 0;
    g_trayMessageClickedHits = 0;
    g_trayActionHits = 0;
    g_deviceLostCount = 0;
}

int prism_host_device_lost_count() { return g_deviceLostCount; }

// Called by the example's Rust callbacks; the counters are read by the checks.
// 由示例的 Rust 回调调用；计数器由各项检查读取。
void prism_host_callback_hit(int kind, int value) {
    Q_UNUSED(value);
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
    default:
        return 0;
    }
}

int prism_host_warning_count() { return g_warningCount; }
