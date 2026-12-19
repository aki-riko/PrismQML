// coding: utf-8
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// PrismQML C++ 任务池 headless 测试 (镜像 Python tests/test_task_runner.py
// 与 tests/test_task_runner_shutdown.py 的行为契约)
#include "prism/TaskRunner.h"
#include "TestProcess.h"

#include <QCoreApplication>
#include <QDebug>
#include <QThread>

#include <atomic>
#include <memory>
#include <stdexcept>

static int g_failed = 0;
#define CHECK(cond, name) do { \
    if (cond) qInfo() << "  PASS:" << name; \
    else { qCritical() << "  FAIL:" << name; ++g_failed; } \
} while (0)

using namespace prism;

/// Two-phase capture helper: create with a placeholder closure that reads
/// ``slot``, then fill ``slot`` before start. Lambdas capture by value at
/// create() time, so anything the closure needs from its own control must
/// cross through this indirection. 两阶段捕获助手：先用读 ``slot`` 的占位闭包
/// create，再在 start 前填充 ``slot``。lambda 在 create 时按值捕获，闭包需要
/// 的自身控制块必须经这层间接跨过。
template <class F>
std::shared_ptr<TaskControl> createWithSlot(F factory) {
    std::shared_ptr<std::shared_ptr<TaskControl>> slot =
        std::make_shared<std::shared_ptr<TaskControl>>();
    auto control =
        TaskControl::create([slot, factory]() -> QVariant { return factory(slot); },
                            nullptr);
    *slot = control;
    return control;
}

static void testSubmitAndComplete() {
    qInfo() << "=== 提交与完成 ===";
    auto control = TaskControl::create([]() -> QVariant { return 42; }, nullptr);
    control->start(0, SubmitPolicy::Queue, TaskBackendKind::Pool);
    CHECK(control->waitBackend(5000), "池任务在超时前结束");
    CHECK(control->state() == TaskState::Succeeded, "正常返回结算为 Succeeded");
    const auto result = control->result();
    CHECK(result.has_value() && result->toInt() == 42, "成功结果可查询");
    CHECK(!control->failure().has_value(), "成功时无失败载荷");
    taskRunner::clearRegistry();
}

static void testFailurePayload() {
    qInfo() << "=== 失败载荷 ===";
    auto control = TaskControl::create(
        []() -> QVariant { throw std::runtime_error("boom-real-data"); }, nullptr);
    control->start(0, SubmitPolicy::Queue, TaskBackendKind::Pool);
    CHECK(control->waitBackend(5000), "失败任务在超时前结束");
    CHECK(control->state() == TaskState::Failed, "异常结算为 Failed");
    const auto failure = control->failure();
    CHECK(failure.has_value() && failure->error == QStringLiteral("boom-real-data"),
          "失败载荷携带异常文本");
    CHECK(!control->result().has_value(), "失败时无成功结果");
    taskRunner::clearRegistry();
}

static void testCancelRequestedError() {
    qInfo() << "=== TaskCancelledError ===";
    auto control = TaskControl::create(
        []() -> QVariant { throw TaskCancelledError{}; }, nullptr);
    control->start(0, SubmitPolicy::Queue, TaskBackendKind::Pool);
    CHECK(control->waitBackend(5000), "取消异常任务在超时前结束");
    CHECK(control->state() == TaskState::Cancelled,
          "抛 TaskCancelledError 结算为 Cancelled");
    taskRunner::clearRegistry();
}

