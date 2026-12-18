// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! Stage-5 example: a Gitora-shaped FileChangeListModel (path / status /
//! staged roles) backed by the generic `ListModel`, displayed in a real
//! window's ListView. The probe drives insert / remove / update from the Rust
//! side and asserts the QML delegate texts follow.
//! 阶段 5 示例：仿 Gitora 的 FileChangeListModel（path / status / staged 三
//! 角色），由通用 `ListModel` 支撑并在真实窗口的 ListView 中显示。探针从
//! Rust 侧驱动增、删、改并断言 QML 委托文本跟随变化。
//!
//! Usage: file_changes_probe   (prints CHECK ... PASS/FAIL lines and
//! FILE_CHANGES_PROBE_OK; exit code 0 on success)
//! 用法：file_changes_probe（打印 CHECK ... PASS/FAIL 行与
//! FILE_CHANGES_PROBE_OK；成功时退出码 0）

use std::cell::RefCell;
use std::path::PathBuf;

use prismqml::{App, ListModelBackend, WindowType};

/// One row: path, status, staged flag. Gitora's FileChangeListModel shape.
/// 一行：路径、状态、暂存标志。Gitora FileChangeListModel 的形态。
#[derive(Clone)]
struct ChangeRow {
    path: String,
    status: String,
    staged: bool,
}

/// The whole model behind one RefCell: the C++ model calls back through a
/// shared reference while Qt drives structure changes, so interior mutability
/// lives here (see ListModelBackend docs).
/// 整个模型置于一个 RefCell 后：C++ 模型经共享引用回调，而 Qt 驱动结构变化，
/// 因此内部可变性放在这里（见 ListModelBackend 文档）。
struct FileChangeListModel {
    rows: RefCell<Vec<ChangeRow>>,
}

impl FileChangeListModel {
    fn new() -> Self {
        Self {
            rows: RefCell::new(Vec::new()),
        }
    }
}

impl ListModelBackend for FileChangeListModel {
    fn role_names(&self) -> Vec<String> {
        vec![
            "path".to_owned(),
            "status".to_owned(),
            "staged".to_owned(),
        ]
    }

    fn row_count(&self) -> usize {
        self.rows.borrow().len()
    }

    fn cell(&self, row: usize, column: usize) -> String {
        let rows = self.rows.borrow();
        let Some(entry) = rows.get(row) else {
            return String::new();
        };
        match column {
            0 => entry.path.clone(),
            1 => entry.status.clone(),
            2 => entry.staged.to_string(),
            _ => String::new(),
        }
    }

    fn insert_row(&mut self, row: usize, cells: Vec<String>) {
        let mut rows = self.rows.borrow_mut();
        let entry = ChangeRow {
            path: cells.first().cloned().unwrap_or_default(),
            status: cells.get(1).cloned().unwrap_or_default(),
            staged: cells.get(2).map(|value| value == "true").unwrap_or(false),
        };
        let target = row.min(rows.len());
        rows.insert(target, entry);
    }

    fn remove_row(&mut self, row: usize) {
        if row < self.rows.borrow().len() {
            self.rows.borrow_mut().remove(row);
        }
    }

    fn set_cell(&mut self, row: usize, column: usize, value: String) {
        let mut rows = self.rows.borrow_mut();
        let Some(entry) = rows.get_mut(row) else {
            return;
        };
        match column {
            0 => entry.path = value,
            1 => entry.status = value,
            2 => entry.staged = value == "true",
            _ => {}
        }
    }
}

fn check(name: &str, ok: bool, detail: impl AsRef<str>) -> bool {
    println!(
        "CHECK {:<34} {}  {}",
        name,
        if ok { "PASS" } else { "FAIL" },
        detail.as_ref()
    );
    ok
}

fn probe_page(window: &mut prismqml::Window<'_>) -> Option<prismqml::QmlObject> {
    // Walk the QObject child tree from the window root: the public facade's
    // child traversal reaches every descendant regardless of whether it is a
    // QQuickItem, which the App-side finder cannot guarantee here.
    // 从窗口根遍历 QObject 子对象树：公开门面的子对象遍历能到达每个后代，不
    // 要求它是 QQuickItem——App 侧查找器在这里没有这个保证。
    let root = window.root_object()?;
    find_by_title(&root)
}

