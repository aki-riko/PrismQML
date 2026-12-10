// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

#include "consumer_factory.h"

#include "prism-host/examples/basic.cxxqt.h"

#include <cstddef>

std::size_t consumer_backend_new() {
    return reinterpret_cast<std::size_t>(new ConsumerBackend());
}