static void testCooperativeCancelWhileRunning() {
    qInfo() << "=== 运行中协作取消 ===";
    std::atomic_bool started{false};
    std::atomic_bool cancelObserved{false};
    // The worker polls cancelRequested and stops cooperatively, exactly
    // like Python raise_if_cancelled(). worker 轮询 cancelRequested 并协作
    // 停止，与 Python raise_if_cancelled() 一致。
    auto polling = createWithSlot(
        [slotSlot = std::shared_ptr<std::shared_ptr<TaskControl>>{}, &started,
         &cancelObserved](
            std::shared_ptr<std::shared_ptr<TaskControl>> slot) -> QVariant {
            Q_UNUSED(slotSlot);
            auto control = slot ? *slot : nullptr;
            started.store(true);
            for (int i = 0; i < 400; ++i) {
                if (control && control->cancelRequested()) {
                    cancelObserved.store(true);
                    throw TaskCancelledError{};
                }
                QThread::msleep(5);
            }
            return QVariant();
        });
    polling->start(0, SubmitPolicy::Queue, TaskBackendKind::Pool);
    for (int i = 0; i < 100 && !started.load(); ++i)
        QThread::msleep(5);
    CHECK(started.load(), "任务已开始运行");
    CHECK(polling->cancel(), "首次 cancel 返回 true");
    CHECK(!polling->cancel(), "第二次 cancel 返回 false");
    CHECK(polling->cancelRequested(), "cancelRequested 置位");
    CHECK(polling->waitBackend(5000), "取消后后端停止");
    CHECK(polling->state() == TaskState::Cancelled, "协作取消结算为 Cancelled");
    CHECK(cancelObserved.load(), "任务侧观察到取消请求");
    taskRunner::clearRegistry();
}

static void testCancelAfterSuccessWins() {
    qInfo() << "=== 运行中取消优先于成功 ===";
    auto control = TaskControl::create(
        []() -> QVariant {
            QThread::msleep(120);
            return QStringLiteral("discarded");
        },
        nullptr);
    control->start(0, SubmitPolicy::Queue, TaskBackendKind::Pool);
    QThread::msleep(30);
    control->cancel();
    CHECK(control->waitBackend(5000), "任务结束");
    CHECK(control->state() == TaskState::Cancelled, "取消后成功结果被丢弃");
    taskRunner::clearRegistry();
}

static void testQueuedCancelBeforeStart() {
    qInfo() << "=== 排队中取消 ===";
    setGlobalMaxThreadCount(1);
    auto blocker = TaskControl::create(
        []() -> QVariant {
            QThread::msleep(300);
            return QVariant();
        },
        nullptr);
    blocker->start(0, SubmitPolicy::Queue, TaskBackendKind::Pool);
    std::atomic_bool queuedRan{false};
    auto queued = TaskControl::create(
        [&queuedRan]() -> QVariant {
            queuedRan.store(true);
            return QVariant();
        },
        nullptr);
    queued->start(0, SubmitPolicy::Queue, TaskBackendKind::Pool);
    QThread::msleep(30); // let the blocker take the only worker
    CHECK(queued->cancel(), "排队任务 cancel 成功");
    CHECK(queued->waitBackend(2000), "排队取消立即结算（无需等 worker）");
    CHECK(queued->state() == TaskState::Cancelled, "排队任务从未启动即 Cancelled");
    CHECK(!queuedRan.load(), "被取消的排队任务没有运行");
    blocker->waitBackend(5000);
    setGlobalMaxThreadCount(-1);
    taskRunner::clearRegistry();
}

static void testRequireAvailableRejected() {
    qInfo() << "=== REQUIRE_AVAILABLE 拒绝 ===";
    setGlobalMaxThreadCount(1);
    auto blocker = TaskControl::create(
        []() -> QVariant {
            QThread::msleep(300);
            return QVariant();
        },
        nullptr);
    blocker->start(0, SubmitPolicy::Queue, TaskBackendKind::Pool);
    QThread::msleep(30);
    auto rejected = TaskControl::create([]() -> QVariant { return 1; }, nullptr);
    rejected->start(0, SubmitPolicy::RequireAvailable, TaskBackendKind::Pool);
    CHECK(rejected->waitBackend(2000), "被拒任务立即结算");
    CHECK(rejected->state() == TaskState::Cancelled,
          "REQUIRE_AVAILABLE 拒绝结算为 Cancelled");
    blocker->waitBackend(5000);
    setGlobalMaxThreadCount(-1);
    taskRunner::clearRegistry();
}

