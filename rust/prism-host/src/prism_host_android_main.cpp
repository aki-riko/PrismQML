// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

// Android entry wrapper: Java's QtActivityLoader calls into C++, which calls
// the Rust staticlib's `prism_app_main`. Qt messages are forwarded to logcat
// because a release APK discards stderr.
// Android 入口包装器：Java 的 QtActivityLoader 进入 C++，C++ 再调用 Rust
// staticlib 的 `prism_app_main`。Release APK 丢弃 stderr，因此把 Qt 消息
// 转发到 logcat。
#include <QDebug>
#include <QMessageLogContext>
#include <QString>

#include <android/log.h>

extern "C" int prism_app_main();

static void prismAndroidMessageHandler(QtMsgType type,
                                       const QMessageLogContext &,
                                       const QString &msg)
{
    int priority = ANDROID_LOG_INFO;
    switch (type) {
    case QtDebugMsg: priority = ANDROID_LOG_DEBUG; break;
    case QtInfoMsg: priority = ANDROID_LOG_INFO; break;
    case QtWarningMsg: priority = ANDROID_LOG_WARN; break;
    case QtCriticalMsg: priority = ANDROID_LOG_ERROR; break;
    case QtFatalMsg: priority = ANDROID_LOG_FATAL; break;
    }
    __android_log_print(priority, "PrismQML", "%s", qPrintable(msg));
}

extern "C" int prism_host_android_main(int argc, char *argv[])
{
    qInstallMessageHandler(prismAndroidMessageHandler);
    (void)argv;  // The probe only needs the process name (argv[0]).
    // 探针只需进程名（argv[0]）。
    __android_log_print(ANDROID_LOG_INFO, "RUST_HOST_ANDROID",
                        "entry argc=%d", argc);
    return prism_app_main();
}