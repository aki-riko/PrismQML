// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Background task pool over `prism::TaskRunner` — the Rust mirror of the
//! Python host's callable task API (`core/task_runner.py`). A [`TaskHandle`]
//! is an opaque id minted by the C++ shim: no raw address reaches the safe
//! API, there is no public delete, and every query returns `Option`.
//! 基于 `prism::TaskRunner` 的后台任务池——Python 宿主可调用任务 API
//! （`core/task_runner.py`）的 Rust 镜像。[`TaskHandle`] 是 C++ shim 签发的
//! 不透明 id：safe API 不接触裸地址、没有公开 delete、每个查询返回 `Option`。
//!
//! The typed closure runs on a worker thread; its result never crosses FFI —
//! it lands in a Rust-owned outcome slot captured by the trampoline, and the
//! completion callback runs on the GUI thread once the event loop delivers
//! the posted wake-up. Closures must be `Send + 'static`: cross-thread safety
//! is enforced by the type system.
//! 类型化闭包在 worker 线程上运行；其结果不过 FFI——落入跳板捕获的 Rust 自有
//! 终态槽，完成回调在 Qt 事件循环投递唤醒后于 GUI 线程运行。闭包须为
//! `Send + 'static`：跨线程安全由类型系统保证。
//!
//! The snippet below pins the same contract at compile time only
//! (`no_run`: CI's feature-less full-suite test binary cannot load the Qt
//! DLLs at run time, and a plain runnable doctest would die on DLL search
//! with exit 0xC0000135 / dynamic-link failure). It fails to compile if
//! `TaskHandle` ever stops being `Send`.
//! 下方片段只在编译期钉住同一契约（`no_run`：CI 无 feature 的全量套件测试
//! 二进制在运行期加载不了 Qt DLL，普通可运行 doctest 会以 0xC0000135/动态
//! 链接失败退出）。`TaskHandle` 一旦不再 `Send` 即编译失败。
//!
//! ```no_run
//! fn assert_send<T: Send>() {}
//! assert_send::<prismqml::TaskHandle>();
//! ```

use std::cell::RefCell;
use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use cxx_qt_lib::QString;

/// Source constant for Python `_task_exit_guard.EXIT_GUARD_TIMEOUT_MS = 5000`
/// — long enough to drain a normal disk write, short enough to never hang a
/// shutting-down process. Python
/// `_task_exit_guard.EXIT_GUARD_TIMEOUT_MS = 5000` 的出处常量——足以排空一次
/// 正常写盘，又不至于让退出流程挂住。
pub const TASK_EXIT_GUARD_TIMEOUT_MS: i32 = 5000;

/// 进程级单调递增任务 id。The process-wide monotonic task id counter.
static NEXT_TASK_ID: AtomicU64 = AtomicU64::new(0);

/// 一个存活任务：完成回调与 worker 写入的终态槽。One live task: the completion
/// callback plus the terminal-outcome slot written by the worker.
/// One queued completion, type-erased: the typed slot and the callback are
/// bundled into a single `FnOnce` so the GUI-thread table needs no `Any`
/// erasure of `T` (review correction to decision ①). 一条排队的完成事件，
/// 已类型擦除：类型化槽与回调捆绑成单个 `FnOnce`，GUI 线程表因此无需对 `T`
/// 做 `Any` 擦除（决策①的审查修正版）。
struct TaskRecord {
    deliver: Box<dyn FnOnce() + Send>,
}

thread_local! {
    /// GUI 线程上的存活任务表。The live-task table on the GUI thread.
    static TASKS: RefCell<HashMap<u64, TaskRecord>> = RefCell::new(HashMap::new());
}

/// 已完成任务的 GUI 线程唤醒队列。Worker threads push finished ids here and
/// post one coalesced wake-up; the next event-loop turn drains it and invokes
/// the completion callbacks. worker 把已完成 id 推入此处并投递一次合并唤醒；
/// 事件循环下一轮排空并调用完成回调。
struct CompletionQueue {
    /// worker 线程推入、GUI 线程排空。Mutex (not RefCell): producers live on
    /// other threads. worker 推入、GUI 排空；Mutex 而非 RefCell：生产者在其他线程。
    pending: Mutex<Vec<u64>>,
    posted: AtomicBool,
}

impl CompletionQueue {
    const fn new() -> Self {
        Self {
            pending: Mutex::new(Vec::new()),
            posted: AtomicBool::new(false),
        }
    }
}

