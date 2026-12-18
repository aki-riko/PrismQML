// coding: utf-8
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// PrismQML C++ 宿主 - 后台任务池实现 (镜像 Python core/task_runner.py 与
// _task_pool/_task_backends/_task_execution/_task_registry/_task_exit_guard)
#include "prism/TaskRunner.h"

#include <QCoreApplication>
#include <QMetaObject>
#include <QMutex>
#include <QRunnable>
#include <QThread>

#include <atomic>
#include <chrono>

namespace prism {

namespace {

std::recursive_mutex &registryMutex() {
    static std::recursive_mutex mutex;
    return mutex;
}

QList<std::shared_ptr<TaskControl>> &controlRegistry() {
    static QList<std::shared_ptr<TaskControl>> controls;
    return controls;
}

int remainingBudgetMs(const std::chrono::steady_clock::time_point &deadline,
                      bool bounded) {
    if (!bounded)
        return -1;
    const auto left =
        std::chrono::duration_cast<std::chrono::milliseconds>(
            deadline - std::chrono::steady_clock::now())
            .count();
    return left > 0 ? static_cast<int>(left) : 0;
}

} // namespace

// ==================== TaskControl::BackendHandle ====================

struct TaskControl::BackendHandle {
    virtual ~BackendHandle() = default;
    // Ask the backend to stop cooperatively (queue removal / interruption).
    // 请求后端协作停止（移除队列 / 中断）。
    virtual void requestCancel() {}
    // Wait until the owned native thread object has fully finished.
    // 等待所属原生线程对象完全结束。
    virtual bool waitForThread(int timeoutMs) { return true; }
};

// ==================== Queue-tracked global pool ====================

namespace detail {

/// QThreadPool subclass that settles its managed queued tasks as cancelled
/// when cleared, mirroring Python TaskThreadPool.clear(). The queue map is
/// guarded by its own mutex so ``clear`` and task submission cannot
/// interleave. 记录受管排队任务的 QThreadPool 子类：clear 时把排队任务结算为
/// 取消，镜像 Python TaskThreadPool.clear()。队列映射由自有互斥锁保护，
/// clear 与提交不会交错。
class ManagedTaskPool final : public QThreadPool {
public:
    using QThreadPool::QThreadPool;

    /// Submit with queue tracking; returns false when REQUIRE_AVAILABLE had
    /// no idle worker. 带队列跟踪地提交；REQUIRE_AVAILABLE 无空闲 worker 时
    /// 返回 false。
    bool startTracked(QRunnable *runnable,
                      const std::shared_ptr<TaskControl> &control, int priority,
                      bool requireAvailable) {
        {
            QMutexLocker locker(&m_queueMutex);
            m_queued.insert(runnable, control);
        }
        const bool started =
            requireAvailable ? tryStart(runnable) : (start(runnable, priority), true);
        if (!started) {
            QMutexLocker locker(&m_queueMutex);
            m_queued.remove(runnable);
        }
        return started;
    }

    /// Remove a still-queued runnable from both queues and settle it as
    /// cancelled; returns whether this call took it. Mirrors Python
    /// ``_try_take_task`` + ``cancel_from_pool_clear``. 从两个队列同时移除仍
    /// 排队的 runnable 并结算为取消，返回本次是否取走。镜像 Python
    /// ``_try_take_task`` + ``cancel_from_pool_clear``。
    bool takeAndSettle(QRunnable *runnable) {
        std::shared_ptr<TaskControl> control;
        {
            QMutexLocker locker(&m_queueMutex);
            const auto it = m_queued.constFind(runnable);
            if (it == m_queued.cend()) {
                std::printf("MARKER takeAndSettle not-in-map\n");
                std::fflush(stdout);
                return false;
            }
            control = it.value();
            m_queued.erase(it);
        }
        const bool taken = tryTake(runnable);
        std::printf("MARKER takeAndSettle tryTake=%d\n", taken ? 1 : 0);
        std::fflush(stdout);
        if (!taken)
            return false;
        if (control)
            control->settleQueuedCancelled(false);
        return true;
    }

    /// Called from ``run()`` on a worker thread: drop queue tracking once
    /// execution begins. 在 worker 线程的 run() 中调用：开始执行后移除队列跟踪。
    void markStarted(QRunnable *runnable) {
        QMutexLocker locker(&m_queueMutex);
        m_queued.remove(runnable);
    }

