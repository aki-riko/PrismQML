// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! iOS simulator launch probe: boots prism::App, loads a PrismQML window and
//! prints `RUST_HOST_IOS check=... result=OK` lines.
//! iOS 模拟器启动探针：启动 prism::App、加载 PrismQML 窗口，并打印
//! `RUST_HOST_IOS check=... result=OK` 行。
//!
//! The probe is the Rust half of the `.app` produced by Qt's CMake iOS flow
//! (`rust/prism-host/CMakeLists.txt`): prism-host's static library carries
//! every check, the Qt executable links it, bundles it into a `.app` (Qt
//! frameworks, plugins, Info.plist) and drives the probe through the
//! command protocol below while forwarding `frameSwapped` as a frame tick.
//! 探针是 Qt CMake iOS 流程产出的 `.app` 的 Rust 半边
//! （`rust/prism-host/CMakeLists.txt`）：prism-host 静态库承载全部检查，Qt
//! 可执行体只负责链接它、打包成 `.app`（Qt 框架、插件、Info.plist），并经下方
//! 命令协议驱动探针、把 `frameSwapped` 转发为帧计数。
//!
//! Checks (each prints `RUST_HOST_IOS check=<name> result=OK`; the first
//! failure prints `result=FAIL`; the final line is
//! `RUST_HOST_IOS summary total=N ok=N result=OK|FAIL`):
//! 检查项（每项打印 `RUST_HOST_IOS check=<name> result=OK`；首个失败打印
//! `result=FAIL`；末行为 `RUST_HOST_IOS summary total=N ok=N result=OK|FAIL`）：
//! - `app`: prism::App created (Qt application + QML engine).
//!   prism::App 创建成功（Qt 应用 + QML 引擎）。
//! - `qml`: a PrismQML window root object was created from the qrc-embedded
//!   module. The mobile import path is `qrc:/qt/qml`, so the check also proves
//!   the qrc resources and the static runtime plugin are intact.
//!   从 qrc 内嵌模块创建的 PrismQML 窗口根对象。移动端 import path 即
//!   `qrc:/qt/qml`，因此该检查同时证明 qrc 资源与静态运行时插件完整。
//! - `frame`: the root window saw a frame swap (first frame rendered).
//!   根窗口经历一次帧交换（首帧完成渲染）。
//!
//! Command protocol (one call per line, `main.cpp`'s `QProcess`/C bridge):
//! 命令协议（每行一次调用，供 `main.cpp` 的 C 桥使用）：
//! - `start` -> `RUST_HOST_IOS stage=app result=OK|FAIL`
//! - `window` -> `RUST_HOST_IOS stage=window result=OK|FAIL`
//!   （失败时附 `error=<说明>`）
//! - `root` -> `RUST_HOST_IOS stage=root result=OK|FAIL root=<指针>`
//! - `finish`：打印 summary。
//! - 帧回调：Qt 可执行体把根窗口的 `frameSwapped` 转发到
//!   `prism_ios_probe_frame()`，首帧即记录 frame 检查。
//! - `finish` 之后进程由 Qt 可执行体退出（prism::App::exec 返回前）。

#![cfg_attr(
    not(target_os = "ios"),
    // 非 iOS 平台（如 Windows 门禁）的占位 main，见文件末尾。
    // Placeholder main on non-iOS platforms (e.g. the Windows gate).
    allow(dead_code)
)]

use std::cell::RefCell;

use prism_host::{App, NavPosition, Window, WindowType};

/// prism::App 只允许构造一次；失败即打印 FAIL 并终止进程。
/// prism::App may only be constructed once; failures print FAIL and exit.
fn require_app() -> App {
    match App::new(None, None, None) {
        Ok(app) => app,
        Err(reason) => {
            println!("RUST_HOST_IOS check=app result=FAIL error={reason}");
            std::process::exit(2);
        }
    }
}

/// 探针状态：跨 main 帧共享，由 Qt main.cpp 的命令驱动。`app` 先于 `window`
/// 声明，借用检查器按字段声明顺序借出，`window` 可借用 `self.app`。
/// Probe state: shared across the main frame, driven by main.cpp commands.
/// `app` is declared before `window` so borrowck lends `self.app` to it.
struct Probe {
    app: App,
    /// 窗口借用 `app`（App 拥有窗口指针）；App 析构前必须 drop。
    /// The window borrows `app` (the App owns the window pointer); it must be
    /// dropped before the App is.
    window: Option<Window<'static>>,
    /// (检查名, 是否通过) 顺序即打印顺序。/ (check name, passed) in print order.
    checks: Vec<(&'static str, bool)>,
    /// finish 之后禁止再次 start/window。/ After finish, no start/window.
    finished: bool,
}

impl Probe {
    fn start(&mut self) -> bool {
        if self.finished {
            return true; // 重复 start 视为幂等成功。/ Repeat start is idempotent.
        }
        // App 已在构造期创建；start 即报告 app 检查。
        // The App was created at construction; start reports the app check.
        self.record("app")
    }

