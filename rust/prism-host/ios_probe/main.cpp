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
#include <QMetaObject>
#include <QQmlApplicationEngine>
#include <QQuickWindow>
#include <QString>
#include <QTimer>

#include <cstddef>
#include <cstdint>
#include <cstdio>

// C bridge exported by the prism-host static library (src/ios_probe.rs)。
// 旧版曾声明 namespace prism_host { quit/exec }，但 Rust 侧从未导出该
// C++ 符号（CI 证据：Undefined symbols prism_host::exec/quit）——
// 现全部经 #[no_mangle] extern "C" 导出，逐个对应。
// C bridge exported by the prism-host static library (src/ios_probe.rs).
// The old namespace prism_host { quit/exec } declaration named C++ symbols
// the Rust side never exported (CI evidence: Undefined symbols
// prism_host::exec/quit) — everything now crosses as #[no_mangle]
// extern "C" symbols, one per line below.
extern "C" bool prism_ios_probe_start();
extern "C" bool prism_ios_probe_window();
extern "C" std::size_t prism_ios_probe_root();
extern "C" void prism_ios_probe_frame();
extern "C" void prism_ios_probe_finish();
extern "C" int prism_ios_probe_exec();
extern "C" void prism_ios_probe_quit();

int main(int argc, char *argv[]) {
    // Rust 侧探针的 prism::App 即 QApplication（shim 以固定 argv 构造），
    // 本文件不再另建 prism::App：双 App 会触发 C++ 的 s_instance qFatal。
    // 参数未用：argv 由 Rust 侧固定提供。
    // The Rust-side probe's prism::App IS the QApplication (the shim
    // constructs it with fixed argv); this file must not create another one —
    // two Apps trip the C++ s_instance qFatal. argc/argv stay unused: the
    // Rust side supplies them.
    (void) argc;
    (void) argv;

    // 1) start：Rust 侧探针的 prism::App（shim 以固定 argv 构造）即 Qt 应用
    // + QML 引擎；Rust 侧记录 app 检查。
    // 1) start: the Rust-side probe's prism::App (the shim constructs it with
    // fixed argv) IS the Qt app + QML engine; the Rust side records the app
    // check.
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
            root != 0 ? reinterpret_cast<QObject *>(static_cast<std::uintptr_t>(root))
                      : nullptr)) {
        // context 对象必须是 win：frameSwapped 在 threaded render loop
        // 下由渲染线程发出（CI 证据 run 49760225852 的二次 App 构造
        // 疑似此因），带 context 后信号自动走 queued 连接回 GUI 线程。
        // The context object must be win: frameSwapped is emitted on the
        // render thread under the threaded render loop (CI evidence run
        // 49760225852's second App construction suspected this); with a
        // context the connection auto-queues back to the GUI thread.
        QObject::connect(win, &QQuickWindow::frameSwapped, win,
                         [] { prism_ios_probe_frame(); });
    }

    // 5) finish：固定延时后打印 summary 并退出事件循环。模拟器上首帧与
    // 加载均应在该窗口内完成；渲染失败时超时路径同样收尾。事件循环属
    // Rust 侧探针的 prism::App（shim 内部持有），退出经 prism_ios_probe_quit。
    // 5) finish: print the summary and quit the event loop after a fixed
    // delay. Loading and the first frame must finish within this window on
    // the simulator; the timeout path finalizes on failure too. The event
    // loop belongs to the Rust-side probe's prism::App (held by the shim);
    // quitting goes through prism_ios_probe_quit.
    QTimer::singleShot(2500, [] {
        prism_ios_probe_finish();
        prism_ios_probe_quit();
    });

    // Rust 侧 App::exec 即 QApplication::exec；退出码经 C 桥回传。
    // The Rust-side App::exec IS QApplication::exec; the exit code crosses
    // the C bridge.
    const int code = static_cast<int>(prism_ios_probe_exec());
    std::fflush(stdout);
    return code;
}