    void clear() {
        QList<QPair<QRunnable *, std::shared_ptr<TaskControl>>> detached;
        {
            QMutexLocker locker(&m_queueMutex);
            for (auto it = m_queued.cbegin(); it != m_queued.cend(); ++it)
                detached.append(qMakePair(it.key(), it.value()));
            m_queued.clear();
        }
        // Take every still-queued task out of the base queue before
        // settling it, mirroring Python clear(): cancel the managed ones,
        // then super().clear() removes whatever is left. 先把仍排队的任务从
        // 基类队列取走再结算，镜像 Python clear()：受管任务取消后
        // super().clear() 清掉剩余。
        for (const auto &entry : detached)
            tryTake(entry.first);
        for (const auto &entry : detached) {
            if (entry.second)
                entry.second->settleQueuedCancelled(true);
        }
    }

private:
    QMutex m_queueMutex;
    QHash<QRunnable *, std::shared_ptr<TaskControl>> m_queued;
};

/// Managed global pool singleton. Lazily created on first access, like
/// Python ``global_task_pool()``. 受管全局池单例，首次访问时惰性创建，
/// 对齐 Python ``global_task_pool()``。
ManagedTaskPool &managedPool() {
    static ManagedTaskPool *pool = new ManagedTaskPool();
    return *pool;
}

} // namespace detail

QThreadPool *globalTaskPool() { return &detail::managedPool(); }

void setGlobalMaxThreadCount(int count) {
    detail::managedPool().setMaxThreadCount(count);
}

int globalMaxThreadCount() { return detail::managedPool().maxThreadCount(); }

// ==================== Pool backend ====================

namespace detail {

class PoolTaskRunnable final : public QRunnable, public TaskControl::BackendHandle {
public:
    explicit PoolTaskRunnable(const std::shared_ptr<TaskControl> &control)
        : m_control(control) {
        // Non-auto-delete is required for safe tryTake use (ABA), exactly
        // like Python _PoolRunnable. 关闭自动删除才能安全 tryTake（ABA），
        // 与 Python _PoolRunnable 一致。
        setAutoDelete(false);
    }

    void run() override {
        detail::managedPool().markStarted(this);
        m_control->execute();
    }

    // Queued cancellation goes through the pool's tracked queue: cancel()
    // calls takeAndSettle so the task never starts. An empty override keeps
    // the polymorphic call site uniform. 排队取消经池的受管队列：cancel() 调
    // takeAndSettle 使任务不致启动；空实现保持多态调用点统一。
    void requestCancel() override {}

private:
    std::shared_ptr<TaskControl> m_control;
};

} // namespace detail

// ==================== Thread backend ====================

namespace detail {

class ThreadTaskWorker final : public QObject {
    Q_OBJECT
public:
    explicit ThreadTaskWorker(const std::shared_ptr<TaskControl> &control)
        : m_control(control) {}

    void execute() {
        m_control->execute();
        emit executeFinished();
    }

signals:
    void executeFinished();

private:
    std::shared_ptr<TaskControl> m_control;
};

class ThreadTaskBackend final : public TaskControl::BackendHandle {
public:
    explicit ThreadTaskBackend(const std::shared_ptr<TaskControl> &control)
        : m_thread(std::make_unique<QThread>()),
          m_worker(std::make_unique<ThreadTaskWorker>(control)) {
        m_worker->moveToThread(m_thread.get());
        QObject::connect(m_worker.get(), &ThreadTaskWorker::executeFinished, m_thread.get(),
                &QThread::quit, Qt::DirectConnection);
        QObject::connect(m_worker.get(), &ThreadTaskWorker::executeFinished,
                m_worker.get(), &QObject::deleteLater);
    }

    ~ThreadTaskBackend() override {
        // Destroying a QThread while its thread still runs aborts the process
        // on Windows (0xC0000409): bounded wait mirrors the Python exit
        // guard. 线程仍在运行时销毁 QThread 会在 Windows 上中止进程
        // （0xC0000409）：有界等待对齐 Python 退出守卫。
        if (m_thread && !m_thread->isFinished())
            m_thread->wait(kTaskExitGuardTimeoutMs);
    }

