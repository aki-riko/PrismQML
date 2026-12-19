# prismqml — Rust host over the C++ `prism` library

> R1 正式 crate：用类型化 Rust API 调用现有 C++ `prism` 静态库，框架服务
> （QML 引擎、context、image provider、WindowsCore 窗口、Mica/DWM）全部复用，
> 不在 Rust 侧重写。crate 名 `prismqml`，源码目录 `rust/prism-host/`。

## 破坏性变更（0.11.0）

`App::new` 自 crate 0.11.0 起新增第 4 个参数 `auto_update_slot_redirect: Option<bool>`
（镜像 Python 的同名构造参数，双槽安装器的入口重定向开关；默认开启，仅 Windows
生效）。升级时在既有调用点补 `None` 即可保持原行为：

```rust
let mut app = App::new(None, None, None, None).expect("prism::App construction failed");
```

该签名随 v0.11.0.0（PyPI）发布，属不兼容 API 变更，故版本号提升到第二段而非构建号。

## 入门（从零到跑起示例）

> 发布到 crates.io 后用 `cargo add prismqml` 引入；包内自带 C++ `prism` 与
> PrismQML QML 源码（`vendor/`），构建时现场编译，但仍必须自备 Qt SDK，并按下面
> 的环境变量配置。也可以从本仓库源码构建。打包与发布流程见 `RELEASING.md`
> 的「Rust crate」一节。

### 前置条件

| 依赖 | 要求 | 出处 |
|---|---|---|
| Qt SDK | `prism` 的 CMake 要求 ≥ 6.9（`cpp/CMakeLists.txt:11` 的 `PRISM_MIN_QT_VERSION`），且必须含 `qtshadertools` 模块（QuickEffects 的 shader 工具，`PRISM_QT_MODULES` 含 `QuickEffects`）；全部 CI job 用 6.10.3（如 `.github/workflows/rust-host-selfcheck.yml:37`、`rust-host-desktop.yml:50`、`build-all.yml` 各 `install-qt-action`）。本机开发用 6.11.1 也可（本 README 的"依赖"节） | 同左 |
| CMake + Ninja | `build.rs` 固定 `.generator("Ninja").profile("Release")`（`rust/prism-host/build.rs`） | 同左 |
| Windows：MSVC | 与 Qt 发布版 `/MD` CRT 一致（`build.rs` 的 Release 注释）；CI 用 `ilammy/msvc-dev-cmd@v1`（`rust-host-selfcheck.yml`）。本机脚本走 `vcvars64.bat`（`rust/prism-host/build.ps1`） | 同左 |
| Rust 工具链 | CI 用 `dtolnay/rust-toolchain@stable`，workflow 未声明 `rust-version` 下限；本 README"依赖"节写 Rust 1.85+（维护者声明，非 workflow 强制） | 同左 |

### 环境变量（以 `build.rs` 与 CI 实际读取为准）

| 变量 | 何时需要 | 说明 |
|---|---|---|
| `QT_HOST_PATH` | 所有平台，必填 | Qt SDK 根目录；`build.rs:68` `expect`，缺失直接 panic。Windows 上即 Qt MSVC SDK 根；Linux/macOS 上 CI 直接给套件根目录（`build.rs` 桌面分支注释）。Windows 上它还同时被 `cpp/CMakeLists.txt` 的 `find_package(Qt6)` 消费 |
| `QMAKE` | Linux/macOS（CI 设置） | 指向套件的 `qmake6`/`qmake`（`rust-host-desktop.yml:66-73`）。注意：`build.rs` 只登记 `QT_QMAKE` 的 rerun-if-env-changed、不直接读 `QMAKE`；CI 注释称 CMake 的 Qt 包配置需要它与套件布局一致。`QT_QMAKE` 本身没有任何 workflow 设置；CMake 的 Qt 包配置是否消费它——未验证 |
| `CMAKE_BUILD_PARALLEL_LEVEL` | 可选 | CI 设为核数；`build.ps1` 设为 4 |
| `PRISM_VCVARS64` | Windows（仅 `build.ps1`） | `vcvars64.bat` 路径，`build.ps1` 必需 |
| `PRISM_CPP_DIR` | 可选 | 覆盖 `cpp/` 源码树，默认仓库根 `cpp/`（`build.rs`） |

运行期环境变量（非构建）：

| 变量 | 说明 |
|---|---|
| `QT_PLUGIN_PATH` | 运行示例时指向 `<Qt>/plugins`（本 README"运行"节、`docs/rust-host-plan.md` 第七节） |
| `PRISMQML_QML_DIR` | QML 模块解析。`App::new(import_path = None)` 时按 `环境变量 → 编译期注入的源码树绝对路径` 解析（`cpp/src/Registry.cpp:90-106`）；源码树默认意味着产物只能在构建机上运行 |
| `PRISM_ARTIFACT_ROOT` | 产物根目录，默认仓库 `.artifacts/`（`examples/basic.rs`、`examples/gallery.rs`） |
| `PRISM_GRAB` | 仅 gallery：抓图存盘后退出（见下） |
| `PRISM_GALLERY_SMOKE` / `PRISM_GALLERY_PAGES` / `PRISM_GALLERY_ICON` | 仅 gallery：CI 冒烟与页面/图标目录覆盖（`examples/gallery.rs`） |

### 构建与运行命令（照抄 CI 在用的）

Windows（`rust-host-selfcheck.yml:44-51` 与 `build-all.yml:365-394` 同款）：

```powershell
# 先让 MSVC 与 Qt 就绪（CI 用 ilammy/msvc-dev-cmd；本机等价于 vcvars64.bat）
$env:QT_HOST_PATH = "<Qt SDK 根目录>"          # CI: $env:QT_ROOT_DIR
$env:QMAKE = "$env:QT_HOST_PATH\bin\qmake.exe"
$env:CMAKE_BUILD_PARALLEL_LEVEL = "4"
cargo build --manifest-path rust/prism-host/Cargo.toml --release --example basic --example gallery --features selfcheck
cargo test --manifest-path rust/prism-host/Cargo.toml --release
# 运行（Qt bin 与插件路径，见 docs/rust-host-plan.md 第七节）：
$env:PATH = "$env:QT_HOST_PATH\bin;$env:PATH"
$env:QT_PLUGIN_PATH = "$env:QT_HOST_PATH\plugins"
.\.artifacts\rust\target\release\examples\basic.exe
.\.artifacts\rust\target\release\examples\gallery.exe
```

