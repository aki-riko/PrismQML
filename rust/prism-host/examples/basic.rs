// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! R1 example: a downstream app defines its own cxx-qt QObject, registers it
//! through `prism_host::App`, and drives a WindowsBar window from pure Rust.
//! R1 示例：下游应用定义自己的 cxx-qt QObject，经 `prism_host::App` 注册，
//! 并用纯 Rust 驱动 WindowsBar 窗口。

#![allow(non_snake_case)]

use std::path::PathBuf;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};

use cxx_qt_lib::QString;
use prism_host::{App, NavPosition, WindowType};

#[cxx_qt::bridge]
mod consumer {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!("consumer_factory.h");
        fn consumer_backend_new() -> usize;
    }

    extern "RustQt" {
        #[qobject]
        #[qproperty(i32, clicks)]
        #[qproperty(QString, hostName)]
        type ConsumerBackend = super::ConsumerBackendRust;

        #[qinvokable]
        fn bump(self: Pin<&mut ConsumerBackend>);
    }

    impl cxx_qt::Constructor<()> for ConsumerBackend {}
}

/// Downstream application state exposed to QML as `backend`.
/// 以 `backend` 暴露给 QML 的下游应用状态。
pub struct ConsumerBackendRust {
    pub clicks: i32,
    pub hostName: QString,
}

impl Default for ConsumerBackendRust {
    fn default() -> Self {
        Self {
            clicks: 0,
            hostName: QString::from("rust"),
        }
    }
}

impl consumer::ConsumerBackend {
    pub fn bump(mut self: Pin<&mut Self>) {
        let next = *self.clicks() + 1;
        self.as_mut().set_clicks(next);
    }
}

impl cxx_qt::Initialize for consumer::ConsumerBackend {
    #[allow(unused_variables)]
    fn initialize(self: Pin<&mut Self>) {}
}