    void start() {
        // Queue ``execute`` instead of connecting QThread::started: the new
        // thread's event loop delivers it, so the worker has no sender
        // (mirrors Python _ThreadBackend.start). 排队调用 execute 而不连接
        // QThread::started：由新线程事件循环投递，worker 没有发送方
        // （镜像 Python _ThreadBackend.start）。
        ThreadTaskWorker *worker = m_worker.get();
        QMetaObject::invokeMethod(
            worker, [worker]() { worker->execute(); }, Qt::QueuedConnection);
        m_thread->start();
    }

    void requestCancel() override { m_thread->requestInterruption(); }

    bool waitForThread(int timeoutMs) override {
        return timeoutMs < 0 ? m_thread->wait() : m_thread->wait(timeoutMs);
    }

private:
    std::unique_ptr<QThread> m_thread;
    std::unique_ptr<ThreadTaskWorker> m_worker;
};

} // namespace detail



// ==================== TaskControl implementation ====================

TaskControl::TaskControl(TaskFn fn, ProgressFn progress)
    : m_fn(std::move(fn)), m_progress(std::move(progress)) {}

std::shared_ptr<TaskControl> TaskControl::create(TaskFn fn, ProgressFn progress) {
    // Constructed inside the member function so the private constructor is
    // visible to make_shared's allocator. 在成员函数内构造，使私有构造函数
    // 对 make_shared 的分配器可见。
    auto control = std::shared_ptr<TaskControl>(new TaskControl(std::move(fn), std::move(progress)));
    control->m_self = control;
    {
        std::lock_guard<std::recursive_mutex> lock(registryMutex());
        controlRegistry().append(control);
    }
    return control;
}

std::shared_ptr<TaskControl> TaskControl::createEmpty() {
    // Constructed inside the member function so the private constructor is
    // visible to make_shared's allocator. 在成员函数内构造，使私有构造函数
    // 对 make_shared 的分配器可见。
    auto control = std::shared_ptr<TaskControl>(new TaskControl(nullptr, nullptr));
    control->m_self = control;
    {
        std::lock_guard<std::recursive_mutex> lock(registryMutex());
        controlRegistry().append(control);
    }
    return control;
}

void TaskControl::setFunction(TaskFn fn) {
    std::lock_guard<std::mutex> lock(m_mutex);
    m_fn = std::move(fn);
}

void TaskControl::setProgressSink(ProgressFn sink) {
    std::lock_guard<std::mutex> lock(m_mutex);
    m_progress = std::move(sink);
}

void TaskControl::setRejectionHook(std::function<void()> hook) {
    std::lock_guard<std::mutex> lock(m_mutex);
    m_rejectionHook = std::move(hook);
}

void TaskControl::setSettledHook(std::function<void()> hook) {
    std::lock_guard<std::mutex> lock(m_mutex);
    m_settledHook = std::move(hook);
}

void TaskControl::storeProgressValue(const QVariant &value) {
    std::lock_guard<std::mutex> lock(m_mutex);
    m_lastProgress = value;
    m_hasProgress = true;
}

std::shared_ptr<TaskControl> TaskControl::sharedSelf() const {
    if (!m_self.expired())
        return m_self.lock();
    return nullptr;
}

void TaskControl::start(int priority, SubmitPolicy policy, TaskBackendKind kind,
                        QThreadPool *pool) {
    Q_UNUSED(pool);
    // The registry keeps one shared_ptr alive, so ``this`` stays valid for
    // the whole call; backends capture their own shared_ptr so the control
    // survives even when the submitter drops its handle early.
    // 注册表保活一份 shared_ptr，``this`` 在整个调用期间有效；后端各自捕获
    // shared_ptr，提交方提前丢弃句柄时控制块依然存活。
    std::shared_ptr<TaskControl> self = sharedSelf();
    if (!self)
        self.reset(this); // fallback: keep one extra reference 兜底：多持一份引用
    // ``m_started`` marks backend execution beginning, not submission: a
    // queued task cancelled before dispatch must still settle as cancelled
    // (mirrors Python: only ``run()`` sets the running state).
    // ``m_started`` 标记后端开始执行而非提交：派发前被取消的排队任务仍须
    // 结算为取消（镜像 Python：只有 run() 置运行态）。
    if (kind == TaskBackendKind::Thread) {
        auto *backend = new detail::ThreadTaskBackend(self);
        m_backend = backend;
        backend->start();
        return;
    }
    auto *runnable = new detail::PoolTaskRunnable(self);
    m_backend = runnable;
    auto *managed = dynamic_cast<detail::ManagedTaskPool *>(globalTaskPool());
    const bool started = managed->startTracked(
        runnable, self, priority, policy == SubmitPolicy::RequireAvailable);
    if (!started) {
        // REQUIRE_AVAILABLE rejected: settle as cancelled right away, like
        // Python's TaskRejectedError path (_start_pool_backend), and notify
        // the host so the terminal outcome reaches the GUI queue.
        // REQUIRE_AVAILABLE 被拒：立即结算为取消，对齐 Python
        // TaskRejectedError 路径（_start_pool_backend），并通知宿主使终态
        // 进入 GUI 队列。
        m_backend = nullptr;
        delete runnable;
        settleQueuedCancelled(false);
        if (m_rejectionHook)
            m_rejectionHook();
    }
}

bool TaskControl::cancel() {
    BackendHandle *backend = nullptr;
    {
        std::lock_guard<std::mutex> lock(m_mutex);
        if (m_settled || m_cancelRequested)
            return false;
        m_cancelRequested = true;
        backend = m_backend;
    }
    // Queued pool work never starts: take it off the tracked queue and
    // settle it here. Mirrors Python TaskHandle.cancel() -> backend.
    // request_cancel() -> _cancel_queued(). 排队中的池任务不致启动：从受管
    // 队列取走并就地结算。镜像 Python TaskHandle.cancel() →
    // backend.request_cancel() → _cancel_queued()。
    auto *runnable = dynamic_cast<detail::PoolTaskRunnable *>(backend);
    if (runnable != nullptr) {
        detail::managedPool().takeAndSettle(runnable);
        std::lock_guard<std::mutex> lock(m_mutex);
        m_backend = nullptr;
        delete runnable;
        return true;
    }
    if (backend)
        backend->requestCancel();
    return true;
}

bool TaskControl::cancelRequested() const {
    std::lock_guard<std::mutex> lock(m_mutex);
    return m_cancelRequested;
}

TaskState TaskControl::state() const {
    std::lock_guard<std::mutex> lock(m_mutex);
    return m_state;
}

std::optional<QVariant> TaskControl::result() const {
    std::lock_guard<std::mutex> lock(m_mutex);
    if (m_state == TaskState::Succeeded)
        return m_result;
    return std::nullopt;
}

std::optional<TaskFailure> TaskControl::failure() const {
    std::lock_guard<std::mutex> lock(m_mutex);
    if (m_state == TaskState::Failed)
        return m_failure;
    return std::nullopt;
}

QVariant TaskControl::progressValue() const {
    std::lock_guard<std::mutex> lock(m_mutex);
    return m_lastProgress;
}

bool TaskControl::progressPublished() const {
    std::lock_guard<std::mutex> lock(m_mutex);
    return m_hasProgress;
}

void TaskControl::reportProgress(const QVariant &value) {
    {
        std::lock_guard<std::mutex> lock(m_mutex);
        m_lastProgress = value;
        m_hasProgress = true;
    }
    if (m_progress)
        m_progress(value);
}

bool TaskControl::waitBackend(int timeoutMs) {
    std::unique_lock<std::mutex> lock(m_mutex);
    if (timeoutMs < 0) {
        m_backendCv.wait(lock, [this] { return m_backendStopped; });
        return true;
    }
    return m_backendCv.wait_for(lock, std::chrono::milliseconds(timeoutMs),
                                [this] { return m_backendStopped; });
}

bool TaskControl::backendStopped() const {
    std::lock_guard<std::mutex> lock(m_mutex);
    return m_backendStopped;
}

void TaskControl::execute() {
    bool running = false;
    std::function<void()> preStartHook;
    {
        std::lock_guard<std::mutex> lock(m_mutex);
        if (m_cancelRequested) {
            m_settled = true;
            m_state = TaskState::Cancelled;
            preStartHook = m_settledHook;
        } else {
            m_started = true;
            m_state = TaskState::Running;
            running = true;
        }
    }
    if (!running && preStartHook) {
        // Cancellation observed before the work started: still a natural
        // settlement, retire the entry through the same hook.
        // 工作开始前已观察到取消：同样是自然结算，经同一钩子退役条目。
        preStartHook();
    }
    if (running) {
        TaskState settle = TaskState::Succeeded;
        QVariant payload;
        std::optional<TaskFailure> failure;
        try {
            payload = m_fn ? m_fn() : QVariant();
        } catch (const TaskCancelledError &) {
            settle = TaskState::Cancelled;
        } catch (...) {
            // Structured failure payload mirrors Python _task_failures.py:
            // the rendered text is all a C++ host carries across this
            // boundary. 结构化失败载荷镜像 Python _task_failures.py：渲染
            // 文本是跨此边界携带的全部信息。
            settle = TaskState::Failed;
            try {
                throw;
            } catch (const std::exception &error) {
                failure = TaskFailure{QString::fromUtf8(error.what())};
            } catch (...) {
                failure = TaskFailure{QStringLiteral("non-standard exception")};
            }
        }
        std::function<void()> settledHook;
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            if (!m_settled) {
                // A cancellation requested while running wins over success,
                // exactly like Python (_task_execution.py run()).
                // 运行中到达的取消优先于成功，与 Python 完全一致。
                if (settle == TaskState::Succeeded && m_cancelRequested)
                    settle = TaskState::Cancelled;
                m_settled = true;
                m_state = settle;
                if (settle == TaskState::Succeeded)
                    m_result = payload;
                else if (settle == TaskState::Failed && failure)
                    m_failure = *failure;
            }
            settledHook = m_settledHook;
        }
        // Fire outside the lock: the hook may re-enter the control (the Rust
        // side pushes into its own queue and posts a queued wake-up).
        // 在锁外触发：钩子可能重入 control（Rust 侧推入自有队列并投递排队唤醒）。
        if (settledHook)
            settledHook();
    }
    markBackendStopped();
}