fn completion_queue() -> &'static CompletionQueue {
    static QUEUE: OnceLock<CompletionQueue> = OnceLock::new();
    QUEUE.get_or_init(CompletionQueue::new)
}

/// 公开任务状态。Public background-task states, mirroring Python `TaskState`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskState {
    Pending,
    Running,
    Succeeded,
    Failed,
    Cancelled,
}

/// 提交策略。Mirrors Python `PoolSubmitPolicy`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubmitPolicy {
    Queue,
    RequireAvailable,
}

/// 执行后端。Mirrors Python `run_in_pool` vs `run_in_thread`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskBackend {
    Pool,
    Thread,
}

/// 单次有界收尾的结果。Mirrors Python `TaskShutdownReport`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShutdownReport {
    pub requested: usize,
    pub stopped: usize,
    pub pending: usize,
}

/// 结构化失败信息。Mirrors Python `TaskFailure`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskFailure {
    /// 渲染后的失败文本（对应 Python `TaskFailure.traceback`）。The rendered
    /// failure text (the Python `TaskFailure.traceback` counterpart).
    pub message: String,
}

/// 任务收尾后交给 `on_done` 的终态。The terminal payload delivered to
/// `on_done`. The typed `Succeeded(T)` value never crosses FFI: the trampoline
/// stores it into a Rust-owned slot and the GUI-thread drain hands it to the
/// callback (phase-3 review decision ①, as corrected in review). 类型化的
/// `Succeeded(T)` 值不过 FFI：跳板把它存进 Rust 自有的槽，GUI 线程排空时交给
/// 回调（阶段 3 批复决策①，审查后修正版）。
#[derive(Debug)]
pub enum TaskOutcome<T> {
    /// 成功，携带任务返回值。Succeeded, carrying the task return value.
    Succeeded(T),
    /// 失败，携带渲染后的异常文本。Failed, carrying the rendered text.
    Failed(TaskFailure),
    /// 协作取消。Cooperative cancellation.
    Cancelled,
}

/// 一个后台任务的不透明句柄。An opaque handle over one background task.
/// Constructible only through [`run_in_pool`] / [`run_in_thread`] /
/// [`submit`]; every method re-resolves the shim-side control by id, so a
/// settled task keeps answering and an unknown id answers `None`/false
/// instead of dangling.
/// 只能经 [`run_in_pool`] / [`run_in_thread`] / [`submit`] 构造；每个方法都按
/// id 重新解析 shim 侧控制块，已结算的任务继续应答，未知 id 应答 `None`/false
/// 而非悬空。
#[derive(Clone, Debug)]
pub struct TaskHandle {
    token: Arc<HandleToken>,
}

/// Shared handle token: the last clone dropping releases the shim-side claim,
/// mirroring Python's reference-counted handle lifetime instead of growing the
/// control table forever (review correction). Queries keep working while any
/// clone lives.
/// 共享句柄令牌：最后一个克隆析构时释放 shim 侧占用，镜像 Python 引用计数的
/// 句柄生命周期而非让控制块表无限增长（审查修正）。任一克隆存活期间查询照常。
#[derive(Debug)]
struct HandleToken {
    id: u64,
}

impl Drop for HandleToken {
    fn drop(&mut self) {
        // The generated binding is already an unsafe fn; no extra block.
        // 生成的绑定本身已是 unsafe fn；无需额外块。
        crate::bridge_root::ffi_root::prism_task_release_handle(self.id);
    }
}

impl TaskHandle {
    /// 句柄表 id，供诊断。The registry id, for diagnostics. Not a QObject
    /// address; arbitrary integers become handles only through crate-private
    /// paths. 不是 QObject 地址：任意整数只能经 crate 私有路径变成句柄。
    pub fn id(&self) -> u64 {
        self.token.id
    }

    /// 当前状态。The current state.
    pub fn state(&self) -> Option<TaskState> {
        // Safety: the state query re-resolves by id; -1 means unknown.
        // 安全性：状态查询按 id 重解析；-1 表示未知。
        match ffi::prism_task_state(self.token.id) {
            0 => Some(TaskState::Pending),
            1 => Some(TaskState::Running),
            2 => Some(TaskState::Succeeded),
            3 => Some(TaskState::Failed),
            4 => Some(TaskState::Cancelled),
            _ => None,
        }
    }

    /// 是否已请求协作取消。Whether cooperative cancellation was requested.
    pub fn cancel_requested(&self) -> bool {
        // Safety: re-resolution contract. 安全性：重解析契约。
        ffi::prism_task_cancel_requested(self.token.id)
    }

