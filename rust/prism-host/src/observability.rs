// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Crash reporting and observation entry points mirroring the Python host's
//! core/crash_reporter.py + core/logger.py behaviour: an explicitly installed
//! native crash reporter delegating to the pinned sentry-native runtime
//! loaded by the C++ prism library, a chained Rust panic hook capturing panics
//! as sentry events, Qt/QML warning forwarding with a Rust callback,
//! log-level resolution through `PRISM_LOG_LEVEL`, and a diagnostic snapshot.
//! 镜像 Python 宿主 core/crash_reporter.py + core/logger.py 行为的崩溃上报与
//! 观测入口：显式安装的原生崩溃上报器（委托 C++ prism 库动态加载的固定版本
//! sentry-native 运行时）、把 panic 捕获为 sentry 事件的链式 Rust panic hook、
//! 带 Rust 回调的 Qt/QML 告警转发、经 `PRISM_LOG_LEVEL` 的日志级别解析，以及
//! 诊断快照。
//!
//! All authoritative logic lives in the C++ `prism` library (prism::crash /
//! prism::obs); this module is a typed facade plus the panic-hook glue.
//! 全部权威逻辑位于 C++ `prism` 库（prism::crash / prism::obs）；本模块只是
//! 类型化门面加 panic hook 胶水。

use std::ffi::{c_char, c_int, CStr};
use std::panic;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use crate::bridge_observability::ffi_obs;

/// Severity of a forwarded Qt/QML message; matches `prism::obs::Severity`.
/// 转发的 Qt/QML 消息严重级别；与 `prism::obs::Severity` 对齐。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum QmlSeverity {
    Debug = 0,
    Info = 1,
    Warning = 2,
    Error = 3,
}

/// One forwarded Qt/QML message delivered to the listener callback.
/// 传递给 listener 回调的一条被转发 Qt/QML 消息。
#[derive(Clone, Debug)]
pub struct QmlMessage {
    /// Mapped severity 映射后的严重级别
    pub severity: QmlSeverity,
    /// Project tag such as `QML` or `QML:JS` 项目标签（如 `QML`、`QML:JS`）
    pub tag: String,
    /// Message text; carries the `[QtContext] ...` suffix at Warning and above
    /// 消息文本；Warning 及以上含 `[QtContext] ...` 后缀
    pub message: String,
    /// Qt message category 消息类别
    pub category: String,
    /// Source file when provided 源文件（若有）
    pub file: String,
    /// Source line when provided 源码行（若有）
    pub line: i32,
    /// Source function when provided 源函数（若有）
    pub function: String,
}

/// Listener receiving every forwarded Qt message. Rust callbacks are invoked
/// inside `std::panic::catch_unwind`; a panicking callback is logged through
/// the C++ logger and never unwinds into C++.
/// 接收每条被转发 Qt 消息的 listener。Rust 回调在 `std::panic::catch_unwind`
/// 内调用；panic 的回调经 C++ 日志器记录，绝不展开进 C++。
pub type QmlListener = Box<dyn Fn(QmlMessage) + Send + Sync + 'static>;