本机 Windows 也可用仓库脚本（`rust/prism-host/build.ps1`，固定 `cargo -j 4` 与
`CMAKE_BUILD_PARALLEL_LEVEL=4`，Release，产物进 `.artifacts/rust/target`）：

```powershell
$env:PRISM_VCVARS64 = "<VS 2022>\VC\Auxiliary\Build\vcvars64.bat"
$env:QT_HOST_PATH = "<Qt MSVC SDK>"
powershell -ExecutionPolicy Bypass -File rust\prism-host\build.ps1
```

Linux / macOS（`rust-host-desktop.yml:59-74、101-102、169-172` 同款）：

```bash
# Qt 模块布局（moc/uic/rcc 位置）必须与 CMake 的 Qt 包配置一致
export QT_HOST_PATH="$QT_ROOT_DIR"
export QMAKE="$QT_ROOT_DIR/bin/qmake6"   # 不存在则 qmake
export PATH="$QT_ROOT_DIR/libexec:$PATH"  # Linux 上 Qt 6 的 moc/uic/rcc 在 libexec
cargo build --manifest-path rust/prism-host/Cargo.toml --release
cargo build --manifest-path rust/prism-host/Cargo.toml --release --example basic --example gallery --features selfcheck
# 运行（CI 在 Linux 用 xvfb-run 包裹；macOS runner 无显示，回退 offscreen）
.artifacts/rust/target/release/examples/basic
```

两个示例都要求 `--features selfcheck`（`Cargo.toml` 的 `[[example]]
required-features = ["selfcheck"]`）。库默认不编译自检工具。

### 最小应用骨架

`examples/gallery.rs` 的真实装配流程（去掉页面表与回调）；每个 API 的完整
清单见下文"API 最小集合"表：

```rust
use prismqml::{App, NavPosition, WindowType};

fn main() {
    // 空参数走 prism 自己的配置解析（App::new 的 doc 注释）。
    let mut app = App::new(None, None, None, None).expect("prism::App construction failed");

    let mut window = app.create_window(WindowType::Bar); // prism::WindowType 0/1/2
    window.set_window_title("PrismQML Rust host");      // Window::setWindowTitle
    window.resize(1200, 800);                            // Window::resize

    // 页面 URL 是 QML 文件路径（examples/basic.rs 用 qml/HomePage.qml 等）。
    window.add_page(
        "/path/to/HomePage.qml",
        "Home",          // 图标名（prism::Icon 注册表）
        "Home",          // 导航文本
        NavPosition::Top,
        true,            // selectable
        true,            // visible
        "",              // 分组父文本
    );

    window.show();
    window.navigate_to(0);
    let code = window.exec(); // 进入 Qt 事件循环，返回退出码
    drop(app);               // 先析构 App（QApplication/引擎/窗口）再退出
    std::process::exit(code);
}
```

完整可运行示例：`examples/basic.rs`（自检窗口、回调、模型、托盘）、
`examples/gallery.rs`（13 页组件画廊）。窗口类型 `WindowType::{Split, Bar,
LeftNavigation}` 对应 `prism::WindowType`（`src/window.rs`）。

### Gallery 示例的环境开关

`examples/gallery.rs` 支持：

- `PRISM_GALLERY_SMOKE=1`：CI 冒烟模式，逐页遍历 + goBack 序列 + 告警计数；
- `PRISM_GRAB=<path>`：交互模式下抓窗口渲染存盘后退出（与 C++ 版
  `cpp/gallery/main.cpp` 的分支一致），打印 `GALLERY_GRAB saved <path> <size>`；
- `PRISM_GALLERY_PAGES` / `PRISM_GALLERY_ICON`：页面与图标目录覆盖。
- `qrc:/image/...` 图片依赖 `examples/resources/gallery.rcc`：prism 的 qrc 只
  打包 PrismQML 模块，该资源与 Python 宿主一样由宿主注册。注意当前只有冒烟
  模式经 `selfcheck::register_gallery_resources` 注册；交互模式（含
  `PRISM_GRAB`）未注册，轮播等页的图片位置显示为空白，不影响导航与页面加载。

### 各平台支持范围与已知差异

- Windows：真实窗口自检门禁（本文"CI"节），本机开发与验收的主平台。
- Linux / macOS 桌面：编译、cargo test 与真实窗口自检在 CI 跑通；
  接入细节与踩坑见 `docs/rust-host-platform-desktop.md`。
- WASM / Android / iOS：见 `docs/rust-host-platform-wasm.md`、
  `docs/rust-host-platform-android.md`、`docs/rust-host-platform-ios.md`；
  移动端目前只有验证探针，不是可分发应用模板。
- 三宿主的当前状态与全部已知差异清单见 `docs/rust-host-plan.md` 第 1.3 节。

## 打包（桌面安装包）

`packaging/` 下是三平台的可拷贝模板；下游拷走后只改应用名、图标、版本即可用。
取舍理由与各平台产物写在 `packaging/README.md`（Windows 选 Inno Setup、Linux
选 tar.gz 的依据都在那里）。CI 入口是 `.github/workflows/rust-host-package.yml`：
三平台构建安装包、上传 artifact（**不发布**），并在每平台做一次解包冒烟
（`PRISM_GRAB` 抓图 + 非纯色断言）。

```powershell
# Windows（先让 MSVC 与 Qt 就绪）
$env:APP_NAME = "MyApp"; $env:APP_EXECUTABLE = "my-app"
powershell -ExecutionPolicy Bypass -File rust\prism-host\packaging\windows\build_win.ps1
```

```bash
# macOS / Linux
APP_NAME=MyApp APP_EXECUTABLE=my-app bash rust/prism-host/packaging/macos/build_mac.sh
APP_NAME=MyApp APP_EXECUTABLE=my-app bash rust/prism-host/packaging/linux/build_linux.sh
```

两条必须知道的约束：