    /// 请求一次协作取消；本次确实发起请求时返回 true。Request cooperative
    /// cancellation once; true when this call requested it. Queued pool work
    /// is removed and settles as cancelled without starting (Python
    /// semantics); running work observes the flag cooperatively.
    /// 排队中的池任务被移除并直接结算为取消而不启动（Python 语义）；运行中的
    /// 工作协作式观察该标志。
    pub fn cancel(&self) -> bool {
        // Safety: re-resolution contract. 安全性：重解析契约。
        ffi::prism_task_cancel(self.token.id)
    }

    /// 等待后端停止。`timeout_ms` 为 `None` 时无限等待（Python `wait(None)`）。
    /// Wait until the backend stopped. `None` waits forever.
    pub fn wait(&self, timeout_ms: Option<i32>) -> bool {
        // Safety: re-resolution contract. 安全性：重解析契约。
        ffi::prism_task_wait_backend(self.token.id, timeout_ms.unwrap_or(-1))
    }

    /// 最近发布的进度值；从未发布过时为 `None`。The latest published progress
    /// value; `None` when nothing was published yet.
    pub fn progress(&self) -> Option<QString> {
        let mut has_value = false;
        // Safety: re-resolution contract. 安全性：重解析契约。
        let value = ffi::prism_task_progress_text(self.token.id, &mut has_value);
        if has_value {
            Some(value)
        } else {
            None
        }
    }

    /// 结构化失败信息；任务未失败时为 `None`。Structured failure details;
    /// `None` when the task did not fail.
    pub fn failure(&self) -> Option<TaskFailure> {
        // Safety: re-resolution contract. 安全性：重解析契约。
        let text = ffi::prism_task_failure_text(self.token.id);
        if text.is_empty() {
            None
        } else {
            Some(TaskFailure {
                message: text.to_string(),
            })
        }
    }

    /// 在 worker 线程上发布一个进度值。Publish one progress value from inside
    /// the running closure — the mirror of Python
    /// `TaskContext.report_progress` (Python publishes arbitrary values; this
    /// facade carries text). 运行中的闭包内调用即镜像 Python
    /// `TaskContext.report_progress`（Python 发布任意值；本门面承载文本）。
    pub fn report_progress(&self, value: &str) {
        // Safety: re-resolution contract. 安全性：重解析契约。
        ffi::prism_task_report_progress(self.token.id, &QString::from(value));
    }
}

// ==================== FFI declarations ====================

/// The trampoline C signature stored in the shim entry. 存入 shim 条目的跳板
/// C 签名。The bridge itself lives in `bridge_root`; this alias only names the
/// signature the C++ side stores. 桥接本体在 `bridge_root`；此别名只命名 C++
/// 侧存储的签名。
pub type TaskTrampolineC = unsafe extern "C" fn(*const ()) -> cxx_qt_lib::QVariant;

/// Re-export of the generated task-pool FFI from the root bridge module.
/// 根桥接模块生成的任务池 FFI 再导出。
pub(crate) use crate::bridge_root::ffi_root as ffi;

// ==================== Submission ====================

/// 把任务提交到受管 Qt 线程池。Run a callable on the managed pool — the Rust
/// mirror of Python `run_in_pool`. The closure runs on a worker thread;
/// `on_done` runs on the GUI thread once the event loop delivers the
/// completion wake-up. Panics inside the closure become [`TaskOutcome::Failed`]
/// with the panic payload rendered as the message; panics inside `on_done`
/// are contained by `catch_unwind` exactly like every other host callback
/// (`callbacks.rs`).
/// 把可调用对象提交到受管线程池——Python `run_in_pool` 的 Rust 镜像。闭包在
/// worker 线程上运行；事件循环投递完成唤醒后 `on_done` 在 GUI 线程运行。闭包内
/// panic 转为带 panic 载荷文本的 [`TaskOutcome::Failed`]；`on_done` 内 panic
/// 与其他宿主回调一样被 `catch_unwind` 兜住（`callbacks.rs`）。
pub fn run_in_pool<T, F>(
    closure: F,
    on_done: impl FnOnce(TaskOutcome<T>) + Send + 'static,
) -> TaskHandle
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    submit_task(closure, on_done, TaskBackend::Pool, SubmitPolicy::Queue, 0)
}

