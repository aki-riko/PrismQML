// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Build the existing C++ `prism` static library with CMake, then link it into
//! a CXX-Qt crate that exposes a typed Rust host API.
//! 用 CMake 构建现有 C++ `prism` 静态库，再链接进暴露类型化 Rust 宿主 API 的 CXX-Qt crate。

use std::env;
use std::path::PathBuf;

// Qt modules required by prism's public link interface (cpp/CMakeLists.txt).
// prism 公开链接接口所需的 Qt 模块（见 cpp/CMakeLists.txt）。
const PRISM_QT_MODULES: &[&str] = &[
    "Core",
    "Gui",
    "Qml",
    "Quick",
    "Svg",
    "Widgets",
    "Network",
    "Sql",
    "Concurrent",
    "QuickControls2",
    "QuickLayouts",
    "QuickEffects",
];

// Win32 system libraries prism links publicly. prism 公开链接的 Win32 系统库。
const PRISM_SYSTEM_LIBS: &[&str] = &["dwmapi", "user32", "shell32"];

// Inputs that change the embedded C++/QML runtime. 会改变内嵌 C++/QML 运行时的输入。
const PRISM_INPUTS: &[&str] = &[
    "cpp/CMakeLists.txt",
    "cpp/src",
    "cpp/include",
    "cpp/third_party",
    "prismqml/PrismQML",
];

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir.join("..").join("..");
    let cpp_dir = repo_root.join("cpp");
    let qt_host_path = env::var("QT_HOST_PATH").expect("QT_HOST_PATH is required (Qt MSVC SDK root)");
    // The heavy self-check is only compiled when the `selfcheck` feature is on.
    // 仅在 `selfcheck` feature 开启时编译重型自检代码。
    let selfcheck_enabled = env::var_os("CARGO_FEATURE_SELFCHECK").is_some();

    println!("cargo:rerun-if-env-changed=QT_HOST_PATH");
    for input in PRISM_INPUTS {
        println!("cargo:rerun-if-changed={}", repo_root.join(input).display());
    }
    println!("cargo:rerun-if-changed=src/prism_host_shim.cpp");
    println!("cargo:rerun-if-changed=src/prism_host_shim.h");
    println!("cargo:rerun-if-changed=src/shim_services.cpp");
    println!("cargo:rerun-if-changed=src/shim_models.cpp");
    println!("cargo:rerun-if-changed=src/selfcheck.cpp");
    println!("cargo:rerun-if-changed=src/selfcheck_models.cpp");
    println!("cargo:rerun-if-changed=src/selfcheck_state.cpp");
    println!("cargo:rerun-if-changed=src/selfcheck_tray.cpp");
    println!("cargo:rerun-if-changed=src/selfcheck_ui.cpp");
    println!("cargo:rerun-if-changed=src/selfcheck_ui.h");
    println!("cargo:rerun-if-changed=src/selfcheck_stub.cpp");
    println!("cargo:rerun-if-changed=examples/consumer_factory.cpp");
    println!("cargo:rerun-if-changed=examples/consumer_factory.h");
    println!("cargo:rerun-if-changed=examples/basic.rs");

    // Release keeps prism on /MD, matching Rust's MSVC CRT and the release Qt libs.
    // Release 让 prism 使用 /MD，与 Rust 的 MSVC CRT 及 Qt 发布版库一致。
    let prism_dst = cmake::Config::new(&cpp_dir)
        .generator("Ninja")
        .profile("Release")
        .define("CMAKE_PREFIX_PATH", &qt_host_path)
        .define("PRISM_BUILD_DEMO", "OFF")
        .define("PRISM_BUILD_GALLERY", "OFF")
        .define("PRISM_BUILD_TESTS", "OFF")
        .define("PRISM_VERIFY_MOBILE", "OFF")
        .build_target("prism")
        .build();

    println!(
        "cargo:rustc-link-search=native={}",
        prism_dst.join("build").display()
    );
    println!("cargo:rustc-link-lib=static=prism");
    for lib in PRISM_SYSTEM_LIBS {
        println!("cargo:rustc-link-lib={lib}");
    }

    let mut builder = cxx_qt_build::CxxQtBuilder::new()
        .file("src/lib.rs")
        // The example defines its own downstream QObject; cxx-qt builds it too.
        // 示例定义自己的下游 QObject；cxx-qt 一并处理它。
        .file("examples/basic.rs");
    for module in PRISM_QT_MODULES {
        builder = builder.qt_module(module);
    }

    let prism_include = cpp_dir.join("include");
    // The host shim is plain C++ (no Q_OBJECT), so it is compiled through cc.
    // 宿主 shim 是纯 C++（无 Q_OBJECT），直接经 cc 编译。
    let builder = unsafe {
        builder.cc_builder(|cc| {
            cc.include("src");
            cc.include("examples");
            cc.include(&prism_include);
            // UTF-8 Chinese comments need /utf-8 under MSVC. 中文注释在 MSVC 下需要 /utf-8。
            cc.flag_if_supported("/utf-8");
            cc.file("src/prism_host_shim.cpp");
            cc.file("src/shim_services.cpp");
            cc.file("src/shim_models.cpp");
            if selfcheck_enabled {
                cc.file("src/selfcheck.cpp");
                cc.file("src/selfcheck_models.cpp");
                cc.file("src/selfcheck_state.cpp");
                cc.file("src/selfcheck_tray.cpp");
                cc.file("src/selfcheck_ui.cpp");
            } else {
                cc.file("src/selfcheck_stub.cpp");
            }
            cc.file("examples/consumer_factory.cpp");
        })
    };

    builder.build();
}
