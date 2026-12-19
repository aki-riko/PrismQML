// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Typed logger facade over `prism::log`.
//! `prism::log` 的类型化日志门面。

use cxx_qt_lib::QString;


/// Log level, matching `prism::log::Level`.
/// 日志级别，与 `prism::log::Level` 对齐。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Level {
    Debug = 0,
    Info = 1,
    Warning = 2,
    Error = 3,
}

pub fn debug(message: &str, tag: &str) {
    crate::bridge_services::ffi_services::prism_log_debug(&QString::from(message), &QString::from(tag));
}

pub fn info(message: &str, tag: &str) {
    crate::bridge_services::ffi_services::prism_log_info(&QString::from(message), &QString::from(tag));
}

pub fn warning(message: &str, tag: &str) {
    crate::bridge_services::ffi_services::prism_log_warning(&QString::from(message), &QString::from(tag));
}

pub fn error(message: &str, tag: &str) {
    crate::bridge_services::ffi_services::prism_log_error(&QString::from(message), &QString::from(tag));
}

pub fn set_level(level: Level) {
    crate::bridge_services::ffi_services::prism_log_set_level(level as i32);
}
