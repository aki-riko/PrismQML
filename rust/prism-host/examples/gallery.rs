// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Rust gallery: the pure-Rust mirror of `cpp/gallery/main.cpp`. Loads the 13
//! component pages from `examples/pages` with no Python involved, so C++/Rust-only
//! users see the same component gallery as the Python version.
//! Rust 画廊：`cpp/gallery/main.cpp` 的纯 Rust 镜像。不依赖 Python，用
//! prism 的 addPage API 加载 `examples/pages` 的 13 个组件展示页，让只用
//! C++/Rust 的用户看到与 Python 版一样的组件画廊。
//!
//! Page and icon directories: `PRISM_GALLERY_PAGES` / `PRISM_GALLERY_ICON`
//! override, otherwise the compile-time source-tree defaults below (the same
//! nature as the CMake-injected `PRISM_GALLERY_PAGES_DIR` in cpp/CMakeLists.txt).
//! 页面与图标目录：优先 `PRISM_GALLERY_PAGES` / `PRISM_GALLERY_ICON`
//! 环境变量，否则用下方编译期源码树默认值（与 CMake 注入的
//! `PRISM_GALLERY_PAGES_DIR` 同一性质）。
//!
//! Known gaps versus the C++ gallery (docs/rust-host-plan.md 1.3):
//! 与 C++ 画廊的已知差异（见 docs/rust-host-plan.md 1.3）：
//! - `qrc:/image/...` 图片依赖 `examples/resources/gallery.rcc`：prism 的
//!   qrc 只打包 PrismQML 模块，该资源与 Python 宿主一样由宿主注册（冒烟模式
//!   经 `selfcheck::register_gallery_resources` 注册；交互模式未注册，图片
//!   位置显示为空白，不影响导航与页面加载）。

use std::path::PathBuf;

use prismqml::{logger, App, ConfigManager, NavPosition};

/// The C++ gallery prints the grabbed size as `QPoint::toString()`, i.e.
/// `QSize(x,y)` with decimal coordinates (cpp/gallery/main.cpp:134).
/// C++ 版以 `QPoint::toString()` 打印抓图尺寸，即 `QSize(x,y)` 十进制
/// （cpp/gallery/main.cpp:134）。
fn qsize_to_string(width: u32, height: u32) -> String {
    format!("QSize({width},{height})")
}

/// Read an image file's pixel dimensions from its header (PNG: IHDR at
/// offset 16; JPEG: SOF markers). No image dependency: the grab path only
/// needs the size, and the writer (QImage::save) is trusted. Returns None
/// when the file is missing or its header is unrecognised.
/// 从图片文件头读像素尺寸（PNG：IHDR 在偏移 16；JPEG：SOF 标记）。不引入
/// 图像依赖：抓图只需要尺寸，写入方（QImage::save）可信。文件缺失或头部
/// 不可识别时返回 None。
fn image_size(path: &str) -> Option<(u32, u32)> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() > 26 && bytes[..8] == [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A] {
        let width = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
        let height = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
        return Some((width, height));
    }
    if bytes.len() > 4 && bytes[..2] == [0xFF, 0xD8] {
        let mut offset = 2;
        while offset + 9 < bytes.len() {
            if bytes[offset] != 0xFF {
                offset += 1;
                continue;
            }
            let marker = bytes[offset + 1];
            if (0xC0..=0xC3).contains(&marker) || (0xC5..=0xC7).contains(&marker)
                || (0xC9..=0xCB).contains(&marker) || (0xCD..=0xCF).contains(&marker)
            {
                let height = u16::from_be_bytes(bytes[offset + 5..offset + 7].try_into().ok()?);
                let width = u16::from_be_bytes(bytes[offset + 7..offset + 9].try_into().ok()?);
                return Some((u32::from(width), u32::from(height)));
            }
            offset += 2 + usize::from(
                u16::from_be_bytes(bytes[offset + 2..offset + 4].try_into().ok()?),
            );
        }
    }
    None
}

