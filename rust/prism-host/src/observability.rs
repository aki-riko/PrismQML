// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Crash reporting and observation entry points mirroring the Python host's
//! core/crash_reporter.py + core/logger.py behaviour: an explicitly
//! installed native crash reporter writing one canonical JSON record per
//! application directory, a chained Rust panic hook producing the same
//! format, Qt/QML warning forwarding with a Rust callback, log-level
//! resolution through `PRISM_LOG_LEVEL`, and a diagnostic snapshot.
//! 镜像 Python 宿主 core/crash_reporter.py + core/logger.py 行为的崩溃上报与
//! 观测入口：显式安装的原生崩溃上报器（每个应用目录一份规范 JSON 记录）、
//! 链式的 Rust panic hook（同格式）、带 Rust 回调的 Qt/QML 告警转发、经
//! `PRISM_LOG_LEVEL` 的日志级别解析，以及诊断快照。
//!
//! All authoritative logic lives in the C++ `prism` library (prism::crash /
//! prism::obs); this module is a typed facade plus the panic-hook glue, per
//! the repository rule that shared capabilities sink into C++ once.
//! 全部权威逻辑位于 C++ `prism` 库（prism::crash / prism::obs）；本模块只是
//! 类型化门面加 panic hook 胶水——遵循"共享能力优先下沉 C++"的仓库规则。

use std::ffi::{c_char, c_int, CStr};
use std::panic;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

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
    /// Message text; carries the `[QtContext] ...` suffix at Warning and
    /// above 消息文本；Warning 及以上含 `[QtContext] ...` 后缀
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

/// Crash kind recorded by the native layer; matches `CrashKind` on the
/// bridge. The signal-handler path maps SIGABRT to `Abort` and everything
/// else to `Signal`. 原生层记录的崩溃种类；与桥接上的 `CrashKind` 对齐。
/// 信号处理器路径把 SIGABRT 映射为 `Abort`，其余为 `Signal`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrashKind {
    /// Unhandled Windows SEH exception 未处理的 Windows SEH 异常
    Seh,
    /// POSIX fatal signal 致命 POSIX 信号
    Signal,
    /// Process aborted via abort() 经 abort() 中止
    Abort,
    /// Rust panic written by the panic hook panic hook 写出的 Rust panic
    RustPanic,
}

/// One parsed crash record read back from the previous run.
/// 从上次运行读回的一份已解析崩溃记录。
#[derive(Clone, Debug)]
pub struct CrashRecord {
    /// What crashed 崩溃种类
    pub kind: CrashKind,
    /// Panic payload / SEH description / signal description 崩溃消息文本
    pub message: String,
    /// Source location when known 源码位置（若有）
    pub location: String,
    /// Application name 应用名
    pub app: String,
    /// Application version 应用版本
    pub app_version: String,
    /// POSIX signal number, 0 when not applicable POSIX 信号编号（不适用为 0）
    pub signal_number: i32,
    /// Signal code (si_code), 0 when not applicable 信号代码
    pub signal_code: i32,
    /// Windows SEH exception code Windows SEH 异常码
    pub exception_code: i64,
    /// Fault address or program counter 故障地址或指令指针
    pub address: i64,
    /// Name/id of the crashing thread 崩溃线程名或标识
    pub thread_name: String,
    /// Process id 进程号
    pub pid: i64,
    /// Thread id 线程号
    pub tid: i64,
    /// Record time in epoch milliseconds 记录时间（纪元毫秒）
    pub timestamp_ms: i64,
    /// Local ISO-8601 record time 本地 ISO 记录时间
    pub timestamp_iso: String,
    /// Uptime at crash time in milliseconds 崩溃时运行毫秒数
    pub uptime_ms: i64,
    /// Best-effort captured frames 尽力捕获的栈帧
    pub backtrace: Vec<String>,
    /// QML warnings collected before the crash 崩溃前收集的 QML 告警
    pub qml_warnings: Vec<String>,
}

/// Retention limits for stored crash records; defaults mirror Python's
/// `DEFAULT_MAX_*` constants. 已存崩溃记录的保留限额；默认镜像 Python 的
/// `DEFAULT_MAX_*` 常量。
#[derive(Clone, Copy, Debug)]
pub struct CrashOptions {
    /// Maximum stored record count 最大保留份数
    pub max_reports: i32,
    /// Maximum record age in days 最大保留天数
    pub max_age_days: i32,
    /// Maximum total size in megabytes 最大总大小（MB）
    pub max_size_mb: i64,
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
    /// Absolute path of the single crash record file 唯一崩溃记录文件绝对路径
    pub record_path: String,
}

