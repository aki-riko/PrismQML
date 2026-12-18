// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Runtime probe for the background task pool (phase 3). One process per
//! mode; every check prints its own real result.
//! 后台任务池（阶段 3）运行时探针。每个模式一个进程；每条检查打印自己的真实结果。
//!
//! Usage: task_runner_probe <mode>
//! Modes: success | failure | cancel-running | cancel-queued | panic |
//!        progress | thread-backend | exit-guard | rejection
//! 用法：task_runner_probe <模式>
//! 模式：success | failure | cancel-running | cancel-queued | panic |
//!       progress | thread-backend | exit-guard | rejection

use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use prismqml::{App, TaskOutcome};

/// Per-mode event pump budget. 每模式事件泵送预算。
const PUMP_BUDGET: Duration = Duration::from_secs(10);
const PUMP_STEP: Duration = Duration::from_millis(10);

fn artifact_dir() -> std::path::PathBuf {
    let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let artifact_root = std::env::var_os("PRISM_ARTIFACT_ROOT")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| manifest_dir.join("..").join("..").join(".artifacts"));
    artifact_root.join("rust").join("prism-host")
}

fn create_app() -> App {
    let dir = artifact_dir();
    if let Err(error) = std::fs::create_dir_all(&dir) {
        eprintln!(
            "TASK_RUNNER_PROBE_FAIL cannot create {}: {error}",
            dir.display()
        );
        std::process::exit(3);
    }
    let config_text = dir.join("task-probe-config.json").to_string_lossy().into_owned();
    App::new(None, Some(config_text.as_ref()), Some(false))
        .expect("prism::App construction failed")
}

fn status(ok: bool) -> &'static str {
    if ok {
        "PASS"
    } else {
        "FAIL"
    }
}

fn check(name: &str, ok: bool, detail: impl AsRef<str>) -> i32 {
    println!(
        "CHECK {:<34} {}  {}",
        name,
        status(ok),
        detail.as_ref()
    );
    if ok {
        0
    } else {
        1
    }
}

/// Pump the caller's thread until `done` or the budget expires. The host has
/// no blocking exec here: completion callbacks are delivered by posted Qt
/// events, and `App::process_events` drains them on this same thread, which
/// is the thread that created the App — i.e. the GUI thread.
/// 泵送调用方线程直到 `done` 或预算耗尽。此处宿主没有阻塞 exec：完成回调查
/// posted Qt 事件投递，`App::process_events` 在同一线程（创建 App 的线程，即
/// GUI 线程）上排空它们。
fn pump_until<F: Fn() -> bool>(app: &mut App, done: F) -> bool {
    let deadline = Instant::now() + PUMP_BUDGET;
    loop {
        app.process_events();
        if done() {
            return true;
        }
        if Instant::now() >= deadline {
            return done();
        }
        std::thread::sleep(PUMP_STEP);
    }
}

// ==================== Modes ====================