/// 把任务提交到独立 QThread。Run a callable on one dedicated thread — the Rust
/// mirror of Python `run_in_thread`. Python's config writer uses this backend;
/// the exit guard covers it identically (a still-running dedicated thread at
/// process teardown aborts on Windows without it).
/// 把可调用对象提交到独立 QThread——Python `run_in_thread` 的 Rust 镜像。
/// Python 的配置写入走此后端；退出守卫对它的覆盖完全一致（缺少它时进程拆除时
/// 仍在运行的独立线程会在 Windows 上中止）。
pub fn run_in_thread<T, F>(
    closure: F,
    on_done: impl FnOnce(TaskOutcome<T>) + Send + 'static,
) -> TaskHandle
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    submit_task(closure, on_done, TaskBackend::Thread, SubmitPolicy::Queue, 0)
}

/// 以显式策略与后端提交。Submit with an explicit policy and backend — the
/// generalised entry behind `run_in_pool`/`run_in_thread`.
pub fn submit<T, F>(
    closure: F,
    on_done: impl FnOnce(TaskOutcome<T>) + Send + 'static,
    backend: TaskBackend,
    policy: SubmitPolicy,
    priority: i32,
) -> TaskHandle
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    submit_task(closure, on_done, backend, policy, priority)
}

fn submit_task<T, F>(
    closure: F,
    on_done: impl FnOnce(TaskOutcome<T>) + Send + 'static,
    backend: TaskBackend,
    policy: SubmitPolicy,
    priority: i32,
) -> TaskHandle
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    // The null keepalive is a plain closure: impl Trait cannot appear in a
    // path, and the box erases it into the payload's resident field anyway.
    // 空 keepalive 就是普通闭包：impl Trait 不能出现在路径里，且盒子本就把
    // 它擦除进 payload 的驻留字段。
    submit_task_inner(closure, Some(|| ()), on_done, backend, policy, priority)
}

#[cfg(feature = "selfcheck")]
fn submit_task_with_keepalive<T, F, K>(
    closure: F,
    keepalive: Option<K>,
    on_done: impl FnOnce(TaskOutcome<T>) + Send + 'static,
    backend: TaskBackend,
    policy: SubmitPolicy,
    priority: i32,
) -> TaskHandle
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
    K: Fn() + Send + 'static,
{
    submit_task_inner(closure, keepalive, on_done, backend, policy, priority)
}

