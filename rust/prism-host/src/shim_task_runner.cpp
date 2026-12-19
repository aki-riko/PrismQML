// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

#include "shim_task_runner.h"

#include "prism/TaskRunner.h"

#include <QCoreApplication>
#include <QHash>
#include <QMetaObject>
#include <QSet>
#include <QObject>
#include <QThread>

#include <atomic>
#include <mutex>

// Plain-C callbacks exported by the Rust crate (see task_runner.rs). Declared
// at global scope so this translation unit stays free of cxx includes.
// Rust crate 导出的纯 C 回调（见 task_runner.rs）。在全局作用域声明使本翻译
// 单元不依赖 cxx 头。
extern "C" {
void prism_host_task_finished(std::uint64_t id);
void prism_host_task_drain();
}

// u64-id registry bridging the Rust host's opaque task handles onto
// prism::TaskControl instances. The typed closure and its result slot live
// entirely on the Rust side; nothing generic crosses this file.
// 把 Rust 宿主的不透明任务句柄桥接到 prism::TaskControl 实例的 u64-id 注册表。
// 类型化闭包与其结果槽完全留在 Rust 侧；本文件不承载任何泛型。
namespace {

struct TaskEntry {
    ~TaskEntry();
    std::shared_ptr<prism::TaskControl> control;
    int kind = 0;
    int priority = 0;
    const void *payload = nullptr;
    prism_shim::prism_task_trampoline trampoline = nullptr;
    // Reclaims the Rust-side payload once the entry dies; every settlement
    // path ends here, so registering it reclaims the payload on all of them.
    // 条目死亡后回收 Rust 侧 payload；全部结算路径都终结于此，因此登记它即在
    // 所有路径上回收。
    prism_shim::prism_task_drop dropPayload = nullptr;
    // Mirrors Python TaskContext: the running closure polls this flag and
    // may stop cooperatively. 镜像 Python TaskContext：运行中的闭包轮询此
    // 标志并可协作停止。
    std::atomic_bool cancelRequested{false};
};

std::recursive_mutex &tableMutex() {
    static std::recursive_mutex mutex;
    return mutex;
}

QHash<std::uint64_t, std::shared_ptr<TaskEntry>> &table() {
    static QHash<std::uint64_t, std::shared_ptr<TaskEntry>> entries;
    return entries;
}

/// Controls that outlive their entries: handle queries keep answering after
/// natural retirement, mirroring Python handles that stay observable after
/// release. Unlike Python's reference counting the table would otherwise only
/// grow, so ``prism_task_release_handle`` removes an entry once the last
/// public handle is gone (review correction): settled tasks drop immediately,
/// unsettled ones are recorded here and retired by the drain.
/// 比条目更长寿的控制块：自然退役后句柄查询继续应答，镜像 Python 释放后仍可观察
/// 的句柄。与 Python 的引用计数不同，否则表只增不减，因此
/// ``prism_task_release_handle`` 在最后一个公开句柄消失后移除条目（审查修正）：
/// 已结算者立即移除，未结算者记于此并由排空退役。
QHash<std::uint64_t, std::shared_ptr<prism::TaskControl>> &controlTable() {
    static QHash<std::uint64_t, std::shared_ptr<prism::TaskControl>> controls;
    return controls;
}

/// Ids whose last handle was released while still unsettled; drained later.
/// 最后一个句柄已释放但尚未结算的 id；随后排空处理。
QSet<std::uint64_t> &releasedPending() {
    static QSet<std::uint64_t> pending;
    return pending;
}

std::shared_ptr<prism::TaskControl> resolveControl(std::uint64_t id) {
    {
        std::lock_guard<std::recursive_mutex> lock(tableMutex());
        const auto entryIt = table().constFind(id);
        if (entryIt != table().cend() && entryIt.value() &&
            entryIt.value()->control)
            return entryIt.value()->control;
        const auto controlIt = controlTable().constFind(id);
        if (controlIt != controlTable().cend())
            return controlIt.value();
        return nullptr;
    }
}

std::shared_ptr<TaskEntry> findEntry(std::uint64_t id) {
    std::lock_guard<std::recursive_mutex> lock(tableMutex());
    const auto it = table().constFind(id);
    return it == table().constEnd() ? nullptr : it.value();
}

} // namespace

// ==================== GUI-thread completion drain ====================

