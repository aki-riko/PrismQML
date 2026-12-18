// coding: utf-8
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// PrismQML C++ 宿主 - 后台任务池 (镜像 Python core/task_runner.py 与 _task_* 系列)
#pragma once

#include <QHash>
#include <QList>
#include <QMetaObject>
#include <QMutex>
#include <QObject>
#include <QString>
#include <QThreadPool>
#include <QVariant>

#include <condition_variable>
#include <cstdint>
#include <functional>
#include <memory>
#include <mutex>
#include <optional>
#include <vector>

namespace prism {

/// Implementation-detail helpers shared between TaskRunner.h and
/// TaskRunner.cpp; not part of the public surface. TaskRunner 内部实现辅助
/// 类型，供 .h 与 .cpp 共享；不属于公开接口。
namespace detail {
class ManagedTaskPool;
class PoolTaskRunnable;
class ThreadTaskWorker;
class ThreadTaskBackend;
} // namespace detail

/// Thrown by a task function to stop cooperatively. Mirrors Python
/// TaskCancelledError (_task_types.py). 任务函数用于协作停止的异常。
/// 镜像 Python TaskCancelledError（_task_types.py）。
class TaskCancelledError {
};

/// Public background-task states. Mirrors Python TaskState (_task_types.py).
/// 公开后台任务状态。镜像 Python TaskState（_task_types.py）。
enum class TaskState { Pending, Running, Succeeded, Failed, Cancelled };

/// Structured exception details from a background task. Mirrors Python
/// TaskFailure{_traceback}; ``error`` carries the rendered failure text
/// (host-side wrappers map it onto the Rust TaskFailure struct).
/// 后台任务的结构化失败信息。镜像 Python TaskFailure；``error`` 承载渲染后的
/// 失败文本（宿主侧封装把它映射进 Rust 的 TaskFailure 结构体）。
struct TaskFailure {
    QString error;
};

/// Control whether pool work may wait in a queue. Mirrors Python
/// PoolSubmitPolicy. ``RequireAvailable`` rejects when no worker thread is
/// currently idle. 控制线程池任务是否允许排队。镜像 Python PoolSubmitPolicy；
/// RequireAvailable 在无空闲 worker 时直接拒绝。
enum class SubmitPolicy { Queue, RequireAvailable };

/// Which backend executes one task. Mirrors Python run_in_pool vs
/// run_in_thread. 任务的执行后端。镜像 Python run_in_pool 与 run_in_thread。
enum class TaskBackendKind { Pool, Thread };

/// Outcome of one bounded shutdown attempt. Mirrors Python
/// TaskShutdownReport{requested_count, stopped_count, pending}.
/// 单次有界退出尝试的结果。镜像 Python TaskShutdownReport。
struct TaskShutdownReport {
    int requestedCount = 0;
    int stoppedCount = 0;
    int pendingCount = 0;
};

/// Internal type-erased control block. One instance per submitted task;
/// shared between the submitter, the backend runnable and the handle table.
/// Do not construct directly — use ``createTaskControl``.
/// 内部类型擦除控制块。每次提交一个实例，由提交方、后端可运行体与句柄表共享。
/// 不要直接构造——用 ``createTaskControl``。
class TaskControl {
public:
    using TaskFn = std::function<QVariant()>;
    using ProgressFn = std::function<void(const QVariant &)>;

    /// Create one control for a typed task closure. The returned object is
    /// kept alive by the active-handle registry until the backend stops.
    /// 为一个类型化任务闭包创建控制块。返回对象由活跃句柄注册表保活直到后端停止。
    static std::shared_ptr<TaskControl> create(TaskFn fn, ProgressFn progress);

    /// Create an empty control whose function and progress sink are installed
    /// later, before ``start``. Used by host shims that keep the typed closure
    /// on their own side of the boundary (the Rust host stores it in a
    /// Rust-owned slot). 创建一个空 control，其任务函数与进度汇在 ``start``
    /// 之前装入。供把类型化闭包留在自己一侧的宿主 shim 使用（Rust 宿主把它存
    /// 在 Rust 自有的槽里）。
    static std::shared_ptr<TaskControl> createEmpty();

