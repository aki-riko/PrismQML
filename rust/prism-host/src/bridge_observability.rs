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
//! The listener surface uses plain extern "C" declarations outside the
//! bridge (same pattern as bridge_root's host_probe_ffi): free-function
//! bindings from extern "Rust" blocks fail in this crate's codegen. The
//! panic-event callback goes through an extern "Rust" opaque type instead -
//! that form works in this crate (see bridge.rs).
//! listener 面使用 bridge 之外的纯 extern "C" 声明（与 bridge_root 的
//! host_probe_ffi 同模式）：本 crate 的代码生成不支持 extern "Rust" 块的
//! 自由函数绑定。panic 事件回调改经 extern "Rust" 不透明类型——该形式在
//! 本 crate 可用（见 bridge.rs）。

/// Plain C ABI surface over the shim facades.
/// shim 门面上的纯 C ABI 面。
pub(crate) mod raw_ffi {
    use std::ffi::c_char;

    extern "C" {
        /// Store the Rust listener trampoline and install prism::obs.
        /// 存储 Rust listener trampoline 并安装 prism::obs。
        pub(crate) fn prism_obs_set_listener(callback: usize);
        /// True when the native crash reporter (sentry runtime) is active;
        /// the panic hook only captures events while this holds.
        /// 原生崩溃上报器（sentry 运行时）已启用时为 true；panic hook 仅在
        /// 成立时捕获事件。
        pub(crate) fn prism_crash_is_installed() -> bool;
        /// Collect caller addresses above the panic hook for best-effort
        /// symbolization in C++; returns how many were written.
        /// 收集 panic hook 之上的调用方地址供 C++ 尽力符号化；返回写入数。
        pub(crate) fn prism_capture_panic_frames(
            frames: *mut super::super::observability::PanicFrameAddress,
            capacity: i32,
        ) -> i32;        /// Capture one panic as a sentry event then abort(); raw C ABI
        /// overload of the QString facade because cxx rejects unit pointers.
        /// 把一次 panic 捕获为 sentry 事件后 abort()；QString 门面的裸 C ABI
        /// 重载，因 cxx 不接受单位指针。
        pub(crate) fn prism_host_capture_panic_event_and_abort(
            text: *const c_char,
            text_len: usize,
            frames: *mut *mut std::ffi::c_void,
            frame_count: i32,
        );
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

        #[rust_name = "crash_install"]
        fn prism_crash_install(max_reports: i32, max_age_days: i32, max_size_mb: i64)
            -> bool;
        #[rust_name = "crash_runtime_dir"]
        fn prism_host_crash_runtime_dir() -> QString;
        #[rust_name = "crash_database_dir"]
        fn prism_host_crash_database_dir() -> QString;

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