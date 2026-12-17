# Rust 宿主 WASM 可行性评估

> 结论先行：工具链、链接与浏览器运行已由真实 CI + 本机浏览器复验走通——Qt
> 6.10.3 wasm 能编出纯 Qt Quick 窗口与 cxx-qt 0.10 程序，`cpp/` 在 wasm 下完整
> 编译，prism + cxx-qt + Qt 静态链接成 wasm 可执行文件（约 39 MB 未压缩）并在
> 浏览器中显示；PrismQML 组件与 SQLite 会话内读写可用，ConfigManager 持久化与
> IDBFS 跨刷新持久化均已在 wasm 下验证。体积优化的两项（nostyles、rcc 不压缩）
> 已产品化：brotli 由 9.95 MB 降至 8.82 MB（−11.3%），f2d824f0 再移除非 Basic
> 样式 impl 插件后约 8.75 MB。托盘不可用
> （`isAvailable()==false`），但 `showMenu()` 打开的 PrismQML 菜单已由用户
> 真实输入验证：Esc 可关闭、鼠标移动后点击外部可关闭；点在透明阴影边距上
> 不关闭的问题已修复（64a989db）并经用户 wasm 手测 5/5 确认；首载异常态
> 两轮 20 次未能复现。
> 点击菜单项后关闭期间文本左移 28px 的根因已查明
> （勾选槽随点击收起，桌面同样存在，非 wasm 专属），已修复并经用户 wasm 手测确认。
> Particles 已确认未链入最终 wasm。本阶段只做探针与评估，不实施裁剪。
> 依据：仓库源码、cxx-qt/qt-build-utils 0.10.0 源码，以及真实 CI 探针
> （编译 48977019714 / 26c1a253；链接 48979193985 / e860c1ee；运行时复验
> 48983791785、48986562581、48988155875、48991355971、48998646944、
> 49024688825、49029403008、49090168355）。

## 一、现状与已知阻塞

1. **`cpp/` 没有 WASM 构建**：`cpp/CMakeLists.txt` 只覆盖桌面（Win/Linux/macOS）、
   Android、iOS；仓库里没有 wasm 构建入口或 Build All job。探针证明它用 Qt wasm
   工具链 **configure_exit=0、build_exit=0**，并且 prism 已能链接进 wasm 可执行
   文件（阶段 4），但尚未提交任何 wasm 构建配置。
2. **Qt Widgets**：`cpp/CMakeLists.txt` 把 `Widgets` 列为必需组件；
   `cpp/src/SystemAndInstance.cpp` 使用 `QSystemTrayIcon`/`QMenu`。
   探针实测：Qt 6.10.3 wasm 包提供 Widgets 头与库，**编译通过且最终链接成功**；
   浏览器运行时 `SystemTrayIcon::isAvailable()==0`，调用不崩溃但没有托盘语义，
   需要降级处理。
3. **线程**：`cpp/src/ConfigManager.cpp:20,380` 使用 `QtConcurrent::run` +
   `QFutureWatcher` 做异步持久化。探针实测编译与链接均通过；浏览器运行时发现
   单线程 wasm 下该任务 10 秒不推进。已修复（提交 **5ab1e24f**）：
   仅在 `Q_OS_WASM` 下改为主线程同步写，并用 `QtFuture::makeReadyValueFuture`
   走同一个 watcher，浏览器复验 `SETTLED`、文件 328 字节、强调色已提交
   （第六节）。桌面/移动路径未变。
4. **平台代码**：`PopupOwner.cpp`、`NativeWindow.cpp`、DWM/Mica 等大量代码已有
   `Q_OS_WIN` 守卫；探针中这些文件在 wasm 目标下也编译通过。
5. **Qt 模块**：探针逐项确认 wasm 包内 **8 个模块与 sqlite 插件（共 9 项）全部 PRESENT**：Quick、
   QuickControls2、QuickLayouts、QuickEffects、Svg、Network、Sql（含
   `plugins/sqldrivers/libqsqlite.a`）、Concurrent。包内存在性已排除；运行时
   仅验证了 Quick/QML 渲染、SQLite 会话内读写与 Controls 组件创建，其余模块的
   运行时行为仍未验证。

## 二、有利条件

- `qt-build-utils 0.10.0` 已显式识别 emscripten 目标并会链接 `qwasm`
  （`installation/shared.rs:195-201`、`utils.rs:53-55`）；探针已用真实 crate 验证
  这条路径可用。
- QML/Quick 是 prism 的主体，Qt for WebAssembly 支持 Quick（WebGL/WebGPU 后端）；
  PrismQML 组件本身是纯 QML，浏览器运行已确认可创建并渲染 `Fluent.Button`。
- 网络/Updater 依赖 `QNetworkAccessManager`，Qt wasm 通过 fetch/XHR 提供网络；
  但需要浏览器 CORS/同源条件，且 `QSaveFile` 下载路径要改为 MEMFS/浏览器下载
  （未验证）。

## 三、需要的工作（按依赖顺序）

1. ~~**Qt WASM SDK 与工具链**~~：已完成探针（第六节）；固定 Qt 6.10.3
   wasm_singlethread + Emscripten 4.0.7 + rustc `wasm32-unknown-emscripten`。