fn submit_task_inner<T, F, K>(
    closure: F,
    keepalive: Option<K>,
    on_done: impl FnOnce(TaskOutcome<T>) + Send + 'static,
    backend: TaskBackend,
    policy: SubmitPolicy,
    priority: i32,
) -> TaskHandle
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
    K: Fn() + Send + 'static,
{
    let id = NEXT_TASK_ID.fetch_add(1, Ordering::Relaxed) + 1;
    // The typed value lives in this slot only: FFI carries scheduling, state
    // and failure text, never the generic result (phase-3 decision ①).
    // 类型化值只存在此槽中：FFI 只承载调度、状态与失败文本，从不承载泛型
    // 结果（阶段 3 决策①）。
    let outcome_slot: Arc<Mutex<Option<TaskOutcome<T>>>> = Arc::new(Mutex::new(None));
    let worker_slot = Arc::clone(&outcome_slot);
    // Safety contract for the trampoline: installed once at create; runs on
    // the worker thread the control schedules; its captures are Arc-shared so
    // the worker owns its writes. 跳板的 safety 契约：create 时装入一次；在
    // control 调度的 worker 线程上运行；其捕获经 Arc 共享，worker 拥有自己的
    // 写入。The payload is heap-allocated and handed to the shim entry, which
    // calls the registered drop function when the entry is destroyed — every
    // settlement path (success, queued cancel, rejection) ends there, so the
    // payload never leaks (review correction). payload 堆上分配并交给 shim
    // 条目，条目销毁时调用登记的回收函数——成功/排队取消/拒绝三条结算路径都
    // 终结于此，因此 payload 不再泄漏（审查修正）。
    // ``Option<K>`` erases into the resident box: the guard leaves with the
    // payload only when the shim entry is destroyed (review requirement).
    // ``Option<K>`` 擦除进驻留盒子：守卫只在 shim 条目销毁时随 payload 离场
    // （审查要求）。
    // Product builds (no `selfcheck`) carry no keepalive field at all; the
    // generic parameter stays in the signature but the box is simply dropped.
    // 正式构建（无 `selfcheck`）完全不携带 keepalive 字段；泛型参数留在签名里
    // 但盒子直接丢弃。
    #[cfg(feature = "selfcheck")]
    let keepalive_box: Option<Box<dyn Fn() + Send>> =
        keepalive.map(|k| Box::new(k) as Box<dyn Fn() + Send>);
    #[cfg(not(feature = "selfcheck"))]
    let _ = keepalive;
    let boxed_payload: Box<TrampolinePayload<F, T>> = Box::new(TrampolinePayload {
        closure: Some(closure),
        outcome_slot: worker_slot,
        #[cfg(feature = "selfcheck")]
        keepalive: keepalive_box,
    });
    let payload_ptr: *const TrampolinePayload<F, T> = Box::into_raw(boxed_payload);
    // The trampoline takes the type-erased pointer and converts internally;
    // no transmute of function signatures needed (review nicety).
    // 跳板接收类型擦除指针并在内部转换；无需转译函数签名（审查顺手项）。
    let trampoline: TaskTrampolineC = trampoline_impl::<F, T>;
    // Reclaim the payload through its concrete type when the shim entry dies.
    // shim 条目销毁时经具体类型回收 payload。
    let drop_payload: TaskDropC = drop_payload_impl::<F, T>;

    let kind = match backend {
        TaskBackend::Pool => 0,
        TaskBackend::Thread => 1,
    };
    // Safety: fresh id; the shim inserts the entry, stores the raw payload
    // pointer plus the drop function and invokes the trampoline on the worker
    // thread. Both pointers travel as raw addresses (cxx integer
    // pass-through). 安全性：新鲜 id；shim 插入条目、存下裸 payload 指针与回收
    // 函数并在 worker 线程上调用跳板。两个指针以裸地址过界（cxx 整数直传）。
    unsafe {
        ffi::prism_task_create(
            id,
            kind,
            priority,
            payload_ptr as *const () as usize,
            (trampoline as *const ()) as usize,
            (drop_payload as *const ()) as usize,
        )
    };

    // Bundle the typed slot with the callback so the GUI-thread table stores
    // one type-erased delivery closure per task.
    // 把类型化槽与回调捆绑，使 GUI 线程表每任务只存一个类型擦除投递闭包。
    let deliver: Box<dyn FnOnce() + Send> = Box::new(move || {
        let outcome = outcome_slot
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
            .unwrap_or(TaskOutcome::Cancelled);
        let name = format!("task.onDone#{id}");
        crate::callbacks::run_guarded(&name, || on_done(outcome));
    });
    TASKS.with(|tasks| {
        tasks.borrow_mut().insert(id, TaskRecord { deliver });
    });

    let submitted =
        // Safety: the entry exists by construction above. 安全性：entry 已按上述构造存在。
        ffi::prism_task_submit(id, policy as i32);
    if !submitted {
        // REQUIRE_AVAILABLE rejected: the C++ side settles it as cancelled
        // (Python TaskRejectedError mirror); deliver that terminal outcome.
        // REQUIRE_AVAILABLE 被拒：C++ 侧结算为取消（Python TaskRejectedError
        // 镜像）；投递该终态。
        // The worker never ran: notify synchronously so the rejected task
        // still delivers its terminal outcome on this thread.
        // worker 从未运行：同步通知，被拒任务仍在本线程投递其终态。
        notify_finished(id);
        drain_completions();
    }

    TaskHandle {
        token: Arc::new(HandleToken { id }),
    }
}

/// The type-erased payload the C trampoline receives. C 跳板接收的类型擦除载荷。
struct TrampolinePayload<F, T> {
    closure: Option<F>,
    /// worker 写入终态、GUI 线程排空时读回的共享槽。The shared slot the worker
    /// writes and the GUI-thread drain reads back.
    outcome_slot: Arc<Mutex<Option<TaskOutcome<T>>>>,
    /// Resident data that leaves with the payload: `F: FnOnce` captures die
    /// when the closure is consumed at call time, so anything whose lifetime
    /// must equal the payload's (the probe's drop guard) rides here instead.
    /// Never read — its only job is to be dropped together with the payload.
    /// Gated with `selfcheck`: product builds must not carry the field at all
    /// (review requirement).
    /// 随 payload 离场的驻留数据：`F: FnOnce` 的捕获在调用消费闭包时即析构，
    /// 因此生命周期必须与 payload 等同的东西（探针的 drop 守卫）住在这里。
    /// 从不被读取——它唯一的职责就是随 payload 一起析构。以 `selfcheck` 门控：
    /// 正式构建不得携带该字段（审查要求）。
    #[cfg(feature = "selfcheck")]
    #[allow(dead_code)]
    keepalive: Option<Box<dyn Fn() + Send>>,
}