fn find_by_title(root: &prismqml::QmlObject) -> Option<prismqml::QmlObject> {
    if root.property_string("probeTitle").as_deref() == Some("file-changes-probe") {
        return Some(*root);
    }
    for index in 0..root.child_count() {
        if let Some(child) = root.child_at(index) {
            if let Some(found) = find_by_title(&child) {
                return Some(found);
            }
        }
    }
    None
}


fn delegate_texts(window: &mut prismqml::Window<'_>) -> Vec<String> {
    let Some(page) = probe_page(window) else {
        return Vec::new();
    };
    // The page refreshes its mirrors on count changes and on this call;
    // reading the mirrored string is the only shape QmlObject supports.
    // 页面在数量变化与本次调用时刷新镜像；读取镜像字符串是 QmlObject 唯一
    // 支持的形态。
    page.invoke("refreshProbeMirrors");
    window.pump_events(100);
    let joined = page.property_string("probeTextsJoined").unwrap_or_default();
    if joined.is_empty() {
        return Vec::new();
    }
    joined.split('\u{1}').map(str::to_owned).collect()
}

fn row_count_qml(window: &mut prismqml::Window<'_>) -> i32 {
    match probe_page(window) {
        Some(page) => page
            .invoke("refreshProbeMirrors")
            .then(|| {
                page.property_string("probeCountText")
                    .and_then(|value| value.parse::<i32>().ok())
            })
            .flatten()
            .unwrap_or(-1),
        None => -1,
    }
}

