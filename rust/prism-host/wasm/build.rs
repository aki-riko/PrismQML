// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Build script for the wasm demo staticlib crate.
//! wasm 示例 staticlib crate 的构建脚本。
//!
//! The demo pages live outside the cpp qrc glob
//! (cpp/CMakeLists.txt only packs prismqml/PrismQML/**), so this crate packs
//! them into its own qrc with the explicit alias the demo resolves
//! (qrc:/qt/qml/PrismQML/wasm_demo/...). The qrc initializer is compiled and
//! whole-archive linked by this crate's own cxx-qt-build build(), which is
//! exactly why the qrc lives here instead of in prism-host: a downstream
//! dependency's qrc/moc/shim objects are compiled by *its* build.rs and never
//! enter this crate's staticlib archive.
//! demo 页面位于 cpp qrc glob 之外（cpp/CMakeLists.txt 只打包
//! prismqml/PrismQML/**），因此本 crate 用显式 alias 把它们打进自己的 qrc
//! （示例解析 qrc:/qt/qml/PrismQML/wasm_demo/...）。qrc 初始化器由本 crate
//! 自己的 cxx-qt-build build() 编译并 whole-archive 链接——这正是 qrc 放在
//! 这里而不是 prism-host 的原因：下游依赖的 qrc/moc/shim 对象由*它的*
//! build.rs 编译，永远进不了本 crate 的 staticlib 归档。

use cxx_qt_build::CxxQtBuilder;
use std::env;
use std::path::PathBuf;

const DEMO_PAGES: &[&str] = &["RustHostWasmHome.qml", "RustHostWasmSecond.qml"];

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir.join("..").join("..").join("..");
    println!("cargo:rerun-if-changed=build.rs");
    for page in DEMO_PAGES {
        println!(
            "cargo:rerun-if-changed={}",
            manifest_dir
                .join("../qml/wasm_demo/qml/pages")
                .join(page)
                .display()
        );
    }
    println!(
        "cargo:rerun-if-changed={}",
        repo_root.join("prismqml/PrismQML").display()
    );

    let mut qrc = cxx_qt_build::QResources::new();
    for page in DEMO_PAGES {
        // cxx-qt-build 0.10 re-exports only QResource/QResources; QResourceFile
        // comes from qt-build-utils 0.10 (a build-dependency of this crate).
        // cxx-qt-build 0.10 只再导出 QResource/QResources；QResourceFile 来自
        // 本 crate 构建依赖的 qt-build-utils 0.10。
        qrc = qrc.resource(
            cxx_qt_build::QResource::new()
                .file(
                    qt_build_utils::QResourceFile::new(format!(
                        "../qml/wasm_demo/qml/pages/{page}"
                    ))
                    .alias(format!("qt/qml/PrismQML/wasm_demo/qml/pages/{page}")),
                ),
        );
    }

    // No qt_module() calls and no cpp_file(): this crate has no bridge of its
    // own. The demo's cxx-qt glue, moc output and shim C++ come from the
    // prism-host dependency through cxx-qt-build's dependency mechanism
    // ([package] links = "prism_host" in prism-host/Cargo.toml plus
    // Interface::export()), which compiles the dependency initializers into
    // this crate's archive with +whole-archive.
    // 不调 qt_module()/cpp_file()：本 crate 自身没有 bridge。示例的 cxx-qt
    // 胶水、moc 产物与 shim C++ 都经 cxx-qt-build 依赖机制从 prism-host
    // 传入（prism-host/Cargo.toml 的 `[package] links = "prism_host"` 加
    // Interface::export()），由它把依赖初始化器编进本 crate 归档并
    // +whole-archive 链接。
    CxxQtBuilder::new().qrc_resources(qrc).build();
}