/// The concrete C trampoline; transmuted to [`TaskTrampolineC`] per task type
/// because the shim stores one undifferentiated function pointer. 具体的 C
/// 跳板；因 shim 只存一个无差别函数指针，按任务类型 transmute 成
/// [`TaskTrampolineC`]。
/// C ABI trampoline: takes the type-erased payload pointer and converts it
/// internally, so no function-signature transmute is needed (review nicety).
/// C ABI 跳板：接收类型擦除的 payload 指针并在内部转换，因此无需转译函数签名
/// （审查顺手项）。
unsafe extern "C" fn trampoline_impl<F, T>(raw: *const ()) -> cxx_qt_lib::QVariant
where
    F: FnOnce() -> T + Send,
    T: Send + 'static,
{
    // Safety: the raw pointer is the `TrampolinePayload<F, T>` allocated at
    // submit; it stays valid until the shim entry calls the registered drop
    // function after the backend stopped.
    // 安全性：裸指针即提交时分配的 `TrampolinePayload<F, T>`；在后端停止、shim
    // 条目调用登记的回收函数之前保持有效。
    let payload: &mut TrampolinePayload<F, T> =
        unsafe { &mut *(raw as *mut TrampolinePayload<F, T>) };
    // Safety: this installation runs exactly once; ptr::replace leaves None
    // behind so an erroneous second call is observable, not UB.
    // 安全性：本次安装恰好运行一次；ptr::replace 留下 None，因此错误的第二次
    // 调用可观察而不是 UB。
    let closure = match unsafe {
        std::ptr::replace(std::ptr::addr_of_mut!(payload.closure), None)
    } {
        Some(closure) => closure,
        None => return { let flag = false; cxx_qt_lib::QVariant::from(&flag) },
    };
    let result = catch_unwind(AssertUnwindSafe(closure));
    match result {
        Ok(_typed_value) => {
            // The typed value lands in the Rust-owned slot; it never crosses
            // FFI, and the GUI-thread drain hands it to the callback.
            // 类型化值落入 Rust 自有槽；从不过 FFI，由 GUI 线程排空交给回调。
            *payload
                .outcome_slot
                .lock()
                .unwrap_or_else(|e| e.into_inner()) =
                Some(TaskOutcome::Succeeded(_typed_value));
            { let flag = true; cxx_qt_lib::QVariant::from(&flag) }
        }
        Err(panic_info) => {
            let message = panic_message(panic_info);
            *payload
                .outcome_slot
                .lock()
                .unwrap_or_else(|e| e.into_inner()) =
                Some(TaskOutcome::Failed(TaskFailure { message }));
            { let flag = false; cxx_qt_lib::QVariant::from(&flag) }
        }
    }
}

/// Render a caught panic payload the same way `callbacks.rs` does.
/// 按 `callbacks.rs` 同样的方式渲染捕获的 panic 载荷。
/// C ABI drop function: reclaims the typed payload through its concrete
/// layout when the shim entry is destroyed. Covers every settlement path —
/// success, queued cancellation and rejection all end at entry destruction.
///
/// Threading constraint (review): the C++ entry may be destructed on ANY
/// thread — the GUI thread (explicit clear / table teardown) or a pool worker
/// (last shared_ptr reference dropped inside `run()`). The body therefore
/// touches nothing but the heap: no `TASKS` thread-local, no GUI objects.
/// `F: Send` and the `Arc<Mutex<...>>` slot make dropping the payload on a
/// worker thread sound.
/// C ABI 回收函数：shim 条目销毁时经具体布局回收类型化 payload。覆盖全部结算
/// 路径——成功、排队取消与拒绝都终结于条目销毁。
///
/// 线程约束（审查）：C++ 条目可能在**任意线程**上析构——GUI 线程（显式清理/
/// 表拆除）或池 worker（`run()` 内最后一个 shared_ptr 引用被释放）。因此函数
/// 体只触碰堆：不碰 `TASKS` thread_local、不碰任何 GUI 对象。`F: Send` 与
/// `Arc<Mutex<...>>` 槽保证在 worker 线程上丢弃 payload 是可靠的。
type TaskDropC = unsafe extern "C" fn(*const ());

unsafe extern "C" fn drop_payload_impl<F, T>(_raw: *const ())
where
    F: Send,
    T: Send,
{
    // Safety: the raw pointer is the live `Box<TrampolinePayload<F, T>>`
    // handed to the shim at create; ownership transfers back here exactly
    // once, at entry destruction — on whichever thread that happens to be
    // (see the threading constraint above; the body touches only the heap).
    // 安全性：裸指针是 create 时交给 shim 的活动
    // `Box<TrampolinePayload<F, T>>`；所有权在条目销毁时恰好一次转回此处——
    // 无论该时刻在哪个线程（见上方线程约束；函数体只触碰堆）。
    drop(unsafe { Box::from_raw(_raw as *mut TrampolinePayload<F, T>) });
}

