// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

#pragma once

#include <QString>
#include <QVariant>

#include <cstdint>

// Background-task pool shims for the Rust host (prism/TaskRunner.h bridge).
// The generic result never crosses this boundary: typed closures live on the
// Rust side and their outcome is stored in a Rust-owned slot; C++ only
// carries scheduling, state, cancellation and the structured failure text.
// Rust 宿主的后台任务池 shim（prism/TaskRunner.h 桥接）。泛型结果不过此边界：
// 类型化闭包留在 Rust 侧、结果存入 Rust 自有的槽；C++ 只承载调度、状态、取消
// 与结构化失败文本。
namespace prism_shim {

// The type-erased trampoline installed per task receives the leaked payload
// pointer created on the Rust side and returns the mirrored QVariant marker
// (true = settled successfully). The typed value never crosses this boundary;
// it stays in the Rust-owned outcome slot.
// 每个任务装入的类型擦除跳板接收 Rust 侧创建的泄漏 payload 指针，返回镜像的
// QVariant 标记（true=成功结算）。类型化值不过此边界；留在 Rust 自有的终态槽中。
typedef QVariant (*prism_task_trampoline)(const void *payload);

// Notify the GUI-thread completion queue that ``id`` finished; the posted
// wake-up drains it and invokes the registered callback.
// 通知 GUI 线程完成队列 ``id`` 已结束；投递的唤醒排空队列并调用登记的回调。
void prism_task_notify_finished(std::uint64_t id);

// Create one pending control for ``id``. ``kind``: 0 = pool, 1 = dedicated
// thread. ``priority`` mirrors Python PoolTaskOptions.priority.
// 为 ``id`` 创建一个 pending 控制块。``kind``：0=线程池，1=独立线程。
// ``priority`` 镜像 Python PoolTaskOptions.priority。
// ``dropPayload`` reclaims the leaked payload through its concrete Rust type
// when the entry is destroyed; it may be null only for entries created before
// this parameter existed (none exist — v1.0 keeps no compat aliases).
// ``dropPayload`` 在条目销毁时经具体 Rust 类型回收泄漏的 payload；仅为此参数
// 出现之前创建的条目允许为空（不存在——v1.0 不保留兼容别名）。
typedef void (*prism_task_drop)(const void *payload);

void prism_task_create(std::uint64_t id, int kind, int priority,
                       std::uintptr_t payload, std::uintptr_t trampoline,
                       std::uintptr_t dropPayload);

// Submit the control created for ``id`` on the backend chosen at create
// time. ``policy``: 0 = queue, 1 = require available. Returns false when
// REQUIRE_AVAILABLE found no idle worker (the task then settles as cancelled,
// mirroring Python TaskRejectedError).
// 把为 ``id`` 创建的控制块提交到 create 时选定的后端。``policy``：0=排队，
// 1=仅当有空闲 worker。REQUIRE_AVAILABLE 无空闲 worker 时返回 false（任务随后
// 结算为取消，镜像 Python TaskRejectedError）。
bool prism_task_submit(std::uint64_t id, int policy);

// Report one progress value from inside the running closure.
// 在运行中的闭包内上报一个进度值。
void prism_task_report_progress(std::uint64_t id, const QString &value);

// Request cooperative cancellation once; true when this call requested it.
// 请求一次协作取消；本次确实发起请求时返回 true。
bool prism_task_cancel(std::uint64_t id);

bool prism_task_cancel_requested(std::uint64_t id);

// TaskState as int: 0 pending, 1 running, 2 succeeded, 3 failed, 4 cancelled.
// TaskState 的整数编码：0 pending，1 running，2 succeeded，3 failed，
// 4 cancelled。
int prism_task_state(std::uint64_t id);

// Structured failure text (Python TaskFailure trace counterpart); empty when
// the task did not fail or the control is gone.
// 结构化失败文本（对应 Python TaskFailure 的 traceback）；任务未失败或控制块
// 已消失时为空。
QString prism_task_failure_text(std::uint64_t id);

// Last published progress value; ``outHasValue`` reports whether any was
// published. 最近发布的进度值；``outHasValue`` 指示是否发布过。
QString prism_task_progress_text(std::uint64_t id, bool &outHasValue);

// Wait until the backend stopped. ``timeoutMs < 0`` waits forever (Python
// wait(None)); returns whether the backend stopped within the budget.
// 等待后端停止。``timeoutMs < 0`` 无限等待（Python wait(None)）；返回是否在
// 预算内停止。
bool prism_task_wait_backend(std::uint64_t id, int timeoutMs);

// Process-wide worker ceiling over the managed global pool.
// 受管全局池的进程级 worker 上限。
void prism_task_set_max_thread_count(int count);
int prism_task_max_thread_count();

// Cancel every live task and wait behind one shared deadline. Fills
// ``outRequested`` / ``outStopped`` / ``outPending``. Mirrors Python
// shutdown_tasks(timeout_ms). 取消全部存活任务并在同一共享截止后等待。
// 填充 ``outRequested`` / ``outStopped`` / ``outPending``。镜像 Python
// shutdown_tasks(timeout_ms)。
void prism_task_shutdown(int timeoutMs, int &outRequested, int &outStopped,
                         int &outPending);

// Number of controls still registered (diagnostics/tests).
// 仍注册的 control 数量（诊断/测试用）。
int prism_task_active_count();

// Retire one settled entry by id; ~TaskEntry then reclaims its payload.
// Invoked from the GUI-thread completion drain, so natural settlement alone
// reclaims the payload (review requirement).
// 按 id 退役一个已结算条目；~TaskEntry 随后回收其 payload。由 GUI 线程完成排空
// 调用，因此仅自然结算即回收 payload（审查要求）。
void prism_task_drop_entry(std::uint64_t id);

// Release the last public handle's claim on ``id``: when the task already
// reached a terminal state the control-table entry is removed immediately;
// otherwise a released-pending flag is recorded and the drain retires it with
// the entry. Mirrors Python reference-counted handle lifetime instead of
// growing the table forever (review correction).
// 释放最后一个公开句柄对 ``id`` 的占用：任务已结算则立即移除控制块表条目；
// 未结算则记录待释放标志，由排空随条目一并退役。镜像 Python 引用计数的句柄
// 生命周期，而非让表无限增长（审查修正）。
void prism_task_release_handle(std::uint64_t id);

/// Test-only: current size of the shim-side control block table. Probes use
/// it to assert the table returns to zero through the natural path only.
/// 仅测试：shim 侧控制块表的当前大小。探针用它在自然路径下断言表归零。
int prism_task_control_count();

// Drop every registered entry, releasing each one's payload through its
// registered drop function. Called from the App-teardown guard so long-lived
// handle tables do not outlive the application. 丢弃全部已注册条目，经各自登记
// 的回收函数释放每个 payload。由 App 拆除守卫调用，使长存句柄表不越过应用存活。
void prism_task_clear_entries();

// Post the coalesced GUI-thread completion wake-up (called from worker
// threads after a task settles). 投递合并的 GUI 线程完成唤醒（任务结算后由
// worker 线程调用）。
void prism_task_post_wakeup();

} // namespace prism_shim