2. **裁剪 prism**：WASM 构建关闭 SystemTray/Widgets；`App.h` 托盘接口条件编译；
   `cpp/src/Updater.cpp` 的 `QProcess::startDetached` 已用 `Q_OS_WASM` 并入移动
   沙箱分支（提交 f58dba6e，桌面/移动行为不变）；确认 DWM/Mica/NativeWindow 的
   Win32 代码全部被 `Q_OS_WIN` 排除（探针中这些文件已编译并通过链接）。
3. **线程模型**：二选一
   - 单线程 wasm：把 ConfigManager 的 `QtConcurrent` 持久化改为单线程/延迟写入；
   - 多线程 wasm：启用 pthreads + SharedArrayBuffer，需要 COOP/COEP 响应头，
     部署复杂度更高。
   单线程模型发现 QtConcurrent 任务不推进，已由 5ab1e24f 改为 wasm 主线程
   同步写并在浏览器验证；多线程 wasm（pthreads）模型未验证。
4. **Rust 侧**：cxx-qt 0.10 的交叉编译已由探针验证；剩余工作是 prism 链接进
   wasm 产物，以及 `build.rs` 按目标平台条件化链接库与 CMake 参数。
5. **CI**：探针 workflow 已存在（`.github/workflows/rust-host-wasm-probe.yml`，
   不挂 Build All），阶段 4 已把 prism + cxx-qt + Qt 链接成 wasm 可执行文件；
   裁剪阶段仍需一个构建 **Rust 宿主自身** wasm 产物的 job。浏览器端运行验收
   仍需单独设计（本机规则禁止浏览器自动化）。
6. **验收边界**：窗口壳、Mica/DWM、托盘、单实例 IPC、SQLite 文件、更新器安装
   等 Windows/桌面能力在 WASM 下要么裁掉，要么替换实现。Rust 宿主的“同一套
   API”在 WASM 上只能是子集。

## 四、工作量与建议

- **编译修补段**：已完成探针验证——Updater 的 `QProcess::startDetached` 用
  `Q_OS_WASM` 并入移动沙箱分支（f58dba6e），prism 在 wasm 下 `build_exit=0`；
  Build All 通过，桌面/移动无回归。
- **链接段**：**已在探针中链接通过**——prism + cxx-qt + Qt 静态链接出
  `prism_wasm_link_probe.js/.wasm`，`configure_exit=0 build_exit=0`，日志无
  `undefined symbol` / `wasm-ld` / `error:`；正式裁剪后仍需重跑。
- **运行时适配段**：已确认的剩余项：
  1. ~~ConfigManager 持久化~~：已修复（5ab1e24f）并在浏览器验证 `SETTLED`、
     文件写入、强调色提交；桌面/移动路径未变。
  2. **托盘不可用**：`SystemTrayIcon::isAvailable()==0`，调用不崩但没有托盘
     语义；修复方向是在 wasm 下定义降级语义（no-op / 走页面内通知）。
  3. ~~**持久化存储**~~：已实现并验证（96557a31 + 6fd2efbb）——pre-js 在
     main 前把 IDBFS 挂到 `$HOME`（`/home/web_user`）并阻塞回填；浏览器两次
     加载验证 `config_exists=0→1`、`accent=#0e5a9c→#12AB34`、
     `sqlite_rows=0→1`。产品内只有 ConfigManager 写入会主动 `FS.syncfs`，
     SQLite 依赖 `pagehide`/`visibilitychange` 兜底；新增公开
     `syncPersistentStorage()` 列为候选项，本轮不加。
  4. **体积**：Release 未压缩 `.wasm` 约 39 MB。已产品化两项 wasm-only
     优化（217aa128）：rcc `--no-compress` 与
     `prism_wasm_drop_unused_controls_styles` 移除非 Basic 样式插件；
     实测 raw 38,277,001 / brotli 8,823,796（run 49095082952，较旧基线
     brotli −11.3%）。当时移除的只是 `*styleplugin` 重复副本；f2d824f0 起
     同时移除 5 个非 Basic 的 `*styleimplplugin`（见第五节），brotli 再降到
     约 8.75 MB。`oz`/`lto`/`noimage` 实测无值得保留的收益（见第六节）。
  运行时的其余行为（窗口、QML 加载、网络）本次只验证到“能显示”和单会话
  读写；网络/CORS 与压缩后加载时间未验证。**无法估算**修复工期。
- 建议：编译与链接探针均已通过，是否继续投入运行时适配，由维护者在确定可用
  验证方式后决定。
- 不建议在 `cpp/` 接入 wasm 前先改 Rust 宿主 API；否则会重复返工。

## 五、未验证项

已验证（编译、链接与浏览器运行）：

- 工具链与固定版本在 CI 上可安装、可编译；
- 纯 Qt Quick 窗口可编出 `.html/.js/.wasm`，**浏览器中真实渲染**（首帧约
  99–178 ms，本机）；
- cxx-qt 0.10（属性 + invokable）可交叉编译、链接并在**浏览器中运行**：
  QML Timer 调用 Rust `incrementCount`，属性从 1 变为 2；
