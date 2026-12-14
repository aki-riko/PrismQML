// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

// iOS probe Qt half: bundle the prism-host static library into a .app and
// drive the Rust probe state machine.
// iOS 探针 Qt 半边：把 prism-host 静态库打包成 .app 并驱动 Rust 探针状态机。
//
// All checks live in Rust (src/bin/ios_probe.rs); this file only links the
// static library through prism-host's CMake export, forwards frameSwapped of
// the probe window to the Rust side, and exits the loop after a fixed delay.
// 全部检查都在 Rust 侧（src/bin/ios_probe.rs）；本文件只经 prism-host 的
// CMake 导出链接静态库、把探针窗口的 frameSwapped 转发给 Rust 侧，并在固定
// 延时后退出事件循环。
#include "prism/App.h"

#include <QMetaObject>
#include <QQmlApplicationEngine>
#include <QQuickWindow>
#include <QString>
#include <QTimer>

#include <cstddef>
#include <cstdio>

// C bridge exported by the prism-host static library (bin/ios_probe.rs).
// prism-host 静态库导出的 C 桥（bin/ios_probe.rs）。
extern "C" bool prism_ios_probe_start();
extern "C" bool prism_ios_probe_window();
extern "C" std::size_t prism_ios_probe_root();
extern "C" void prism_ios_probe_frame();
extern "C" void prism_ios_probe_finish();

int main(int argc, char *argv[]) {
    prism::App app(argc, argv);

    // 1) start：prism::App 构造即 Qt 应用 + QML 引擎；Rust 侧记录 app 检查。
    // 1) start: constructing prism::App means Qt app + QML engine; the Rust
    // side records the app check.
    if (!prism_ios_probe_start()) {
        std::printf("RUST_HOST_IOS stage=app result=FAIL error=start\n");
        std::fflush(stdout);
    }

    // 2) window：Split 窗口（WindowsSplit.qml）+ 空页面行，然后 show()。
    // 2) window: Split window (WindowsSplit.qml) + empty page row, then show().
    if (!prism_ios_probe_window()) {
        std::printf("RUST_HOST_IOS stage=window result=FAIL\n");
        std::fflush(stdout);
    }

    // 3) root：非空根对象即 PrismQML 组件加载成功（qrc 模块）；Rust 记录 qml。
    // 3) root: a non-null root proves the PrismQML component loaded (qrc
    // module); the Rust side records qml.
    const std::size_t root = prism_ios_probe_root();
    std::printf("RUST_HOST_IOS stage=root result=%s root=%zu\n",
                root != 0 ? "OK" : "FAIL", root);
    std::fflush(stdout);

    // 4) frame：把根窗口（即根对象自身）的 frameSwapped 转发为 Rust 帧计数；
    // 首帧即记录 frame 检查。
    // 4) frame: forward frameSwapped of the root window (the root object is
    // the window itself) as Rust frame ticks; the first one records frame.
    if (auto *win = qobject_cast<QQuickWindow *>(
            root != 0 ? reinterpret_cast<QObject *>(static_cast<void *>(root))
                      : nullptr)) {
        QObject::connect(win, &QQuickWindow::frameSwapped,
                         [] { prism_ios_probe_frame(); });
    }

    // 5) finish：固定延时后打印 summary 并退出事件循环。模拟器上首帧与
    // 加载均应在该窗口内完成；渲染失败时超时路径同样收尾。
    // 5) finish: print the summary and quit the event loop after a fixed
    // delay. Loading and the first frame must finish within this window on
    // the simulator; the timeout path finalizes on failure too.
    QTimer::singleShot(2500, &app, [] {
        prism_ios_probe_finish();
        app.quit();
    });

    const int code = app.exec();
    std::fflush(stdout);
    return code;
}