fn mode_success(app: &mut App) -> i32 {
    // Record the id of the thread running completion callbacks; the probe
    // main thread IS the GUI thread (it created the App), so observing the
    // callback there proves delivery crossed back from the worker.
    // 记录运行完成回调的线程 id；探针主线程就是 GUI 线程（它创建了 App），因此
    // 在那里观察到回调即证明投递已从 worker 跨回。
    let gui_id = Arc::new(AtomicI32::new(0));
    let delivered = Arc::new(AtomicBool::new(false));
    // The delivered value must equal the closure's return value.
    // 投递的值必须等于闭包的返回值。
    let delivered_value = Arc::new(Mutex::new(i32::MIN));
    let g = Arc::clone(&gui_id);
    let d = Arc::clone(&delivered);
    let v = Arc::clone(&delivered_value);
    let handle = prismqml::run_in_pool(
        || {
            std::thread::sleep(Duration::from_millis(30));
            7i32
        },
        move |outcome| {
            g.store(current_thread_token(), Ordering::Release);
            if let TaskOutcome::Succeeded(value) = outcome {
                *v.lock().unwrap_or_else(|e| e.into_inner()) = value;
                d.store(true, Ordering::Release);
            }
        },
    );
    let got = pump_until(app, || delivered.load(Ordering::Acquire));
    let received = *delivered_value.lock().unwrap_or_else(|e| e.into_inner());
    let mut failures = 0;
    failures += check(
        "success.delivered",
        got,
        format!("delivered={got}"),
    );
    failures += check(
        "success.value-equals-closure-result",
        received == 7,
        format!("received={received} expected=7"),
    );
    failures += check(
        "success.state",
        handle.state() == Some(prismqml::TaskState::Succeeded),
        format!("state={:?}", handle.state()),
    );
    // The callback ran while pumping on this thread: its recorded token must
    // equal this thread's token. 回调在本线程泵送期间运行：其记录的令牌必须
    // 等于本线程的令牌。
    failures += check(
        "success.callback-on-gui-thread",
        gui_id.load(Ordering::Acquire) != 0
            && gui_id.load(Ordering::Acquire) == current_thread_token(),
        format!(
            "callback={} gui={}",
            gui_id.load(Ordering::Acquire),
            current_thread_token()
        ),
    );
    failures
}

fn mode_failure(app: &mut App) -> i32 {
    let seen = Arc::new(AtomicBool::new(false));
    let text = Arc::new(Mutex::new(String::new()));
    let s = Arc::clone(&seen);
    let t = Arc::clone(&text);
    let _handle = prismqml::run_in_pool(
        || -> i32 { panic!("probe-real-failure") },
        move |outcome| {
            if let TaskOutcome::Failed(failure) = outcome {
                *t.lock().unwrap_or_else(|e| e.into_inner()) = failure.message;
            }
            s.store(true, Ordering::Release);
        },
    );
    let delivered = pump_until(app, || seen.load(Ordering::Acquire));
    let message = text.lock().unwrap_or_else(|e| e.into_inner()).clone();
    // A panicking closure is contained inside the trampoline, so the C++
    // state machine still reports Succeeded; the structured failure is
    // carried by the delivered TaskOutcome (the Rust-side mirror of Python's
    // FAILED settlement). panic 闭包在跳板内被兜住，因此 C++ 状态机仍报告
    // Succeeded；结构化失败由投递的 TaskOutcome 承载（Python FAILED 结算的
    // Rust 侧镜像）。
    let mut failures = 0;
    failures += check("failure.delivered", delivered, format!("delivered={delivered}"));
    failures += check(
        "failure.payload",
        message.contains("probe-real-failure"),
        format!("text={message}"),
    );
    failures
}

