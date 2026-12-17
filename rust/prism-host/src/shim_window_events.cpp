// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

// Window event callbacks bridged from Rust. Split from prism_host_shim.cpp so
// each file stays well under the 700-line limit.
// 从 Rust 桥接到 Window 的事件回调。从 prism_host_shim.cpp 拆出，保证单文件
// 远低于 700 行上限。

#include "prism_host_shim.h"

#include "prism-host/src/bridge.cxxqt.h"

#include "prism/Window.h"

#include <QImage>
#include <QQuickWindow>
#include <memory>

// Grab the window's rendered scene and save it as an image file, mirroring
// the C++ gallery's PRISM_GRAB branch (cpp/gallery/main.cpp:126-138:
// qobject_cast<QQuickWindow *>(w.rootObject()) -> grabWindow() -> save).
// false only when the root is not a QQuickWindow; otherwise the C++ gallery
// prints its marker line even when the saved image turns out to be null, so
// the return value only distinguishes "no QQuickWindow root".
// 抓取窗口渲染场景并存为图片文件，镜像 C++ 画廊 PRISM_GRAB 分支
// （cpp/gallery/main.cpp:126-138：qobject_cast<QQuickWindow *>(w.rootObject())
// → grabWindow() → save）。仅根对象不是 QQuickWindow 返回 false；其余情况
// C++ 画廊即便存下空图片也打印标记行，故返回值只区分"根不是 QQuickWindow"。
bool prism_window_grab_save(prism::Window &window, const QString &path) {
    QObject *root = window.rootObject();
    auto *quickWindow = qobject_cast<QQuickWindow *>(root);
    if (!quickWindow)
        return false;
    quickWindow->grabWindow().save(path);
    return true;
}

bool prism_window_set_current_page_callback(
    prism::Window &window, rust::Box<CurrentPageChangedCallback> callback) {
    // std::function requires a copyable callable; the shared_ptr keeps the
    // move-only rust::Box alive and drops it with the last copy.
    // std::function 要求可拷贝的 callable；shared_ptr 持有 move-only 的
    // rust::Box，并在最后一个副本析构时释放它。
    auto holder = std::make_shared<rust::Box<CurrentPageChangedCallback>>(
        std::move(callback));
    window.onCurrentPageChanged(
        [holder](int index) { (*holder)->call(index); });
    return true;
}
