// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! R1 example: pure Rust setup of a WindowsBar window through the typed API.
//! R1 示例：用纯 Rust 通过类型化 API 装配 WindowsBar 窗口。

use std::path::PathBuf;

use prism_host::{App, NavPosition, WindowType};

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

    // Keep probe config out of the user's home directory; never persist appearance.
    // 探针配置不写入用户主目录，也不持久化外观。
    let mut app = App::new(None, Some(config_text.as_str()), Some(false))
        .expect("prism::App construction failed");

    if !app.install_backend("backend") {
        eprintln!("HOST_SELFCHECK_FAIL backend registration failed");
        std::process::exit(2);
    }

    let mut window = app.create_window(WindowType::Bar);
    window.set_window_title("PrismQML Rust host");
    window.resize(960, 640);
    window.set_splash(false, "", "", "");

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

    window.show();

    let artifact_text = artifact_dir.to_string_lossy().into_owned();
    let exit_code = app.run_selfcheck(
        &mut window,
        second_index,
        artifact_text.as_str(),
        "backend",
    );

    // Destroy the prism::App (and with it the QML engine / QApplication) before
    // exiting, so Qt shuts down cleanly instead of leaking its vsync service.
    // 退出前销毁 prism::App（连同 QML 引擎与 QApplication），让 Qt 干净退出。
    drop(window);
    drop(app);
    std::process::exit(exit_code);
}