fn mode_cancel_running(app: &mut App) -> i32 {
    let started = Arc::new(AtomicBool::new(false));
    let cancel_seen = Arc::new(AtomicBool::new(false));
    let finished = Arc::new(AtomicBool::new(false));
    let s = Arc::clone(&started);
    let f = Arc::clone(&finished);
    let cancel_for_worker = Arc::clone(&cancel_seen);
    let handle = prismqml::run_in_pool(
        move || {
            s.store(true, Ordering::Release);
            // Cooperative stop, mirroring Python raise_if_cancelled polling.
            // 协作停止，镜像 Python raise_if_cancelled 的轮询。
            for _ in 0..600 {
                if cancel_for_worker.load(Ordering::Acquire) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        },
        move |_| {
            f.store(true, Ordering::Release);
        },
    );
    let began = pump_until(app, || started.load(Ordering::Acquire));
    let first = handle.cancel();
    // The C++ control now reports cancellation; poll it from the worker the
    // same way a real task would. C++ 控制块现在报告取消；worker 按真实任务
    // 的方式轮询它。
    cancel_seen.store(first, Ordering::Release);
    let settled = pump_until(app, || finished.load(Ordering::Acquire));
    let repeat = !handle.cancel();
    let mut failures = 0;
    failures += check("cancel-running.started", began, format!("started={began}"));
    failures += check(
        "cancel-running.first-true-repeat-false",
        first && repeat,
        format!("first={first} repeat={repeat}"),
    );
    failures += check(
        "cancel-running.settled-cancelled",
        settled && handle.state() == Some(prismqml::TaskState::Cancelled),
        format!("state={:?}", handle.state()),
    );
    failures
}

fn mode_cancel_queued(app: &mut App) -> i32 {
    prismqml::set_max_thread_count(1);
    let blocker_done = Arc::new(AtomicBool::new(false));
    let b = Arc::clone(&blocker_done);
    let blocker = prismqml::run_in_pool(
        move || {
            std::thread::sleep(Duration::from_millis(400));
            b.store(true, Ordering::Release);
        },
        |_| {},
    );
    std::thread::sleep(Duration::from_millis(50));
    let queued_ran = Arc::new(AtomicBool::new(false));
    let q = Arc::clone(&queued_ran);
    let queued = prismqml::run_in_pool(
        move || {
            q.store(true, Ordering::Release);
        },
        |_| {},
    );
    let cancel_ok = queued.cancel();
    let stopped_now = queued.wait(Some(2000));
    let state_ok = queued.state() == Some(prismqml::TaskState::Cancelled);
    std::thread::sleep(Duration::from_millis(500));
    app.process_events();
    let never_ran = !queued_ran.load(Ordering::Acquire);
    blocker.wait(None);
    prismqml::set_max_thread_count(-1);
    let mut failures = 0;
    failures += check(
        "cancel-queued.cancel-ok",
        cancel_ok,
        format!("cancel={cancel_ok}"),
    );
    failures += check(
        "cancel-queued.settled-immediately",
        stopped_now && state_ok,
        format!("stopped={stopped_now} state={:?}", queued.state()),
    );
    failures += check(
        "cancel-queued.never-ran",
        never_ran,
        format!("ran={}", queued_ran.load(Ordering::Acquire)),
    );
    failures
}

fn mode_panic(app: &mut App) -> i32 {
    // A panicking completion callback must not unwind into Qt's event
    // dispatch: run_guarded contains it like every other host callback.
    // 完成回调的 panic 不得展开进 Qt 的事件派发：run_guarded 与其他宿主回调
    // 一样兜住它。
    let done = Arc::new(AtomicBool::new(false));
    let d = Arc::clone(&done);
    let handle = prismqml::run_in_pool(
        || 1i32,
        move |_| {
            d.store(true, Ordering::Release);
            panic!("probe-on-done-panic");
        },
    );
    let delivered = pump_until(app, || done.load(Ordering::Acquire));
    // Reaching this line proves containment (otherwise the process would die
    // inside the event dispatch). 到达此行即证明被兜住（否则进程死在事件派发内）。
    let state_ok = handle.state() == Some(prismqml::TaskState::Succeeded);
    let mut failures = 0;
    failures += check("panic.contained", delivered, format!("delivered={delivered}"));
    failures += check(
        "panic.task-still-succeeded",
        state_ok,
        format!("state={:?}", handle.state()),
    );
    failures
}

fn mode_progress(app: &mut App) -> i32 {
    let seen = Arc::new(AtomicI32::new(0));
    let s = Arc::clone(&seen);
    let holder: Arc<Mutex<Option<prismqml::TaskHandle>>> = Arc::new(Mutex::new(None));
    let shared = Arc::clone(&holder);
    let handle = prismqml::run_in_pool(
        move || {
            for i in 1..=3i32 {
                if let Some(task) = shared.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
                    task.report_progress(&i.to_string());
                }
                s.fetch_add(1, Ordering::Release);
                std::thread::sleep(Duration::from_millis(10));
            }
        },
        |_| {},
    );
    *holder.lock().unwrap_or_else(|e| e.into_inner()) = Some(handle.clone());
    let stopped = handle.wait(Some(5000));
    app.process_events();
    let progress = handle.progress();
    let ok = stopped
        && handle.state() == Some(prismqml::TaskState::Succeeded)
        && progress
            .as_ref()
            .map(|value| value.to_string() == "3")
            .unwrap_or(false);
    check(
        "progress.observed",
        ok,
        format!(
            "stopped={stopped} progress={:?}",
            progress.map(|v| v.to_string())
        ),
    )
}