void TaskControl::settleQueuedCancelled(bool requestCancelFlag) {
    bool settledHere = false;
    {
        std::lock_guard<std::mutex> lock(m_mutex);
        // Pool-clear path: the cancellation flag is raised as well, exactly
        // like Python cancel_from_pool_clear() (mirrors _try_take_task with
        // request_control=True). 池清理路径同时置起取消标志，与 Python
        // cancel_from_pool_clear()（request_control=True）一致。
        if (requestCancelFlag && !m_settled)
            m_cancelRequested = true;
        if (!m_started && !m_settled) {
            m_settled = true;
            m_state = TaskState::Cancelled;
            settledHere = true;
        }
    }
    if (settledHere) {
        std::function<void()> settledHook;
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            settledHook = m_settledHook;
        }
        detachBackend();
        markBackendStopped();
        // Queued cancellation before start is a natural settlement: the host
        // retires the entry through the same hook (review requirement — the
        // rejection/queued paths must reclaim without an explicit clear).
        // 启动前的排队取消同样是自然结算：宿主经同一钩子退役条目（审查要求——
        // 拒绝/排队路径不得依赖显式清表即回收）。
        if (settledHook)
            settledHook();
    }
}

void TaskControl::markBackendStopped() {
    {
        std::lock_guard<std::mutex> lock(m_mutex);
        m_backendStopped = true;
    }
    m_backendCv.notify_all();
}

