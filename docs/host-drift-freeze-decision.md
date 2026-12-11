# 三宿主漂移与 cpp/ 冻结决策材料

> 状态：已决定（2026-12-11，维护者委托采用 B+C，见第五节）。本文其余部分保留为
> 事实与方案材料。
> 范围：Python（`prismqml/python`）、C++（`cpp/`）与 Rust（`rust/prism-host`）三套宿主
> 共享同一份 QML 时的接口漂移。

## 一、已发生的真实漂移

### 1. 弹层 owner 未清除（已修复，b2f3bfc3）

- QML `PopupWindowCore.qml` 的 `_clearQtPopupOwner()` 以
  `typeof WindowHelper.clearPopupWindowOwner === "function"` 作为前置条件。
- Python 的 `WindowHelper` 有 `clearPopupWindowOwner`
  （`prismqml/python/core/window_helper.py:221`），C++ 的
  `cpp/include/prism/WindowHelper.h` 长期没有这个 slot。
- 结果：C++ 宿主的弹层原生 owner 一直指向主窗口，主窗口 HWND 销毁时 Windows
  连带销毁弹层，报 `External WM_DESTROY`；Python 宿主不复现。Rust 宿主链接
  C++ `prism`，因此同样复现（demo 3/3）。
- 修复：C++ 补上该 slot（b2f3bfc3），逻辑逐条对齐 Python。修复后 demo 0/5，
  Rust `SHUTDOWN warnings=0`。

### 2. WindowHelper 其余接口漂移（截至本材料编写时）

| 能力 | Python `WindowHelper` | C++ `WindowHelper` |
|------|----------------------|--------------------|
| `ensurePopupWindowOwner` / `releasePopupWindowCapture` | 有 | 有 |
| `clearPopupWindowOwner` | 有 | 有（b2f3bfc3 补齐） |
| `registerWindowFollower` / `updateWindowFollowerGeometry` / `unregisterWindowFollower` | 有 | 有 |
| `registerWindowAttachment` / `unregisterWindowAttachment` | 有 | 有（228e5503 补齐） |
| `windowAttachmentGeometry` | 有 | 有（228e5503 补齐） |
| `devicePixelRatioAt` | 有 | 有（228e5503 补齐） |
| `windowFollowerReservationsChanged` 信号 | 有 | 有（占位新增/变化/移除时发出，与 Python 同名同参数；本轮补齐） |

证据：
- Python 方法表：`prismqml/python/core/window_helper.py:140-565`；
- C++ 信号与 slot 表：`cpp/include/prism/WindowHelper.h:29-67`；
- QML 侧调用点可通过 `grep -rn "WindowHelper\." prismqml/PrismQML` 枚举。

这些缺失在 QML 侧的表现分三类，不能一概称为“静默降级”：

- **未守卫，运行期 TypeError**（attachment 三项）：
  - `WindowOutsideGeometry.qml:24-27` 只检查 `typeof WindowHelper` 是否存在，随后
    直接调用 `windowAttachmentGeometry`；
  - `WindowOutsideOverlay.qml:74-93` 同样直接调用 `registerWindowAttachment` /
    `unregisterWindowAttachment`；
  - 真实复现（C++ demo 触发窗口外通知，`QT_FORCE_STDERR_LOGGING=1`）：
    `WindowOutsideOverlay.qml:76: TypeError: Property 'registerWindowAttachment' of
    object prism::WindowHelper(...) is not a function`，通知未能正常显示。Rust 宿主
    链接同一 C++ 库，同样受影响。
- **有 typeof 守卫，静默降级**：`devicePixelRatioAt`
  （`SmoothScrollHelper.qml:159`、`NavigationSmoothScroll.qml:58`）。
- **QML 有守卫的消费者（已补齐）**：`windowFollowerReservationsChanged` 在
  `WindowOutsideOverlay.qml` 的 `Connections` 中连接（`ignoreUnknownSignals: true`）。
  补齐前 C++/Rust 宿主没有该信号，不会产生告警，但附属窗口占位变化时不会重定位
  外侧通知。现在 C++ `WindowHelper` 在 `registerWindowFollower` 使占位真实变化、
  或 `unregisterWindowFollower` 移除占位时发出该信号（与 Python 一致，占位不变时
  不重复发出）；`cpp/tests/test_window_attachment.cpp` 锁定发出次数，Rust 真实
  窗口自检 `window outside reservation reattach/release` 验证通知随占位外移并复位。

## 二、漂移的成因

1. 三套宿主各自实现同一组 QML 上下文对象/helper，没有共享接口源。
2. QML 的能力探测只覆盖部分调用点（`typeof ... === "function"`），未守卫的调用
   会在运行期抛 TypeError；CI 的 QML 合同测试通常只验证 Python 宿主。
