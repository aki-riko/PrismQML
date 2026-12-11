// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

#include "prism_host_shim.h"

#include <QDebug>

// The real self-check lives in selfcheck.cpp and is only compiled with the
// `selfcheck` feature; this stub keeps the cxx bridge linkable by default.
// 真正的自检在 selfcheck.cpp，只在 `selfcheck` feature 下编译；本 stub 保证
// 默认构建仍能链接 cxx bridge。
int prism_host_run_selfcheck(prism::App &, prism::Window &, int, int,
                             const QString &, const QString &, bool) {
    qCritical("prism-host: selfcheck feature is not enabled; "
              "prism_host_run_selfcheck is unavailable");
    return 1;
}

void prism_host_callback_hit(int, int) {}

int prism_host_warning_count() { return 0; }