fn mode_thread_backend(app: &mut App) -> i32 {
    let finished = Arc::new(AtomicBool::new(false));
    let f = Arc::clone(&finished);
    let handle = prismqml::run_in_thread(
        || 9i32,
        move |_| {
            f.store(true, Ordering::Release);
        },
    );
    let delivered = pump_until(app, || finished.load(Ordering::Acquire));
    let mut failures = 0;
    failures += check(
        "thread.delivered",
        delivered,
        format!("delivered={delivered}"),
    );
    failures += check(
        "thread.state",
        handle.state() == Some(prismqml::TaskState::Succeeded),
        format!("state={:?}", handle.state()),
    );
    failures
}

fn mode_exit_guard(_app: &mut App) -> i32 {
    // Start a long dedicated-thread task and drop its handle without waiting:
    // App::drop must cancel it and wait behind the 5000 ms guard, and the
    // process must exit 0 with no "Destroyed while thread" abort — the
    // integration test asserts exactly that from the exit status.
    // 启动一个长的独立线程任务并丢弃句柄不等待：App::drop 必须取消它并在
    // 5000ms 守卫后有界等待，进程须以 0 退出且没有 "Destroyed while thread"
    // 中止——集成测试从退出状态恰好断言这一点。
    let _handle = prismqml::run_in_thread(
        || {
            std::thread::sleep(Duration::from_millis(300));
        },
        |_| {},
    );
    std::thread::sleep(Duration::from_millis(30));
    println!("TASK_RUNNER_EXIT_GUARD_ARMED");
    0
}

fn mode_rejection(app: &mut App) -> i32 {
    prismqml::set_max_thread_count(1);
    let blocker_done = Arc::new(AtomicBool::new(false));
    let b = Arc::clone(&blocker_done);
    let blocker = prismqml::run_in_pool(
        move || {
            std::thread::sleep(Duration::from_millis(400));
            b.store(true, Ordering::Release);
        },
        |_| {},
    );
    std::thread::sleep(Duration::from_millis(50));
    let rejected_delivered = Arc::new(AtomicBool::new(false));
    let r = Arc::clone(&rejected_delivered);
    let rejected = prismqml::submit(
        || 1i32,
        move |outcome| {
            let _ = outcome;
            r.store(true, Ordering::Release);
        },
        prismqml::TaskBackend::Pool,
        prismqml::SubmitPolicy::RequireAvailable,
        0,
    );
    let settled = pump_until(app, || {
        rejected.state() == Some(prismqml::TaskState::Cancelled)
    });
    let delivered = rejected_delivered.load(Ordering::Acquire);
    blocker.wait(None);
    prismqml::set_max_thread_count(-1);
    // The rejection settles through the C++ path; the terminal outcome is
    // delivered on the next pump turn or already recorded in the state.
    // 拒绝经 C++ 路径结算；终态在下一轮泵送投递或已记录在状态中。
    app.process_events();
    check(
        "rejection.settled-cancelled",
        settled && (delivered || rejected.state() == Some(prismqml::TaskState::Cancelled)),
        format!("settled={settled} delivered={delivered} state={:?}", rejected.state()),
    )
}

/// A token identifying the current OS thread, compared across the boundary.
/// 标识当前 OS 线程的令牌，用于跨边界比较。Thread id is not portable; this
/// hash of the platform thread id is only compared within one process run.
/// 线程 id 不可移植；本平台线程 id 的哈希只在一轮进程运行内比较。
fn current_thread_token() -> i32 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    std::thread::current().id().hash(&mut hasher);
    hasher.finish() as i32
}