- `cpp/` 可用 wasm 工具链 configure，且 27 个 `src/*.cpp`、moc、qrc 与
  qrcodegen 全部编译通过（Updater 修复后 `build_exit=0`）；
- wasm 包内 8 个模块与 sqlite 插件（共 9 项）均存在；
- prism + cxx-qt + Qt 静态链接成 wasm 可执行文件，`Qt::Concurrent` 在
  `wasm_singlethread` 下可链接（`WASM_PROBE stage=4 result=OK`）；
- **prism 链接探针在浏览器中启动并显示**：`prism::App` 构造、context 注入、
  cxx-qt QML 加载均成功（首帧约 202–476 ms，本机；`.wasm` 39,265,729 字节）；
- **真实 PrismQML 组件可用**：QML 通过 qrc 导入路径创建 `Fluent.Button` 并渲染；
- **SQLite 在会话内可用**：`QSQLITE` 写入 `/tmp/wasm_probe.db` 后读回；
- **ConfigManager 持久化已在 wasm 下修复并验证**（5ab1e24f）：单线程 wasm
  改为主线程同步写 + `QtFuture::makeReadyValueFuture` 复用同一 watcher，
  浏览器复验 `SETTLED`、`file_size=328`、`accent=#12AB34`、结束
  `thread_pool_end active=0`；
- **托盘在 wasm 下的调用取证**（run 49095082952、49099369552）：`isAvailable()==0`，
  12 步托盘调用全部返回 OK（增删菜单项、勾选/启用、tooltip/icon、`showMenu`、
  `showMessage`、`show`/`hide`、析构），`usesPrismMenu=1`，全程无崩溃；
  `showMenu()` 并非空操作——它打开的是 PrismQML 菜单（`PopupNativeWindow`），
  第 24 轮直接读 `isOpen`：4 次加载中 3 次在 1 s 时仍为 1，且窗口
  `focus_is_menu=1 menu_active=1`（拿到焦点且为 active）。
  更正：第 23 轮据可见窗口计数得出“菜单 1 s 内自关”是**误读**——`before`
  基线本身在 1 和 2 之间跳，`open=2` 不代表回落；且第 24 轮 `after_5s=2`
  与 `open` 相同，5 s 时菜单很可能仍开着。
  第 24 轮另有 1 次加载出现异常态：`isOpen=0` 但窗口 focused/active。
  后续用 run 49234997448 的产物补做两轮受控取证（每轮 10 次页面加载，
  一轮 `df=0`、一轮先点击页面取得焦点后 `df=1`）：共 20 次**均未复现**，
  每轮 `verdict=OPEN`，`isOpen` 在 14–25 ms 完成置位并保持为 1，窗口
  `visible/active/focused/exposed` 全为 1；按“未能复现”处理。取证探针与
  判读方法见提交 f290c882（原分支 `claude/wasm-first-load-abd1f4` 已删除，见下文）；
- **托盘菜单真实输入关闭（用户本机 Chrome/Edge 手测，非自动化）**：
  使用第 24 轮产物，菜单出现后按 **Esc 立即关闭**；菜单出现后**先移动鼠标、
  再点击外部**也立即关闭。这两种真实输入路径均实测通过；点在弹层透明
  边距上的情形见下方（已修复并经用户 wasm 手测 5/5 确认）；
- **IDBFS 跨刷新持久化**（96557a31 + 6fd2efbb）：冷启动
  `idbfs_restore config_exists=0 accent=#0e5a9c sqlite_rows=0`，刷新后
  `config_exists=1 accent=#12AB34 sqlite_rows=1`；`idbfs_populate` 均先于
  `idbfs_restore`，证明 main 被阻塞到回填完成；`idbfs_sync` /
  `idbfs_sync_sqlite` / `idbfs_flush(visibilitychange)` 均 OK；
- **nostyles 构建变体在浏览器验证**：基线、nostyles 两边 `check=popup`
  均 OK（`opened=1 closed=1`），四项检查与 IDBFS 冷/热无回归，无样式缺失
  警告；传输量 brotli −911 KB；
- **两项体积优化已产品化并验证**（217aa128，run 49090168355；当前数据来自
  run 49095082952）：wasm 下 rcc `--no-compress` +
  `prism_wasm_drop_unused_controls_styles` 移除 5 个 `*styleplugin`；
  raw 38,277,001、brotli 8,823,796（与上一产品化轮一致，托盘取证增量可忽略；
  较旧基线 brotli −1,124,928，−11.3%）；浏览器四项检查、Popup、IDBFS 冷/热
  均通过，无样式警告；该轮 Build All 曾因测试误引入未声明的 PyYAML 依赖
  失败，已改为纯文本解析并在后续轮次转绿。