- **PrismQML QML 模块必须手工随包**。`windeployqt` / `macdeployqt` 只收集 Qt
  自己的模块；`App::new(import_path = None)` 又解析编译期源码树路径。分发包里
  把 `prismqml/PrismQML/`（含 qmldir 与 i18n/*.json）整目录拷进包内 `qml/`
  子目录（macOS 为 `Contents/Resources/qml/`），应用从 `current_exe()` 推导
  `<exe 目录>/qml` 并显式传给 `App::new(Some(path), …)`——参考
  `examples/gallery.rs` 的 `resolved_import_path`；`resolveImportPath` 会自行拼上
  `/PrismQML`（`cpp/src/Registry.cpp`），指错一层是最常见的失败原因。
  `PRISMQML_QML_DIR` 仅作调试覆盖，正常分发包不设它。
- **产物一律未签名**。Windows 的 `[Code]` 段、macOS 的 codesign/notarize 都
  需要下游按自己的证书补；`packaging/README.md` 末尾列了三平台的做法。

产物固定落在 `<PRISM_ARTIFACT_ROOT|仓库 .artifacts>/rust/package/<APP_NAME>/`。
本仓库的 Rust 线不用 Nuitka；Python 打包链路不受影响。

## 自定义列表模型（替代逐对象 C++ factory）

cxx-qt 0.10 没有 item-model 支持（`cxx-qt-lib` 0.10 的 `src/qml/` 只有引擎与
图片提供者类型），因此下游每种后端对象通常都要写一段 C++ factory。
`ListModel` 消除这一步：用纯 Rust 实现 `ListModelBackend`，注册一次即可在
QML `ListView` 中使用。

```rust
use prismqml::{App, ListModelBackend, WindowType};

struct MyBackend { rows: std::cell::RefCell<Vec<(String, bool)>> }

impl ListModelBackend for MyBackend {
    fn role_names(&self) -> Vec<String> { vec!["name".into(), "staged".into()] }
    fn row_count(&self) -> usize { self.rows.borrow().len() }
    fn cell(&self, row: usize, column: usize) -> String { /* ... */ String::new() }
    fn insert_row(&mut self, row: usize, cells: Vec<String>) { /* ... */ }
    fn remove_row(&mut self, row: usize) { /* ... */ }
    fn set_cell(&mut self, row: usize, column: usize, value: String) { /* ... */ }
    // reset_rows 有默认实现：清空后逐行 insert_row。
}

let mut app = App::new(None, None, None, None)?;
// 注册即创建 C++ QAbstractListModel 并挂为 context property；所有权交给
// QML 引擎，返回的句柄在模型存活期间仍可调用变更方法。
let model = app.register_list_model("myModel", MyBackend { rows: Default::default() });
model.insert_row(0, &["a.txt", "false"]);
model.set_cell(0, 1, "true");   // QML 收到 dataChanged
model.remove_row(0);            // QML 收到 rowsRemoved
model.reset_rows(&[vec!["only.ts", "false"]]);
```

要点：

- 单元格是字符串；QML 角色从 `Qt::UserRole + 1` 开始，与
  `prism::TableListModel` 一致，既有委托表达式可直接沿用。
- `App::register_list_model` 按值消费后端；返回的 `ListModel` 句柄走阶段 1 的
  共享句柄表（`QPointer` 支撑），模型销毁后每次调用都可观测地失败而不是崩溃。
- 回调 panic 由 `catch_unwind` 兜住，不跨 Qt 栈帧：读取失败回退默认值，变更
  失败保持模型不变。
- C++ 侧需要读整行时用 `getRow(index)`（`Q_INVOKABLE`，镜像
  `prism::TableListModel::getRow`）；QML 函数无法经 `QmlObject` 返回数组，所以
  探针页把聚合结果镜像进字符串属性再读（见
  `qml/FileChangesProbePage.qml`）。
- 完整示例：`examples/file_changes.rs` + `qml/FileChangesProbePage.qml`
  （仿 Gitora 的 `FileChangeListModel`，三角色 path/status/staged），6 项
  `CHECK` 断言增、删、改、重置后 QML 侧数量与文本跟随变化。

## 依赖

- Qt 6.11.1 MSVC SDK
- MSVC 2022 BuildTools
- Rust 1.85+
- `cpp/` 的 `prism` 静态库（`build.rs` 经 `cmake` crate 构建；发布包用
  `vendor/cpp`，仓库检出用仓库内 `cpp/`）

## 构建

```powershell
$env:PRISM_VCVARS64 = "<VS 2022>\VC\Auxiliary\Build\vcvars64.bat"
$env:QT_HOST_PATH = "<Qt MSVC SDK>"
powershell -ExecutionPolicy Bypass -File rust\prism-host\build.ps1
```

脚本固定 `cargo -j 4` 与 `CMAKE_BUILD_PARALLEL_LEVEL=4`，Release 构建，
产物进入 `.artifacts/rust/target`。

库默认不编译自检工具；示例构建带 `--features selfcheck`。

## 运行

```powershell
$env:PATH = "$env:QT_HOST_PATH\bin;$env:PATH"
$env:QT_PLUGIN_PATH = "$env:QT_HOST_PATH\plugins"
.\.artifacts\rust\target\release\examples\basic.exe
```

示例是纯 Rust 装配：`App::new` → 下游 QObject → `register_object` →
`create_window` → `set_window_title` / `resize` / `set_splash` / `add_page` →
`show` → `run_selfcheck`（仅 `selfcheck` feature）。

## 下游 QObject 注册

`App::register_object` 是 `unsafe fn`，接受任何实现
`cxx_qt::Upcast<cxx_qt::QObject>` 的 cxx-qt QObject 的 `Pin<&mut Q>`：

```rust
let mut app = prismqml::App::new(None, None, None, None)?;
unsafe {
    app.register_object("backend", backend_pin);
}
```

`# Safety` 契约：对象必须分配在堆上（例如 `new`），没有其他所有者，注册后
所有权交给 QML 引擎，调用方不得再释放它。`Pin<&mut Q>` 让 shim 直接拿到可变
引用，不再需要 `const_cast`。

- cxx-qt 0.10 的 `Upcast<QObject>` 由 `#[qobject]` 自动生成（见
  `cxx-qt-gen` 的 `generator/rust/fragment.rs`）。
- **cxx-qt 0.10 没有 Rust 侧 QObject 构造入口**；下游需要用一个小型 C++ 工厂
  创建自己的 QObject，示例见 `examples/consumer_factory.cpp`。
- 注册后引擎接管所有权；调用方不得再删除对象。
- 库自身不再定义任何 QObject；`HostBackend` 已移到示例，作为下游用法示范。

## 应用自有根 QML（仿 Gitora 迁移路径）

自带 `main.qml` 的应用（根对象是 `QtObject`，内部创建 `Fluent.Windows`，把
覆盖层挂到 `window.contentItem`）不需要 `create_window`：

