# 三宿主漂移与 cpp/ 冻结决策材料

> 状态：待维护者决策。本文只整理事实、方案与代价，不替维护者拍板。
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
| `registerWindowAttachment` / `unregisterWindowAttachment` | 有 | **无** |
| `windowAttachmentGeometry` | 有 | **无** |
| `devicePixelRatioAt` | 有 | **无** |
| `windowFollowerReservationsChanged` 信号 | 有 | **无** |

证据：
- Python 方法表：`prismqml/python/core/window_helper.py:140-565`；
- C++ slot 表：`cpp/include/prism/WindowHelper.h:24-44`；
- QML 侧调用点可通过 `grep -rn "WindowHelper\." prismqml/PrismQML` 枚举。

这类缺失不会让 QML 报错，因为共享 QML 普遍使用
`typeof WindowHelper.xxx === "function"` 做能力探测；缺失时静默降级，缺陷只在
特定宿主上以行为差异（层级、跟随、像素比）或关闭期告警的形式暴露。

## 二、漂移的成因

1. 三套宿主各自实现同一组 QML 上下文对象/helper，没有共享接口源。
2. QML 的能力探测（`typeof ... === "function"`）把“缺失”变成静默降级，CI 的
   QML 合同测试通常只验证 Python 宿主。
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
3. 存量缺口（`registerWindowAttachment` / `windowAttachmentGeometry` /
   `devicePixelRatioAt` / 跟随预留变更信号）按实际使用面评估：若 QML 只在
   Python 宿主用到，应在 C++/Rust 侧明确降级并在文档登记；若跨宿主共用，则补齐
   C++ 实现。

## 五、需要维护者决定的事项

1. 是否冻结 `cpp/` 新特性（A）、只加门禁（B）、或采用同步政策（C/B+C）。
2. 若选择 B/C：首批纳入合同门禁的上下文对象范围。
3. 存量 WindowHelper 缺口是补齐 C++ 还是登记为平台差异。
