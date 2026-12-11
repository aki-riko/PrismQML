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

#include <memory>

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