```rust
let mut app = prismqml::App::new(None, Some(config), Some(false), None)?;

// 值类型上下文属性必须在加载根之前注册（QML 在加载期解析它们）。
// 每个 register_context_* 返回 bool：同名已持有其他值类型时为 false。
// Each register_context_* returns bool: false when the name already holds
// another value type.
assert(app.register_context_map("AppInfo", &[("app.name", "my-app")]));
assert(app.register_context_string_list("AppIconsDir", &["/icons"]));
assert(app.register_context_string("FluentIconsDir", "/icons/fluent"));
assert(app.register_context_bool("AppTraceEnabled", true));
assert(app.register_context_i32("AppBuildNumber", 1));
assert(app.register_context_f64("AppScaleFactor", 1.0));

// 经 engine()->load() 加载根文档，拿到不透明根句柄。
let root: prismqml::QmlObject = app.load_root(r"D:\app\main.qml")?;
let window = root.find_child_by_name("mainWindow");      // Option<QmlObject>，按 objectName 递归查找
root.invoke("activateWindow");                           // 无参元对象调用 -> bool
root.invoke_string("setTitle", "x");                     // 字符串/整数/布尔参数同理
if let Some(holder) = window {
    app.set_property_string(&holder, "marker", "r");     // 属性写入（bool/i32/f64/String）
    assert_eq!(holder.property_string("marker").as_deref(), Some("r")); // 读取为 Option<T>
}

// 对自定义根窗口用同一组 Python Window 兼容控制。
let mut control = app.window_control(&root);
control.activate();
control.show_maximized();
```

- `QmlObject` 是不透明句柄：只能由宿主函数构造（`load_root` / `find_child_by_name`
  / `child_at` / `root_object`），外部无法从裸地址伪造。shim 侧每个句柄背后是
  `QPointer<QObject>` 加单调递增 id；对象销毁或 App drop 后，该句柄的每次调用都
  失败（`is_alive()` 为 false、`property_*` 为 `None`、`invoke*` 为 `false`）而
  不是触碰已释放内存。`QmlObject::destroy()` 经句柄表直接释放对象，供自检与
  嵌入式生命周期管理使用。
- `invoke*` 经 `QMetaObject::invokeMethod` 以单个 `QVariant` 参数匹配任意单参数
  QML 方法；方法不存在或调用失败返回 `false`。返回值本身经属性 getter 读取
  （QML 方法可先写属性）。注意：带必填参数的 QML 函数（如 `function f(a, b)`）
  不匹配单参数调用，返回 `false`；可选参数（`function f(a)`）可以。
- 同名上下文属性已持有其他类型时再次注册返回 `false`，不悄悄改类型。
- `window_control` 每次调用都重新在句柄之下遍历 QObject 子对象定位
  `QQuickWindow`，因此 QtObject 根内含 `Fluent.Windows` 时无需任何 C++ 转换，
  取句柄时窗口尚未创建也可以。`close` 直接接受关闭；该路径暂无 Rust 侧
  `on_closing` 回调。
- 外壳的 `windowTitle` 属性会同步到原生 `QWindow::title`
  （`WindowsCore.qml` 的 `title: windowTitle`），改名走该属性即可。
- QApplication 级：`process_events`、`set_application_name` /
  `set_application_version` / `set_organization_name` /
  `set_application_display_name` 与对应回读（`application_name` 等）。
- 真实窗口验收见 `examples/root_probe.rs` + `qml/AppRootProbe.qml`（R5 自检，
  CI 门禁 `ROOT_SELFCHECK_OK`）。

## API 最小集合

