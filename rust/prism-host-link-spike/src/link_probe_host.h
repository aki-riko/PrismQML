// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

#pragma once

#include <QString>
#include <cstdint>

// Run the R0.5 probe: prism::App + WindowsCore shell + Rust backend object.
// 运行 R0.5 探针：prism::App + WindowsCore 窗口壳 + Rust 后端对象。
// Returns 0 only when every acceptance check passes. 仅当全部验收项通过时返回 0。
std::int32_t run_link_probe(const QString &pagesDir, const QString &artifactDir);