fn main() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let qml_dir = manifest_dir.join("qml");
    let artifact_root = std::env::var_os("PRISM_ARTIFACT_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest_dir.join("..").join("..").join(".artifacts"));
    let artifact_dir = artifact_root.join("rust").join("prism-host");
    if std::fs::create_dir_all(&artifact_dir).is_err() {
        std::process::exit(3);
    }
    let config_text = artifact_dir
        .join("file-changes-probe-config.json")
        .to_string_lossy()
        .into_owned();

    let mut app = App::new(None, Some(config_text.as_str()), Some(false))
        .expect("prism::App construction failed");
    // Surface QML load warnings during development: the inline window QML
    // fails silently otherwise (basic.rs installs the handler inside
    // run_selfcheck only).
    // 开发期显示 QML 加载告警：否则内联窗口 QML 静默失败（basic.rs 只在
    // run_selfcheck 内安装处理器）。
    // Route QML/Qt messages through prism's logger so load failures are
    // visible instead of silent (the self-check installs this handler inside
    // run_selfcheck only).
    // 让 QML/Qt 消息经 prism 的 logger 输出，使加载失败可见而不是静默（自检
    // 只在 run_selfcheck 内安装该处理器）。
    prismqml::logger::set_level(prismqml::logger::Level::Debug);

    let model = app.register_list_model("fileChangeModel", FileChangeListModel::new());

    // Install the message handler before the window builds, so inline-window
    // and page-load failures are visible instead of silent.
    // 在建窗之前安装消息处理器，使内联窗口与页面加载失败可见而不是静默。
    prismqml::selfcheck::install_warning_handler(
        artifact_dir.to_string_lossy().as_ref(),
    );
    prismqml::logger::set_level(prismqml::logger::Level::Debug);

    let mut window = app.create_window(WindowType::Bar);
    window.set_window_title("File changes probe");
    window.resize(900, 600);
    let page = qml_dir.join("FileChangesProbePage.qml");
    window.add_page(
        page.to_string_lossy().as_ref(),
        "Table",
        "Files",
        prismqml::NavPosition::Top,
        true,
        true,
        "",
    );
    // A second page so a later navigate_to hop is a real page change; prism
    // builds page objects through the navigation path. Both pages must be
    // added before show() (prism warns otherwise).
    // 第二个页面使之后的 navigate_to 切换成为真实切页；prism 经导航路径建页面
    // 对象。两页都必须在 show() 之前添加（否则 prism 告警）。
    let other = qml_dir.join("SecondPage.qml");
    window.add_page(
        other.to_string_lossy().as_ref(),
        "Table",
        "Other",
        prismqml::NavPosition::Top,
        true,
        true,
        "",
    );
    window.show();
    window.navigate_to(0);
    // Poll until the probe page exists instead of assuming a fixed delay
    // (same pattern as the wasm demo's pump_until_pages_found).
    // 轮询到探针页存在为止，而不是假设固定延迟（与 wasm 示例的
    // pump_until_pages_found 相同模式）。
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while std::time::Instant::now() < deadline {
        window.pump_events(50);
        if probe_page(&mut window).is_some() {
            break;
        }
    }

    // Drive the model from Rust; QML delegates must follow. The event loop
    // is pumped instead of run so the probe can assert synchronously.
    // 从 Rust 侧驱动模型；QML 委托必须跟随。泵送事件循环而非运行它，使探针
    // 能同步断言。
    let mut failures = 0;
    // Phase 1: initial rows.
    // 阶段 1：初始行。
    model.insert_row(0, &["src/a.cpp", "modified", "false"]);
    model.insert_row(1, &["src/b.cpp", "added", "true"]);
    window.pump_events(900);
    let texts = delegate_texts(&mut window);
    let qml_count = row_count_qml(&mut window);
    failures += !check(
        "listmodel initial count",
        texts.len() == 2 && model.row_count() == 2 && qml_count == 2,
        format!("qml={} rust={} qmlView={}", texts.len(), model.row_count(), qml_count),
    ) as i32;
    failures += !check(
        "listmodel initial row text",
        texts.first().map(String::as_str)
            == Some("src/a.cpp [modified] staged=false"),
        format!("{:?}", texts.first()),
    ) as i32;

    // Phase 2: update a cell (staged flag) - dataChanged path.
    // 阶段 2：更新一个单元格（暂存标志）——dataChanged 路径。
    model.set_cell(0, 2, "true");
    // Let the delegate re-render and the page mirror refresh; the QML side
    // refreshes on count changes and on every explicit read, but dataChanged
    // alone does not bump the count, so pump longer before reading.
    // 让委托重渲染并刷新页面镜像；QML 侧在数量变化与每次显式读取时刷新，但
    // dataChanged 不改变数量，因此读取前多泵送一段时间。
    window.pump_events(1200);
    let texts = delegate_texts(&mut window);
    failures += !check(
        "listmodel update reflects",
        texts.first().map(String::as_str)
            == Some("src/a.cpp [modified] staged=true"),
        format!("{:?}", texts.first()),
    ) as i32;

    // Phase 3: insert at the top shifts existing rows.
    // 阶段 3：在顶部插入使既有行下移。
    model.insert_row(0, &["src/z.cpp", "deleted", "false"]);
    window.pump_events(600);
    let texts = delegate_texts(&mut window);
    failures += !check(
        "listmodel insert order",
        texts.len() == 3
            && texts.first().map(String::as_str) == Some("src/z.cpp [deleted] staged=false"),
        format!("{:?}", texts),
    ) as i32;

    // Phase 4: remove the middle row (index 1 of z/a/b leaves z/b).
    // 阶段 4：删除中间一行（z/a/b 删 index 1 后剩 z/b）。
    model.remove_row(1);
    window.pump_events(900);
    let texts = delegate_texts(&mut window);
    failures += !check(
        "listmodel remove reflects",
        texts.len() == 2
            && texts.first().map(String::as_str) == Some("src/z.cpp [deleted] staged=false")
            && texts.last().map(String::as_str) == Some("src/b.cpp [added] staged=true"),
        format!("{:?}", texts),
    ) as i32;

    // Phase 5: full reset through the trait default implementation.
    // 阶段 5：经 trait 默认实现整体重置。
    model.reset_rows(&[vec!["only/one.ts", "renamed", "false"]]);
    window.pump_events(600);
    let texts = delegate_texts(&mut window);
    failures += !check(
        "listmodel reset reflects",
        texts.len() == 1
            && texts.first().map(String::as_str)
                == Some("only/one.ts [renamed] staged=false"),
        format!("{:?}", texts),
    ) as i32;

    drop(window);
    drop(app);
    if failures == 0 {
        println!("FILE_CHANGES_PROBE_OK");
        std::process::exit(0);
    }
    println!("FILE_CHANGES_PROBE_FAIL failures={failures}");
    std::process::exit(1);
}