fn panic_message(payload: Box<dyn std::any::Any + Send>) -> String {
    payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("non-string panic payload")
        .to_owned()
}

/// C 导出：shim 在 worker 线程结算后回调，把 id 推入 GUI 完成队列。C export
/// called back by the shim from the worker thread after settlement: push the
/// id into the GUI completion queue.
#[no_mangle]
pub extern "C" fn prism_host_task_finished(id: u64) {
    notify_finished(id);
}

/// C 导出：GUI 线程的排队唤醒到达时由 shim 调用，排空完成队列并调用登记的
/// 回调。C export invoked by the shim when the queued GUI-thread wake-up
/// arrives: drain the completion queue and invoke the registered callbacks.
#[no_mangle]
pub extern "C" fn prism_host_task_drain() {
    drain_completions();
}

/// Submit one task whose payload additionally carries resident data that
/// leaves with it. The keepalive closure runs nowhere; it only proves the
/// payload's lifetime governs the guarded resource (probe support; gated with
/// `selfcheck` so product builds never link it).
/// 提交一个 payload 额外携带驻留数据的任务。keepalive 闭包不被调用，只证明
/// payload 的生命周期支配被守卫的资源（探针支持；以 `selfcheck` 门控使产品构建
/// 永不链接它）。
#[cfg(feature = "selfcheck")]
pub fn run_in_pool_with_keepalive<T, F, K>(
    closure: F,
    keepalive: K,
    on_done: impl FnOnce(TaskOutcome<T>) + Send + 'static,
) -> TaskHandle
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
    K: Fn() + Send + 'static,
{
    submit_task_with_keepalive(closure, Some(keepalive), on_done, TaskBackend::Pool, SubmitPolicy::Queue, 0)
}

#[cfg(feature = "selfcheck")]
pub fn run_in_thread_with_keepalive<T, F, K>(
    closure: F,
    keepalive: K,
    on_done: impl FnOnce(TaskOutcome<T>) + Send + 'static,
) -> TaskHandle
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
    K: Fn() + Send + 'static,
{
    submit_task_with_keepalive(closure, Some(keepalive), on_done, TaskBackend::Thread, SubmitPolicy::Queue, 0)
}

#[cfg(feature = "selfcheck")]
pub fn submit_with_keepalive<T, F, K>(
    closure: F,
    keepalive: K,
    on_done: impl FnOnce(TaskOutcome<T>) + Send + 'static,
    backend: TaskBackend,
    policy: SubmitPolicy,
    priority: i32,
) -> TaskHandle
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
    K: Fn() + Send + 'static,
{
    submit_task_with_keepalive(closure, Some(keepalive), on_done, backend, policy, priority)
}

// ==================== Completion delivery ====================

/// worker 线程结算后调用：把已完成 id 推入 GUI 队列并投递一次合并唤醒。Called
/// from the worker thread after settlement: push the finished id into the GUI
/// queue and post one coalesced wake-up.
pub(crate) fn notify_finished(id: u64) {
    let queue = completion_queue();
    queue.pending.lock().unwrap_or_else(|e| e.into_inner()).push(id);
    if !queue.posted.swap(true, Ordering::AcqRel) {
        // Safety: no captured state; the shim posts to the app thread.
        // 安全性：无捕获状态；shim 向应用线程投递。
        ffi::prism_task_post_wakeup();
    }
}

/// 排空完成队列（GUI 线程）：读回终态槽并调用登记的回调。Drain the completion
/// queue (GUI thread): read the terminal-outcome slots back and invoke the
/// registered callbacks. Invoked from the shim's posted-event handler.
pub(crate) fn drain_completions() {
    let queue = completion_queue();
    let ids: Vec<u64> = {
        let mut guard = queue.pending.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *guard)
    };
    queue.posted.store(false, Ordering::Release);
    for id in ids {
        // Pop one queued completion in FIFO order; the bundled closure reads
        // the typed slot and invokes the host callback under run_guarded.
        // 按 FIFO 弹出一条排队的完成事件；捆绑闭包读类型化槽并在 run_guarded
        // 下调用宿主回调。
        let record = TASKS.with(|tasks| tasks.borrow_mut().remove(&id));
        if let Some(record) = record {
            (record.deliver)();
        }
        // The task reached a terminal state naturally: retire its shim entry
        // now so ~TaskEntry reclaims the payload on the normal path — no
        // explicit table clear required (review requirement). Rejection and
        // queued-cancellation deliveries land here too.
        // 任务已自然到达终态：立即退役其 shim 条目，使 ~TaskEntry 在正常路径上
        // 回收 payload——无需显式清表（审查要求）。拒绝与排队取消的投递同样落到
        // 这里。
        ffi::prism_task_drop_entry(id);
    }
}

