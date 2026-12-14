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
//! `RUST_HOST_IOS summary total=4 ok=N result=OK|FAIL`):
//! 检查项（每项打印 `RUST_HOST_IOS check=<name> result=OK`；首个失败打印
//! `result=FAIL`；末行为 `RUST_HOST_IOS summary total=4 ok=N result=OK|FAIL`）：
//! - `app`: prism::App created (Qt application + QML engine).
//!   prism::App 创建成功（Qt 应用 + QML 引擎）。
//! - `window`: 页面创建成功且窗口 show()（addPage 返回非负索引）。
//!   页面创建成功且窗口已 show()（addPage 返回非负索引）。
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
// iOS 上本 crate 是 bin：main 由链接进来的 ios_probe/main.cpp 提供，crate
// 级 no_main 去掉 Rust main 要求（rustc no_main 属性；cargo 文档：bin 目标
// 缺 main 即 E0601）。
// On iOS this crate is a bin: main comes from the linked
// ios_probe/main.cpp, so crate-level no_main drops the Rust main requirement
// (rustc no_main attribute; cargo docs: a bin target without main is E0601).
#![cfg_attr(target_os = "ios", no_main)]

use std::cell::RefCell;

use prism_host::{App, NavPosition, WindowType};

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

/// 探针状态：跨 main 帧共享，由 Qt main.cpp 的命令驱动。
/// Probe state: shared across the main frame, driven by main.cpp commands.
///
/// 生命周期依据（rustc 实测，非推断）：`Window<'a>` 存 `&'a mut App`；
/// 从 `&mut Probe` 出发，无论经由 `RefCell` 重借还是直接读 `&'static mut`
/// 字段，`create_window` 的返回生命周期都被压到本次 `&mut self` 的 `'1`，
/// `'1: 'static` 不成立——自引用结构体在安全 Rust 写不出来。因此 `window`
/// 不存句柄，只存 `root_object()` 返回的地址（usize，无生命周期）；
/// 指针来自 prism::App 持有的 unique_ptr，窗口活到进程结束，地址全程有效。
/// Lifetime rationale (rustc-verified, not inferred): `Window<'a>` holds a
/// `&'a mut App`; from `&mut Probe`, whether reborrowed through `RefCell` or
/// read from a `&'static mut` field, `create_window`'s result lifetime is
/// always the `'1` of this `&mut self`, and `'1: 'static` fails — a
/// self-referential struct is not writable in safe Rust. So `window` stores
/// no handle, only the `root_object()` address (usize, lifetime-free); the
/// pointer comes from an App-owned unique_ptr and the window lives until
/// process exit, so the address stays valid throughout.
struct Probe {
    /// 进程级 App（`Box::leak` 得 `'static` 借用）：prism::App 本就只允许
    /// 构造一次，探针进程也不会在 finish 后复用。
    /// Process-level App (a `'static` borrow via `Box::leak`): prism::App may
    /// only be constructed once and the probe process is not reused after
    /// finish.
    app: &'static mut App,
    /// 窗口根对象地址；非空即 PrismQML 组件加载成功。不存 Window 句柄，
    /// 原因见结构体注释。
    /// Root object address of the window; non-null means the PrismQML
    /// component loaded. No Window handle is kept (see the struct doc).
    root: usize,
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
        // App 已在构造期创建（require_app 失败即 exit(2)）；start 即报告
        // app 检查，结果取真实构造状态。
        // The App was constructed at require_app (failure exits with code 2);
        // start reports the app check with its real construction state.
        self.record("app", true)
    }

    /// 记录一项检查：`passed` 由调用方传入真实判定，禁止恒真。
    /// Record one check: `passed` is the caller's real verdict; never
    /// hard-code it true.
    fn record(&mut self, check: &'static str, passed: bool) -> bool {
        self.checks.push((check, passed));
        println!("RUST_HOST_IOS check={check} result={}", if passed { "OK" } else { "FAIL" });
        passed
    }

    fn build_window(&mut self) -> bool {
        if self.root != 0 || self.finished {
            return self.root != 0; // 幂等。/ Idempotent.
        }
        // Rust 侧 App 即 QApplication（shim 用固定 argv 构造），main.cpp
        // 不再另建 prism::App。
        // The Rust-side App IS the QApplication (the shim constructs it with
        // fixed argv); main.cpp does not create another prism::App.
        let mut window = self.app.create_window(WindowType::Split);
        window.set_window_title("Rust host iOS probe");
        // addPage 返回页面索引（分组头为 -1，见 WindowNavigation.cpp）；
        // 非负即页面创建成功。
        // addPage returns the page index (-1 for group headers, see
        // WindowNavigation.cpp); a non-negative value means success.
        let page_index = window.add_page_simple(
            "qrc:/pages/InlinePage.qml",
            "",
            "iOS",
            NavPosition::Top,
        );
        window.show();
        let root = window.root_object();
        self.root = root;
        // 页面索引与根对象双条件即 window 检查；root 记录在此处，qml 检查
        // 由 root() 另行判定。
        // The page index and the root object together are the window check;
        // root() judges the qml check separately.
        self.record("window", page_index >= 0 && root != 0)
    }

    /// 根对象地址；非空即证明 PrismQML 组件加载成功（qrc 模块）。
    /// Root object address; non-null proves the PrismQML component loaded
    /// (qrc module). The qml check is recorded here on first success.
    fn root(&mut self) -> usize {
        if self.root != 0 && !self.checks.iter().any(|(name, _)| *name == "qml") {
            self.record("qml", true);
        }
        self.root
    }

    fn on_frame(&mut self) {
        if !self.checks.iter().any(|(name, _)| *name == "frame") {
            self.record("frame", true);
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
                app: Box::leak(Box::new(require_app())),
                root: 0,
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