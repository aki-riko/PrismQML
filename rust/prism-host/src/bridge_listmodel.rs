// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Third cxx-qt bridge carrying the generic Rust-driven list model: C++
//! entry points plus the `ListModelCallback` extern "Rust" half. Same
//! standalone form as `bridge_root.rs`; its C++ TU includes
//! `list_model_backend.h`, which also supplies the declarations for the
//! free-function entries below.
//! 第三个 cxx-qt 桥接，承载通用 Rust 驱动列表模型：C++ 入口加
//! `ListModelCallback` 的 extern "Rust" 半边。与 `bridge_root.rs` 同为独立
//! 形态；其 C++ 翻译单元包含 `list_model_backend.h`，同时为下列自由函数条目
//! 提供声明。

use crate::listmodel::ListModelCallback;

#[cxx_qt::bridge]
pub(crate) mod ffi {
    unsafe extern "C++" {
        include!("list_model_backend.h");
        // Kind codes: 0 null, 1 bool, 2 i32, 3 f64, 4 string.
        // kind 编码：0 空、1 布尔、2 i32、3 f64、4 串。
        fn prism_list_model_new(callback: Box<ListModelCallback>) -> usize;
        #[cfg(feature = "selfcheck")]
        fn prism_list_model_destroy(handle: usize);
        unsafe fn prism_list_model_insert_row(
            handle: usize,
            row: usize,
            kinds: Vec<i32>,
            payloads: Vec<String>,
        );
        unsafe fn prism_list_model_remove_row(handle: usize, row: usize);
        unsafe fn prism_list_model_set_cell(
            handle: usize,
            row: usize,
            column: usize,
            kind: i32,
            payload: String,
        );
        unsafe fn prism_list_model_reset_rows(
            handle: usize,
            row_count: usize,
            kinds: Vec<i32>,
            payloads: Vec<String>,
        );
        fn prism_list_model_row_count(handle: usize) -> usize;
        unsafe fn prism_list_model_cell(
            handle: usize,
            row: usize,
            column: usize,
            kind: *mut i32,
            payload: *mut String,
        );
    }

    extern "Rust" {
        // Callbacks; each guards its closure with catch_unwind. 各自 catch_unwind 守护。
        type ListModelCallback;
        fn lm_role_names(self: &ListModelCallback) -> Vec<String>;
        fn lm_row_count(self: &ListModelCallback) -> usize;
        fn lm_cell(
            self: &ListModelCallback,
            row: usize,
            column: usize,
            kind: &mut i32,
            payload: &mut String,
        );
        fn lm_insert_row(
            self: &ListModelCallback,
            row: usize,
            kinds: &Vec<i32>,
            payloads: &Vec<String>,
        );
        fn lm_remove_row(self: &ListModelCallback, row: usize);
        fn lm_set_cell(
            self: &ListModelCallback,
            row: usize,
            column: usize,
            kind: i32,
            payload: &str,
        );
        fn lm_reset_rows(
            self: &ListModelCallback,
            row_count: usize,
            kinds: &Vec<i32>,
            payloads: &Vec<String>,
        );
    }
}