    /// Install the task closure before submission. 提交前装入任务闭包。
    void setFunction(TaskFn fn);

    /// Install the progress sink invoked by ``reportProgress``.
    /// 装入由 ``reportProgress`` 调用的进度汇。
    void setProgressSink(ProgressFn sink);

    /// Store one published progress value without invoking the sink; used by
    /// shims whose sink writes straight back into this control.
    /// 存储一个已发布的进度值而不调用汇；供汇直接写回本 control 的 shim 使用。
    void storeProgressValue(const QVariant &value);

    /// Install a hook invoked once when a REQUIRE_AVAILABLE submission is
    /// rejected (the task has already settled as cancelled by then). Hosts
    /// use it to push the terminal outcome into their completion queues.
    /// 装入一个钩子，在 REQUIRE_AVAILABLE 提交被拒时调用一次（届时任务已结算
    /// 为取消）。宿主用它把终态推入自己的完成队列。
    void setRejectionHook(std::function<void()> hook);

    /// Install a hook invoked on the GUI thread right after a natural
    /// settlement (success / failure / cooperative cancellation of running or
    /// pre-start cancelled work). Hosts use it to retire the entry and
    /// reclaim its payload without waiting for an explicit table clear —
    /// reclamation must not depend on the test-only clear path.
    /// 装入一个钩子，在自然结算（成功/失败/运行中或启动前取消）后于 GUI 线程
    /// 立即调用一次。宿主用它退役条目并回收其 payload，而不等显式清表——回收
    /// 不得依赖仅测试使用的清表路径。
    void setSettledHook(std::function<void()> hook);

    // Submit on the calling thread; normally the Qt application thread.
    // 在调用线程提交；通常是 Qt 应用线程。
    void start(int priority, SubmitPolicy policy, TaskBackendKind kind,
               QThreadPool *pool = nullptr);

    /// Request cooperative cancellation once. Returns whether this call was
    /// the one that requested it. Queued pool work is removed and settled as
    /// cancelled without ever starting. 请求一次协作取消，返回本次是否为首次。
    /// 排队中的池任务被移除并直接结算为取消，不会启动。
    bool cancel();

    bool cancelRequested() const;
    TaskState state() const;
    std::optional<QVariant> result() const;      // Succeeded only 仅成功时
    std::optional<TaskFailure> failure() const;  // Failed only 仅失败时
    QVariant progressValue() const;              // latest published value 最近发布值
    bool progressPublished() const;
    void reportProgress(const QVariant &value);

    /// Block until the backend has stopped. ``timeoutMs < 0`` waits forever
    /// (mirrors Python ``wait(None)``); 0 polls. 阻塞至后端停止；负值无限等待
    /// （镜像 Python wait(None)），0 为轮询。
    bool waitBackend(int timeoutMs);
    bool backendStopped() const;

private:
    struct BackendHandle;
    friend class detail::ManagedTaskPool;
    friend class detail::PoolTaskRunnable;
    friend class detail::ThreadTaskWorker;
    friend class detail::ThreadTaskBackend;

    explicit TaskControl(TaskFn fn, ProgressFn progress);

    /// Publish the shared ownership of this control to the backend classes
    /// defined in TaskRunner.cpp. 把本控制块的共享所有权交给 TaskRunner.cpp
    /// 内定义的后端类。
    std::shared_ptr<TaskControl> sharedSelf() const;

    /// Drop the non-owning observer pointer once native work is gone.
    /// 原生工作结束后卸下非拥有观察者指针。
    void detachBackend() { m_backend = nullptr; }

    void execute();                 // runs on the worker thread 在工作线程运行
    void settleQueuedCancelled(bool requestCancel);
    void markBackendStopped();

