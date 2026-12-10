# prism-host — Rust host over the C++ `prism` library

> R1 正式 crate：用类型化 Rust API 调用现有 C++ `prism` 静态库，框架服务
> （QML 引擎、context、image provider、WindowsCore 窗口、Mica/DWM）全部复用，
> 不在 Rust 侧重写。

## 依赖

- Qt 6.11.1 MSVC SDK
- MSVC 2022 BuildTools
- Rust 1.85+
- 仓库内 `cpp/` 的 `prism` 静态库（`build.rs` 经 `cmake` crate 构建）

## 构建

```powershell
$env:PRISM_VCVARS64 = "<VS 2022>\VC\Auxiliary\Build\vcvars64.bat"
$env:QT_HOST_PATH = "<Qt MSVC SDK>"
powershell -ExecutionPolicy Bypass -File rust\prism-host\build.ps1
```

脚本固定 `cargo -j 4` 与 `CMAKE_BUILD_PARALLEL_LEVEL=4`，Release 构建，
产物进入 `.artifacts/rust/target`。

## 运行

```powershell
$env:PATH = "$env:QT_HOST_PATH\bin;$env:PATH"
$env:QT_PLUGIN_PATH = "$env:QT_HOST_PATH\plugins"
.\.artifacts\rust\target\release\examples\basic.exe
```

示例是纯 Rust 装配：`App::new` → `install_backend` → `create_window` →
`set_window_title` / `resize` / `set_splash` / `add_page` → `show` →
`run_selfcheck`。

## API 最小集合

| Rust | 对应 `prism` |
|---|---|
| `App::new(import_path, config_path, persist)` | `prism::App(int&, char**, QString, bool, QString, optional<bool>)` |
| `App::create_window(WindowType)` | `App::createWindow(WindowType)` |
| `App::exec()` | `App::exec()` |
| `App::install_backend(name)` | 创建 Rust `HostBackend` QObject，挂到引擎并注册 context property |
| `Window::set_window_title` | `Window::setWindowTitle` |
| `Window::resize` | `Window::resize` |
| `Window::set_splash` | `Window::setSplash` |
| `Window::add_page` | `Window::addPage` |
| `Window::navigate_to` | `Window::navigateTo` |
| `Window::show` | `Window::show` |

签名以 `cpp/include/prism/App.h` 与 `Window.h` 为准；`prism` 的 C++ 源码未改。

## 自检

`prism_host_run_selfcheck` 真实可见窗口运行并输出 `CHECK ... PASS/FAIL`：

- 11 个 context 对象齐全
- 静态库 qrc 资源存在
- `PrismQmlAsynchronousPageLoaderEnabled` 与 C++/Python 一致
- 图形后端为 `Direct3D11`
- 根对象继承 `WindowsCore`
- QML 读取 Rust 属性
- QML 点击 → Rust invokable → 属性通知
- 导航到第二页
- D3D11 场景回读非空白
- 屏幕抓图前确认窗口中心归探针所有，抓图非空白
- Qt/QML 告警数为 0

最终输出 `HOST_SELFCHECK_OK failures=0 exec=0` 才算通过。
