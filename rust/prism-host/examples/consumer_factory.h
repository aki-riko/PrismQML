// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

#pragma once

#include <cstddef>

// Create the example's downstream QObject; cxx-qt 0.10 has no Rust-side
// QObject constructor.
// 创建示例的下游 QObject；cxx-qt 0.10 没有 Rust 侧 QObject 构造入口。
std::size_t consumer_backend_new();
