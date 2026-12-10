# R0 probe: Rust host for PrismQML

> 方案、宿主契约与 R1–R4 阶段计划见
> [docs/rust-host-plan.md](../../docs/rust-host-plan.md)。

> 目标：验证 Rust（CXX-Qt）能否创建 Qt QML 引擎、注入 PrismQML 所需的
> `ThemeManager` context 属性，并加载现有 QML 组件。
>
> 这不是正式宿主实现，只是可行性探针；成功后再按 R1–R4 推进。

## 依赖

- Qt 6.11.1 MSVC SDK（本项目使用 `D:\Qt\6.11.1\msvc2022_64`）
- MSVC 2022 BuildTools
- Rust 1.85+

## 构建

脚本只读取环境变量，不保存个人机器路径：

```powershell
$env:PRISM_VCVARS64 = "<VS 2022>\VC\Auxiliary\Build\vcvars64.bat"
$env:QT_HOST_PATH = "<Qt MSVC SDK>"
powershell -ExecutionPolicy Bypass -File rust\prism-host-spike\build.ps1
```

等价的裸命令（需已在 vcvars64 环境中）：

```powershell
$env:QMAKE = "$env:QT_HOST_PATH\bin\qmake.exe"
cargo build --manifest-path rust\prism-host-spike\Cargo.toml
```

## 运行

```powershell
cargo run --manifest-path rust\prism-host-spike\Cargo.toml
```

验收点：

1. 出现一个 520×360 的真实窗口，背景为 `ThemeManager.accentColor`；
2. 窗口内出现 `Fluent.Button`（证明 `import PrismQML` 与组件加载正常）；
3. 800ms 后背景变为 `#22CC88`（证明 QML → Rust invokable 与属性通知生效）；
4. 终端出现 `[probe] loaded, accent = ...` 与 `[probe] accent = ...`。

## R0 验证结果（2026-12-10）

- 构建通过：Rust 1.96 + cxx-qt 0.10 + Qt 6.11.1 + MSVC 14.44。
- 运行通过，真实窗口加载现有 PrismQML QML：
  - `qml: [probe] loaded, accent = #0e5a9c`
  - `qml: [probe] accent = #22cc88`
  - 退出码 `0`，无 XHR / Translator 警告。
- `Fluent.Button` 随 QML 树完成实例化，无 QML 错误。
- 构建期踩到的三个坑已固化在代码里：桥命名空间、MSVC 源文件编码（`/utf-8`）、
  cxx-qt 默认构造无 `QObject* parent` 重载。

## 已知边界

- 只注入 `ThemeManager`；`ConfigManager`、`ShadowManager`、`MicaManager`、
  `NativeWindow`、`WindowHelper`、`PlatformInfo` 等尚未注入，因此
  `WindowsCore`/`NavigationWindowCore` 等窗口壳还无法直接使用。
- 未注册 `svg` image provider，`WindowIcon` 暂不可用。
- 未实现 `accentScale`（当前无组件直接读取）。