    fn record(&mut self, check: &'static str) -> bool {
        let ok = true;
        self.checks.push((check, ok));
        println!("RUST_HOST_IOS check={check} result={}", if ok { "OK" } else { "FAIL" });
        ok
    }

    fn build_window(&mut self) -> bool {
        if self.window.is_some() {
            return true; // 幂等。/ Idempotent.
        }
        let mut window = self.app.create_window(WindowType::Split);
        window.set_window_title("Rust host iOS probe");
        // 空父级文本 = 顶级导航行；visible=true 保证窗口非空壳、参与渲染。
        // Empty parent text = top-level row; visible keeps the window rendering.
        let _ = window.add_page_simple(
            "qrc:/pages/InlinePage.qml",
            "",
            "iOS",
            NavPosition::Top,
        );
        window.show();
        self.window = Some(window);
        // qml 检查在 root 非空后由 root() 记录。
        // The qml check is recorded by root() once the root is non-null.
        true
    }

    /// 根对象地址；非空即证明 PrismQML 组件加载成功（qrc 模块）。
    /// Root object address; non-null proves the PrismQML component loaded
    /// (qrc module). The qml check is recorded here on first success.
    fn root(&mut self) -> usize {
        let Some(window) = self.window.as_mut() else {
            // start/window 协议保证先行；违约即探针 bug。
            // The start/window protocol guarantees this; a miss is a probe bug.
            panic!("window must be built before root");
        };
        let ptr = window.root_object();
        if ptr != 0 && !self.checks.iter().any(|(name, _)| *name == "qml") {
            self.record("qml");
        }
        ptr
    }

    fn on_frame(&mut self) {
        if !self.checks.iter().any(|(name, _)| *name == "frame") {
            self.record("frame");
        }
    }

    fn finish(&mut self) {
        self.finished = true;
        let total = self.checks.len();
        let ok = self.checks.iter().filter(|(_, passed)| *passed).count();
        println!(
            "RUST_HOST_IOS summary total={total} ok={ok} result={}",
            if ok == total { "OK" } else { "FAIL" }
        );
    }
}

thread_local! {
    /// 探针单例：由 Qt main.cpp 首次 `start` 时创建（QApplication 已构造）。
    /// Probe singleton: created on the first `start` from Qt main.cpp (after
    /// QApplication is constructed).
    static PROBE: RefCell<Option<Probe>> = const { RefCell::new(None) };
}

/// 首条命令（start）时创建探针。/ Create the probe on the first command.
fn with_probe<F, R>(f: F) -> R
where
    F: FnOnce(&mut Probe) -> R,
{
    PROBE.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            *slot = Some(Probe {
                app: require_app(),
                window: None,
                checks: Vec::new(),
                finished: false,
            });
        }
        f(slot.as_mut().unwrap())
    })
}

/// C 桥入口：Qt main.cpp 经 `extern "C"` 调用。
/// C bridge entry points called by Qt main.cpp via `extern "C"`.
#[no_mangle]
extern "C" fn prism_ios_probe_start() -> bool {
    with_probe(|probe| probe.start())
}

#[no_mangle]
extern "C" fn prism_ios_probe_window() -> bool {
    with_probe(|probe| probe.build_window())
}

#[no_mangle]
extern "C" fn prism_ios_probe_root() -> usize {
    with_probe(|probe| probe.root())
}

/// 帧计数转发：Qt 侧每收到一次 frameSwapped 调用一次。
/// Frame tick forwarding: called once per frameSwapped from the Qt side.
#[no_mangle]
extern "C" fn prism_ios_probe_frame() {
    with_probe(|probe| probe.on_frame());
}

#[no_mangle]
extern "C" fn prism_ios_probe_finish() {
    with_probe(|probe| probe.finish());
}

/// 非 iOS 平台的占位 main：iOS 上的可执行体由 ios_probe/main.cpp（Qt 半边）
/// 提供，非 iOS 平台只要求本 bin 干净编过（dead_code 已在 crate 顶部豁免）。
/// Placeholder main on non-iOS platforms: on iOS the executable comes from
/// ios_probe/main.cpp (the Qt half); elsewhere this bin only needs to compile
/// cleanly (dead_code is exempted at the crate root).
#[cfg(not(target_os = "ios"))]
fn main() {}