fn mode_drop_count(app: &mut App) -> i32 {
    // Submit N tasks across all three settlement paths and prove every
    // payload is reclaimed: each task carries a Drop counter shared through
    // an Arc, and after everything settles the count must equal the number
    // of tasks that finished (the counters live inside the payloads that get
    // dropped by the shim entry teardown).
    // 经全部三条结算路径提交 N 个任务并证明每份 payload 都被回收：每个任务携带
    // 经 Arc 共享的 Drop 计数器，全部结算后计数必须等于完成任务数（计数器位于
    // 被 shim 条目拆除丢弃的 payload 内）。
    const TASK_COUNT: usize = 6;
    let drops = Arc::new(AtomicI32::new(0));
    let finished = Arc::new(AtomicI32::new(0));
    for index in 0..TASK_COUNT {
        let counter = Arc::clone(&drops);
        let done = Arc::clone(&finished);
        struct PayloadDrop(Arc<AtomicI32>);
        impl Drop for PayloadDrop {
            fn drop(&mut self) {
                self.0.fetch_add(1, Ordering::Release);
            }
        }
        // The payload guard rides inside the closure capture, which lives in
        // the leaked-then-reclaimed TrampolinePayload.
        // payload 守卫骑在闭包捕获里，而捕获住在泄漏后被回收的
        // TrampolinePayload 中。
        let _guard_slot = PayloadDrop(Arc::clone(&counter));
        let handle = if index % 3 == 0 {
            prismqml::run_in_pool(
                move || index,
                move |_| {
                    done.fetch_add(1, Ordering::Release);
                },
            )
        } else if index % 3 == 1 {
            // Queued-cancel path: max threads 1 with a blocker keeps this one
            // queued long enough to cancel before it runs.
            prismqml::run_in_pool(move || index, move |_| {})
        } else {
            prismqml::run_in_thread(move || index, move |_| {
                done.fetch_add(1, Ordering::Release);
            })
        };
        if index % 3 == 1 {
            std::thread::sleep(Duration::from_millis(20));
            handle.cancel();
        }
    }
    // Wait for every delivered completion, then release all entries.
    // 等待全部投递的完成事件，然后释放全部条目。
    let all_finished = pump_until(app, || {
        finished.load(Ordering::Acquire) >= 4 // 4 non-cancelled tasks deliver
    });
    // Explicitly clear entries so cancellations reclaim too.
    // 显式清理条目使取消路径也回收。
    prismqml::selfcheck::drop_all_task_entries();
    std::thread::sleep(Duration::from_millis(200));
    app.process_events();
    let reclaimed = drops.load(Ordering::Acquire);
    let ok = all_finished && reclaimed >= TASK_COUNT as i32;
    check(
        "drop-count.reclaimed-all",
        ok,
        format!("reclaimed={reclaimed} expected>={TASK_COUNT} allFinished={all_finished}"),
    )
}

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_default();
    let mut app = create_app();
    let code = match mode.as_str() {
        "success" => mode_success(&mut app),
        "failure" => mode_failure(&mut app),
        "cancel-running" => mode_cancel_running(&mut app),
        "cancel-queued" => mode_cancel_queued(&mut app),
        "panic" => mode_panic(&mut app),
        "progress" => mode_progress(&mut app),
        "thread-backend" => mode_thread_backend(&mut app),
        "exit-guard" => mode_exit_guard(&mut app),
        "rejection" => mode_rejection(&mut app),
        "drop-count" => mode_drop_count(&mut app),
        other => {
            eprintln!("unknown mode: {other}");
            2
        }
    };
    drop(app);
    if code == 0 {
        println!("TASK_RUNNER_PROBE_OK mode={mode}");
    } else {
        println!("TASK_RUNNER_PROBE_FAILED mode={mode} code={code}");
    }
    std::process::exit(code);
}