- **非 Basic 的 Controls 样式资源已全部移除**（f2d824f0）：217aa128 只移除了
  5 个 `*styleplugin`（QStyle 侧），5 个 `*styleimplplugin` 仍被链接。原因是
  QtQuick.Controls 的 qmldir 为每套样式生成 `optional import
  QtQuick.Controls.<style> auto`，qmlimportscanner 把 optional import 也计入
  依赖（qtdeclarative v6.10.3 `tools/qmlimportscanner/main.cpp:214-225`），
  每套样式的 `.impl` 模块因此各占一条 LINKTARGET。f2d824f0 把匹配式扩展为
  `style(impl)?plugin`，Basic 及共用 impl 不受影响，并在探针 CI 增加符号门禁
  （非 Basic 样式的资源或插件实例符号残留即失败）。实测 run 49233619785 两次
  运行：raw 37,870,433 / brotli 8,754,525 与 8,752,724；对比基线 run
  49228322838（单样本）raw 38,326,518 / brotli 8,833,796，raw −456,085
  （−1.2%）、brotli 约 −80 KB（−0.9%）。实际收益远小于此前估计的归档对象
  上界，因为上界按未经链接裁剪的 `.o` 计算。符号门禁 `WASM_STYLE_SYMBOLS
  result=OK`，探针原有运行时检查均通过。
- **Particles 未链入最终 wasm**（run 49095082952 取证）：
  `_conf.cmake` 导入配置、`link.txt`、CMake 依赖图三处均无 Particles，
  符号表 `QQuickParticle` 计数 **0**；`libQt6QuickParticles.a` 只是存在于
  Qt 安装包里的归档，未被链接。此前 data 表按归档对象大小把它计入约
  450 KB，**该行作废**。
- **点在弹层透明阴影边距上不关闭（已修复，64a989db）**：**根因由 canary 命中
  数据证实**——同一产物、同一条件的两轮里 `areaVisible` / `areaEffEnabled` /
  `areaWindowMatch` / `src` 全部相同，只有 `areaHit` 与 `canaryHit` 从 1 变
  0：按下的局部坐标落在 200×88 的 item 矩形之外，Qt Quick 的
  `QQuickItem::contains()` 判假、`pointerTargets` 为空，没有任何 item 收到
  press，事件也不被接受（`qquickdeliveryagent.cpp` 的 `eventTargets` /
  `deliverPressOrReleaseEvent`）。弹层窗口左边缘与指针重合
  （`SystemTrayMenu.qml:24,45` 把 `QCursor::pos()` 原样交给 `open()`），
  失败样本整数 `local` 显示 0、成功样本 canary 打出 `0.0,51.7`；
  `(-0.5, 0)` 的负小数坐标是**推断、未直接观测**（失败轮没有浮点打点，
  修复后的手测也未留截图）。修复：`marginCloseArea` 四周外扩
  `Enums.popupMetrics.edgeHitSlop`（=1，仅 wasm 开关下生效），按下时先换算
  回窗口坐标再判面板，面板边界与桌面行为不变。**用户 wasm 手测 5/5 关闭**
  （产物 run 49302642838），Build All 的 Linux QML full-suite 通过。

未验证：

- **点击菜单项后，关闭期间文本左移 28px：已修复并经用户 wasm 手测确认**
  （run 49280640698：点 Probe 项后菜单消失全过程文字不动；非 wasm 专属，
  修复前所有平台同样存在）。探针托盘项本身
  `checkable=true` 且被 `setActionChecked(..., true)`（`main.cpp:265,280`）；
  点击走 `ActionLogic.js:43-44` 把 `checked` 取反，勾选图标变不可见，Row
  按 Qt 规则不再布局不可见子项，于是 `spacing.xl` 16 + `spacing.l` 12
  = 28px 一并让出，文本 x 从 64 回到 36。原先“托盘菜单项不可勾选”的判断有误，
  桌面那份 (76,34,48,12) 对照也不是同一个可勾选项。修复：`Action.qml` 对
  `checkable/radioMode` 行常驻勾选槽，只用 `opacity` 控制图标显隐，不可勾选行
  布局不变；桌面定向回归 133 项全绿，未勾选的可勾选菜单宽度按批准增加 28
  （本机实测 384→412）；
- **托盘菜单首载异常态（未能复现，取证已停止）**：第 24 轮 4 次加载中有
  1 次 `isOpen=0` 但窗口 focused/active；后续两轮受控取证（`df=0`、`df=1`
  各 10 次页面加载，共 20 次）**0 次复现**，每轮打开均在 14–25 ms 完成并
  保持 `isOpen=1`。原“可能与边距时好时坏的时序有关”的猜测未验证，不再推测。
  探针 f290c882（`probe_firstload.cpp/.h`：页面带 `?fl=1` 时自动重载 10 轮，
  每轮记录 `isOpen/_openRequested/isClosing/表面恢复标志`、原生窗口
  `visible/active/focused/exposed`、`_popupWindow` 同一性、1 s 快照与窗口
  事件/焦点时序，输出 `verdict=OPEN/CLOSED/ABNORMAL_OPEN0_ACTIVE/...`）原保存在
  分支 `claude/wasm-first-load-abd1f4`；该分支已按维护者要求删除，f290c882
  （探针）与 b550792d（记录）不再被任何分支引用，未合入 main。异常态再次出现时
  需按上述字段重写探针，或在 reflog 过期前用 `git branch <名称> b550792d` 恢复；
  不带 `?fl=1` 时探针不工作，不影响同一产物上的其它手测；
