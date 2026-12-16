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
    // Split on newlines and write each line under the same tag: multi-line
    // messages (e.g. the page-load failure followed by its reason) were
    // collapsed into one logcat entry, hiding the reason line (CI run
    // 49780639019).
    // 按换行拆开、逐行用同一 tag 写入：多行消息（如"页面加载失败"后跟
    // 具体原因）曾被压成一条 logcat 条目，原因行因此不可见（CI run
    // 49780639019）。
    const auto lines = msg.split(QLatin1Char('\n'), Qt::SkipEmptyParts);
    for (const QString &line : lines)
        __android_log_print(priority, "PrismQML", "%s", qPrintable(line));
}

// Qt's Android plugin dlsym's the literal "main" (qtbase v6.10.3
// androidjnimain.cpp:411/414, called at :468); a differently named entry
// is never found. The previous prism_host_android_main name meant dlsym
// returned null and the plugin aborted before reaching it (CI run
// 49764969455: SIGSEGV rip=0 on the Qt main-loop thread).
// Qt Android 插件 dlsym 的字面符号是 "main"（qtbase v6.10.3
// androidjnimain.cpp:411/414，:468 调用）；别名入口永远找不到。之前的
// prism_host_android_main 名字使 dlsym 返回 null、插件在到达它之前就中止
// （CI run 49764969455：Qt main-loop 线程 SIGSEGV rip=0）。
extern "C" int main(int argc, char *argv[])
{
    qInstallMessageHandler(prismAndroidMessageHandler);
    (void)argv;  // The probe only needs the process name (argv[0]).
    // 探针只需进程名（argv[0]）。
    __android_log_print(ANDROID_LOG_INFO, "RUST_HOST_ANDROID",
                        "entry argc=%d", argc);
    return prism_app_main();
}