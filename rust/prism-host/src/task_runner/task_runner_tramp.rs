//! Type-erased trampoline machinery split out of its parent module to keep
//! both files under the 700-line hard limit (AGENTS.md 5.1). Crate-internal
//! only; the public facade stays in the parent module.
//! 从父模块拆出的类型擦除跳板机制，使两文件都满足 700 行硬限（AGENTS.md 5.1）。
//! 仅 crate 内部；公开门面留在父模块。

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;
use std::sync::Mutex;

use super::{TaskFailure, TaskOutcome};

/// The type-erased payload the C trampoline receives. C 跳板接收的类型擦除载荷。
pub(crate) struct TrampolinePayload<F, T> {
    pub(crate) closure: Option<F>,
    /// worker 写入终态、GUI 线程排空时读回的共享槽。The shared slot the worker
    /// writes and the GUI-thread drain reads back.
    pub(crate) outcome_slot: Arc<Mutex<Option<TaskOutcome<T>>>>,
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
    pub(crate) keepalive: Option<Box<dyn Fn() + Send>>,
}

/// The concrete C trampoline; transmuted to [`TaskTrampolineC`] per task type
/// because the shim stores one undifferentiated function pointer. 具体的 C
/// 跳板；因 shim 只存一个无差别函数指针，按任务类型 transmute 成
/// [`TaskTrampolineC`]。
/// C ABI trampoline: takes the type-erased payload pointer and converts it
/// internally, so no function-signature transmute is needed (review nicety).
/// C ABI 跳板：接收类型擦除的 payload 指针并在内部转换，因此无需转译函数签名
/// （审查顺手项）。
pub(crate) unsafe extern "C" fn trampoline_impl<F, T>(raw: *const ()) -> cxx_qt_lib::QVariant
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
pub(crate) type TaskDropC = unsafe extern "C" fn(*const ());

pub(crate) unsafe extern "C" fn drop_payload_impl<F, T>(_raw: *const ())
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
