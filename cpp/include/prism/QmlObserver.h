// coding: utf-8
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// PrismQML C++ 宿主 - QmlObserver Qt/QML 观测器
// (镜像 Python core/logger.py 的 install_qt_message_handler /
// _create_qt_message_handler: QtContext、过滤、面包屑与诊断快照)。
#pragma once

#include <functional>
#include <QString>
#include <QStringList>

namespace prism {
namespace obs {

// Severity of an observed Qt message 观测到的 Qt 消息严重级别。
enum class Severity { Debug = 0, Info = 1, Warning = 2, Error = 3 };

// One forwarded Qt/QML message 一条转发的 Qt/QML 消息。
struct Message {
    Severity severity;   // Mapped log level 映射后的日志级别
    QString tag;         // Project tag, e.g. QML or QML:JS 项目标签
    QString message;     // Message text with [QtContext] suffix at Warning+ 含上下文的消息文本
    QString category;    // Qt message category Qt 消息类别
    QString file;        // Source file when provided 源文件（若有）
    int line = 0;        // Source line when provided 源码行（若有）
    QString function;    // Source function when provided 源函数（若有）
};

using Listener = std::function<void(const Message &)>;

// Install the observer as the process-wide Qt message handler. Mirrors
// Python's behaviour: empty/whitespace-only messages are dropped, QML
// warnings that carry only their source location are dropped, the known
// transient clipboard-retry noise is filtered, breadcrumb-prefixed messages
// ([懒加载诊断]/[启动剖析]) accumulate in a bounded ring and replay as
// DEBUG lines after every Warning+, and Warning+ messages gain a
// "[QtContext] ..." suffix. An explicitly installed listener receives every
// forwarded message before logging. Explicit call only; a second call logs
// a warning and returns true (mirrors Python's idempotent install).
// 把观测器安装为进程级 Qt 消息处理器。镜像 Python 行为：空/纯空白消息丢弃、
// 只含源码位置的 QML 警告丢弃、已知剪贴板重试噪声过滤、面包屑前缀消息
// （[懒加载诊断]/[启动剖析]）入有界环形队列并在每条 Warning+ 后以 DEBUG 回放，
// Warning+ 消息追加 "[QtContext] ..." 后缀。显式安装的 listener 在记日志前
// 收到每条被转发的消息。仅显式调用生效；重复调用告警并返回 true
// （镜像 Python 幂等安装）。
bool install();

// Register the callback receiving every forwarded Qt message. Passing an
// empty function removes the previous callback. Callback panics propagate
// to the caller; Rust hosts wrap it with catch_unwind.
// 注册接收每条被转发消息的回调。传空函数移除既有回调。回调 panic 会传播给
// 调用方；Rust 宿主用 catch_unwind 包裹。
void setListener(Listener listener);

// Warnings collected since install(), oldest first; empties the buffer.
// 安装以来收集的警告（最旧在前），取走后清空缓冲。
QStringList takeCollectedWarnings();

// A readable JSON snapshot: app name/version, current log level, collected
// warnings, recent breadcrumbs, uptime and platform information.
// 可读 JSON 快照：应用名/版本、当前日志级别、已收集警告、最近面包屑、
// 运行时长与平台信息。
QString diagnosticSnapshot();

}  // namespace obs
}  // namespace prism