| Rust | 对应 `prism` |
|---|---|
| `App::new(import_path, config_path, persist, auto_update_slot_redirect)` | `prism::App(int&, char**, QString, bool, QString, optional<bool>)`；第 4 参数镜像 Python 同名构造参数（Windows 双槽入口重定向），见「破坏性变更（0.11.0）」 |
| `App::create_window(WindowType)` | `App::createWindow(WindowType)` |
| `App::exec()` | `App::exec()` |
| `App::register_object(name, &QObject)` | `rootContext()->setContextProperty` |
| `App::set_application_icon` | `App::setApplicationIcon` |
| `App::set_theme` / `get_theme` | `prism::setTheme` / `getTheme` |
| `App::set_skin` / `get_skin` | `prism::setSkin` / `getSkin` |
| `App::is_dark` | `prism::isDark` |
| `App::set_accent_color` / `get_accent_color` | `prism::setAccentColor` / `getAccentColor` |
| `App::set_reduce_motion` / `is_reduce_motion` | `prism::setReduceMotion` / `isReduceMotion` |
| `Window::set_window_title` | `Window::setWindowTitle` |
| `Window::resize` | `Window::resize` |
| `Window::set_splash` | `Window::setSplash` |
| `Window::add_page` | `Window::addPage` |
| `Window::navigate_to` | `Window::navigateTo` |
| `Window::show` | `Window::show` |
| `Window::set_translated_window_title` | `Window::setTranslatedWindowTitle` |
| `Window::set_window_icon` | `Window::setWindowIcon` |
| `Window::set_caption_action` / `clear_caption_action` | `Window::setCaptionAction` / `clearCaptionAction` |
| `Window::add_translated_page` | `Window::addTranslatedPage` |
| `Window::add_group` / `add_translated_group` | `Window::addGroup` / `addTranslatedGroup` |
| `Window::set_translated_splash` | `Window::setTranslatedSplash` |
| `Window::go_back` / `can_go_back` / `has_previous_page` | `Window::goBack` / `canGoBack` / `hasPreviousPage` |
| `Window::is_valid` | `Window::isValid` |
| `Window::grab_save` | `QQuickWindow::grabWindow` + `QImage::save`（根对象为 QQuickWindow 时；镜像 `cpp/gallery/main.cpp` 的 PRISM_GRAB 分支） |
| `Window::on_bottom_item_clicked` | `Window::onBottomItemClicked` |
| `Window::on_current_page_changed` | `Window::onCurrentPageChanged`（导航点击、历史弹栈、编程式 `navigateTo` 均分发，且仅一次） |
| `Window::on_caption_action_triggered` | `Window::onCaptionActionTriggered` |
| `Window::on_closing` | `Window::onClosing` |
| `App::on_pause` / `on_resume` | `App::onPause` / `onResume` |
| `prismqml::quit()` | `QCoreApplication::quit()`（无实例时 no-op） |
| `logger::debug` / `info` / `warning` / `error` / `set_level` | `prism::log::*` |
| `observability::install_crash_reporter(CrashOptions)` | `prism::crash::install`（显式安装；动态加载固定版本 sentry-native 运行时，逐条镜像 Python crash_reporter.py） |
| `observability::install_panic_hook()` | Rust panic hook：已安装上报器时经 `prism::crash::capturePanicEventAndAbort` 捕获一条 sentry 事件后 abort（Crashpad 产出 minidump）；未安装时只链式调用原 hook |
| `observability::install_qml_warning_listener(cb)` / `collected_warnings()` | `prism::obs::install` / `takeCollectedWarnings`（镜像 Python install_qt_message_handler） |
| `observability::current_log_level()` / `set_log_level` | `prism::log::resolveLevel(PRISM_LOG_LEVEL)` / `setLevel` |
| `observability::diagnostic_snapshot()` | `prism::obs::diagnosticSnapshot` |
| `Store::new` / `define` / `get` / `set` / `reset` / `batch` / `watch` / `watch_all` | `prism::Store` |
| `StoreValue`（`Null` / `Bool` / `I32` / `I64` / `F64` / `String`） | 无效 `QVariant` / `bool` / `int` / `qlonglong` / `double` / `QString` |
| `SingleInstance::new(&App, app_id, cb)` / `is_running` | `prism::SingleInstance` |
| `App::create_system_tray_icon(icon, tooltip, menu_on_left_click)` | `App::createSystemTrayIcon` |
| `SystemTray` 的 `set_icon` / `set_tool_tip` / `add_action` / `set_action_checked` / `set_action_enabled` / `add_separator` / `show_message` / `show` / `hide` / `is_available` / `uses_prism_menu` | `prism::SystemTrayIcon` 同名方法 |
| `SystemTray::on_activated` / `on_message_clicked` | `activated(int)` / `messageClicked()` 信号 |
| `App::enable_auto_update(repo, current, keyword)` | `App::enableAutoUpdate` |
| `Updater` 的 `set_api_base_url` / `check_for_update` / `download_update` / `open_in_browser` / `run_installer_and_quit` / `exec` | `prism::Updater` 同名方法 |
| `Updater::on_*`（updateAvailable / upToDate / checkFailed / downloadProgress / downloadFinished / downloadFailed） | 对应信号 |
| `TableListModel::new` / `set_items` / `get_row` / `count` | `prism::TableListModel` |
| `SqlListModel::new` / `open_database` / `set_page_size` / `set_cursor_columns` / `set_query` / `refresh` / `count` / `get_row` | `prism::SqlListModel` |
| `App::register_table_model` / `register_sql_model` | `rootContext()->setContextProperty`（所有权交给引擎） |
| `ModelRow`（`set` / `get`，值为 `StoreValue`） | 行数据 ⇄ `QVariantMap` |
| `SqlListModel::set_router` / `clear_router` + `DbRouter` trait | `prism::DbRouter` / `SingleDbRouter` |
| `ConfigManager::initialize` / `config_path` / `theme` / `set_theme` / `lazy_loading` / `set_lazy_loading` / `accent_color` / `set_accent_color` / `appearance_persistence_enabled` / `persistence_pending` / `wait_for_persistence` | `prism::ConfigManager` |
| `Icon::path` / `get_path` / `is_valid` / `resolve_color` / `set_resource_root` | `prism::Icon` |
| `Window::on_current_page_changed` | 新增 C++ 公共回调 API（对标 Python `currentIndexChanged`） |
| `selfcheck::callback_hit` / `warning_count` / `create_model_probe_database` | 自检计数器与测试库（仅 `selfcheck` feature） |
| `App::load_root(url)` → `QmlObject`（`is_alive` / `destroy` / `find_child_by_name` / `child_at` / `child_count` / `object_name` / `invoke*` / `property_*`；`App::find_item` / `item_property_bool` / `root_object` 同返回 `Option<QmlObject>`） | `App::engine()->load()` + `QObject::children()` + `QMetaObject::invokeMethod` + `QObject::property`，句柄经 shim 句柄表的 `QPointer` 保活 |
| `App::set_property_bool/i32/f64/string` | `QObject::setProperty` |
| `App::register_context_string/bool/i32/f64/string_list/map` + `context_*` 回读 | `rootContext()->setContextProperty`（值类型，加载前注册；同名异型拒绝） |
| `App::window_control(handle)` → `QuickWindowControl`（`show/activate/raise/hide/close/show_maximized/show_minimized/show_normal/is_visible/is_maximized/is_minimized/set_minimum_size/set_maximum_size/window_title/resize`） | Python `WindowCompatMixin` 对 `QQuickWindow` 的同组转发 |
| `App::register_list_model(name, backend)` → `ListModel`（`row_count` / `cell` / `insert_row` / `remove_row` / `set_cell` / `reset_rows` / `destroy` / `id`）+ `ListModelBackend` trait（`role_names` / `row_count` / `cell` / `insert_row` / `remove_row` / `set_cell` / `reset_rows`） | `QAbstractListModel` 子类（`rowCount` / `data` / `roleNames` / `getRow`）经 shim 回调进 Rust；结构变化通知用 `begin/endInsertRows`、`begin/endRemoveRows`、`begin/endResetModel` 与 `dataChanged` |
| `App::process_events` / `set_application_name` / `set_application_version` / `set_organization_name` / `set_application_display_name` + 回读 | `QCoreApplication`/`QGuiApplication` 静态方法（Python `App` 同名转发） |
| `Window::add_overlay(OverlaySource)` / `content_item` / `set_language` / `set_mica_effect_enabled` / `is_mica_effect_enabled` / `set_lazy_loading` / `set_lazy_loading_style` / `queue_page_creation` / `create_queued_page_now` / `flush_queued_page_creation` / `has_page_created` / `cancel_queued_page_creation` / `queued_page_creation_state` / `current_index` / `pump_events` / `show_splash` / `set_splash_enabled` | Python `WindowCompatMixin` 同名方法（阶段 2）。命名与语义差异见下四行 |
| `Window::queue_page_creation(index)` / `create_queued_page_now(index)` / `flush_queued_page_creation()` / `has_page_created(index)` / `cancel_queued_page_creation(index)` / `queued_page_creation_state()` | Python `_page_prewarm.py` 的 `prewarmPage` / `cancelPagePrewarm` / `pagePrewarmState`。**刻意不同名**：排队索引由 C++ `prism::Window::ensurePageVisible` 真正建页（`prism_host_shim.cpp` 转发），触发点是 `pump_events` 开头的一次冲刷——Rust 宿主没有自己的定时器，调用方驱动的事件循环就是唯一的调度器，因此没有 Python 的帧预算调度（`_schedule_page_prewarm` 的 QTimer 排程、`perf_counter` 预算核算、`_page_prewarm_in_flight`/`budgetMs`/`overrunCount` 状态一概没有）。状态类型因此只报告懒加载开关与排队索引两个字段，是 Python 字典的子集。统一两者需把调度下沉到 C++ `prism::Window`，列为后续待办（见 `docs/rust-host-plan.md`） |
| `Window::show_splash()` / `set_splash_enabled(bool)` | 转发 `prism::Window::setSplash(true/false, …)` 与 `setTranslatedSplash`，语义与 Python `window_core.showSplash` / `setSplash` 一致（配置图标/标题/副标题并确保开启）。Python 另有的 `fast_splash.py` 原生快速启动画面（QML 引擎加载前弹出）为 **Python 独有**，本宿主无对应实现 |
| `Store::bind_qml(key)` → QML 上下文无关的绑定对象（`key` 常量属性、携带 notify 的 `value` 属性、`close()`）；`snapshot()` 返回单个 map | Python `Store.bind(key)` 与 `StoreObject.snapshot()`（阶段 2）。`snapshot` 在 C++ shim 里组装 `QMap<QString,QVariant>` 后一次过界，不再是平行的键/值列表；绑定对象由 cxx-qt 生成并按 (store, key) 缓存，与 Python 的按键绑定缓存同形 |
| `SystemTray` 的 `tool_tip` 回读 / `is_visible` / `set_visible` / `supports_messages` / `set_action_text` / `update_action` / `remove_action` / `clear_actions` / `add_submenu` / `show_info` / `show_warning` / `show_error_message` / `on_about_to_show` | `prism::SystemTrayIcon` 与 QML 菜单同名方法（阶段 2）。差异：`supports_messages` 直接转发 `QSystemTrayIcon::supportsMessages()`，当前平台返回 false |
| `Updater` 的 `install_strategy` / `enable_auto_update_with_strategy` / `stage_installer_for_next_launch` / `supports_release_cache` / `set_require_artifact_digest` | Python `Updater` 同名成员（阶段 2）。差异：`supports_release_cache` 如实返回 false——C++ 侧没有发布缓存，Python 宿主返回 true |
| `SingleInstance::app_id` / `try_lock` / `unlock` / `on_activate_requested` | `prism::SingleInstance`（阶段 2）。差异：`on_activate_requested` 连到现有的 `secondInstanceStarted` 信号，没有 Python `_single_instance.py` 的 ack 握手 |
| `Store::register_qml(app, name)` → QML 上下文属性（门面 invokable `value(key)` / `setValue(key, value)`、信号 `changed(key, newValue, oldValue)`）；`snapshot()` | Python `Store.as_qml()` + `StoreObject`（阶段 2）。快照经 C++ shim 组装 `QMap<QString,QVariant>` 一次过界，与 Python 的 QVariantMap 返回同形 |
| `run_in_pool(closure, on_done)` / `run_in_thread(...)` → `TaskHandle`（`state` / `cancel` / `cancel_requested` / `wait` / `progress` / `failure` / `report_progress` / `id`）；`submit(..., backend, policy, priority)`；`shutdown_tasks(timeout)` → `ShutdownReport`；`set_max_thread_count(n)`；`TaskOutcome`（`Succeeded` / `Failed(TaskFailure)` / `Cancelled`） | `prism::TaskControl` / `prism::taskRunner::shutdownTasks` / `globalTaskPool`（C++ 新增，镜像 Python `core/task_runner.py`：池与独立线程两种后端、协作取消、排队取消即时结算、REQUIRE_AVAILABLE 拒绝、失败载荷、进度上报、5000ms 退出守卫）。泛型结果不过 FFI——留在 Rust 自有槽中，完成回调经 Qt 排队连接在 GUI 线程调用，panic 由 `catch_unwind` 兜住 |