/// Install the process-wide native crash reporter through the C++ `prism`
/// library. Explicit call only - nothing installs automatically, so existing
/// hosts keep their behaviour. A second call logs a warning and reports the
/// existing installation as successful (mirrors Python's idempotent
/// install). Returns `None` when the application has no distinct name or no
/// writable data location.
/// 经 C++ `prism` 库安装进程级原生崩溃上报器。仅显式调用——不自动安装，现有
/// 宿主行为不变。重复调用记一条告警并把既有安装当作成功回报（镜像 Python 的
/// 幂等安装）。应用无专属名字或无可写数据目录时返回 `None`。
pub fn install_crash_reporter(options: CrashOptions) -> Option<CrashInstall> {
    let installed = ffi_obs::prism_crash_install(
        options.max_reports,
        options.max_age_days,
        options.max_size_mb,
    );
    if !installed {
        return None;
    }
    let record_path = ffi_obs::crash_record_path().to_string();
    if record_path.is_empty() {
        return None;
    }
    Some(CrashInstall { record_path })
}

/// Absolute path of the single crash record file, empty when the application
/// has no distinct name. Test/diagnostic helper.
/// 唯一崩溃记录文件的绝对路径；应用无专属名字时为空。测试/诊断助手。
pub fn debug_record_path() -> String {
    ffi_obs::crash_record_path().to_string()
}

/// Read back the crash record left by the previous run; `None` when absent
/// or unreadable. Never deletes the record.
/// 读回上次运行留下的崩溃记录；不存在或不可读时为 `None`。绝不删除记录。
pub fn last_crash_record() -> Option<CrashRecord> {
    // c_char on Windows is i8; keep every buffer in that element type.
    // Windows 上 c_char 是 i8；所有缓冲保持该元素类型。
    let mut kind = vec![0i8; 32];
    let mut message = vec![0i8; 4096];
    let mut location = vec![0i8; 512];
    let mut app = vec![0i8; 256];
    let mut app_version = vec![0i8; 256];
    let mut thread_name = vec![0i8; 256];
    let mut timestamp_iso = vec![0i8; 64];
    let mut backtrace_ptr: *mut c_char = std::ptr::null_mut();
    let mut backtrace_len = 0usize;
    let mut warnings_ptr: *mut c_char = std::ptr::null_mut();
    let mut warnings_len = 0usize;
    let mut signal_number = 0i32;
    let mut signal_code = 0i32;
    let mut exception_code = 0i64;
    let mut address = 0i64;
    let mut pid = 0i64;
    let mut tid = 0i64;
    let mut timestamp_ms = 0i64;
    let mut uptime_ms = 0i64;
    let mut out = crate::bridge_observability::raw_ffi::PrismCrashRecordOut {
        kind: kind.as_mut_ptr(),
        kind_cap: kind.len(),
        message: message.as_mut_ptr(),
        message_cap: message.len(),
        location: location.as_mut_ptr(),
        location_cap: location.len(),
        app: app.as_mut_ptr(),
        app_cap: app.len(),
        app_version: app_version.as_mut_ptr(),
        app_version_cap: app_version.len(),
        thread_name: thread_name.as_mut_ptr(),
        thread_name_cap: thread_name.len(),
        timestamp_iso: timestamp_iso.as_mut_ptr(),
        timestamp_iso_cap: timestamp_iso.len(),
        backtrace_out: &mut backtrace_ptr,
        backtrace_len: &mut backtrace_len,
        qml_warnings_out: &mut warnings_ptr,
        qml_warnings_len: &mut warnings_len,
        signal_number: &mut signal_number,
        signal_code: &mut signal_code,
        exception_code: &mut exception_code,
        address: &mut address,
        pid: &mut pid,
        tid: &mut tid,
        timestamp_ms: &mut timestamp_ms,
        uptime_ms: &mut uptime_ms,
    };
    if !unsafe { crate::bridge_observability::raw_ffi::prism_host_crash_read_last(&mut out) } {
        return None;
    }
    // Safety: every pointer above addresses live stack locals; the two list
    // pointers own malloc'd strings from this call. The shim NUL-terminates
    // every string buffer it writes.
    // 安全性：上述每个指针都指向存活栈局部变量；两个列表指针持有本次调用的
    // malloc 字符串。shim 写入的每个字符串缓冲都以 NUL 结尾。
    let record = CrashRecord {
        kind: match c_str_to_str(&kind).as_str() {
            "rust_panic" => CrashKind::RustPanic,
            "seh" => CrashKind::Seh,
            "abort" => CrashKind::Abort,
            _ => CrashKind::Signal,
        },
        message: c_str_to_string(&message),
        location: c_str_to_string(&location),
        app: c_str_to_string(&app),
        app_version: c_str_to_string(&app_version),
        thread_name: c_str_to_string(&thread_name),
        timestamp_iso: c_str_to_string(&timestamp_iso),
        signal_number,
        signal_code,
        exception_code,
        address,
        pid,
        tid,
        timestamp_ms,
        uptime_ms,
        backtrace: join_lines(backtrace_ptr, backtrace_len),
        qml_warnings: join_lines(warnings_ptr, warnings_len),
    };
    unsafe {
        if !backtrace_ptr.is_null() {
            crate::bridge_observability::raw_ffi::prism_host_free_string(backtrace_ptr);
        }
        if !warnings_ptr.is_null() {
            crate::bridge_observability::raw_ffi::prism_host_free_string(warnings_ptr);
        }
    }
    Some(record)
}

