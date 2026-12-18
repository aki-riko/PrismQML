// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Third cxx bridge carrying the crash-reporting and observation surface
//! (`prism::crash` / `prism::obs` facades declared in prism_host_shim.h).
//! Split from `bridge.rs` / `bridge_root.rs` so every bridge module stays
//! well under the 700-line limit; it also keeps stage-4 declarations from
//! colliding with parallel stages editing the same files.
//! 第三个 cxx 桥接，承载崩溃上报与观测面（prism_host_shim.h 中声明的
//! prism::crash / prism::obs 门面）。从 bridge.rs / bridge_root.rs 拆出，使
//! 每个桥接模块远低于 700 行上限；同时避免阶段 4 的声明与并行阶段编辑的
//! 同一批文件冲突。
//!
//! The record read/write/listener surface uses plain extern "C" declarations
//! outside the bridge (same pattern as bridge_root's host_probe_ffi): cxx
//! cannot express struct or list-returning entries there, and free-function
//! bindings from extern "Rust" blocks fail in this crate's codegen.
//! 记录的读/写与 listener 面使用 bridge 之外的纯 extern "C" 声明（与
//! bridge_root 的 host_probe_ffi 同模式）：cxx 无法在其中表达结构体或列表
//! 返回条目，且本 crate 的代码生成不支持 extern "Rust" 块的自由函数绑定。

use std::ffi::c_char;

/// Caller-provided output buffers for `prism_host_crash_read_last`; string
/// fields are NUL-terminated UTF-8, list fields receive malloc'd strings.
/// Mirrors the struct in prism_host_shim.h verbatim.
/// `prism_host_crash_read_last` 的调用方输出缓冲；字符串字段为 NUL 结尾
/// UTF-8，列表字段收到 malloc 字符串。逐字镜像 prism_host_shim.h 的结构体。
#[repr(C)]
pub(crate) struct PrismCrashRecordOut {
    pub kind: *mut c_char,
    pub kind_cap: usize,
    pub message: *mut c_char,
    pub message_cap: usize,
    pub location: *mut c_char,
    pub location_cap: usize,
    pub app: *mut c_char,
    pub app_cap: usize,
    pub app_version: *mut c_char,
    pub app_version_cap: usize,
    pub thread_name: *mut c_char,
    pub thread_name_cap: usize,
    pub timestamp_iso: *mut c_char,
    pub timestamp_iso_cap: usize,
    pub backtrace_out: *mut *mut c_char,
    pub backtrace_len: *mut usize,
    pub qml_warnings_out: *mut *mut c_char,
    pub qml_warnings_len: *mut usize,
    pub signal_number: *mut i32,
    pub signal_code: *mut i32,
    pub exception_code: *mut i64,
    pub address: *mut i64,
    pub pid: *mut i64,
    pub tid: *mut i64,
    pub timestamp_ms: *mut i64,
    pub uptime_ms: *mut i64,
}

/// Plain C ABI surface over the shim facades.
/// shim 门面上的纯 C ABI 面。
pub(crate) mod raw_ffi {
    pub(crate) use super::PrismCrashRecordOut;
    use std::ffi::c_char;

    extern "C" {
        /// Store the Rust listener trampoline and install prism::obs.
        /// 存储 Rust listener trampoline 并安装 prism::obs。
        pub(crate) fn prism_obs_set_listener(callback: usize);
        /// Fill `out` from the last crash record; false when none exists.
        /// 用上次崩溃记录填充 `out`；不存在时为 false。
        pub(crate) fn prism_host_crash_read_last(
            out: *mut PrismCrashRecordOut,
        ) -> bool;
        /// Free a string produced by the record reader.
        /// 释放记录读取器产出的字符串。
        pub(crate) fn prism_host_free_string(text: *mut c_char);
        /// Write a pre-formatted JSON crash record (raw UTF-8 overload used
        /// by the panic hook).
        /// 写入预格式化的 JSON 崩溃记录（panic hook 使用的裸 UTF-8 重载）。
        pub(crate) fn prism_host_crash_write_record(
            kind: *const c_char,
            json_text: *const c_char,
        ) -> bool;
    }
}

#[cxx::bridge]
pub(crate) mod ffi_obs {
    unsafe extern "C++" {
        include!("prism_host_shim.h");

        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;

        fn prism_crash_install(
            max_reports: i32,
            max_age_days: i32,
            max_size_mb: i64,
        ) -> bool;
        #[rust_name = "crash_record_path"]
        fn prism_host_crash_record_path() -> QString;
        #[rust_name = "obs_collect_for_record"]
        fn prism_host_obs_collect_for_record() -> QString;
        #[rust_name = "obs_take_collected_warnings"]
        fn prism_host_obs_take_collected_warnings() -> QStringList;
        #[rust_name = "obs_diagnostic_snapshot"]
        fn prism_host_obs_diagnostic_snapshot() -> QString;
        #[rust_name = "log_resolve_level"]
        fn prism_host_log_resolve_level() -> i32;
        // Distinct rust_name avoids a second same-named wrapper symbol in
        // this module's translation unit (cxx bridges emit one symbol per
        // declared function name).
        // 不同的 rust_name 避免本模块翻译单元出现第二个同名包装符号（每个
        // cxx 桥接按声明函数名各发一个符号）。
        #[rust_name = "obs_set_log_level"]
        fn prism_log_set_level(level: i32);
    }
}