### 托盘（R4-B）

- 真实窗口验收使用 `App` 的 QML 引擎创建托盘，实测菜单路径为 **PrismQML QML 菜单**
  （自检打印 `TRAY_MENU_PATH usesPrismMenu=1`）。
- 自检通过元对象触发 `activated`、`messageClicked` 与菜单项回调，并读回
  `setActionChecked` / `setActionEnabled` 的 QML 菜单项状态；`show_message`
  只断言调用后没有新增告警，不断言气泡显示。
- 自检结束前调用 `hide()` 并销毁托盘对象，不在通知区留下图标。

### 更新器（R4-B）

- `requireArtifactDigest` 默认 true；摘要格式为 `sha256:<64 位十六进制>`，
  由 release 资产的 `digest` 字段提供。
- 验收只访问本机 mock HTTP 服务（`127.0.0.1` 随机端口），覆盖：有新版本
  `updateAvailable`、版本相同 `upToDate`、500 与非法 JSON `checkFailed`、
  下载小文件的 `downloadProgress` + `downloadFinished`（核对内容并删除文件）、
  错误摘要 `downloadFailed`。
- 下载文件由 `prism::Updater` 写入系统临时目录，探针在完成后删除；错误摘要
  路径由 C++ 清理。
- `open_in_browser` 与 `run_installer_and_quit` 已有运行时验证：前者通过
  `QDesktopServices::setUrlHandler("https", ...)` 拦截并断言捕获 URL（不打开真实
  浏览器），后者用测试假安装包验证参数、标记文件与事件循环退出；验证后注销处理器
  并清理标记。

### 数据模型（R4-C）

- `TableListModel` / `SqlListModel` 由 Rust 创建；`App::register_table_model` /
  `register_sql_model` **按值消费句柄**，所有权交给 QML 引擎（`setParent` +
  context property），因此不需要 `unsafe` 调用方，也无法注册后继续使用或重复
  注册（`compile_fail,E0382` 锁定）。
- 行数据用 `ModelRow`（列名 → `StoreValue`）表示，经 cxx-qt-lib 的
  `QMap<QString, QVariant>` / `QList<QVariant>` 双向转换。
- Qt 6.11.1 的 SQLite 驱动把 INTEGER 列统一作为 `qlonglong` 返回：i32 范围内的值
  读回 `StoreValue::I32`，超出范围的读回 `StoreValue::I64`；`I64` 写入时转为
  `QVariant(qlonglong)`。`Store` 读回的变体跟随所存 `QVariant` 的类型，不做这种收窄。
- `SqlListModel` 只支持 `SingleDbRouter` 语义（`open_database` 单库路径）。
  `DbRouter` / `SingleDbRouter` 是 C++ 虚类，**Rust 侧不继承、不支持多 shard
  fan-out**；需要多库路由时应在 C++ 侧扩展。
- `set_page_size` 须在 `set_query` 前调用；`set_cursor_columns` 为空时走
  LIMIT/OFFSET，非空且单库时走 keyset。keyset 的顺序翻页（0→1→…）已验证；
  随机跳页仍回退 OFFSET，这是 `prism::SqlListModel` 既有语义。
