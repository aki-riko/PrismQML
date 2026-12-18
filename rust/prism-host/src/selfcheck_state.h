// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

// Shared self-check counters and the Qt message handler. Split from
// selfcheck.cpp so model checks can live in their own file.
// 自检共享计数器与 Qt 消息处理器。从 selfcheck.cpp 拆出，供模型自检文件复用。

#pragma once

#include <QString>

#include <atomic>

// Qt message handlers may run on any thread, so the two counters they touch
// are atomic; the callback counters below stay on the GUI thread.
// Qt 消息处理器可能在任何线程运行，因此它触碰的两个计数器使用原子类型；
// 下面的回调计数器仍只在 GUI 线程使用。
extern std::atomic<int> g_warningCount;
extern std::atomic<int> g_deviceLostCount;
extern int g_bottomHits;
extern int g_captionHits;
extern int g_currentPageHits;
extern int g_currentPageIndex;
extern int g_closingIgnoreHits;
extern int g_closingAllowHits;
extern int g_pauseHits;
extern int g_resumeHits;
extern int g_trayActivatedHits;
extern int g_trayMessageClickedHits;
extern int g_trayActionHits;
extern int g_trayAboutToShowHits;

void prism_host_install_message_handler();
void prism_host_reset_callback_counters();
int prism_host_device_lost_count();

// R4-C 收尾调查：把每条非 debug/info 消息追加到 <artifactDir>/warnings.log。
// R4-C wrap-up investigation: append every non-debug/info message to
// <artifactDir>/warnings.log.
void prism_host_set_warning_log_dir(const QString &artifactDir);
void prism_host_set_warning_phase(int phase);

// 阶段 0 归因：把已记录的告警原文（<artifactDir>/warnings.log）逐行打到 stdout，
// 让 CI 日志直接可见是哪项检查产生的告警。Phase-0 attribution: print the raw
// warning log lines to stdout so CI shows which check produced them.
void prism_host_dump_warning_log(const QString &artifactDir, int expectedCount);

// 非 Windows 平台的图形后端信息行（Qt 默认后端，不作断言）。非 Windows 桌面用
// Qt 默认后端（cpp/src/App.cpp），只打印不断言。Informational graphics-backend
// line for non-Windows platforms (Qt default backend; no assertion).
void prism_host_print_graphics_backend_info(int graphicsApi);