static void testProgress() {
    qInfo() << "=== 进度上报 ===";
    std::atomic_int seen{0};
    std::shared_ptr<std::shared_ptr<TaskControl>> slot =
        std::make_shared<std::shared_ptr<TaskControl>>();
    auto reporting = TaskControl::create(
        [slot, &seen]() -> QVariant {
            auto control = *slot;
            for (int i = 1; i <= 3; ++i) {
                if (control)
                    control->reportProgress(QVariant(i));
                seen.fetch_add(1);
                QThread::msleep(10);
            }
            return QVariant(seen.load());
        },
        nullptr);
    *slot = reporting;
    reporting->start(0, SubmitPolicy::Queue, TaskBackendKind::Pool);
    CHECK(reporting->waitBackend(5000), "带进度任务结束");
    CHECK(seen.load() == 3, "任务内三次上报全部发生");
    CHECK(reporting->progressPublished(), "progressPublished 置位");
    CHECK(reporting->progressValue().toInt() == 3, "最近进度值可查询");
    taskRunner::clearRegistry();
}

static void testShutdownReport() {
    qInfo() << "=== shutdown_tasks ===";
    auto slow = TaskControl::create(
        []() -> QVariant {
            QThread::msleep(200);
            return QVariant();
        },
        nullptr);
    slow->start(0, SubmitPolicy::Queue, TaskBackendKind::Pool);
    QThread::msleep(20);
    const auto report = taskRunner::shutdownTasks(5000);
    CHECK(report.requestedCount >= 1, "报告计数了存活任务");
    CHECK(report.stoppedCount >= 1 && report.pendingCount == 0,
          "有界等待内全部停止");
    CHECK(slow->state() == TaskState::Cancelled || slow->backendStopped(),
          "收尾后慢任务已取消或停止");
    taskRunner::clearRegistry();
}

static void testThreadBackend() {
    qInfo() << "=== 独立线程后端 ===";
    auto control = TaskControl::create([]() -> QVariant { return 7; }, nullptr);
    control->start(0, SubmitPolicy::Queue, TaskBackendKind::Thread);
    CHECK(control->waitBackend(5000), "独立线程任务结束");
    CHECK(control->state() == TaskState::Succeeded, "独立线程正常结算");
    taskRunner::clearRegistry();
}

static void testThreadBackendDroppedWhileRunning() {
    qInfo() << "=== 独立线程仍在运行时丢弃句柄 ===";
    {
        auto control = TaskControl::create(
            []() -> QVariant {
                QThread::msleep(150);
                return QVariant();
            },
            nullptr);
        control->start(0, SubmitPolicy::Queue, TaskBackendKind::Thread);
        QThread::msleep(20);
        // drop the handle without waiting: the registry keeps it alive
    }
    const auto report = taskRunner::shutdownTasks(kTaskExitGuardTimeoutMs);
    CHECK(report.pendingCount == 0, "退出守卫收掉了在跑的独立线程任务");
    taskRunner::clearRegistry();
}

int main(int argc, char *argv[]) {
    if (!prism::test::configureNonInteractiveProcess()) return 2;
    QCoreApplication app(argc, argv);
    testSubmitAndComplete();
    testFailurePayload();
    testCancelRequestedError();
    testCooperativeCancelWhileRunning();
    testCancelAfterSuccessWins();
    testQueuedCancelBeforeStart();
    testRequireAvailableRejected();
    testProgress();
    testShutdownReport();
    testThreadBackend();
    testThreadBackendDroppedWhileRunning();
    qInfo() << (g_failed == 0 ? "TASK_RUNNER_TESTS OK" : "TASK_RUNNER_TESTS FAILED")
            << g_failed;
    return g_failed == 0 ? 0 : 1;
}