// ==================== Registry & shutdown ====================

namespace taskRunner {

QList<std::shared_ptr<TaskControl>> activeControls() {
    std::lock_guard<std::recursive_mutex> lock(registryMutex());
    return controlRegistry();
}

TaskShutdownReport shutdownTasks(int timeoutMs) {
    QList<std::shared_ptr<TaskControl>> handles;
    {
        std::lock_guard<std::recursive_mutex> lock(registryMutex());
        handles = controlRegistry();
    }
    TaskShutdownReport report;
    report.requestedCount = static_cast<int>(handles.size());
    const auto deadline =
        std::chrono::steady_clock::now() + std::chrono::milliseconds(timeoutMs);
    const bool bounded = timeoutMs >= 0;
    for (const auto &control : handles) {
        if (!control)
            continue;
        control->cancel();
        const int budget = remainingBudgetMs(deadline, bounded);
        if (control->waitBackend(budget)) {
            ++report.stoppedCount;
            std::lock_guard<std::recursive_mutex> lock(registryMutex());
            controlRegistry().removeAll(control);
        } else {
            ++report.pendingCount;
        }
    }
    return report;
}

void clearRegistry() {
    std::lock_guard<std::recursive_mutex> lock(registryMutex());
    controlRegistry().clear();
}

int activeCount() {
    std::lock_guard<std::recursive_mutex> lock(registryMutex());
    return static_cast<int>(controlRegistry().size());
}

} // namespace taskRunner

} // namespace prism

#include "TaskRunner.moc"