namespace {

/// Post the coalesced completion wake-up onto the GUI thread with a queued
/// invocation; Qt guarantees delivery on the receiving thread, mirroring
/// Python's queued signal relay. No moc needed: the functor overload of
/// ``QMetaObject::invokeMethod`` does not require a registered meta-object.
/// 以排队调用把合并完成唤醒投到 GUI 线程；Qt 保证在接收线程上送达，镜像
/// Python 的排队信号中继。无需 moc：``QMetaObject::invokeMethod`` 的 functor
/// 重载不要求已注册的元对象。
void postCompletionWakeUp() {
    QCoreApplication *app = QCoreApplication::instance();
    if (app == nullptr)
        return;
    QMetaObject::invokeMethod(app, []() { prism_host_task_drain(); },
                              Qt::QueuedConnection);
}

} // namespace

namespace prism_shim {

void prism_task_post_wakeup() { postCompletionWakeUp(); }

} // namespace prism_shim

namespace {

TaskEntry::~TaskEntry() {
    if (dropPayload != nullptr && payload != nullptr)
        dropPayload(payload);
}

} // namespace

namespace prism_shim {

void prism_task_create(std::uint64_t id, int kind, int priority,
                       std::uintptr_t payloadAddress,
                       std::uintptr_t trampolineAddress,
                       std::uintptr_t dropPayloadAddress) {
    // The Rust side passes all three as raw addresses; reinterpret them back.
    // Rust 侧以裸地址传入三者；在此解释回指针。
    const void *payload = reinterpret_cast<const void *>(payloadAddress);
    auto trampoline =
        reinterpret_cast<prism_shim::prism_task_trampoline>(trampolineAddress);
    auto dropPayload =
        reinterpret_cast<prism_shim::prism_task_drop>(dropPayloadAddress);
    std::lock_guard<std::recursive_mutex> lock(tableMutex());
    auto entry = std::make_shared<TaskEntry>();
    entry->kind = kind;
    entry->priority = priority;
    entry->payload = payload;
    entry->trampoline = trampoline;
    entry->dropPayload = dropPayload;
    entry->control = prism::TaskControl::createEmpty();
    // The C++ task function invokes the Rust trampoline on the worker thread
    // and then notifies the GUI-thread completion queue. The typed value
    // never crosses this boundary; only the mirrored marker does.
    // C++ 任务函数在 worker 线程上调用 Rust 跳板，然后通知 GUI 线程完成队列。
    // 类型化值不过此边界；只有镜像标记过界。
    std::weak_ptr<TaskEntry> weak = entry;
    // A REQUIRE_AVAILABLE rejection settles inside start(); push the terminal
    // outcome into the GUI queue the same way a finished task does.
    // REQUIRE_AVAILABLE 被拒时在 start() 内结算；以与完成任务相同的方式把终态
    // 推入 GUI 队列。
    entry->control->setRejectionHook([id]() { prism_task_notify_finished(id); });
    // Natural settlements (success / failure / cooperative or queued
    // cancellation) notify the same way, so the GUI-thread drain can retire
    // the entry and reclaim the payload without any explicit table clear
    // (review requirement: reclamation must ride the normal path).
    // 自然结算（成功/失败/协作或排队取消）以同样方式通知，使 GUI 线程排空得以
    // 退役条目并回收 payload，而不依赖任何显式清表（审查要求：回收必须走正常
    // 路径）。
    entry->control->setSettledHook([id]() { prism_task_notify_finished(id); });
    entry->control->setFunction([weak, id]() -> QVariant {
        const std::shared_ptr<TaskEntry> shared = weak.lock();
        if (!shared || shared->trampoline == nullptr)
            return QVariant(false);
        const QVariant result = shared->trampoline(shared->payload);
        prism_task_notify_finished(id);
        return result;
    });
    // The sink publishes directly into the control's stored value: routing
    // it back through reportProgress would recurse (reportProgress invokes
    // the sink itself). 汇直接写入 control 的存储值：经 reportProgress 回路由
    // 会递归（reportProgress 自身调用汇）。
    entry->control->setProgressSink([control = entry->control](const QVariant &value) {
        control->storeProgressValue(value);
    });
    table().insert(id, entry); // QHash<u64, shared_ptr<TaskEntry>>
    controlTable().insert(id, entry->control);
}

void prism_task_notify_finished(std::uint64_t id) {
    prism_host_task_finished(id);
}

bool prism_task_submit(std::uint64_t id, int policy) {
    auto entry = findEntry(id);
    if (entry == nullptr || entry->control == nullptr)
        return false;
    const auto submitPolicy =
        policy == 1 ? prism::SubmitPolicy::RequireAvailable : prism::SubmitPolicy::Queue;
    const auto kind = entry->kind == 1 ? prism::TaskBackendKind::Thread
                                       : prism::TaskBackendKind::Pool;
    entry->control->start(entry->priority, submitPolicy, kind);
    // REQUIRE_AVAILABLE rejection settles the task as cancelled inside
    // start(); the Rust side observes it through prism_task_state.
    // REQUIRE_AVAILABLE 被拒时 start() 内部已把任务结算为取消；Rust 侧经
    // prism_task_state 观察到该状态。
    return true;
}

void prism_task_report_progress(std::uint64_t id, const QString &value) {
    auto entry = findEntry(id);
    if (entry == nullptr || entry->control == nullptr)
        return;
    entry->control->reportProgress(QVariant(value));
}

bool prism_task_cancel(std::uint64_t id) {
    auto entry = findEntry(id);
    const std::shared_ptr<prism::TaskControl> control =
        entry != nullptr ? entry->control : resolveControl(id);
    if (control == nullptr)
        return false;
    const bool requested = control->cancel();
    if (requested && entry != nullptr)
        entry->cancelRequested.store(true);
    return requested;
}

bool prism_task_cancel_requested(std::uint64_t id) {
    auto entry = findEntry(id);
    if (entry != nullptr && entry->cancelRequested.load())
        return true;
    const auto control = resolveControl(id);
    return control != nullptr && control->cancelRequested();
}

int prism_task_state(std::uint64_t id) {
    const auto control = resolveControl(id);
    if (control == nullptr)
        return -1;
    switch (control->state()) {
    case prism::TaskState::Pending:
        return 0;
    case prism::TaskState::Running:
        return 1;
    case prism::TaskState::Succeeded:
        return 2;
    case prism::TaskState::Failed:
        return 3;
    case prism::TaskState::Cancelled:
        return 4;
    }
    return -1;
}

QString prism_task_failure_text(std::uint64_t id) {
    const auto control = resolveControl(id);
    if (control == nullptr)
        return QString();
    const auto failure = control->failure();
    return failure.has_value() ? failure->error : QString();
}

QString prism_task_progress_text(std::uint64_t id, bool &outHasValue) {
    outHasValue = false;
    const auto control = resolveControl(id);
    if (control == nullptr)
        return QString();
    outHasValue = control->progressPublished();
    return control->progressValue().toString();
}

bool prism_task_wait_backend(std::uint64_t id, int timeoutMs) {
    const auto control = resolveControl(id);
    if (control == nullptr)
        return true;
    return control->waitBackend(timeoutMs);
}

void prism_task_set_max_thread_count(int count) {
    prism::setGlobalMaxThreadCount(count);
}

int prism_task_max_thread_count() { return prism::globalMaxThreadCount(); }

void prism_task_shutdown(int timeoutMs, int &outRequested, int &outStopped,
                         int &outPending) {
    const auto report = prism::taskRunner::shutdownTasks(timeoutMs);
    outRequested = report.requestedCount;
    outStopped = report.stoppedCount;
    outPending = report.pendingCount;
}

int prism_task_active_count() { return prism::taskRunner::activeCount(); }

void prism_task_drop_entry(std::uint64_t id) {
    std::lock_guard<std::recursive_mutex> lock(tableMutex());
    table().remove(id);
    // The terminal notification arrives through the same drain; retire the
    // control-table entry together with it when no handle remains.
    // 终态通知经同一排空到达；无剩余句柄时随之一并退役控制块表条目。
    if (releasedPending().contains(id)) {
        releasedPending().remove(id);
        controlTable().remove(id);
    }
}

void prism_task_release_handle(std::uint64_t id) {
    std::lock_guard<std::recursive_mutex> lock(tableMutex());
    const auto controlIt = controlTable().constFind(id);
    if (controlIt == controlTable().cend())
        return;
    const auto state = controlIt.value()->state();
    const bool settled = state != prism::TaskState::Pending &&
                         state != prism::TaskState::Running;
    if (settled && !table().contains(id)) {
        // No live entry and a terminal state: nothing left to observe.
        // 无活动条目且已终态：没有可再观察的东西。
        controlTable().remove(id);
        return;
    }
    releasedPending().insert(id);
}

int prism_task_control_count() {
    std::lock_guard<std::recursive_mutex> lock(tableMutex());
    return static_cast<int>(controlTable().size());
}

void prism_task_clear_entries() {
    QHash<std::uint64_t, std::shared_ptr<TaskEntry>> detached;
    {
        std::lock_guard<std::recursive_mutex> lock(tableMutex());
        detached = table();
        table().clear();
        controlTable().clear();
    }
    // Detached entries die here; ~TaskEntry reclaims each payload.
    // 脱管条目在此销毁；~TaskEntry 回收每个 payload。
}

} // namespace prism_shim