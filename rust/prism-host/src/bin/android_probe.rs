// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Thin Android probe binary: type-checks `android_probe.rs` (the lib module
//! carrying `prism_app_main`) on every platform. Cargo builds bins from
//! src/bin, never lib-only cfg-gated modules, so this bin references the
//! module's internals explicitly; the staticlib export itself comes from
//! lib.rs's `#[cfg(target_os = "android")] mod android_probe;`.
//! 薄 Android 探针 bin：让携带 `prism_app_main` 的 lib 模块
//! `android_probe.rs` 在每个平台都过类型检查。cargo 从 src/bin 编 bin，不编
//! lib-only 的 cfg 门控模块，故本 bin 显式引用模块内部项；staticlib 的导出
//! 本体来自 lib.rs 的 `#[cfg(target_os = "android")] mod android_probe;`。

#![allow(non_snake_case)]

#[cfg(target_os = "android")]
use std::ptr;

#[cfg(not(target_os = "android"))]
fn main() {}

/// Type-check the lib module's constants and helpers. The module is
/// cfg-gated to Android, so this test block is too (the bin's own test
/// target compiles on every platform).
/// 类型检查 lib 模块的常量与助手。模块 cfg 门控到 Android，故本测试块同样
/// 门控（bin 自身的 test 目标在每个平台都编）。
#[cfg(all(test, target_os = "android"))]
mod lib_module_checks {
    #[test]
    fn probe_page_url_is_pinned() {
        assert_eq!(
            crate::android_probe::PAGE_QML_URL,
            "qrc:/qt/qml/AndroidProbePage.qml"
        );
    }

    #[test]
    fn probe_check_names_match_total() {
        let names = crate::android_probe::check_names();
        assert_eq!(names.len(), 3, "app + qml + window");
    }
}

#[cfg(all(test, target_os = "android"))]
mod entry_tests {
    #[test]
    fn entry_point_symbol_is_stable() {
        // The C++ wrapper calls this symbol by name through the cxx-qt
        // generated staticlib; keep the exact spelling.
        // C++ 包装器经 staticlib 按名字调用该符号；拼写必须精确。
        let symbol_ptr = ptr::addr_of!(crate::android_probe::prism_app_main);
        assert!(!symbol_ptr.is_null());
    }
}