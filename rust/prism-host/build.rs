// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Build the existing C++ `prism` static library with CMake, then link it into
//! a CXX-Qt crate that exposes a typed Rust host API.
//! 用 CMake 构建现有 C++ `prism` 静态库，再链接进暴露类型化 Rust 宿主 API 的 CXX-Qt crate。

use std::env;
use std::path::PathBuf;

// The APK probe page URL is pinned here (the alias keeps the qt/qml/
// prefix); the page itself is attached to the executable target by
// PrismRustAndroid.cmake - the prism archive build.rs links into the cargo
// staticlib never reaches the final executable, so a qrc mount there would
// be dead code on Android (iOS proved the same).
// APK 探针页 URL 在此钉死（alias 保留 qt/qml/ 前缀）；页面本体由
// PrismRustAndroid.cmake 挂到可执行目标——build.rs 链接进 cargo staticlib
// 的 prism 归档到不了最终可执行文件，挂 qrc 在那里对 Android 是死代码
// （iOS 已证实同一点）。
const ANDROID_PROBE_QML: &str = "qml/AndroidProbePage.qml";
// Used by the android branch only; keep it referenced so the zero-warning
// lint passes on every target.
// 仅 android 分支使用；保留引用使零警告 lint 在所有目标上通过。
const ANDROID_PROBE_QRC_ALIAS: &str = "qt/qml/AndroidProbePage.qml";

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
    // A published package carries the C++/QML sources in vendor/ (same
    // cpp/ + prismqml/ layout as the repository, so cpp/CMakeLists.txt's
    // ../prismqml still resolves); a repository checkout has no vendor/.
    // 发布包把 C++/QML 源码放在 vendor/（与仓库相同的 cpp/ + prismqml/ 布局，
    // cpp/CMakeLists.txt 的 ../prismqml 照常解析）；仓库检出中没有 vendor/。
    let vendor_root = manifest_dir.join("vendor");
    let source_root = if vendor_root.join("cpp").is_dir() {
        vendor_root
    } else {
        manifest_dir.join("..").join("..")
    };
    // PRISM_CPP_DIR overrides the cpp/ tree (the iOS probe CMake project passes
    // the same absolute path so build.rs's prism build and the subproject's
    // point at one tree). Default stays source_root/cpp.
    // PRISM_CPP_DIR 覆盖 cpp/ 源码树（iOS 探针 CMake 工程传同一路径，保证
    // build.rs 的 prism 构建与子工程指向同一棵树）。默认 source_root/cpp。
    let cpp_dir = env::var("PRISM_CPP_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| source_root.join("cpp"));
    let qt_host_path = env::var("QT_HOST_PATH").expect("QT_HOST_PATH is required (Qt MSVC SDK root)");
    // Build scripts see the compile target through CARGO_CFG_TARGET_*, not cfg!.
    // 构建脚本通过 CARGO_CFG_TARGET_* 读取目标平台，不能用 cfg!。
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    // The heavy self-check is only compiled when the `selfcheck` feature is on.
    // 仅在 `selfcheck` feature 开启时编译重型自检代码。
    let selfcheck_enabled = env::var_os("CARGO_FEATURE_SELFCHECK").is_some();
    // The iOS-probe handle resolver is gated with its Rust feature, same
    // pattern as the selfcheck macro: the C++ side sees PRISM_HOST_IOS_PROBE
    // exactly when the feature is on.
    // iOS 探针句柄解析器与其 Rust feature 同门控，照搬自检宏的模式：feature
    // 开启时 C++ 一侧恰好看到 PRISM_HOST_IOS_PROBE。
    let ios_probe_enabled = env::var_os("CARGO_FEATURE_IOS_PROBE").is_some();

    println!("cargo:rerun-if-env-changed=QT_HOST_PATH");
    println!("cargo:rerun-if-env-changed=PRISM_CPP_DIR");
    println!("cargo:rerun-if-env-changed=PRISM_QT_ANDROID");
    println!("cargo:rerun-if-env-changed=QT_ANDROID");
    println!("cargo:rerun-if-env-changed=PRISM_QT_IOS");
    println!("cargo:rerun-if-env-changed=QT_IOS");
    println!("cargo:rerun-if-env-changed=QT_WASM");
    println!("cargo:rerun-if-env-changed=CXX_QT_AUTORCC_OPTIONS");
    println!("cargo:rerun-if-env-changed=ANDROID_NDK_ROOT");
    println!("cargo:rerun-if-env-changed=ANDROID_SDK_ROOT");
    for input in PRISM_INPUTS {
        println!("cargo:rerun-if-changed={}", source_root.join(input).display());
    }
    // Directory mtime alone is unreliable on Windows; watch every file the
    // build actually consumes so any C++ edit re-runs this script and every
    // bin/test relinks against the fresh prism.lib.
    // Windows 上目录 mtime 不可靠；监视构建实际消费的每个文件，使任何 C++
    // 改动都重跑本脚本并让所有 bin/test 重新链接新的 prism.lib。
    for watched in ["cpp/src", "cpp/include"] {
        let watch_root = source_root.join(watched);
        if let Ok(entries) = std::fs::read_dir(&watch_root) {
            for entry in entries.flatten() {
                if entry.path().is_file() {
                    println!("cargo:rerun-if-changed={}", entry.path().display());
                }
            }
        }
    }
    println!("cargo:rerun-if-changed=src/prism_host_shim.cpp");
    println!("cargo:rerun-if-changed=src/prism_host_shim.h");
    println!("cargo:rerun-if-changed=src/prism_host_android_main.cpp");
    println!("cargo:rerun-if-changed=src/shim_services.cpp");
    println!("cargo:rerun-if-changed=src/shim_store_facade.cpp");
    println!("cargo:rerun-if-changed=src/shim_models.cpp");
    println!("cargo:rerun-if-changed=src/shim_router.cpp");
    println!("cargo:rerun-if-changed=src/shim_config.cpp");
    println!("cargo:rerun-if-changed=src/shim_icons.cpp");
    println!("cargo:rerun-if-changed=src/shim_window_events.cpp");
    println!("cargo:rerun-if-changed=src/shim_rootqml.cpp");
    println!("cargo:rerun-if-changed=src/shim_listmodel.cpp");
    println!("cargo:rerun-if-changed=src/list_model_backend.h");
    // The bridge's list-model C++ declarations live in this header; without
    // a trigger here, editing it leaves cxx's generated output stale.
    // 桥接的列表模型 C++ 声明在该头文件中；缺少触发器时编辑它会让 cxx 的生成
    // 产物陈旧。
    println!("cargo:rerun-if-changed=src/shim_task_runner.cpp");
    println!("cargo:rerun-if-changed=src/shim_task_runner.h");
    println!("cargo:rerun-if-changed=src/store_qml.rs");
    println!("cargo:rerun-if-changed=src/selfcheck.cpp");
    println!("cargo:rerun-if-changed=src/selfcheck_closing.cpp");
    println!("cargo:rerun-if-changed=src/selfcheck_closing.h");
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
    println!("cargo:rerun-if-changed=src/shim_observability.cpp");
    println!("cargo:rerun-if-changed=examples/consumer_factory.cpp");
    println!("cargo:rerun-if-changed=examples/consumer_factory.h");
    println!("cargo:rerun-if-changed=examples/basic.rs");
    println!("cargo:rerun-if-changed=src/bin/android_probe.rs");
    if target_os == "android" {
        println!(
            "cargo:rerun-if-changed={}",
            manifest_dir.join(ANDROID_PROBE_QML).display()
        );
        // The alias is asserted by the contract test; reference it so the
        // zero-warning lint passes on non-android targets too.
        // alias 由合同测试断言；引用它使零警告 lint 在非 android 目标也通过。
        println!("cargo:rerun-if-env-changed=PRISM_QT_ANDROID_ALIAS_{ANDROID_PROBE_QRC_ALIAS}");
    }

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
        let ndk_root =
            env::var("ANDROID_NDK_ROOT").expect("ANDROID_NDK_ROOT is required for Android builds");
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
        // 取证（run 49521970954 的 otool）：Qt 6.10.3 iOS 包是 fat 包，
        // arm64 = 真机、x86_64 = 模拟器（无 arm64 模拟器切片），故模拟器
        // 构建取 x86_64；本分支只在 target_os == "ios" 时生效，桌面
        // （else 分支）与 Android 不受影响。
        // Evidence (otool from run 49521970954): the Qt 6.10.3 iOS package
        // is a fat package with arm64 = device and x86_64 = simulator (no
        // arm64 simulator slice), so simulator builds use x86_64. This
        // branch only runs when target_os == "ios"; desktop (else branch)
        // and Android are unaffected.
        cmake_config
            .define("CMAKE_TOOLCHAIN_FILE", &toolchain)
            .define("CMAKE_PREFIX_PATH", &qt_ios)
            .define("CMAKE_OSX_SYSROOT", "iphonesimulator")
            .define("CMAKE_OSX_ARCHITECTURES", "x86_64")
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
        // Linux/macOS desktop: the CI Qt comes from jurplel/install-qt-action,
        // so there is no "MSVC SDK root" to point at; use the kit root.
        // Linux/macOS 桌面：CI 的 Qt 来自 jurplel/install-qt-action，不存在
        // “MSVC SDK 根目录”，直接使用套件根目录。
        println!("cargo:rerun-if-env-changed=QT_QMAKE");
        println!("cargo:rerun-if-env-changed=CMAKE_GENERATOR");
    }

    let prism_dst = cmake_config.build_target("prism").build();

    println!(
        "cargo:rustc-link-search=native={}",
        prism_dst.join("build").display()
    );
    // Default-lib (not +whole-archive): the archive keeps prism as an
    // UNDEFINED reference, so the final link must provide prism itself -
    // the CMake subproject target does (CI: undefined prism_app_main until
    // the staticlib was linked at all).
    // default-lib（非 +whole-archive）：归档里 prism 保持未定义引用，最终
    // 链接必须自行提供 prism——由 CMake 子工程目标提供（CI：staticlib 根本
    // 没被链接前报 undefined prism_app_main）。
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
    // The CMake APK target (prism_host_android_apk) links the prism archive
    // explicitly; no link-arg is emitted because `rustc-link-arg` only
    // applies to benchmarks, binaries, cdylibs, examples and tests - never to
    // a staticlib (cargo docs, build-scripts / rustc-link-arg).
    // CMake 的 APK 目标（prism_host_android_apk）显式链接 prism 归档；这里
    // 不发 link-arg：按 cargo 文档，`rustc-link-arg` 只作用于 benchmarks、
    // binaries、cdylib、examples 与 tests，staticlib 不适用。

    let mut builder = cxx_qt_build::CxxQtBuilder::new()
        .files([
            "src/bridge.rs",
            "src/bridge_root.rs",
            "src/bridge_listmodel.rs",
            "src/store_qml.rs",
            "src/bridge_updater.rs",
            "src/bridge_services.rs",
            "src/bridge_observability.rs",
        ])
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
    // The generic list model declares Q_OBJECT (cellDataChanged), so its
    // header goes through moc exactly like the self-check handler header.
    // 通用列表模型声明了 Q_OBJECT（cellDataChanged），其头文件照自检
    // handler 头文件的同一模式经 moc 处理。
    builder = builder.cpp_file(manifest_dir.join("src/list_model_backend.h"));
    for module in PRISM_QT_MODULES {
        builder = builder.qt_module(module);
    }
    let prism_include = cpp_dir.join("include");
    // cpp/src carries internal headers (e.g. UpdateSlots_p.h) that the host
    // shim forwards to; expose the same directory the CMake library compiles
    // from so `#include "UpdateSlots_p.h"` resolves under cc as well.
    // cpp/src 承载宿主 shim 需要转发的内部头（如 UpdateSlots_p.h）；把它加入
    // include 路径，使 `#include "UpdateSlots_p.h"` 在 cc 下同样可解析。
    let prism_internal_include = cpp_dir.join("src");
    // The host shim is plain C++ (no Q_OBJECT), so it is compiled through cc.
    // 宿主 shim 是纯 C++（无 Q_OBJECT），直接经 cc 编译。
    let builder = unsafe {
        builder.cc_builder(|cc| {
            cc.include("src");
            cc.include("examples");
            cc.include(&prism_include);
            cc.include(&prism_internal_include);
            // UTF-8 Chinese comments need /utf-8 under MSVC. 中文注释在 MSVC 下需要 /utf-8。
            cc.flag_if_supported("/utf-8");
            cc.file("src/prism_host_shim.cpp");
            if target_os == "android" {
                // The probe binary's C++ entry wrapper (only compiled for the
                // Android target; other targets never link this bin).
                // 探针二进制的 C++ 入口包装器（仅 Android 目标编译；其它目标
                // 从不链接该 bin）。
                cc.file("src/prism_host_android_main.cpp");
            }
            cc.file("src/shim_services.cpp");
            cc.file("src/shim_store_facade.cpp");
            cc.file("src/shim_models.cpp");
            cc.file("src/shim_router.cpp");
            cc.file("src/shim_config.cpp");
            cc.file("src/shim_icons.cpp");
            cc.file("src/shim_window_events.cpp");
            cc.file("src/shim_rootqml.cpp");
            cc.file("src/shim_listmodel.cpp");
            cc.file("src/shim_task_runner.cpp");
            // Crash reporting / diagnostics facade over prism::crash and
            // prism::obs; default builds link it (no feature gate).
            // prism::crash 与 prism::obs 之上的崩溃上报/诊断门面；默认构建
            // 即链接（无 feature 门控）。
            cc.file("src/shim_observability.cpp");
            // Prism links the C++ prism library itself, which resolves its own
            // system dependencies (dlopen among them) at its link line.
            // prism 库自身链接时解决自己的系统依赖（含 dlopen）。
            if selfcheck_enabled {
                // The gallery example's bridge declarations are gated on this
                // macro (see selfcheck_attachment.h); define it for the C++
                // side of the crate so both halves agree.
                // 画廊示例的 bridge 声明以此宏门控（见 selfcheck_attachment.h）；
                // 在 crate 的 C++ 一侧同样定义，保证两边一致。
                cc.define("PRISM_HOST_SELFCHECK", None);
                cc.file("src/selfcheck.cpp");
                cc.file("src/selfcheck_closing.cpp");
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
            if ios_probe_enabled {
                // Mirror of the Rust `ios-probe` feature: gates the
                // prism_host_resolve_object declaration and definition.
                // Rust `ios-probe` feature 的镜像：门控
                // prism_host_resolve_object 的声明与定义。
                cc.define("PRISM_HOST_IOS_PROBE", None);
            }
            cc.file("examples/consumer_factory.cpp");
        })
    };

    // Export so the wasm demo crate (rust/prism-host/wasm) discovers this
    // crate's cxx-qt initializers (shim/moc glue, prism archive link
    // directives) through DEP_*_CXX_QT_MANIFEST_PATH and compiles them into
    // its own archive with +whole-archive. Requires the `[package] links`
    // key in Cargo.toml.
    // 导出后 wasm 示例 crate（rust/prism-host/wasm）经
    // DEP_*_CXX_QT_MANIFEST_PATH 发现本 crate 的 cxx-qt 初始化器
    // （shim/moc 胶水、prism 归档链接指令），并以 +whole-archive 编进
    // 自己的归档。要求 Cargo.toml 的 `[package] links` 键。
    builder.build().export();
}
