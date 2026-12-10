# R0.5 probe: Rust host linking the C++ `prism` library

> 方案与路线对比见 [docs/rust-host-plan.md](../../docs/rust-host-plan.md)。

> 目标：验证「复用路线」——Rust 不重写框架服务，而是链接现有 C++ `prism`
> 静态库，由 `prism::App` 完成全部 context 注入；Rust 只定义应用自己的 QObject。
>
> 这是可行性探针，不是正式宿主实现。

## 验证什么

| 检查项 | 证明 |
|--------|------|
| 11 个 context 对象 | `prism::registerTypes` 在 Rust 进程内完成注入 |
| `embedded qrc resource` | `prism` 静态库内嵌的 QML 资源没有被链接器丢弃 |
| `async page loader flag` | 异步页面加载开关与 C++/Python 宿主一致（Win + Qt 6.11.1 为 `false`） |
| `graphics api Direct3D11` | 实际渲染后端是 D3D11（读 `rendererInterface()`，不是推断） |
| `root is WindowsCore` | 根窗口是 `WindowsCore` 派生窗口壳 |
| `QML reads Rust property` | QML 读取 Rust `ProbeBackend.hostName` |
| `Rust invokable + notify` | `Fluent.Button.clicked` → Rust `bump()` → 属性通知 → 文本更新 |
| `navigate to page 1` | `prism::Window` 导航与懒加载页面 |
| `scene grab non-blank` | D3D11 场景回读不是空白，存到 `.artifacts/rust/link-spike/scene.png` |
| `window on top at center` | 窗口中心点确实属于探针窗口（`WindowFromPoint`），否则屏幕抓图会拍到别的窗口 |
| `screen grab non-blank` | 屏幕抓图（含 DWM 合成）不是空白，存到 `.artifacts/rust/link-spike/screen.png`；被遮挡时判失败 |
| `no Qt/QML warnings` | 全程无 Qt/QML 告警 |

全部通过时打印 `LINK_PROBE_OK` 并以 0 退出。

## 构建

```powershell
$env:PRISM_VCVARS64 = "<VS 2022>\VC\Auxiliary\Build\vcvars64.bat"
$env:QT_HOST_PATH = "<Qt MSVC SDK>"
powershell -ExecutionPolicy Bypass -File rust\prism-host-link-spike\build.ps1
```

- 使用 Release：`prism` 与 Qt 发布版库都是 `/MD`，Debug 下 CMake 会切到 `/MDd`，
  与 Rust 的 MSVC CRT 不一致。
- `build.rs` 通过 `cmake` crate 只构建 `prism` 目标（关闭 demo/gallery/tests），
  中间产物在 `.artifacts/rust/target/release/build/` 下。

## 运行

```powershell
$env:PATH = "$env:QT_HOST_PATH\bin;$env:PATH"
$env:QT_PLUGIN_PATH = "$env:QT_HOST_PATH\plugins"
.\.artifacts\rust\target\release\prism-host-link-spike.exe
```

探针会打开真实窗口，约 4 秒后自动退出。配置写到
`.artifacts/rust/link-spike/config.json`，不持久化外观，不写用户主目录。

## 已知边界

- 页面路径由编译期 `CARGO_MANIFEST_DIR` 决定，只能在构建它的机器上运行。
