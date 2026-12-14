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
    // Build scripts see the compile target through CARGO_CFG_TARGET_*, not cfg!.
    // 构建脚本通过 CARGO_CFG_TARGET_* 读取目标平台，不能用 cfg!。
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    // The heavy self-check is only compiled when the `selfcheck` feature is on.
    // 仅在 `selfcheck` feature 开启时编译重型自检代码。
    let selfcheck_enabled = env::var_os("CARGO_FEATURE_SELFCHECK").is_some();

    println!("cargo:rerun-if-env-changed=QT_HOST_PATH");
    println!("cargo:rerun-if-env-changed=PRISM_QT_ANDROID");
    println!("cargo:rerun-if-env-changed=QT_ANDROID");
    println!("cargo:rerun-if-env-changed=PRISM_QT_IOS");
    println!("cargo:rerun-if-env-changed=QT_IOS");
    println!("cargo:rerun-if-env-changed=QT_WASM");
    println!("cargo:rerun-if-env-changed=CXX_QT_AUTORCC_OPTIONS");
    println!("cargo:rerun-if-env-changed=ANDROID_NDK_ROOT");
    println!("cargo:rerun-if-env-changed=ANDROID_SDK_ROOT");
    // Staticlib builds of the wasm_demo example have no main() consumer, so
    // dead-code analysis reports every item unused; the lint is scoped by this
    // cfg (consumed by examples/wasm_demo.rs).
    // wasm_demo 示例的 staticlib 构建没有 main() 消费者，dead-code 分析会把
    // 全部 item 报为未使用；用该 cfg 限定 lint（由 examples/wasm_demo.rs 消费）。
    println!("cargo::rustc-check-cfg=cfg(prism_wasm_demo_staticlib)");
    println!("cargo::rustc-cfg=prism_wasm_demo_staticlib");
    for input in PRISM_INPUTS {
        println!("cargo:rerun-if-changed={}", repo_root.join(input).display());
    }
    println!("cargo:rerun-if-changed=src/prism_host_shim.cpp");
    println!("cargo:rerun-if-changed=src/prism_host_shim.h");
    println!("cargo:rerun-if-changed=src/shim_services.cpp");
    println!("cargo:rerun-if-changed=src/shim_models.cpp");
    println!("cargo:rerun-if-changed=src/shim_router.cpp");
    println!("cargo:rerun-if-changed=src/shim_config.cpp");
    println!("cargo:rerun-if-changed=src/shim_icons.cpp");
    println!("cargo:rerun-if-changed=src/shim_window_events.cpp");
    println!("cargo:rerun-if-changed=src/selfcheck.cpp");
    println!("cargo:rerun-if-changed=src/selfcheck_models.cpp");
    println!("cargo:rerun-if-changed=src/selfcheck_attachment.cpp");
    println!("cargo:rerun-if-changed=src/selfcheck_attachment.h");
    println!("cargo:rerun-if-changed=src/selfcheck_state.cpp");
    println!("cargo:rerun-if-changed=src/selfcheck_state.h");
    println!("cargo:rerun-if-changed=src/selfcheck_tray.cpp");
    println!("cargo:rerun-if-changed=src/selfcheck_ui.cpp");
    println!("cargo:rerun-if-changed=src/selfcheck_ui.h");
    println!("cargo:rerun-if-changed=src/selfcheck_stub.cpp");
    println!("cargo:rerun-if-changed=src/selfcheck_url_handler.h");
    println!("cargo:rerun-if-changed=src/shim_updater_runtime.cpp");
    println!("cargo:rerun-if-changed=examples/consumer_factory.cpp");
    println!("cargo:rerun-if-changed=examples/consumer_factory.h");
    println!("cargo:rerun-if-changed=examples/basic.rs");
    println!("cargo:rerun-if-changed=examples/wasm_demo.rs");
    println!("cargo:rerun-if-changed=qml/wasm_demo/qml/pages/RustHostWasmHome.qml");
    println!("cargo:rerun-if-changed=qml/wasm_demo/qml/pages/RustHostWasmSecond.qml");

    // Release keeps prism on /MD on Windows, matching Rust's MSVC CRT and the
    // release Qt libs.  Android uses the NDK toolchain from the CI environment.
    // Release 让 Windows 上的 prism 使用 /MD，与 Rust MSVC CRT 及 Qt 发布版库
    // 一致；Android 使用 CI 环境提供的 NDK 工具链。
    let mut cmake_config = cmake::Config::new(&cpp_dir);
    cmake_config
        .generator("Ninja")
        .profile("Release")
        .define("PRISM_BUILD_DEMO", "OFF")
        .define("PRISM_BUILD_GALLERY", "OFF")
        .define("PRISM_BUILD_TESTS", "OFF")
        .define("PRISM_VERIFY_MOBILE", "OFF");

    if target_os == "android" {
        let qt_android = env::var("PRISM_QT_ANDROID")
            .or_else(|_| env::var("QT_ANDROID"))
            .expect("PRISM_QT_ANDROID or QT_ANDROID is required for Android builds");
        let ndk_root = env::var("ANDROID_NDK_ROOT")
            .expect("ANDROID_NDK_ROOT is required for Android builds");
        let toolchain = PathBuf::from(&ndk_root)
            .join("build")
            .join("cmake")
            .join("android.toolchain.cmake");
        assert!(
            toolchain.is_file(),
            "Android NDK toolchain not found: {}",
            toolchain.display()
        );
        let android_abi = match target_arch.as_str() {
            "aarch64" => "arm64-v8a",
            "armv7" => "armeabi-v7a",
            "x86_64" => "x86_64",
            "x86" => "x86",
            other => panic!("unsupported Android architecture: {other}"),
        };
        cmake_config
            .define("CMAKE_TOOLCHAIN_FILE", &toolchain)
            .define("ANDROID_ABI", android_abi)
            .define("ANDROID_PLATFORM", "android-28")
            .define("ANDROID_STL", "c++_shared")
            .define("ANDROID_NDK_ROOT", &ndk_root)
            .define(
                "ANDROID_SDK_ROOT",
                env::var("ANDROID_SDK_ROOT").unwrap_or_default(),
            )
            .define("CMAKE_PREFIX_PATH", &qt_android)
            .define(
                "Qt6_DIR",
                PathBuf::from(&qt_android)
                    .join("lib")
                    .join("cmake")
                    .join("Qt6"),
            )
            .define("CMAKE_FIND_ROOT_PATH_MODE_PACKAGE", "BOTH")
            .define("QT_HOST_PATH", &qt_host_path);
    } else if target_os == "ios" {
        // iOS simulator builds are validated only on the macOS CI runner.
        // iOS 模拟器构建只在 CI 的 macOS runner 上验证。
        let qt_ios = env::var("PRISM_QT_IOS")
            .or_else(|_| env::var("QT_IOS"))
            .expect("PRISM_QT_IOS or QT_IOS is required for iOS builds");
        let toolchain = PathBuf::from(&qt_ios)
            .join("lib")
            .join("cmake")
            .join("Qt6")
            .join("qt.toolchain.cmake");
        assert!(
            toolchain.is_file(),
            "iOS Qt toolchain not found: {}",
            toolchain.display()
        );
        cmake_config
            .define("CMAKE_TOOLCHAIN_FILE", &toolchain)
            .define("CMAKE_PREFIX_PATH", &qt_ios)
            .define("CMAKE_OSX_SYSROOT", "iphonesimulator")
            .define("CMAKE_OSX_ARCHITECTURES", "arm64")
            .define("QT_HOST_PATH", &qt_host_path);
    } else if target_os == "emscripten" {
        // The cmake crate wraps CMake in emcmake/emmake automatically for
        // emscripten targets (cmake-0.1.58 src/lib.rs cmake_configure_command),
        // so the wasm branch only has to point CMake at the wasm Qt package.
        // cmake crate 对 emscripten 目标自动用 emcmake/emmake 包裹 CMake
        // （cmake-0.1.58 src/lib.rs cmake_configure_command），因此本分支只需把
        // CMake 指向 wasm Qt 包。
        let qt_wasm = env::var("PRISM_QT_WASM")
            .or_else(|_| env::var("QT_WASM"))
            .expect("PRISM_QT_WASM or QT_WASM is required for emscripten builds");
        cmake_config
            .define("CMAKE_PREFIX_PATH", &qt_wasm)
            .define(
                "Qt6_DIR",
                PathBuf::from(&qt_wasm)
                    .join("lib")
                    .join("cmake")
                    .join("Qt6"),
            )
            .define("CMAKE_FIND_ROOT_PATH_MODE_PACKAGE", "BOTH")
            .define("QT_HOST_PATH", &qt_host_path);
    } else {
        cmake_config.define("CMAKE_PREFIX_PATH", &qt_host_path);
    }

    let prism_dst = cmake_config.build_target("prism").build();

    println!(
        "cargo:rustc-link-search=native={}",
        prism_dst.join("build").display()
    );
    println!("cargo:rustc-link-lib=static=prism");
    // Win32 system libraries only apply to Windows targets; keeping the const
    // referenced preserves the link-contract gate and avoids dead-code warnings.
    // Win32 系统库只对 Windows 目标生效；保留常量引用以满足链接合同门禁并避免
    // dead_code 警告。
    if target_os == "windows" {
        for lib in PRISM_SYSTEM_LIBS {
            println!("cargo:rustc-link-lib={lib}");
        }
    }

    let mut builder = cxx_qt_build::CxxQtBuilder::new()
        .file("src/bridge.rs")
        // The example defines its own downstream QObject; cxx-qt builds it too.
        // 示例定义自己的下游 QObject；cxx-qt 一并处理它。
        .file("examples/basic.rs");
    if selfcheck_enabled {
        // QDesktopServices::setUrlHandler needs a moc-registered slot. The
        // header is passed as an absolute path so moc embeds a resolvable
        // include in the generated source.
        // QDesktopServices::setUrlHandler 需要 moc 注册的 slot；以绝对路径传入，
        // 保证 moc 在生成源码里写入可解析的 include。
        builder = builder.cpp_file(manifest_dir.join("src/selfcheck_url_handler.h"));
    }
    for module in PRISM_QT_MODULES {
        builder = builder.qt_module(module);
    }
    // The demo pages live under rust/prism-host/qml/, outside the cpp qrc glob
    // (cpp/CMakeLists.txt only packs prismqml/PrismQML/**). cxx-qt-build's
    // qrc_resources() adds them with an explicit alias so the example's
    // qrc:/qt/qml/PrismQML/wasm_demo/... URLs resolve; without a QmlModule the
    // prefix must be written out in the alias.
    // demo 页面位于 rust/prism-host/qml/，在 cpp 的 qrc glob（cpp/CMakeLists.txt
    // 只打包 prismqml/PrismQML/**）之外。用 cxx-qt-build 的 qrc_resources() 加
    // 显式 alias，示例的 qrc:/qt/qml/PrismQML/wasm_demo/... URL 才能解析；
    // 无 QmlModule 时前缀必须写进 alias。
    let mut wasm_demo_qrc = cxx_qt_build::QResources::new();
    for page in ["RustHostWasmHome.qml", "RustHostWasmSecond.qml"] {
        // cxx-qt-build 0.10 re-exports only QResource/QResources; QResourceFile
        // comes from qt-build-utils 0.10 (a build-dependency of this crate).
        // cxx-qt-build 0.10 只再导出 QResource/QResources；QResourceFile 来自
        // 本 crate 构建依赖的 qt-build-utils 0.10。
        wasm_demo_qrc = wasm_demo_qrc.resource(
            cxx_qt_build::QResource::new().file(
                qt_build_utils::QResourceFile::new(format!(
                    "qml/wasm_demo/qml/pages/{page}"
                ))
                .alias(format!("qt/qml/PrismQML/wasm_demo/qml/pages/{page}")),
            ),
        );
    }
    builder = builder.qrc_resources(wasm_demo_qrc);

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
            cc.file("src/shim_router.cpp");
            cc.file("src/shim_config.cpp");
            cc.file("src/shim_icons.cpp");
            cc.file("src/shim_window_events.cpp");
            if selfcheck_enabled {
                cc.file("src/selfcheck.cpp");
                cc.file("src/selfcheck_models.cpp");
                cc.file("src/selfcheck_attachment.cpp");
                cc.file("src/selfcheck_state.cpp");
                cc.file("src/selfcheck_tray.cpp");
                cc.file("src/selfcheck_ui.cpp");
                // Updater runtime verification; default builds must not link
                // this test-only code.
                // 更新器运行时验证；默认构建不得链接这些测试专用代码。
                cc.file("src/shim_updater_runtime.cpp");
            } else {
                cc.file("src/selfcheck_stub.cpp");
            }
            cc.file("examples/consumer_factory.cpp");
        })
    };

    builder.build();
}
