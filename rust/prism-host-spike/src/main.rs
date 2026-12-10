// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QUrl};
use prism_host_spike::qobject::{configure_prism_qml_environment, install_prism_context};

fn main() {
    let mut app = QGuiApplication::new();

    // Must run before the QML engine is created.
    // 必须在创建 QML 引擎之前执行。
    configure_prism_qml_environment();

    let mut engine = QQmlApplicationEngine::new();

    let import_path = format!("{}/../../prismqml", env!("CARGO_MANIFEST_DIR"));
    engine
        .pin_mut()
        .add_import_path(&QString::from(import_path.as_str()));

    install_prism_context(engine.pin_mut());

    let qml_file = format!("{}/qml/Probe.qml", env!("CARGO_MANIFEST_DIR"));
    engine
        .pin_mut()
        .load(&QUrl::from_local_file(&QString::from(qml_file.as_str())));

    let exit_code = app.pin_mut().exec();

    // Destroy the engine before the application so Qt shuts down cleanly.
    // 先销毁引擎再销毁应用，让 Qt 干净退出。
    drop(engine);
    drop(app);
    std::process::exit(exit_code);
}