- 验收：Rust 侧 1000 行、首/中/末行、页大小 50 的 OFFSET 与 keyset 跨页读取、
  `refresh`；真实窗口用 PrismQML `ListView` 绑定两个模型，断言委托数量与文本，
  并滚动到第 500 行验证 QML 侧分页加载。
- 测试数据库建在 `.artifacts/rust/prism-host/`；探针在进程内删除或由集成测试
  在进程退出后删除，用于验证 Windows 文件锁已释放。

### 原始 FFI 不公开

cxx-qt bridge 模块是私有的（`mod ffi`），下游只能使用上表的类型化门面；
`cargo test --doc` 用 `compile_fail,E0603` 锁住 `prismqml::ffi::*` 不可访问。
bridge 内所有带所有权转移或裸指针语义的函数（`register_object`、
`store_unwatch` 等）同时是 `unsafe fn`，作为第二道防线。

### 单实例与事件循环

`SingleInstance::new` 需要传入 `&App`：底层 `QLocalServer` / `QLocalSocket`
依赖 `QCoreApplication` 及其事件循环。首个进程必须运行 `App::exec()`，
第二实例的通知回调才会送达；第二个进程构造成功后读取 `is_running()` 并自行退出。

`prismqml::quit()` 是自由函数而不是 `App::quit(&self)`：典型调用方是
`'static` 回调（例如第二实例通知），无法借用 `App`。C++ 侧先检查应用实例，
所以在 `App::new` 之前或 `App` 销毁之后调用都是 no-op。

## 回调

- 闭包要求 `'static`，不要求 `Send`；只在 GUI 线程调用。
- 每个回调以 `rust::Box<T>` 交给 C++，由 `std::shared_ptr` 捕获进 `std::function`。
  `prism::Window` / `prism::App` 销毁或替换回调时，`std::function` 析构释放
  shared_ptr → `rust::Box` → Rust 闭包。依据是 `Window.h` / `App.h` 中的
  `std::function` 成员与 `rust::Box` 的 drop 语义。
- `on_closing` 收到 `CloseEvent`：调用 `ignore()` 取消关闭；
  `request_hide_on_close()` 让已接受的关闭以隐藏收尾。
- 回调 panic 由 `catch_unwind` 捕获并 `eprintln!`，不会跨 FFI 展开或 abort。

主题函数在 C++ 侧是进程级自由函数；Rust 侧把它们做成 `App` 的方法，让安全代码
无法在 Qt 应用存在之前调用，编译期保证“先有 App，再谈主题”。

签名以 `cpp/include/prism/App.h` 与 `Window.h` 为准；`prism` 的 C++ 源码未改。

## 生命周期与线程安全

- `App` 与 `Window` 都是 `!Send + !Sync`：Qt GUI 对象必须留在创建线程。
- `Window<'a>` 借用 `App`，编译器保证窗口不能比 App 活得久。
- `Window` 提供 `exec` / `run_selfcheck`，因为它们需要在借用期间同时驱动 App。
- `App` 每进程只能构造一次；第二次 `App::new` 返回 `Err`，不会触发 prism 的 qFatal。
- `Store` / `BatchGuard` / `WatchGuard` / `SystemTray` / `Updater` 都是 `!Send`；
  `TableListModel` / `SqlListModel` 同样 `!Send`；`WatchGuard` 借用 `Store`，
  `SystemTray` / `Updater` 借用 `App`，都不能比宿主活得久。
  `cargo test --doc` 用 `compile_fail` 锁住这些边界，并锁住“先 drop App 再用
  Window/Tray/Updater”“把 Window 移进线程”“注册模型后继续使用句柄”等误用。

## 崩溃上报与观测（阶段 4）

- 全部权威逻辑在 C++ `prism` 库：`prism::crash`（CrashReporter）与
  `prism::obs`（QmlObserver），Rust 侧只是类型化门面加 panic hook 胶水。
- 崩溃上报复用仓库固定的 sentry-native 运行时（pin 见
  `scripts/crash_runtime_pin.json`，tag 0.17.5），与 Python 宿主同一套：
  - 运行时动态加载（Windows `LoadLibraryW` / POSIX `dlopen`），prism 库无
    链接期依赖；文件缺失记日志并返回 false，与 Python 一致。
  - 运行时目录约定（供打包模板使用）：`<可执行文件目录>/crash/`；macOS
    .app 内为 `Contents/Frameworks/crash/`。开发/测试覆盖用
    `PRISM_CRASH_RUNTIME_DIR`（镜像 Python 的同名环境变量）。
  - 转储目录为 `<AppLocalDataLocation>/<应用名>/crashpad`，应用名判定
    （空名、python/pythonw、程序名回退拒绝）与限额（20 份 / 30 天 /
    200MB、cache_keep=SENTRY_CACHE_KEEP_ALWAYS、auto_session_tracking 关、
    退出时 sentry_close）逐条镜像 Python `crash_reporter.py`。
  - Android/iOS/WASM：进程外 Crashpad 组合未随这些平台打包，`install`
    直接返回 false 并记日志；仅 QML 告警收集与诊断快照可用。
- panic hook：上报器已安装时把 panic 报告（payload、位置、线程身份与
  `std::backtrace` 输出）写成附件 `rust-panic-report.txt` 并设 extra 键
  `rust_panic`，随后 `abort()`；Crashpad 在硬崩溃时惰性读取附件，使它随
  minidump 一起出现在数据库目录。不用 `sentry_capture_event`：未设 DSN 时
  没有 transport，进程内捕获的事件不会落盘。未安装上报器时只链式调用原有
  hook。Windows 上 MSVC 的 `abort()` 经 `__fastfail` 结束进程，退出码为
  0xC0000409（STATUS_STACK_BUFFER_OVERRUN），这是 Windows 的 abort 语义，
  不是 POSIX 的 3；权威栈以 minidump 为准。
- “上次是否崩溃”读回 API 未提供（Python 也没有；JSON 记录方案已按协调
  评审裁决作废）。如需要，后续基于转储目录的 minidump 存在性与时间戳
  单独评审。
- **C++ 宿主行为变更**（相对旧版 prism）：日志默认级别从 DEBUG 改为
  INFO，并新增读取 `PRISM_LOG_LEVEL`（名称或数值，非法值告警回退
  INFO）——对齐 AGENTS.md 4.7 与 Python logger 的解析时机（单例首次构造）。
