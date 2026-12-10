// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

// Shared self-check counters and the Qt message handler. Split from
// selfcheck.cpp so model checks can live in their own file.
// 自检共享计数器与 Qt 消息处理器。从 selfcheck.cpp 拆出，供模型自检文件复用。

#pragma once

extern int g_warningCount;
extern int g_deviceLostCount;
extern int g_bottomHits;
extern int g_captionHits;
extern int g_closingIgnoreHits;
extern int g_closingAllowHits;
extern int g_pauseHits;
extern int g_resumeHits;
extern int g_trayActivatedHits;
extern int g_trayMessageClickedHits;
extern int g_trayActionHits;

void prism_host_install_message_handler();
void prism_host_reset_callback_counters();
int prism_host_device_lost_count();