- **SQLite 的产品内持久化依赖 `pagehide`/`visibilitychange` 兜底**：没有公开的
  `syncPersistentStorage()`；验证时探针显式 `FS.syncfs`，产品路径只观察到
  `visibilitychange` 兜底成功，浏览器异常退出（崩溃/断电）时是否丢失未验证；
- prism 自己的 stderr 日志在浏览器控制台不可见，未观测到 App 内部告警；
- 网络/CORS、QSaveFile 下载路径、压缩（gzip/brotli）后的体积与加载时间；
- 运行时验证本次使用 Claude Browser 预览面板 + 本地 http.server，只打开
  本地产物（用户在本会话批准）；该方式不进入 CI，也不覆盖真实部署环境。

## 六、探针结果

- **CI**：`Rust host WASM toolchain probe`，编译探针 run **48977019714** / 提交
  **26c1a253**；链接探针 run **48979193985** / 提交 **e860c1ee**；运行时复验
  run **48983791785** / **48986562581** / **48988155875**（提交 **5a0acd1b** /
  **8acba40e** / **a525399e**）。Ubuntu + Qt **6.10.3**（`wasm_singlethread`，
  aqt `all_os` 归档）+ Emscripten **4.0.7**（按 Qt 6.10 文档固定：
  <https://doc.qt.io/qt-6.10/wasm.html>，“Emscripten for 6.10.3 is
  Emscripten 4.0.7”）+ rustc `wasm32-unknown-emscripten`；编译器 Clang 21
  （em++）。
- **阶段 1（纯 Qt Quick，`rust/prism-wasm-probe/qt-min/`）**：
  `WASM_PROBE stage=1 result=OK`，产出 `prism_wasm_qt_min.html/.js/.wasm` 与
  `qtloader.js`。
- **阶段 2（cxx-qt 0.10，`rust/prism-wasm-probe/cxxqt-min/`）**：
  `WASM_PROBE stage=2 result=OK`，cxx-qt QObject（两个属性 + invokable）经
  Corrosion + cxx-qt-cmake 0.10.0 编出
  `prism_wasm_cxxqt_min.html/.js/.wasm` + `qtloader.js`；rustc + emcc 链接全部走通。
  cxx-qt-build 的 “GNU ld.bfd 可能失败” 警告未造成失败。
- **阶段 3（只报告，不门禁）**：最终一轮 `WASM_PROBE stage=3 result=REPORTED
  configure_exit=0 build_exit=0`。prism 的 27 个 `src/*.cpp`、moc、qrc、
  qrcodegen 全部编译通过。此前唯一错误
  （`cpp/src/Updater.cpp:632 QProcess::startDetached`）已由 f58dba6e 的
  `Q_OS_WASM` 沙箱分支修复；Build All（48979193972）与真实窗口自检
  （48979194065）同轮通过，桌面/移动无回归。Widgets
  （SystemAndInstance/SystemTrayIcon/QMenu）、QtConcurrent（ConfigManager）、
  Sql、Svg、Network、WindowHelper、ScreenEyedropper 均编译通过。
- **阶段 4（prism 链接探针，`rust/prism-wasm-probe/prism-link/`）**：
  `WASM_PROBE stage=4 result=OK configure_exit=0 build_exit=0`。顶层 CMake 以
  `add_subdirectory` 构建未修改的 `cpp/`，C++ main 构造 `prism::App` 并加载
  cxx-qt QML 模块；`[100%] Linking CXX executable prism_wasm_link_probe.js`
  成功，日志无 `undefined symbol`、`wasm-ld` 或 `error:`，唯一的 cxx-qt-build
  GNU ld.bfd 提示未造成失败。`prism_wasm_link_probe.wasm` 从
  **27,974,677 字节** 增长到 **39,265,729 字节（约 37.4 MiB，Release、未压缩，
  未经 wasm-opt/gzip/brotli）**；增量来自修复 QML 扫描根后导入的插件。
  阶段 4 本身只做链接；运行时验证见下一小节。