type ListenerRef<'a> = &'a (dyn Fn(QmlMessage) + Send + Sync + 'static);

/// Cache retention limits passed to the sentry runtime; defaults mirror
/// Python's `DEFAULT_MAX_*` constants. 缓存保留限额，传给 sentry 运行时；
/// 默认镜像 Python 的 `DEFAULT_MAX_*` 常量。
#[derive(Clone, Copy, Debug)]
pub struct CrashOptions {
    /// Maximum cached report count 最大缓存份数
    pub max_reports: i32,
    /// Maximum cache age in days 最大缓存天数
    pub max_age_days: i32,
    /// Maximum total cache size in megabytes 最大缓存总大小（MB）
    pub max_size_mb: i32,
}

impl Default for CrashOptions {
    fn default() -> Self {
        Self {
            max_reports: 20,
            max_age_days: 30,
            max_size_mb: 200,
        }
    }
}

/// Successful result of [`install_crash_reporter`].
/// [`install_crash_reporter`] 的成功结果。
#[derive(Clone, Debug)]
pub struct CrashInstall {
    /// Per-application dump directory owned by the Crashpad handler
    /// Crashpad handler 持有的应用专属转储目录
    pub database_dir: String,
    /// Directory the pinned sentry runtime was located in
    /// 定位固定版本 sentry 运行时所用的目录
    pub runtime_dir: String,
}

/// Install the process-wide native crash reporter through the C++ `prism`
/// library, which dynamically loads the pinned sentry-native runtime exactly
/// like Python's ctypes path. Explicit call only. A second call logs a
/// warning and reports the existing installation (mirrors Python's idempotent
/// install). Returns `None` when the application has no distinct name, the
/// platform has no packaged runtime (Android/iOS/WASM), or the runtime files
/// are missing.
/// 经 C++ `prism` 库安装进程级原生崩溃上报器，其与 Python ctypes 路径一致地
/// 动态加载固定版本 sentry-native 运行时。仅显式调用。重复调用记一条告警并把
/// 既有安装当作成功回报（镜像 Python 的幂等安装）。应用无专属名字、平台无打包
/// 运行时（Android/iOS/WASM）或运行时文件缺失时返回 `None`。
pub fn install_crash_reporter(options: CrashOptions) -> Option<CrashInstall> {
    let installed = ffi_obs::crash_install(
        options.max_reports,
        options.max_age_days,
        options.max_size_mb,
    );
    if !installed {
        return None;
    }
    Some(CrashInstall {
        database_dir: ffi_obs::crash_database_dir().to_string(),
        runtime_dir: ffi_obs::crash_runtime_dir().to_string(),
    })
}

// Extract human-readable text from an arbitrary panic payload.
// 从任意 panic payload 提取可读文本。
fn format_panic_payload(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(text) = payload.downcast_ref::<&str>() {
        (*text).to_owned()
    } else if let Some(text) = payload.downcast_ref::<String>() {
        text.clone()
    } else {
        format!("{payload:?}")
    }
}

// The chained-hook state is intentionally leaked: installation takes
// ownership of the previous hook's box forever, keeping the chain valid
// without lifetime management.
// 链式 hook 状态刻意泄漏：安装永久持有前一个 hook 的 box，使链条无需生命周期
// 管理即保持有效。
struct HookState {
    previous: Box<dyn Fn(&panic::PanicHookInfo<'_>) + Sync + 'static>,
}
// Debug formatting of ThreadId is the portable numeric form on current
// stable toolchains ("ThreadId(N)" or a bare number). Used by the panic
// event text below.
// Debug 格式化在当前稳定工具链上是可移植的数字形式（"ThreadId(N)" 或裸数字）。
// 供下方 panic 事件文本使用。
fn thread_id_number() -> u32 {
    format!("{:?}", std::thread::current().id())
        .trim_start_matches("ThreadId(")
        .trim_end_matches(')')
        .parse::<u32>()
        .unwrap_or(0)
}

// Capture the panic backtrace through the standard library: it walks unwind
// tables rather than frame pointers, so it works on Windows, Linux, macOS,
// iOS and Android alike, reports "unsupported" instead of failing on WASM,
// and yields symbol names rather than bare addresses. The minidump remains
// the authoritative stack source.
// 经标准库捕获 panic 栈回溯：它走 unwind 表而非帧指针，故 Windows、Linux、
// macOS、iOS 与 Android 通用，WASM 上返回 unsupported 而非失败，且产出符号名
// 而非裸地址。minidump 仍是权威栈来源。
fn panic_backtrace_text() -> String {
    let backtrace = std::backtrace::Backtrace::force_capture();
    match backtrace.status() {
        std::backtrace::BacktraceStatus::Captured => backtrace.to_string(),
        _ => String::new(),
    }
}

// Build the panic event text: payload, location, thread identity and the
// captured backtrace.
// 构造 panic 事件文本：payload、位置、线程身份与捕获的栈回溯。
/// Build the panic report text handed to the native layer: payload,
/// location, thread identity and the captured backtrace. Public because
/// the integration-test child prints it verbatim.
/// 构造交给原生层的 panic 报告文本：payload、位置、线程身份与捕获的栈回溯。
/// 公开是因为集成测试子进程会原样打印它。
#[doc(hidden)]
pub fn panic_event_text(info: &panic::PanicHookInfo<'_>) -> String {
    let message = format_panic_payload(info.payload());
    // PanicHookInfo::location is Option<Location> on current stable.
    // 当前稳定版上 PanicHookInfo::location 是 Option<Location>。
    let location = match info.location() {
        Some(location) => format!(
            "{}:{}:{}",
            location.file(),
            location.line(),
            location.column()
        ),
        None => String::new(),
    };
    let thread = std::thread::current()
        .name()
        .unwrap_or("main")
        .to_owned();
    let backtrace = panic_backtrace_text();
    format!(
        "rust panic: {}\nlocation: {}\nthread: {} ({}) pid: {}\nbacktrace:\n{}",
        message,
        location,
        thread,
        thread_id_number(),
        std::process::id(),
        backtrace,
    )
}

/// Build the same report text the hook would produce, without needing a live
/// PanicHookInfo: used by the integration-test child to print the payload and
/// backtrace an operator can read.
/// 在不依赖存活 PanicHookInfo 的情况下构造 hook 将产出的同一报告文本：供集成
/// 测试子进程打印运维者可读的 payload 与栈回溯。
#[cfg(feature = "selfcheck")]
pub fn panic_report_preview() -> String {
    format!(
        "rust panic: {}\nlocation: {}\nthread: {} ({}) pid: {}\nbacktrace:\n{}",
        "deliberate panic for stage4",
        "<file>:<line>:<column>",
        std::thread::current().name().unwrap_or("main"),
        thread_id_number(),
        std::process::id(),
        panic_backtrace_text(),
    )
}
// Panic hook implementation. When the sentry runtime is installed, capture
// one minimal event through the C++ facade and abort so Crashpad produces a
// minidump; otherwise just chain into the previous hook.
// panic hook 实现。sentry 运行时已安装时经 C++ 门面捕获一条最小事件并 abort，
// 使 Crashpad 产出 minidump；否则只链接进前一个 hook。
extern "C" fn chained_panic_hook(info: &panic::PanicHookInfo<'_>) {
    // A panicking hook must not unwind twice; guard every step with
    // catch_unwind and fall through to the previous hook even when capture
    // fails before abort().
    // panic 中的 hook 不得二次展开；每一步都用 catch_unwind 兜住，捕获在
    // abort() 之前失败也要继续调用前一个 hook。
    let state = HOOK_STATE.load(Ordering::Acquire);
    if unsafe { crate::bridge_observability::raw_ffi::prism_crash_is_installed() } {
        let captured = panic::catch_unwind(panic::AssertUnwindSafe(|| {
            let text = panic_event_text(info);
            // capturePanicEventAndAbort ends the process via abort() once the
            // event is captured; it never returns on the success path.
            // capturePanicEventAndAbort 在捕获事件后经 abort() 结束进程；成功
            // 路径不会返回。
            // cxx cannot express unit pointers, so this crosses as a raw
            // C ABI call (see bridge_observability::raw_ffi).
            // cxx 无法表达单位指针，故经裸 C ABI 调用跨越（见
            // bridge_observability::raw_ffi）。
            let bytes = text.as_bytes();
            // SAFETY: `bytes` and its length address live stack locals for the
            // duration of this call.
            // 安全性：bytes 与其长度在调用期间指向存活的栈局部变量。
            unsafe {
                crate::bridge_observability::raw_ffi::prism_host_capture_panic_event_and_abort(
                    bytes.as_ptr() as *const c_char,
                    bytes.len(),
                );
            }
        }));
        if captured.is_ok() {
            // Should be unreachable (abort ended the process); chain anyway.
            // 理论上不可达（abort 已结束进程）；仍然链接以防万一。
        }
    }
    if state != 0 {
        // Safety: the box lives forever (see HookState leak note).
        // 安全性：该 box 永久存活（见 HookState 泄漏说明）。
        let state = unsafe { &*(state as *const HookState) };
        let _ = panic::catch_unwind(panic::AssertUnwindSafe(|| {
            (state.previous)(info);
        }));
    }
}

static HOOK_STATE: AtomicUsize = AtomicUsize::new(0);

/// Install a chained Rust panic hook. When the native crash reporter is
/// installed it captures the panic as one sentry event (payload, location,
/// thread identity plus the captured backtrace text) and aborts so Crashpad
/// produces a minidump; otherwise it only calls the previous hook. Explicit
/// call only; installing twice chains again.
/// 安装链式 Rust panic hook。原生崩溃上报器已安装时把 panic 捕获为一条
/// sentry 事件（payload、位置、线程身份加捕获的 backtrace 文本）并 abort，
/// 使 Crashpad 产出 minidump；否则只调用前一个 hook。仅显式调用；安装两次
/// 则再次链接。
pub fn install_panic_hook() {
    let previous = panic::take_hook();
    let boxed: Box<dyn Fn(&panic::PanicHookInfo<'_>) + Sync + 'static> =
        Box::new(previous);
    let state = Box::leak(Box::new(HookState { previous: boxed }));
    HOOK_STATE.store(state as *const HookState as usize, Ordering::Release);
    panic::set_hook(Box::new(|info| chained_panic_hook(info)));
}

// ==================== Log level 日志级别 ====================

/// Set the process-wide log level, mirroring Python's `set_level`.
/// 设置进程级日志级别，镜像 Python 的 `set_level`。
pub fn set_log_level(level: crate::logger::Level) {
    // The set-level facade is declared once per bridge module (each cxx
    // module generates its own translation unit), same pattern as the other
    // stage facades.
    // set-level 门面在每个桥接模块各声明一次（每个 cxx 模块生成自己的翻译
    // 单元），与其他阶段门面的模式相同。
    ffi_obs::obs_set_log_level(level as i32);
}

/// Current effective log level, resolved from `PRISM_LOG_LEVEL` exactly like
/// Python's `resolve_log_level` (name or number, invalid values fall back to
/// INFO with a warning).
/// 当前生效日志级别，按 Python `resolve_log_level` 同样方式从
/// `PRISM_LOG_LEVEL` 解析（级别名或数字，非法值告警并回退 INFO）。
pub fn current_log_level() -> crate::logger::Level {
    match ffi_obs::log_resolve_level() {
        0 => crate::logger::Level::Debug,
        2 => crate::logger::Level::Warning,
        3 => crate::logger::Level::Error,
        _ => crate::logger::Level::Info,
    }
}

// ==================== QML observer QML 观测 ====================

// The authoritative listener lives in this global cell as a fat reference.
// The C++ std::function copy hands back an address that may be truncated or
// collapsed to 0x1 for ZST environments, so dispatch reads this cell instead
// of trusting the value passed through C++.
// 权威 listener 以胖引用形式保存在这个全局单元中。C++ 的 std::function
// 副本传回的地址可能被截断、ZST 环境甚至塌缩为 0x1，因此派发读取本单元而
// 不信任经 C++ 传递的值。
static REGISTERED_LISTENER: Mutex<Option<ListenerRef<'static>>> = Mutex::new(None);

/// Trampoline invoked by the C++ observer for every forwarded Qt message.
/// It converts the C strings and guards the user callback with
/// catch_unwind (a panicking callback is logged and dropped, never unwound
/// into C++).
/// C++ 观测器对每条被转发 Qt 消息调用的 trampoline。它转换 C 字符串并用
/// catch_unwind 兜住用户回调（panic 的回调被记录并丢弃，绝不在 C++ 里展开）。
extern "C" fn prism_rust_obs_trampoline(
    severity: c_int,
    tag: *const c_char,
    message: *const c_char,
    category: *const c_char,
    file: *const c_char,
    line: c_int,
    function: *const c_char,
) {
    let registered = REGISTERED_LISTENER
        .lock()
        .ok()
        .and_then(|slot| *slot);
    let Some(listener) = registered else {
        return;
    };
    let to_string = |pointer: *const c_char| {
        if pointer.is_null() {
            String::new()
        } else {
            unsafe { CStr::from_ptr(pointer) }.to_string_lossy().into_owned()
        }
    };
    let forwarded = QmlMessage {
        severity: match severity {
            0 => QmlSeverity::Debug,
            1 => QmlSeverity::Info,
            3 => QmlSeverity::Error,
            _ => QmlSeverity::Warning,
        },
        tag: to_string(tag),
        message: to_string(message),
        category: to_string(category),
        file: to_string(file),
        line,
        function: to_string(function),
    };
    // A panicking user callback must never unwind into C++ code.
    // panic 的用户回调绝不得展开进 C++ 代码。
    let result =
        panic::catch_unwind(panic::AssertUnwindSafe(|| listener(forwarded)));
    if result.is_err() {
        crate::logger::error(
            "[Observability] QML listener panicked; message dropped",
            "Logger",
        );
    }
}

/// Install the Qt/QML observer and register `listener` as the callback
/// receiving every forwarded Qt message. Mirrors Python's
/// `install_qt_message_handler` plus warning collection. Explicit call
/// only; installing again replaces the listener.
/// 安装 Qt/QML 观测器并把 `listener` 注册为接收每条被转发 Qt 消息的回调。
/// 镜像 Python 的 `install_qt_message_handler` 加告警收集。仅显式调用；
/// 重复安装替换 listener。
pub fn install_qml_warning_listener(listener: QmlListener) {
    // Leak the listener so the registered reference has 'static lifetime;
    // re-installing leaks the previous one as well (a handful of installs
    // per process at most).
    // 泄漏 listener 使注册的引用具备 'static 生命期；重复安装同样泄漏旧的
    // （每进程至多安装几次）。
    let leaked: ListenerRef<'static> = Box::leak(listener);
    if let Ok(mut slot) = REGISTERED_LISTENER.lock() {
        *slot = Some(leaked);
    }
    // SAFETY: the trampoline symbol exists in this crate's shim TU.
    // 安全性：trampoline 符号位于本 crate 的 shim 翻译单元。
    let trampoline = prism_rust_obs_trampoline as *const () as usize;
    unsafe {
        crate::bridge_observability::raw_ffi::prism_obs_set_listener(trampoline)
    };
}

/// Warnings collected since the observer was installed, oldest first;
/// empties the buffer. Requires [`install_qml_warning_listener`].
/// 观测器安装以来收集的告警（最旧在前）；取走后清空缓冲。需要已调用
/// [`install_qml_warning_listener`]。
pub fn collected_warnings() -> Vec<String> {
    ffi_obs::obs_take_collected_warnings()
        .iter()
        .map(|item| item.to_string())
        .collect()
}

/// Readable JSON diagnostic snapshot: app identity, current log level,
/// collected warnings, recent breadcrumbs, uptime and platform information.
/// 可读 JSON 诊断快照：应用身份、当前日志级别、已收集告警、最近面包屑、
/// 运行时长与平台信息。
pub fn diagnostic_snapshot() -> String {
    ffi_obs::obs_diagnostic_snapshot().to_string()
}
