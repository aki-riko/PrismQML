// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    CxxQtBuilder::new_qml_module(
        QmlModule::new("com.prismqml.wasm_probe").qml_file("../qml/main.qml"),
    )
    .qt_module("Qml")
    .qt_module("Quick")
    .files(["src/lib.rs"])
    .build();
}
