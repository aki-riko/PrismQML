// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

fn main() {
    let builder = cxx_qt_build::CxxQtBuilder::new()
        .qt_module("Qml")
        .qt_module("Quick")
        .file("src/lib.rs");

    // The probe shim is plain C++ (no Q_OBJECT), so it is compiled through
    // `cc` directly instead of going through moc.
    // 探针 shim 是纯 C++（无 Q_OBJECT），直接经 cc 编译，不走 moc。
    let builder = unsafe {
        builder.cc_builder(|cc| {
            cc.include("src");
            // Source files carry UTF-8 Chinese comments; without /utf-8 MSVC
            // reads them as the ANSI code page and can swallow the following
            // line as part of a comment.
            // 源文件含 UTF-8 中文注释；不加 /utf-8 时 MSVC 会按 ANSI 代码页
            // 解析，可能把下一行吞进注释里。
            cc.flag_if_supported("/utf-8");
            cc.file("src/prism_context_shim.cpp");
        })
    };

    builder.build();
}