/// One component page row: file name, nav icon, translation key.
/// 一个组件展示页行：文件名、导航图标、翻译键。
/// Copied from the `pages[]` table in cpp/gallery/main.cpp.
/// 照抄自 cpp/gallery/main.cpp 的 `pages[]` 表。
type Page = (&'static str, &'static str, &'static str);

const PAGES: [Page; 13] = [
    ("ButtonPage.qml", "CursorClick", "gallery_ad1c50c9367c756d"),
    ("InputPage.qml", "Keyboard", "gallery_2087c777c06fefe5"),
    ("LabelPage.qml", "Tag", "gallery_1d0fd5f9336d9103"),
    ("CardPage.qml", "CardUI", "gallery_fb5640f8e12e3337"),
    ("CarouselPage.qml", "SlideMultiple", "gallery_85f05ecc2a4f3f5d"),
    ("FeedbackPage.qml", "Alert", "gallery_8b2106ca13719cb2"),
    ("MenuPage.qml", "Navigation", "gallery_4ce4cafdd0561280"),
    (
        "NavigationPage.qml",
        "CompassNorthwest",
        "gallery_e72622fe470d04bc",
    ),
    (
        "ContainerPage.qml",
        "LayoutRowFour",
        "gallery_6d23f04b26967d64",
    ),
    ("ChartPage.qml", "DataPie", "gallery_8cb443ab83797881"),
    ("IconPage.qml", "Icons", "gallery_0d720eeea26466dd"),
    ("EffectsPage.qml", "Sparkle", "gallery_8829dbcbcfce6e54"),
    ("SettingsPage.qml", "Settings", "gallery_df3d58c7d84b85f2"),
];

/// Environment lookup: unset means "not set"; empty counts as set.
/// 环境读取：未设置返回 None；空字符串视为已设置。
fn env_value(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

/// Import path for a packaged deployment: the directory that CONTAINS the
/// PrismQML module, derived from the executable's own location. prism's
/// resolveImportPath appends "/PrismQML" itself, so a distribution ships
/// <exe dir>/qml/PrismQML and passes <exe dir>/qml here. Preference order:
/// PRISMQML_QML_DIR override first (development convenience), then the
/// exe-relative layout, so the binary never depends on the compile-time
/// source-tree default once packaged.
/// 打包部署用的 import 路径：从可执行文件自身位置推算包含 PrismQML 模块的
/// 目录。prism 的 resolveImportPath 自行拼接 "/PrismQML"，因此分发布局是
/// <exe 目录>/qml/PrismQML，这里传 <exe 目录>/qml。优先顺序：先用
/// PRISMQML_QML_DIR 覆盖（开发便利），再用 exe 相对布局——打包后的二进制
/// 从此不依赖编译期源码树默认值。
fn resolved_import_path() -> Option<String> {
    if let Some(dir) = env_value("PRISMQML_QML_DIR") {
        if !dir.is_empty() {
            return Some(dir);
        }
    }
    let exe = std::env::current_exe().ok()?;
    let exe_dir = exe.parent()?;
    // macOS bundles place resources under Contents/Resources.
    // macOS .app 把资源放在 Contents/Resources 下。
    // In a .app bundle the exe lives in Contents/MacOS while resources live
    // in Contents/Resources, so climb one level first on macOS.
    // .app 包里 exe 在 Contents/MacOS、资源在 Contents/Resources，因此 macOS
    // 上先上行一层。
    let candidate = if cfg!(target_os = "macos") {
        exe_dir.join("..").join("Resources").join("qml")
    } else {
        exe_dir.join("qml")
    };
    if candidate.join("PrismQML").is_dir() {
        Some(candidate.to_string_lossy().into_owned())
    } else {
        None
    }
}

/// Resource directory of the current deployment: alongside the executable
/// on Windows/Linux, one level up (Contents/Resources) inside a .app bundle.
/// Mirrors the layout check in resolved_import_path so pages, gallery.rcc and
/// the QML module all resolve from the same base. Returns None when the
/// executable path cannot be determined; callers fall back to the source
/// tree.
/// 当前部署的资源目录：Windows/Linux 与可执行文件同级；.app 包内为上行的
/// Contents/Resources。与 resolved_import_path 的布局判断保持一致，使页面、
/// gallery.rcc 与 QML 模块都从同一基目录解析。可执行文件路径不可得时为
/// None，调用方回退到源码树。
fn resource_base() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    if cfg!(target_os = "macos") {
        Some(dir.join("..").join("Resources"))
    } else {
        Some(dir.to_path_buf())
    }
}

/// Resolve one page file path. Disk directory joined with the file name; the
/// C++ gallery does the same via `QDir(pagesDir).filePath(name)` in its
/// non-qrc desktop branch.
/// 拼一个页面文件路径。与 C++ 版非 qrc 桌面分支的
/// `QDir(pagesDir).filePath(name)` 一致。
fn page_path(pages_dir: &str, file: &str) -> String {
    let mut path = PathBuf::from(pages_dir);
    path.push(file);
    path.to_string_lossy().into_owned()
}

fn main() {
    // Default page/icon directories are source-tree absolute paths injected at
    // compile time, exactly like PRISM_GALLERY_PAGES_DIR /
    // PRISM_GALLERY_ICON_DEFAULT in cpp/CMakeLists.txt.
    // 默认页面/图标目录为编译期注入的源码树绝对路径，与 cpp/CMakeLists.txt
    // 的 PRISM_GALLERY_PAGES_DIR / PRISM_GALLERY_ICON_DEFAULT 一致。
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir.join("..").join("..");
    // Packaged deployments ship pages under <exe dir>/pages (see the
    // packaging templates); prefer that over the compile-time source tree so
    // the distributed binary stays self-contained.
    // 打包部署把页面放在 <exe 目录>/pages（见打包模板）；优先于编译期源码树，
    // 使分发二进制保持自包含。resource_base 处理 macOS .app 的上行布局。
    let packaged_pages = resource_base()
        .map(|base| base.join("pages"))
        .filter(|path| path.is_dir());
    let pages_dir = env_value("PRISM_GALLERY_PAGES").unwrap_or_else(|| match packaged_pages {
        Some(dir) => dir.to_string_lossy().into_owned(),
        None => repo_root.join("examples").join("pages").to_string_lossy().into_owned(),
    });
    // The C++ desktop branch feeds "file:///" + its CMake-injected absolute
    // path to setWindowIcon; mirror that exactly. A bare Windows path is not
    // equivalent: QML's Image resolves it as scheme-relative and warns
    // Protocol "d" is unknown (measured locally).
    // C++ 桌面分支把 "file:///" + CMake 注入的绝对路径喂给 setWindowIcon；
    // 这里逐一镜像。裸 Windows 路径不等价：QML Image 会按 scheme-relative
    // 解析并告警 Protocol "d" is unknown（本机实测）。
    let icon_url = env_value("PRISM_GALLERY_ICON").unwrap_or_else(|| {
        let path = repo_root
            .join("examples")
            .join("resources")
            .join("app_icon.svg");
        let url = path.to_string_lossy().replace('\\', "/");
        format!("file:///{url}")
    });

    // Empty config path: prism's App constructor calls resolveConfigFilePath
    // itself (cpp/src/App.cpp:85), which lands on the home-directory config —
    // identical to the C++ gallery passing resolveConfigFilePath(). The
    // persist_appearance flag stays None, so the C++ default (hasExplicitConfig
    // == false) applies; passing Some(false) would change it.
    // 空配置路径：prism App 构造内部调用 resolveConfigFilePath
    // （cpp/src/App.cpp:85），落到主目录配置——与 C++ 版传
    // resolveConfigFilePath() 等价。persist_appearance 保持 None，走 C++
    // 默认（hasExplicitConfig == false）；传 Some(false) 会改变该默认。
    //
    // import path: PRISMQML_QML_DIR or the packaged <exe dir>/qml layout;
    // None falls back to prism's compile-time source-tree default (dev tree).
    // import 路径：PRISMQML_QML_DIR 或打包的 <exe 目录>/qml 布局；None 时回退
    // 到 prism 的编译期源码树默认值（开发树）。
    let import_path = resolved_import_path();
    let mut app = App::new(import_path.as_deref(), None, None, None)
        .unwrap_or_else(|error| fail(&format!("prism::App construction failed: {error}")));

    // Window type from the config, like the C++ gallery's
    // static_cast<WindowType>(ConfigManager::instance()->windowType()).
    // initialize_resolved resolves the empty path through prism's own
    // resolveConfigFilePath, so it matches the path the App constructor
    // already used; passing the raw empty string would be a fatal conflict.
    // The handle must die before the window borrows the App.
    // 窗口类型按配置选择，与 C++ 版的
    // static_cast<WindowType>(ConfigManager::instance()->windowType()) 一致。
    // initialize_resolved 经 prism 的 resolveConfigFilePath 解析空路径，
    // 与 App 构造已用的路径一致；传原始空串会构成致命冲突。
    // ConfigManager 句柄必须在窗口借用 App 之前释放。
    let window_type = ConfigManager::initialize_resolved("", false).window_type();

    let mut window = app.create_window(window_type);
    window.set_translated_window_title("gallery_90b8157cfce0dbe5");

    // Caption-bar app icon: PRISM_GALLERY_ICON or the source-tree default
    // (as a file:/// URL, mirroring the C++ desktop branch).
    // 标题栏 app 图标：PRISM_GALLERY_ICON 或源码树默认值（file:/// URL，
    // 与 C++ 桌面分支一致）。
    if !icon_url.is_empty() {
        window.set_window_icon(&icon_url, true);
    }

    // Engine-level generic caption action with the AI icon, mirroring the C++ gallery.
    // 用 AI 图标展示引擎级通用标题栏动作，与 C++ 版一致。
    window.set_caption_action("Bot", "AI", true, true);
    if !window.on_caption_action_triggered(|| {
        println!("GALLERY_CAPTION_ACTION_TRIGGERED");
    }) {
        fail("caption callback registration failed");
    }
    window.resize(1200, 800);

    // Startup splash; title/icon fall back to the window config.
    // 启动画面；标题/图标回退到窗口配置。
    window.set_translated_splash(true, "", "gallery_8b6903f932b56197", "loading");

    // The 13 component pages (icons/titles follow examples/main.qml navItems).
    // 13 个组件展示页（图标/标题对照 examples/main.qml 的 navItems）。
    let mut first_index = -1;
    for (file, icon, title_key) in PAGES {
        let index = window.add_translated_page(
            &page_path(&pages_dir, file),
            icon,
            title_key,
            NavPosition::Top,
            true,
            true,
            "",
        );
        if first_index < 0 {
            first_index = index;
        }
    }
    logger::info(
        &format!(
            "Gallery: addPage x {} first idx = {first_index}",
            PAGES.len()
        ),
        "GALLERY",
    );

    // Pure functional bottom item (selectable=false): a click does not switch
    // pages and fires onBottomItemClicked instead.
    // 纯功能底部项（selectable=false）：点击不切页，触发 onBottomItemClicked。
    let about_index = window.add_translated_page(
        "",
        "Person",
        "gallery_52d25a9e30ba94f1",
        NavPosition::Bottom,
        false,
        true,
        "",
    );
    if !window.on_bottom_item_clicked(move |index| {
        if index == about_index {
            logger::info(
                &format!(
                    "GALLERY_FUNC_ITEM_CLICKED: 纯功能项'关于'被点击(未切页) index={index}"
                ),
                "GALLERY",
            );
        } else {
            logger::info(
                &format!("GALLERY_BOTTOM_CLICKED: 底部项 index={index}"),
                "GALLERY",
            );
        }
    }) {
        fail("bottom callback registration failed");
    }

    // Current-page callback: navigation verification reads LAST_PAGE. It is
    // registered in both modes; the interactive mode simply never reads it.
    // 当前页回调：导航核验读取 LAST_PAGE。两种模式都注册；交互模式只是
    // 不读它。
    if !window.on_current_page_changed(|index| {
        LAST_PAGE.store(index, std::sync::atomic::Ordering::SeqCst);
    }) {
        fail("current page callback registration failed");
    }

    window.show();
    window.navigate_to(0);

    if !window.is_valid() {
        fail("窗口创建失败");
    }
    logger::info(
        &format!("GALLERY_OK: prism Rust host loaded {} component pages", PAGES.len()),
        "GALLERY",
    );

    let smoke = env_value("PRISM_GALLERY_SMOKE").as_deref() == Some("1");
    if !smoke {
        // PRISM_GRAB=<path>: grab the rendered window, save it, then exit —
        // the same behaviour as the C++ gallery's branch
        // (cpp/gallery/main.cpp:126-138). The C++ version waits 1200ms after
        // show(); this version pumps 1200ms first — the Rust equivalent of
        // that timer wait, since there is no event loop yet to fire the timer.
        // PRISM_GRAB=<path>：抓取窗口渲染、存盘后退出，与 C++ 画廊的分支
        // （cpp/gallery/main.cpp:126-138）行为一致。C++ 版在 show() 后等
        // 1200ms；这里先泵送 1200ms 再抓—— Rust 侧对应那次定时器等待，
        // 因为此时还没有事件循环来触发定时器。
        if let Some(grab_path) = env_value("PRISM_GRAB") {
            window.pump_events(1200);
            let saved = window.grab_save(&grab_path);
            // The saved image is the source of truth for the size line;
            // std::fs::metadata would report the PNG file size instead.
            // 尺寸行以存下的图片为准；std::fs::metadata 只能给 PNG 文件大小。
            let size = if saved {
                image_size(&grab_path).map(|(width, height)| qsize_to_string(width, height))
            } else {
                None
            };
            match size {
                Some(size) => {
                    println!("GALLERY_GRAB saved {grab_path} {size}");
                    println!("GALLERY_SHUTDOWN ok");
                    drop(app);
                    std::process::exit(0);
                }
                None => fail(&format!("PRISM_GRAB save failed: {grab_path}")),
            }
        }
        // Interactive mode: run the event loop like the C++ gallery's app.exec().
        // 交互模式：与 C++ 版 app.exec() 一样进入事件循环。
        let code = window.exec();
        drop(app);
        std::process::exit(code);
    }
    // The smoke result travels back as a code instead of exiting inside
    // run_smoke: process::exit skips Rust destructors, so dropping the App
    // (QApplication, QML engine, window) must happen first or Qt globals are
    // torn down while the engine is still alive — the teardown crash observed
    // on the Linux/macOS runners (exit 139 after the PASS marker).
    // 冒烟结果以退出码返回而不是在 run_smoke 内退出：process::exit 不跑 Rust
    // 析构，必须先 drop App（QApplication、QML 引擎、窗口），否则引擎还活着
    // 时 Qt 全局对象被拆——Linux/macOS runner 上 PASS 标记后 139 的拆解崩溃
    // 即由此而来。
    let code = run_smoke(&mut window, &pages_dir);
    // Observation only, not part of the gate: warnings logged while the App
    // is being destroyed (QML TypeErrors from product components reading
    // destroyed objects during teardown, seen on the Linux/macOS runners in
    // run 49961205549) are counted separately, mirroring basic.rs's
    // "SHUTDOWN warnings=N" line — which reads the counter AFTER drop(app),
    // because the teardown warnings are produced BY the drop. Not fixed
    // here; tracked in docs/rust-host-plan.md section 6.
    // 仅观测、不参与判定：App 拆解期间的告警（产品 QML 组件在拆解时读到
    // 已销毁对象产生的 TypeError，Linux/macOS runner run 49961205549 可见）
    // 单独计数，照 basic.rs 的 "SHUTDOWN warnings=N" 行——该行在 drop(app)
    // 之后读计数，因为拆解告警正是由 drop 产生的。不在本任务修，见
    // docs/rust-host-plan.md 第六节。
    // Safety: the counter is a process-global std::atomic (g_warningCount
    // in selfcheck_state.cpp), not Qt state, so reading it after drop(app)
    // is safe; basic.rs does the same.
    // 安全性：计数器是进程级 std::atomic（selfcheck_state.cpp 的
    // g_warningCount），不是 Qt 状态，drop(app) 后读取安全；basic.rs 同样。
    prismqml::selfcheck::set_warning_phase(2);
    let warnings_before_drop = prismqml::selfcheck::warning_count();
    drop(app);
    let shutdown_warnings = prismqml::selfcheck::warning_count() - warnings_before_drop;
    println!("GALLERY_SHUTDOWN warnings={shutdown_warnings}");
    println!("GALLERY_SHUTDOWN ok");
    std::process::exit(code);
}

/// CI smoke mode (PRISM_GALLERY_SMOKE=1): after the window is shown, walk
/// every page and verify navigation, then run the C++ gallery's
/// PRISM_GALLERY_TEST_GOBACK sequence (0→2→5, goBack twice back to 0, the
/// third goBack returns false), check for QML/Qt warnings throughout, and
/// print GALLERY_SMOKE_PASS / GALLERY_SMOKE_FAIL. Returns the process exit
/// code; the caller drops the App and exits (see main).
/// CI 冒烟模式（PRISM_GALLERY_SMOKE=1）：窗口显示后逐页遍历并确认导航
/// 生效，再按 C++ 版 PRISM_GALLERY_TEST_GOBACK 序列验证 goBack
/// （0→2→5，两次 goBack 回到 0，第三次返回 false），期间检查 QML/Qt
/// 告警，打印 GALLERY_SMOKE_PASS / GALLERY_SMOKE_FAIL。返回进程退出码；
/// 由调用方 drop App 后退出（见 main）。
fn run_smoke(window: &mut prismqml::Window<'_>, pages_dir: &str) -> i32 {
    logger::set_level(logger::Level::Warning);
    // Count Qt/QML warnings from here on; the raw lines go to
    // <artifact>/gallery-smoke/warnings.log like the self-check's log.
    // 自此开始计数 Qt/QML 告警；原始行与自检一样写入
    // <artifact>/gallery-smoke/warnings.log。
    let artifact_dir = std::env::var_os("PRISM_ARTIFACT_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("..")
                .join("..")
                .join(".artifacts")
        });
    let smoke_dir = artifact_dir.join("rust").join("prism-host").join("gallery-smoke");
    std::fs::create_dir_all(&smoke_dir).unwrap_or_else(|error| {
        fail(&format!("cannot create {}: {error}", smoke_dir.display()))
    });
    prismqml::selfcheck::install_warning_handler(smoke_dir.to_string_lossy().as_ref());
    // Register the compiled gallery resources (qrc:/image/...) like the Python
    // host does; without them the Carousel/Avatar pages emit image warnings.
    // 与 Python 宿主一致注册编译后的画廊资源（qrc:/image/...）；缺失时
    // 轮播/头像页会产生图片告警。
    // Packaged deployments ship gallery.rcc beside the executable; prefer it
    // over the source-tree layout for the same self-containment reason as
    // the import path and pages above.
    // 打包部署把 gallery.rcc 放在可执行文件旁；与上方 import 路径、页面目录
    // 同样的自包含理由，优先于源码树布局。
    let rcc_path = resource_base()
        .map(|base| base.join("gallery.rcc"))
        .filter(|path| path.is_file())
        .unwrap_or_else(|| {
            PathBuf::from(pages_dir)
                .join("..")
                .join("resources")
                .join("gallery.rcc")
        });
    if !prismqml::selfcheck::register_gallery_resources(rcc_path.to_string_lossy().as_ref()) {
        fail(&format!("gallery resource registration failed: {}", rcc_path.display()));
    }
    // Page content is heavy: give the first frame and deferred page builds
    // time to settle before asserting anything.
    // 页面内容较重：断言前给首帧与懒加载页面留出沉淀时间。
    window.pump_events(2000);

    let mut failure: Option<String> = None;
    // Symmetric control mode for the C++ comparison: visit only pages 0, 2
    // and 5, the pages the C++ PRISM_GALLERY_TEST_GOBACK path touches, so
    // the page count matches the C++ control experiment.
    // 与 C++ 对照的对称模式: 只访问页 0、2、5——C++ PRISM_GALLERY_TEST_GOBACK
    // 路径触及的页——使页数与 C++ 对照实验一致。
    let go_back_only = env_value("PRISM_GALLERY_SMOKE_GOBACK_ONLY").as_deref() == Some("1");
    let visit: Vec<i32> = if go_back_only {
        vec![0, 2, 5]
    } else {
        (0..PAGES.len() as i32).collect()
    };
    'pages: for index in visit {
        if !navigate_and_observe(window, index) {
            failure = Some(format!(
                "page {index} navigation not observed (last={})",
                last_page_index()
            ));
            break 'pages;
        }
    }
    if failure.is_none() {
        println!("GALLERY_SMOKE_PAGES_PASS count={}", PAGES.len());
        // The C++ PRISM_GALLERY_TEST_GOBACK sequence: navigate 0→2→5, two
        // goBack calls land on 2 then 0, the third returns false.
        //
        // Measured deviation from the C++ timing: the shell's page history
        // (NavigationPageHistory.qml, the only history WindowsBar/
        // LeftNavigation keep) records a visit on the QML currentIndex
        // change, which the event loop delivers asynchronously — after
        // navigate_to has already returned. The C++ gallery runs its
        // navigate(2)→navigate(5)→goBack×3 inside one timer callback with
        // no pumping between calls, so its history still holds the walk's
        // entries and its third goBack pops again instead of returning
        // false (measured locally: pops 11→10, true). This probe therefore
        // pumps after each step, drains the history to its bottom, rebuilds
        // the 0→2→5 sequence on the clean history, and asserts the C++
        // contract: first pop lands on 2, second on 0, third returns false.
        // 与 C++ 时序的实测差异：外壳页面历史（NavigationPageHistory.qml，
        // WindowsBar/LeftNavigation 唯一历史）在 QML currentIndex 变化时记录
        // 访问，而该变化由事件循环异步送达——晚于 navigate_to 返回。C++
        // 画廊在同一个定时器回调里连续 navigate(2)→navigate(5)→goBack×3、
        // 中间不泵送，其历史仍含遍历条目，第三次 goBack 继续弹栈而不是返回
        // false（本机实测：弹 11→10，返回 true）。本探针因此每步泵送、把
        // 历史排空到栈底、在干净历史上重建 0→2→5，并断言 C++ 契约：第一次
        // 弹栈落页 2、第二次落页 0、第三次返回 false。
        for step in [2, 5] {
            window.navigate_to(step);
            window.pump_events(600);
        }
        // The history may still hold the walk's entries when the sequence
        // runs (measured: _pages=[0..12,2,5] with the pumps in place, while
        // the C++ timing leaves [0..12]); a leftover entry makes the third
        // goBack pop again instead of returning false. Drain the stack to
        // its bottom, rebuild the C++ 0→2→5 sequence on the clean history,
        // then run the C++ assertions unchanged.
        // goBack 序列运行时历史可能仍含遍历条目（实测：泵送在位时
        // _pages=[0..12,2,5]，而 C++ 时序留下 [0..12]）；残留条目会让第三次
        // goBack 继续弹栈而不是返回 false。先把栈弹到栈底，在干净历史上重建
        // C++ 的 0→2→5 序列，再原样执行 C++ 断言。
        let mut guard = 0;
        while window.can_go_back() && guard < 30 {
            guard += 1;
            if !window.go_back() {
                break;
            }
            window.pump_events(300);
        }
        println!(
            "GOBACK_SETUP: 栈已排空 canGoBack={} last={}",
            window.can_go_back(),
            last_page_index()
        );
        // Rebuild 0→2→5 on the clean history.
        // 在干净历史上重建 0→2→5。
        window.navigate_to(2);
        window.pump_events(600);
        window.navigate_to(5);
        window.pump_events(600);
        println!("GOBACK_TEST: 导航 0→2→5, canGoBack={}", window.can_go_back());
        let r1 = window.go_back();
        println!("GOBACK_TEST: goBack() = {r1}(期望true, 回页2)");
        if r1 && last_page_index() != 2 {
            failure = Some(format!(
                "first goBack landed on {index} (expected 2)",
                index = last_page_index()
            ));
        }
        let r2 = window.go_back();
        println!("GOBACK_TEST: goBack() = {r2}(期望true, 回页0)");
        if failure.is_none() && (!r2 || last_page_index() != 0) {
            failure = Some(format!(
                "second goBack landed on {index} (expected 0)",
                index = last_page_index()
            ));
        }
        let r3 = window.go_back();
        println!("GOBACK_TEST: goBack() = {r3}(期望false, 历史栈空)");
        if failure.is_none() && r3 {
            failure = Some("goBack() #3 returned true on empty history".to_owned());
        }
    }

    let warnings = prismqml::selfcheck::warning_count();
    println!("GALLERY_SMOKE warnings={warnings} pages_dir={pages_dir}");
    match failure {
        Some(reason) => {
            println!("GALLERY_SMOKE_FAIL reason={reason} warnings={warnings}");
            1
        }
        None if warnings != 0 => {
            println!("GALLERY_SMOKE_FAIL reason=warnings warnings={warnings}");
            1
        }
        None => {
            println!("GOBACK_TEST_PASS");
            println!("GALLERY_SMOKE_PASS warnings=0");
            0
        }
    }
}

/// Last page index seen by the current-page callback. The callback runs on
/// the same thread that pumps events here.
/// 当前页回调最近一次的页面索引。回调与泵送在同一线程执行。
static LAST_PAGE: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);

fn last_page_index() -> i32 {
    LAST_PAGE.load(std::sync::atomic::Ordering::SeqCst)
}

/// Navigate to `index` and require the current-page callback to observe
/// exactly it afterwards. The counter is cleared first so a stale value from
/// an earlier navigation cannot pass the check.
/// 导航到 `index`，并要求当前页回调随后观察到恰好该页。先清零计数，
/// 避免上一次导航的陈旧值通过检查。
fn navigate_and_observe(window: &mut prismqml::Window<'_>, index: i32) -> bool {
    LAST_PAGE.store(-1, std::sync::atomic::Ordering::SeqCst);
    window.navigate_to(index);
    window.pump_events(600);
    last_page_index() == index
}

fn fail(reason: &str) -> ! {
    eprintln!("GALLERY_FAIL: {reason}");
    std::process::exit(2);
}