fn main() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let qml_dir = manifest_dir.join("qml");

    // PRISM_ARTIFACT_ROOT overrides the repository artifact root (AGENTS.md 1.3).
    // PRISM_ARTIFACT_ROOT 覆盖仓库产物根目录（见 AGENTS.md 1.3）。
    let artifact_root = std::env::var_os("PRISM_ARTIFACT_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest_dir.join("..").join("..").join(".artifacts"));
    let artifact_dir = artifact_root.join("rust").join("prism-host");
    if let Err(error) = std::fs::create_dir_all(&artifact_dir) {
        eprintln!(
            "HOST_SELFCHECK_FAIL cannot create {}: {error}",
            artifact_dir.display()
        );
        std::process::exit(3);
    }

    let config_path = artifact_dir.join("config.json");
    let config_text = config_path.to_string_lossy().into_owned();

    // The downstream QObject is created by a tiny C++ factory; cxx-qt 0.10
    // does not expose a Rust-side QObject constructor.
    // 下游 QObject 由一个小型 C++ 工厂创建；cxx-qt 0.10 没有 Rust 侧构造入口。
    let backend_ptr = consumer::consumer_backend_new();
    if backend_ptr == 0 {
        eprintln!("HOST_SELFCHECK_FAIL consumer backend creation failed");
        std::process::exit(2);
    }

    // Keep probe config out of the user's home directory; never persist appearance.
    // 探针配置不写入用户主目录，也不持久化外观。
    let mut app = App::new(None, Some(config_text.as_str()), Some(false))
        .expect("prism::App construction failed");

    // R1 left this unverified: a second App::new must return Err instead of
    // hitting prism's qFatal. The C++ self-check counts the result.
    // R1 遗留未验证项：第二次 App::new 必须返回 Err，而不是触发 prism 的 qFatal。
    // 结果交给 C++ 自检计数。
    let second_app_rejected = match App::new(None, None, None) {
        Ok(_) => {
            eprintln!("HOST_SELFCHECK_FAIL second App::new succeeded");
            std::process::exit(2);
        }
        Err(_) => true,
    };

    app.set_application_icon(
        "qrc:/qt/qml/PrismQML/controls/icons/fluent/Apps.svg",
        true,
    );

    if !app.on_pause(|| prism_host::qobject::prism_host_callback_hit(4, 0)) {
        eprintln!("HOST_SELFCHECK_FAIL pause callback registration failed");
        std::process::exit(2);
    }
    if !app.on_resume(|| prism_host::qobject::prism_host_callback_hit(5, 0)) {
        eprintln!("HOST_SELFCHECK_FAIL resume callback registration failed");
        std::process::exit(2);
    }

    // Safety: the factory returns a fresh heap-allocated QObject with no other
    // owner; register_object transfers ownership to the QML engine.
    // 安全性：工厂返回全新的堆分配 QObject，没有其他所有者；
    // register_object 会把所有权交给 QML 引擎。
    let registered = unsafe {
        let backend = Pin::new_unchecked(
            &mut *(backend_ptr as *mut consumer::ConsumerBackend),
        );
        app.register_object("backend", backend)
    };
    if !registered {
        eprintln!("HOST_SELFCHECK_FAIL backend registration failed");
        std::process::exit(2);
    }

    let mut window = app.create_window(WindowType::Bar);
    window.set_window_title("PrismQML Rust host");
    window.resize(1200, 800);
    window.set_splash(false, "", "", "");
    window.set_window_icon(
        "qrc:/qt/qml/PrismQML/controls/icons/fluent/Settings.svg",
        true,
    );
    window.set_caption_action("Settings", "Probe action", true, true);

    if !window.on_bottom_item_clicked(|index| {
        prism_host::qobject::prism_host_callback_hit(0, index);
    }) {
        eprintln!("HOST_SELFCHECK_FAIL bottom callback registration failed");
        std::process::exit(2);
    }
    if !window.on_caption_action_triggered(|| {
        prism_host::qobject::prism_host_callback_hit(1, 0);
        panic!("probe callback panic");
    }) {
        eprintln!("HOST_SELFCHECK_FAIL caption callback registration failed");
        std::process::exit(2);
    }
    let close_count = AtomicUsize::new(0);
    if !window.on_closing(move |event| {
        let count = close_count.fetch_add(1, Ordering::SeqCst);
        if count == 0 {
            event.ignore();
            prism_host::qobject::prism_host_callback_hit(2, 0);
        } else {
            prism_host::qobject::prism_host_callback_hit(3, 0);
        }
    }) {
        eprintln!("HOST_SELFCHECK_FAIL closing callback registration failed");
        std::process::exit(2);
    }

    let home_page = qml_dir.join("HomePage.qml");
    let second_page = qml_dir.join("SecondPage.qml");

    window.add_page(
        home_page.to_string_lossy().as_ref(),
        "Home",
        "Home",
        NavPosition::Top,
        true,
        true,
        "",
    );
    let second_index = window.add_page(
        second_page.to_string_lossy().as_ref(),
        "Settings",
        "Second",
        NavPosition::Top,
        true,
        true,
        "",
    );
    if second_index < 0 {
        eprintln!("HOST_SELFCHECK_FAIL add_page after show or invalid");
        std::process::exit(2);
    }

    // Pure functional bottom item so bottomItemClicked reaches the callback.
    // 纯功能底部项，使 bottomItemClicked 能到达回调。
    window.add_page("", "Person", "User", NavPosition::Bottom, false, true, "");

    // Group header + translated child page for the navigation-row check.
    // 分组头 + 翻译子页面，用于导航行数检查。
    let third_page = qml_dir.join("ThirdPage.qml");
    window.add_group("Probe group", "Folder", NavPosition::Top, true);
    let child_index = window.add_translated_page(
        third_page.to_string_lossy().as_ref(),
        "Settings",
        "page",
        NavPosition::Top,
        true,
        true,
        "Probe group",
    );
    if child_index < 0 {
        eprintln!("HOST_SELFCHECK_FAIL add_translated_page failed");
        std::process::exit(2);
    }

    // run_selfcheck shows the window after checking it is invalid before show.
    // run_selfcheck 在检查“show 前 invalid”之后自行显示窗口。
    let artifact_text = artifact_dir.to_string_lossy().into_owned();
    let exit_code = window.run_selfcheck(
        second_index,
        artifact_text.as_str(),
        "backend",
        second_app_rejected,
    );

    // Destroy the prism::App (and with it the QML engine / QApplication) before
    // exiting, so Qt shuts down cleanly instead of leaking its vsync service.
    // 退出前销毁 prism::App（连同 QML 引擎与 QApplication），让 Qt 干净退出。
    drop(window);
    drop(app);
    // Observation only: shutdown-time warnings are after the last CHECK.
    // 仅用于观测：退出阶段的告警发生在最后一次 CHECK 之后。
    println!(
        "SHUTDOWN warnings={}",
        prism_host::qobject::prism_host_warning_count()
    );
    std::process::exit(exit_code);
}