3. Rust 宿主直接链接 C++ `prism`，所以 C++ 的缺失会同时影响 Rust，但 Rust 侧
   的门禁只覆盖自己新增的绑定，发现不了 C++/Python 之间的缺口。
4. 没有强制“同一 QML 调用的 helper 方法必须在每个宿主存在”的合同门禁。

## 三、可选方案

### A. 冻结 `cpp/` 新特性

- 做法：在 Rust 宿主追平前，`cpp/` 只修 bug，不新增公开 slot/组件。
- 优点：立即停止新的 C++/Python 漂移；Rust 只需追平现有表面。
- 缺点：
  - “新特性”边界难界定（bug 修复常伴 API 增补）；
  - 会阻塞 C++ 宿主自身的发布与问题修复；
  - 不解决已存在的缺口（WindowHelper 的 attachment 等）；
  - 需要维护者持续裁决每一次 `cpp/` 变更。
- 代价：流程成本高，代码成本低。

### B. 不冻结，增加 C++/Python 接口合同门禁

- 做法：新增 tooling 测试，解析 Python `WindowHelper` 的公开方法集与 C++
  `WindowHelper.h` 的 `public slots`，并要求 QML 中出现的
  `WindowHelper.<method>(` 调用在两个宿主都存在；平台专属差异用显式 allowlist。
- 优点：直接针对真实调用面；不需要冻结；能立即发现本次这类缺口。
- 缺点：只覆盖被 QML 调用的方法；语义差异（返回值/行为）仍需测试；需要维护
  allowlist。
- 代价：门禁约 0.5–1 天；补 C++ 缺失的 attachment 等能力另计 1–3 天。
- 可行性：现有 `tests/tooling/test_test_command_contracts.py` 已有解析 workflow/
  源码文本的先例，`tests/qml/test_popup_owner_integration.py` 已有 QML 调用点
  断言；新增同类测试没有技术障碍。

### C. “同一变更内三宿主同步”政策

- 做法：任何新增 QML 调用的 helper slot/信号，必须在同一变更中同时落到 C++ 与
  Python（Rust 若绑定该表面也一并更新），否则门禁失败。
- 优点：从流程上消除漂移；与 B 的门禁天然配套。
- 缺点：跨语言改动变大；紧急修复可能被迫携带两套实现。
- 代价：流程成本中等；建议与 B 一起采用。

## 四、建议（供维护者选择）

1. **不建议做全量 `cpp/` 冻结**：它解决不了存量缺口，还会阻塞 C++ 宿主修复。
2. 建议采用 **B + C**：
   - 先加 C++/Python helper 接口合同门禁（从 `WindowHelper` 开始，逐步覆盖
     `ThemeManager`、`ConfigManager` 等 QML 直接调用的上下文对象）；
   - 新规则：QML 调用的 helper 表面必须三宿主同步，门禁强制。
3. 存量缺口按复现结果分级处理：
   - attachment 三项是用户可见的运行期错误（窗口外通知在 C++/Rust 宿主上抛
     TypeError），应优先补齐 C++ 实现，或让 QML 对缺失能力显式降级；
   - `devicePixelRatioAt` 已有守卫，属可接受的静默降级，可登记为平台差异；
   - `windowFollowerReservationsChanged` 由 QML 守卫连接，缺失时外侧通知不随占位
     重定位；已由维护者委托决定补齐到 C++（见上表）。
   修复由维护者决定；本材料不实施。

## 五、维护者决定

> **维护者委托决定（2026-12-11）：采用 B + C，不冻结 `cpp/`。**
>
> - **B**：新增 C++/Python/QML 三宿主接口合同门禁，首批只覆盖 `WindowHelper`
>   （`tests/tooling/test_window_helper_contract.py`：QML 中出现的每个
>   `WindowHelper.<method>(` 调用，必须在 Python `window_helper.py` 与 C++
>   `WindowHelper.h` 公开 slot 中都存在）；平台差异必须以显式 allowlist 登记并逐条
>   写明原因。本轮补齐 attachment 三项与 `devicePixelRatioAt` 后，allowlist 为空。
> - **C**：任何新增 QML 调用的 helper slot/信号，必须同一变更内同时落到 C++ 与
>   Python；由上述门禁强制执行。
> - `ThemeManager`、`ConfigManager` 等其余 QML 上下文对象后续分批纳入门禁，属后续
>   工作，不在本轮范围。
> - 同步规则只记录在本文件，不写入 `AGENTS.md`（后者由维护者维护）；执行由门禁保证。
> - **版本号**：本轮不升版本。C++ 宿主与 Rust 宿主都不进入 pip 包，pip 版本号不
>   代表这些 API；下次发版时按 `RELEASING.md` 在变更说明中列出“C++ 新增
>   `Window::onCurrentPageChanged`、WindowHelper 新增 attachment 系列方法”。