- **运行时验证（浏览器）**：**用户在本会话明确批准浏览器操作**，工具为
  Claude Browser 预览面板 + 本地 `python -m http.server`，只打开本地产物，
  未访问外网；无 SharedArrayBuffer/COOP-COEP 报错，`.wasm` 响应
  `Content-Type: application/wasm`。
  - 阶段 1 `prism_wasm_qt_min.html`：深色底 + “PrismQML WASM probe” 正常渲染；
    首帧约 **99 ms（warm）/ 178 ms（cold）**；`.wasm` 18,796,539 字节；控制台
    仅页面自带 `qtlogo.svg` 404。
  - 阶段 2 `prism_wasm_cxxqt_min.html`：页面显示 “Rust property count: 2 /
    count=2”，QML Timer 调用 Rust `incrementCount` 在真实运行时生效；首帧约
    **207 ms**（warm）；`.wasm` 19,125,152 字节；控制台仅页面级 404。
  - 阶段 4 `prism_wasm_link_probe.html`：修复前（提交 e860c1ee 的产物）报
    `qrc:/qt/qml/com/prismqml/wasm_probe/qml/main.qml:6:1: module "QtQuick"
    plugin "qtquick2plugin" not found`；提交 5a0acd1b 通过
    `QT_QML_IMPORT_SCANNER_EXTRA_ROOT_PATHS` 同时加入探针 QML 与
    `prismqml/PrismQML` 两个扫描根后，同一页面**正常显示**（1024×768，
    `prism::App` 构造、context 注入、cxx-qt QML 加载均成功）；首帧约
    **202–476 ms**（warm，不同轮次）；`.wasm` 39,265,729 字节。
  - `_conf.cmake` 静态证据：本轮导入 **49 条** QML 模块/插件，包括 QtQuick、
    QtQml.Models、QtQuick.Layouts/Effects/Shapes/Window/Templates/Dialogs、
    `Qt.labs.folderlistmodel`，以及 **QtQuick.Controls 与全部 6 套样式
    （Basic/Fusion/Imagine/Material/Universal/FluentWinUI3）及其 impl**。
    Controls 由 `controls/containers/_internal/WidgetToolTipPopup.qml` 与
    `controls/utils/_internal/PopupInlineSurface.qml` 的内部 Popup 引入；
    扫描结果同时含 6 套样式的 **impl** 插件，这也解释了产品化后
    `*styleimplplugin` 资源仍在符号表里的现象（后由 f2d824f0 移除，见第五节）；
    样式资源核对见第 20 轮更正后的 data 段表。
  - 运行时检查（`console.log` 前缀 `WASM_RUNTIME`，第 10 轮原文）：
    ```
    check=prismqml_component result=OK detail=button_created
    check=sqlite result=OK detail=write_read_back path=/tmp/wasm_probe.db
    [warn] QSystemTrayIcon::setVisible: No Icon set
    check=system_tray result=OK detail=isAvailable=0
    check=thread_pool detail=max=1 active=0 ideal=1
    check=config_manager_persist result=PENDING detail=call_ms=2 settled_ms=10032 file_exists=0 file_size=-1 polling_ms=10000
    check=thread_pool_end detail=active=1
    ```
    截图确认 `Fluent.Button`（“wasm probe”）与 cxx-qt 属性页同屏渲染。
  - **修复前诊断（第 10 轮）**：单线程 wasm 下 `QThreadPool max=1 ideal=1`，
    `QtConcurrent::run` 提交的持久化任务 **10 秒内没有执行**
    （`file_exists=0`，结束时 `active=1`）；`persistencePending` 一直为 true。
    根因只记录为“任务未推进”。
  - **修复与复验（第 11 轮，提交 5ab1e24f）**：仅在 `Q_OS_WASM` 下改为主线程
    同步写，并用 `QtFuture::makeReadyValueFuture` 交给同一个 watcher（复用
    `finishPersistence()`，保持 setter 返回时 pending 的时序）；桌面/移动路径
    未变。浏览器原文：
    ```
    check=prismqml_component result=OK detail=button_created
    check=sqlite result=OK detail=write_read_back path=/tmp/wasm_probe.db
    check=system_tray result=OK detail=isAvailable=0
    check=thread_pool detail=max=1 active=0 ideal=1
    check=config_manager_persist result=SETTLED detail=call_ms=2 settled_ms=523 file_exists=1 file_size=328 polling_ms=10000
    check=config_manager_accent detail=accent=#12AB34
    check=thread_pool_end detail=active=0
    ```
    `SETTLED`、配置文件 328 字节（MEMFS）、强调色已提交、结束无活动线程，
    与期望一致；其余三项检查无回归。`.wasm` 39,264,365 字节。
  - **IDBFS 跨刷新复验（第 13 轮，run 48998646944 / 提交 6fd2efbb）**：
    实现为 `cpp/wasm/prism_idbfs_pre.js`（pre-js：preRun 挂载 IDBFS 到
    `$HOME`、`addRunDependency` 阻塞并 `FS.syncfs(true)` 回填、失败退化为
    MEMFS）+ `cpp/CMakeLists.txt` 仅 wasm 的 `--pre-js`/`-lidbfs.js` INTERFACE
    链接选项 + ConfigManager 仅 wasm 写入后 `FS.syncfs(false)`。
    清空 IndexedDB 前后均为 `[]`（冷启动成立），两次加载原文：
    ```
    第 1 次（冷启动）:
    WASM_RUNTIME check=idbfs_populate result=OK detail=populated
    qml: WASM_RUNTIME check=idbfs_restore detail=config_exists=0 accent=#0e5a9c sqlite_rows=0
    qml: WASM_RUNTIME check=sqlite result=OK detail=write_read_back path=/home/web_user/wasm_probe.db rows=1
    qml: WASM_RUNTIME check=config_manager_persist result=SETTLED detail=call_ms=8 settled_ms=521 file_exists=1 file_size=328 polling_ms=10000
    qml: WASM_RUNTIME check=config_manager_accent detail=accent=#12AB34
    WASM_RUNTIME check=idbfs_sync_sqlite result=OK
    WASM_RUNTIME check=idbfs_sync result=OK
    （另有一条 emscripten error 级提示：warning: 2 FS.syncfs operations in flight at once）

    第 2 次（刷新后）:
    WASM_RUNTIME check=idbfs_populate result=OK detail=populated
    qml: WASM_RUNTIME check=idbfs_restore detail=config_exists=1 accent=#12AB34 sqlite_rows=1
    qml: WASM_RUNTIME check=sqlite result=OK detail=write_read_back path=/home/web_user/wasm_probe.db rows=1
    qml: WASM_RUNTIME check=config_manager_persist result=SETTLED detail=call_ms=0 settled_ms=508 file_exists=1 file_size=328 polling_ms=10000
    qml: WASM_RUNTIME check=config_manager_accent detail=accent=#12AB34
    WASM_RUNTIME check=idbfs_sync_sqlite result=OK
    （刷新时还观察到 idbfs_flush result=OK reason=visibilitychange）
    ```
    `idbfs_populate` 两次都在 `idbfs_restore` 之前，证明 main 被阻塞到回填
    完成；冷热两次的 `config_exists`/`accent`/`sqlite_rows` 与期望一致。
    第 2 次没有新的 `idbfs_sync`，是因为强调色与已加载值相同、ConfigManager
    没有产生写操作（`call_ms=0`）。
  - **data 段与体积优化（第 15–20 轮）**：基线构建 data 段 16,244,623 字节，
    产品化构建（run 49095082952）为 **15,471,986 字节**（−772,637，−4.8%）。
    下表是按 Qt 归档对象大小（链接前上界）做的定位，并在第 20 轮用符号表
    逐行复核了“是否真的链入”：
    | 来源（归档对象） | 归档对象字节（上界） | 占基线 data | 链入证据 |
    |------|------|-----------|----------|
    | `qrc_prismqml_components.cpp.o`（PrismQML QML/图标） | 7,529,376 | 46.4% | 是：`qInitResources_prismqml_components` 符号 + 805 处 `PrismQML` 字符串 |
    | Controls 样式资源合计（五套样式 raw_qml ≈458K、style/shaders ≈60K、Imagine 9-patch 1,055,290） | ≈1,570,000 | ≈9.7% | 部分：5 个 `*styleplugin` 已从链接移除，但 5 个 `*styleimplplugin` 的 `qInitResources_*_raw_qml_0`、`qmlcache_*`、Imagine shaders 仍在符号表（第 20 轮时点；f2d824f0 起已移除，符号门禁 OK，实测 brotli 约 −80 KB） |
    | QuickDialogs2QuickImpl（raw_qml+qrc+shaders） | ≈168,000 | ≈1.0% | 是：`qInitResources_QuickDialogs2QuickImpl` 符号 |
    | QtQuick.Particles | **0** | **0%** | **否**：导入配置、link.txt、CMake 依赖图均无 Particles，符号表 `QQuickParticle` 计数 0；此前按归档对象计入 ≈450,000（≈2.8%）有误 |
    | Widgets `qrc_qstyle` | 353,000 | ≈2.2% | 是：`qInitResources_qstyle`/`qstyle1`/`qstyle_fusion` 符号 |
    | 其余 Qt qrc/静态数据（字体、其它 qrc、表） | ≈6,170,000 | ≈38% | 未确认：只有归档对象上界，未逐项核对链入 |
    说明：归档对象大小是**上界**，不等于最终 data 段贡献，各行不可直接相加
    （表内合计会超过 100%）；凡未取得符号/链接证据的行都已标注“未确认”。
    data 段减少约 0.77 MB 与“移除 5 个 `*styleplugin` 重复副本 + 其它产品化
    改动”方向一致，但本表无法把减少量精确分摊到行。
    样式在 code 段仅占 0.55%（`stage4-symbols.txt`：Basic 7.5K、Fusion 5.2K、
    Universal 8.6K、Material 24.1K、FluentWinUI3 38.7K），但其 QML 资源在
    data 段；`nostyles` 变体在 `qt_import_qml_plugins` 之后从目标
    `LINK_LIBRARIES` 移除 5 个非 Basic 样式插件（configure 日志逐条打印），
    实际效果：
    | 变体 | raw | gzip9 | brotli11 |
    |------|-----|-------|----------|
    | 基线（run 49029403008） | 39,274,284 | 14,273,595 | 9,948,724 |
    | nostyles | 36,999,809 | 12,934,456 | 9,037,633 |
    | oz（run 49014580167） | 37,346,218 | 14,077,291 | 9,894,563 |
    | noimage | 38,762,776 | 14,152,711 | 9,861,575 |
    | lto | ≈基线 | ≈基线 | ≈基线 |
    `nostyles` 在浏览器复验通过：基线与 nostyles 的 `check=popup` 均
    `OK detail=opened=1 closed=1`（`useQtPopupWindow + openAtControl` 走
    PopupInlineSurface），四项检查、IDBFS 冷/热两次加载无回归，控制台
    没有 `module "QtQuick.Controls.Material" is not installed` 类警告。
    `QtQuick.Dialogs` 在 DropZone/AvatarSelector/ImageCropper/
    SettingsCardRenderLayer 四处真实 import，属产品需要。
    - **rcc 压缩**：当前 `--no-zstd`（zlib）与 `--no-compress` 的对比（本机
      Qt 6.10.3 rcc，与 CI 等价）：zlib raw 7,535,921 / gzip 2,744,854 /
      brotli 1,754,892；plain raw 8,799,756 / gzip 2,606,611 /
      brotli 1,538,646。资源不压缩反而让传输更小（gzip −138KB、
      brotli −216KB），计划只在 wasm 下切换（桌面不变）。
  - **体积优化已产品化（217aa128；最新数据 run 49095082952）**：两项均已
    进入 prism 的 wasm 构建，探针基线即产品化后的构建：
    - raw **38,277,001**、brotli11 **8,823,796**（对比旧基线 9,948,724，
      **−1,124,928，−11.3%**）；与上一产品化轮 38,263,403 / 8,823,531
      只差托盘取证代码的增量；configure 日志有 5 条
      `prism: dropping unused Controls style plugin …`，无 WARNING。
    - rcc：`prism_attach_generated_qrc` 在 wasm 下用 `--no-compress`
      （rcc main.cpp:157,230-238 表明等价 `--compress-algo=none`，隐含不用
      zstd），桌面/Android/iOS 仍 `--no-zstd`。
    - 样式：新增 `cpp/cmake/PrismWasm.cmake` 的
      `prism_wasm_drop_unused_controls_styles(<target>)`，非 wasm 空操作；
      wasm 下移除 Material/Universal/Fusion/Imagine/FluentWinUI3 五个
      `*styleplugin`。契约要求调用方先显式 `qt_import_qml_plugins`；
      Qt 6.10.3 `_QT_QML_PLUGINS_IMPORTED` 保护使 finalizer 不会重复导入。
      依据 `Accessors.h:57` 与 Python `utils.py:74` 均强制 Basic。
      **注意**：本轮符号表确认 5 个 `*styleimplplugin` 的 raw_qml/qmlcache
      仍被链接，移除的是 QStyle 侧重复副本，不是全部样式资源。
      后续已由 f2d824f0 一并移除非 Basic 的 `*styleimplplugin`，实测 brotli
      约 −80 KB，见第五节；本轮记录的归档对象上界（Imagine 1,134,465 等）
      不代表实际链接体积。
    - 浏览器复验（基线即产品化构建）：四项检查、`check=popup
      result=OK detail=opened=1 closed=1`、IDBFS 冷/热两次加载均通过；
      控制台无样式解析警告。Build All 本轮因测试误引入未声明的 PyYAML
      依赖失败（仅测试侧，已改为纯文本解析），代码构建与探针均通过。
  - **未采用（已测）**：`oz`（启动中位数 670ms 对基线 654ms，无收益，
    传输仅 −0.5%）、`lto`（Qt 预编译库无 LTO 字节码，≈0）、`noimage`
    （brotli −87KB，但排除 imageformats 会让下游 `Image` 的 jpg/svg 读取
    路径变化）。
  - prism 自身的 stderr 日志（ThemeManager/ConfigManager/Store 等 qInfo/
    qWarning）在浏览器控制台**不可见**，因此“App 内部无告警”未验证。