    TaskFn m_fn;
    ProgressFn m_progress;
    mutable std::mutex m_mutex;
    bool m_cancelRequested = false;
    bool m_started = false;
    bool m_settled = false;
    TaskState m_state = TaskState::Pending;
    std::optional<QVariant> m_result;
    std::optional<TaskFailure> m_failure;
    QVariant m_lastProgress;
    bool m_hasProgress = false;
    bool m_backendStopped = false;
    std::condition_variable m_backendCv;
    // Ownership lives in the registry plus whatever shared_ptr the backends
    // captured at start(); this weak pointer only serves late queries after
    // the caller dropped its handle. 所有权在注册表与后端捕获的 shared_ptr；
    // 此弱指针仅供调用方丢弃句柄后的迟到查询。
    std::weak_ptr<TaskControl> m_self;
    BackendHandle *m_backend = nullptr;   // non-owning observer 非拥有观察者
    std::function<void()> m_rejectionHook;   // REQUIRE_AVAILABLE rejection 被拒钩子
    std::function<void()> m_settledHook;     // 自然结算钩子（GUI 线程调用）
};

/// Active-task registry and bounded shutdown. Mirrors Python
/// _task_registry.py + shutdown_tasks(). C++ has no atexit hook wired here:
/// hosts call ``shutdownTasks`` from their own teardown path (the Rust host
/// does so from ``App::drop`` with the Python exit-guard timeout).
/// 活跃任务注册表与有界收尾。镜像 Python _task_registry.py + shutdown_tasks()。
/// C++ 侧不自动挂接退出钩子：宿主在自己的拆除路径调用（Rust 宿主在 App::drop
/// 以 Python 退出守卫的超时值调用）。
namespace taskRunner {

/// Snapshot of every live control (Python ``_active_handles()``).
/// 全部存活控制块的快照（对应 Python ``_active_handles()``）。
QList<std::shared_ptr<TaskControl>> activeControls();

/// Cancel every live task and wait behind one shared deadline. Mirrors
/// Python ``shutdown_tasks(timeout_ms)``: each remaining budget is computed
/// against the same deadline so total waiting never exceeds the timeout.
/// 取消全部存活任务并在同一共享截止后等待。镜像 Python shutdown_tasks：
/// 每个剩余预算按同一截止时间计算，总等待不超过超时。
TaskShutdownReport shutdownTasks(int timeoutMs);

/// Drop every registered control without waiting (test support).
/// 丢弃全部已注册控制块且不等待（测试支持）。
void clearRegistry();

/// Number of controls still in the registry (Python len(_active_handles())).
/// 注册表中仍存活的 control 数量（对应 Python len(_active_handles())）。
int activeCount();

} // namespace taskRunner

/// Managed global thread pool singleton. Mirrors Python global_task_pool():
/// process-wide, created lazily. Unlike the Python TaskThreadPool, ``clear``
/// settles queued tasks as cancelled instead of dropping them silently.
/// 受管全局线程池单例。镜像 Python global_task_pool()：进程级、惰性创建。
/// 与 Python TaskThreadPool 不同，clear 把排队任务结算为取消而非静默丢弃。
QThreadPool *globalTaskPool();

/// Process-wide worker ceiling, mirroring the Python default (untouched
/// QThreadPool default). Rust hosts expose this as set_max_thread_count.
/// 进程级 worker 上限，对齐 Python 默认（不改动的 QThreadPool 默认值）。
/// Rust 宿主以 set_max_thread_count 暴露。
void setGlobalMaxThreadCount(int count);
int globalMaxThreadCount();

/// Default deadline for the Rust host's App-teardown guard. Source: Python
/// ``_task_exit_guard.EXIT_GUARD_TIMEOUT_MS = 5000`` — long enough to drain
/// a normal disk write, short enough to never hang a shutting-down process.
/// Rust 宿主 App 拆除守卫的默认截止。出处：Python
/// ``_task_exit_guard.EXIT_GUARD_TIMEOUT_MS = 5000``——足以排空一次正常写盘，
/// 又不至于让退出流程挂住。
constexpr int kTaskExitGuardTimeoutMs = 5000;

} // namespace prism