// Read a NUL-terminated UTF-8 buffer written by the shim.
// 读取 shim 写入的 NUL 结尾 UTF-8 缓冲。
unsafe fn c_str(buffer: &[c_char]) -> String {
    let bytes: Vec<u8> = buffer.iter().map(|byte| *byte as u8).collect();
    let end = bytes.iter().position(|byte| *byte == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

fn c_str_to_str(buffer: &[c_char]) -> String {
    // SAFETY: caller guarantees NUL termination within `buffer`.
    // 安全性：调用方保证缓冲内存在 NUL 结尾。
    unsafe { c_str(buffer) }
}

fn c_str_to_string(buffer: &[c_char]) -> String {
    c_str_to_str(buffer).to_owned()
}

fn join_lines(text: *mut c_char, length: usize) -> Vec<String> {
    if text.is_null() || length == 0 {
        return Vec::new();
    }
    // SAFETY: the pointer owns `length` malloc'd bytes from this call.
    // 安全性：该指针持有本次调用的 length 个 malloc 字节。
    unsafe {
        let bytes = std::slice::from_raw_parts(text as *const u8, length);
        let lossy = String::from_utf8_lossy(bytes);
        lossy.lines().map(str::to_owned).collect()
    }
}

// ==================== Panic hook panic 钩子 ====================

// The hook state is intentionally leaked: the first hook installation takes
// ownership of the previous hook's box forever, which keeps chained hooks
// valid without any lifetime management.
// hook 状态刻意泄漏：首次安装永久持有前一个 hook 的 box，使链式 hook 无需
// 生命周期管理即保持有效。
struct HookState {
    previous: Box<dyn Fn(&panic::PanicHookInfo<'_>) + Sync + 'static>,
}

fn format_panic_payload(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(text) = payload.downcast_ref::<&str>() {
        (*text).to_owned()
    } else if let Some(text) = payload.downcast_ref::<String>() {
        text.clone()
    } else {
        format!("{payload:?}")
    }
}

fn escape_json_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

// Debug formatting of ThreadId is the portable numeric form on current
// stable toolchains ("ThreadId(N)" or a bare number).
// Debug 格式化在当前稳定工具链上是可移植的数字形式（"ThreadId(N)" 或裸数字）。
fn thread_id_number() -> i64 {
    format!("{:?}", std::thread::current().id())
        .trim_start_matches("ThreadId(")
        .trim_end_matches(')')
        .parse::<i64>()
        .unwrap_or(0)
}

fn write_panic_record(info: &panic::PanicHookInfo<'_>) {
    let kind = std::ffi::CString::new("rust_panic").expect("static kind");
    let message = format_panic_payload(info.payload());
    // PanicHookInfo::location is Option<Location> on current stable.
    // 当前稳定版上 PanicHookInfo::location 是 Option<Location>。
    let location = match info.location() {
        Some(panic_location) => format!(
            "{}:{}:{}",
            panic_location.file(),
            panic_location.line(),
            panic_location.column()
        ),
        None => String::new(),
    };
    let thread = std::thread::current()
        .name()
        .unwrap_or("main")
        .to_owned();
    let backtrace = std::backtrace::Backtrace::capture();
    let frames: Vec<String> =
        if backtrace.status() == std::backtrace::BacktraceStatus::Captured {
            backtrace.to_string().lines().map(str::to_owned).collect()
        } else {
            Vec::new()
        };
    // Collected QML warnings ride along so a post-warning crash is
    // self-contained; takeCollectedWarnings empties the buffer, matching
    // its documented consumption semantics.
    // 收集到的 QML 告警随记录同行，使"告警后崩溃"自包含；
    // takeCollectedWarnings 清空缓冲，与其文档化消费语义一致。
    let collected =
        crate::bridge_observability::ffi_obs::obs_collect_for_record().to_string();
    let qml_warnings: Vec<String> = collected
        .lines()
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect();
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let list = |items: &[String]| -> String {
        items
            .iter()
            .map(|item| escape_json_string(item))
            .collect::<Vec<_>>()
            .join(",")
    };
    let json = format!(
        "{{\"app\":{},\"app_version\":{},\"kind\":\"rust_panic\",\"signal\":0,\"code\":0,\\
         \"exception_code\":0,\"address\":0,\"thread_name\":{},\"pid\":{},\"tid\":{},\\
         \"timestamp_ms\":{},\"timestamp_iso\":\"\",\"uptime_ms\":0,\"message\":{},\\
         \"location\":{},\"qml_warnings\":[{}],\"backtrace\":[{}]}}",
        escape_json_string(&panic_app_name()),
        escape_json_string(&panic_app_version()),
        escape_json_string(&thread),
        std::process::id(),
        thread_id_number(),
        now_ms,
        escape_json_string(&message),
        escape_json_string(&location),
        list(&qml_warnings),
        list(&frames),
    );
    unsafe {
        crate::bridge_observability::raw_ffi::prism_host_crash_write_record(
            kind.as_ptr(),
            json.as_ptr() as *const c_char,
        )
    };
}

// The panic hook cannot rely on Qt strings (the crash may happen during
// teardown), so app identity comes from environment variables the host
// process already carries; QCoreApplication is not guaranteed alive here.
// panic hook 不能依赖 Qt 字符串（崩溃可能发生在拆解期间），应用身份取自宿主
// 进程已携带的环境变量；此处不保证 QCoreApplication 仍存活。
fn panic_app_name() -> String {
    std::env::var("PRISM_OBS_APP_NAME").unwrap_or_default()
}

fn panic_app_version() -> String {
    std::env::var("PRISM_OBS_APP_VERSION").unwrap_or_default()
}

extern "C" fn chained_panic_hook(info: &panic::PanicHookInfo<'_>) {
    // A panicking hook must not unwind twice; guard with catch_unwind and
    // fall through to the previous hook even when record writing fails.
    // panic 中的 hook 不得二次展开；用 catch_unwind 兜住，记录写失败也要
    // 继续调用前一个 hook。
    let state = HOOK_STATE.load(Ordering::Acquire);
    if state != 0 {
        // Safety: the box lives forever (see HookState leak note).
        // 安全性：该 box 永久存活（见 HookState 泄漏说明）。
        let state = unsafe { &*(state as *const HookState) };
        let _ = panic::catch_unwind(panic::AssertUnwindSafe(|| {
            write_panic_record(info);
        }));
        let previous = &state.previous;
        let _ = panic::catch_unwind(panic::AssertUnwindSafe(|| previous(info)));
        return;
    }
    let _ = panic::catch_unwind(panic::AssertUnwindSafe(|| write_panic_record(info)));
}

static HOOK_STATE: AtomicUsize = AtomicUsize::new(0);

/// Install a chained Rust panic hook that writes a crash record in the same
/// canonical format as the native reporter (`kind: "rust_panic"`, including
/// payload, location, thread name and backtrace) before calling the previous
/// hook. Explicit call only. Installing twice chains again; the record of
/// the outermost hook wins because it writes last... actually each hook in
/// the chain writes, and the innermost (first installed) writes first -
/// documents last-writer-wins on the single record file.
/// 安装链式 Rust panic hook：以与原生上报器相同的规范格式写出崩溃记录
/// （`kind: "rust_panic"`，含 payload、位置、线程名与栈回溯），再调用先前
/// 的 hook。仅显式调用。安装两次则再次链接；单一记录文件上后写者覆盖先写
/// 者（文档化 last-writer-wins）。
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