/// App-teardown guard: cancel everything still running and wait behind the
/// Python exit-guard deadline. Mirrors Python `_task_exit_guard` (atexit →
/// shutdown_tasks(5000), pending only warns). The Rust host calls this from
/// `App::drop`; hosts may also call [`shutdown_tasks`] earlier themselves.
/// App 拆除守卫：取消全部仍在运行的任务并在 Python 退出守卫截止后有界等待。
/// 镜像 Python `_task_exit_guard`（atexit → shutdown_tasks(5000)，pending 仅
/// 告警）。Rust 宿主在 `App::drop` 调用它；宿主也可自己提前调用
/// [`shutdown_tasks`]。
pub(crate) fn shutdown_on_app_drop() {
    let report = shutdown_tasks(Some(TASK_EXIT_GUARD_TIMEOUT_MS));
    if report.pending > 0 {
        eprintln!(
            "prism-host: {} background task(s) still running at exit",
            report.pending
        );
    }
    // Release every shim entry (and therefore every leaked-style payload)
    // once the guard has stopped what it could.
    // 守卫尽最大努力停止之后，释放每个 shim 条目（进而释放每份 payload）。
    // The generated binding is already an unsafe fn; no extra block needed.
    // 生成的绑定本身已是 unsafe fn；无需额外块。
    ffi::prism_task_clear_entries();
}



/// Test-only: release every shim entry now (the App-teardown guard calls the
/// same path). Exposed for probes that assert payload reclamation mid-run.
/// 仅测试：现在释放每个 shim 条目（App 拆除守卫走同一路径）。供断言运行中
/// payload 回收的探针使用。
#[cfg(feature = "selfcheck")]
pub(crate) fn clear_task_entries_for_tests() {
    // The generated binding is already an unsafe fn; no extra block needed.
    // 生成的绑定本身已是 unsafe fn；无需额外块。
    ffi::prism_task_clear_entries();
}

/// Test-only: current size of the shim-side control block table — the entry
/// per submitted task that outlived no handle review flagged as the remaining
/// slow leak (review correction). Probes assert it returns to zero after all
/// handles drop and completions drain through the natural path.
/// 仅测试：shim 侧控制块表的当前大小——每任务一条、句柄全部释放后排空归零是
/// 本轮审查收口的泄漏点（审查修正）。探针断言其自然路径排空后回到零。
#[cfg(feature = "selfcheck")]
pub(crate) fn task_control_count_for_tests() -> i32 {
    // The generated binding is already an unsafe fn; no extra block needed.
    // 生成的绑定本身已是 unsafe fn；无需额外块。
    ffi::prism_task_control_count()
}

// ==================== Pool knobs ====================

/// 设置进程级 worker 上限。Set the process-wide worker ceiling over the
/// managed pool (never calling it mirrors Python's untouched `QThreadPool`
/// default). 受管池的进程级 worker 上限（从不调用时镜像 Python 未改动的
/// `QThreadPool` 默认值）。
pub fn set_max_thread_count(count: i32) {
    // Safety: plain integer knob. 安全性：普通整数旋钮。
    ffi::prism_task_set_max_thread_count(count);
}

/// 取消全部存活任务并在同一共享截止后等待。Cancel every live task and wait
/// behind one shared deadline — the mirror of Python `shutdown_tasks`.
/// `timeout_ms` 为 `None` 时无限等待。`None` waits forever.
pub fn shutdown_tasks(timeout_ms: Option<i32>) -> ShutdownReport {
    let mut requested = 0i32;
    let mut stopped = 0i32;
    let mut pending = 0i32;
    // Safety: the shim fills all three counters. 安全性：shim 填充全部三个计数。
            ffi::prism_task_shutdown(
            timeout_ms.unwrap_or(-1),
            &mut requested,
            &mut stopped,
            &mut pending,
        )
    ;
    ShutdownReport {
        requested: requested as usize,
        stopped: stopped as usize,
        pending: pending as usize,
    }
}