- `diagnostic_snapshot()` 是 Python 没有的新增能力；内容仅含级别名、
  计数、运行时长与平台名，不含环境变量值或路径之外的用户数据。
- 安装均为显式调用，不在 App 构造时自动生效，既有宿主行为不变。
## CI

`.github/workflows/build-all.yml` 的 `rust_host` job 在 `windows-latest` 上运行：
Qt 6.10.3（与 C++ desktop job 同一套安装与 `setup-python: false`）、MSVC、
Rust stable；缓存键包含 `rust/prism-host/Cargo.lock`，产物落在
`.artifacts/rust/target`。

步骤：默认 feature 的 `cargo build --release`（`[lints.rust] warnings = "deny"`）、
`cargo test --release`（doctest / single_instance / updater mock）、
`--features selfcheck --test models|router|config|updater_runtime`、编译
`--example basic --features selfcheck`，以及经 `scripts/test_process.py` 运行的
链接合同门禁。

真实窗口自检 `basic.exe`（可见窗口、前台、截屏、托盘）由独立 workflow
`.github/workflows/rust-host-selfcheck.yml` 在 `windows-latest` 上执行：推送命中
`rust/**`、`cpp/**`、`prismqml/PrismQML/**` 或该 workflow 本身时自动运行，也可手动
触发；每次跳过托盘/模型与屏幕像素，连续跑 3 次，全部 `HOST_SELFCHECK_OK` 且
`SHUTDOWN warnings=0` 才通过；随后运行 gallery 冒烟（`PRISM_GALLERY_SMOKE=1`，
要求 `GALLERY_SMOKE_PASS` + `GALLERY_SHUTDOWN ok`）与 gallery 抓图冒烟
（`PRISM_GRAB=<png>`，断言退出码 0、`GALLERY_GRAB saved` 标记、png 尺寸非零、
非纯色）。`build-all.yml` 只编译它，防止自检代码腐化。
Linux/macOS 桌面门禁为 `.github/workflows/rust-host-desktop.yml`（编译、cargo
test、真实窗口自检与 gallery 冒烟；Linux 经 xvfb）。各平台接入细节见
`docs/rust-host-platform-{desktop,wasm,android,ios}.md`。
`build-all.yml` 的 android job 还会交叉编译 `aarch64-linux-android` 的宿主库
（rlib 与 staticlib）。

## Debug 构建

Dev profile（不带 `--release`）已完整验证：`cargo build` / `cargo test`
（doctest、single_instance、updater mock）/ `--features selfcheck`（models /
router / config / updater_runtime）/ debug 版真实窗口 `basic.exe` 全部通过
（111 项 CHECK、三个 SELFCHECK_OK、warnings.log 只剩 3 条 prism 既有告警）。

- `build.rs` 无论 Cargo profile 都按 Release 构建 `prism` 静态库（/MD）；debug
  版 `basic.exe` 依赖 `Qt6Core.dll` / `VCRUNTIME140.dll`，不含 `d` 后缀的
  Debug Qt/CRT，CRT 与 Qt 均为 release，和 Rust MSVC 默认的 `/MD` 一致。
- Rust 侧带调试符号：`basic.pdb` 正常生成，panic backtrace 能看到
  `prismqml::…` 的函数名与 `src/…rs:行号`。
- C++ `prism` 静态库是 Release 构建，**没有 C++ 调试符号**；如需 C++ 符号
  需要另行评审 `RelWithDebInfo` 方案，当前不提供。
- Debug 构建只在本机验证，CI 仍只跑 release（避免构建时间翻倍）。

## import path 警告

`App::new(import_path = None)` 使用 `prism` 编译期写入的**源码树绝对路径**
（`PRISM_QML_DIR_DEFAULT`），因此产物只能在构建机上运行。分发时要么传入明确的
`import_path`（打包场景推荐：从 `current_exe()` 推导 `<exe 目录>/qml`，见
`examples/gallery.rs` 与 `packaging/README.md`），要么设置 `PRISMQML_QML_DIR`
（仅作调试覆盖）。

## 自检

`run_selfcheck` 仅在 `selfcheck` feature 下编译；它真实可见窗口运行并输出
`CHECK ... PASS/FAIL`：

- 11 个 context 对象齐全
- `isValid` 在 `show` 前为 false、`show` 后为 true
- 静态库 qrc 资源存在
- `PrismQmlAsynchronousPageLoaderEnabled` 与 C++/Python 一致
- 图形后端为 `Direct3D11`
- 根对象继承 `WindowsCore`
- `set_application_icon` / `set_window_icon` / `set_caption_action` 到达 QML 根属性；
  `clear_caption_action` 后再次断言
- 导航分组 + 翻译子页面使 `navigationItems` 行数符合预期
- 主题/皮肤/强调色/减少动效：改成不同值后读回一致，并确认到达 `ThemeManager`
  与 `Enums.accentColor`，最后恢复原值
- QML 读取下游 QObject 的 Rust 属性
- QML 点击 → 下游 Rust invokable → 属性通知
- 第二次 `App::new` 返回 `Err`，进程不 abort
- bottomItemClicked / captionActionTriggered 回调被调用；caption 回调 panic 后被捕获，
  进程继续执行后续检查
- pause / resume 回调被调用
- 关闭请求第一次 `ignore()` 后窗口仍可见；第二次放行后窗口关闭
- 弹层首次打开时是独立 QWindow；首个菜单项点击生效；Escape 可关闭
- Mica 一致性以 DWM 属性为准：自检打印 `MICA_HWND` 与
  backdrop/dark/corner/border；像素截图只在前台时采集，否则打印
  `MICA_PIXEL_SKIPPED foreground_unavailable`，不抢前台
- Mica 一致性手动探针：`scripts/mica_probe.py`（最小 Python 宿主）与
  `scripts/compare_mica_attrs.py`（两边属性逐项比对）
- 窗口外通知贴在宿主右侧；注册右侧附属窗口占位后，经
  `windowFollowerReservationsChanged` 外移让开占位，注销后复位
- 运行日志无 `device lost`
- `drop(app)` 后打印 `SHUTDOWN warnings=N`，仅观测退出阶段告警
- 导航到第二页；`canGoBack` / `hasPreviousPage` 为 true
- `goBack()` 返回 true，`currentIndex` 回到 0，根页不能继续返回
- D3D11 场景回读非空白
- 屏幕抓图前确认窗口中心归探针所有，抓图非空白
- Qt/QML 告警数为 0

最终输出 `HOST_SELFCHECK_OK failures=0 exec=0` 才算通过。