- **包内模块清单**：Quick、QuickControls2、QuickLayouts、QuickEffects、Svg、
  Network、Sql（`plugins/sqldrivers/libqsqlite.a`）、Concurrent 全部 PRESENT。
- **踩过的坑**（已固定在探针里）：
  1. aqt `all_os` 的 wasm 归档解压后 `qt-cmake`/`qmake` 缺执行位，需 `chmod +x`；
  2. Corrosion 的 `CRATES` 按 **Cargo 包名** 匹配，CMake 目标按 **lib target 名**
     命名，二者必须都统一成下划线形式；
  3. cxx-qt-cmake 0.10.0 默认把 `QMAKE` 设为 `Qt::qmake`（交叉构建时是宿主 Qt）
     并用 `corrosion_set_env_vars` 覆盖环境变量；必须通过 `cxx_qt_import_crate`
     的 `QMAKE` 参数显式传目标包的 qmake，否则 qt-build-utils 读到 x86 头；
  4. cxx-qt invokable 的 `self: Pin<&mut Self>` 在连续 setter 前需
     `mut self` + `self.as_mut()`。
- **判断**：编译、链接与浏览器运行均已验证；ConfigManager 持久化（5ab1e24f）
  与 IDBFS 跨刷新持久化（96557a31 + 6fd2efbb）已完成；体积优化
  （217aa128：rcc 不压缩 + 样式裁剪；f2d824f0：再移除非 Basic 样式 impl 插件）
  已产品化，brotli 由 9.95 MB 降至约 8.75 MB。托盘不可用，但 `showMenu()` 打开的
  PrismQML 菜单已由用户真实输入验证（Esc 关闭、鼠标移动后点击外部关闭）；
  点在透明阴影边距上不关闭已修复（64a989db，用户 wasm 手测 5/5）；
  首载异常态两轮 20 次未能复现；
  点击菜单项后文本左移 28px 的根因已查明
  并修复（勾选槽常驻，用户 wasm 手测确认，run 49280640698）；
  Particles 已确认未链入。
  在这些项完成前，不应对外宣称“Rust 宿主支持 WASM”；运行时验证方式
  （Claude Browser + 本地 server）也不进入 CI。
