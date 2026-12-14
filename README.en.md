# PrismQML

[简体中文](./README.md) | **English**

> **One QML component set, multiple design languages — switchable at runtime.**
> PrismQML is a **multi-skin UI engine** built on PySide6 + QML: the same components render as **Fluent Design**, **Neobrutalism**, **Vintage Ticket**, or **Neumorphism**, switched live, with 120fps+ smooth animations.

![PrismQML four-skin component render comparison](docs/images/prismqml-skins.png)

- **Install**: `pip install prismqml`
- **Documentation**: [aki-riko.github.io/PrismQML](https://aki-riko.github.io/PrismQML/en/)
- **Use it for**: modern Python + QML desktop apps that need reusable controls, theme tokens, runtime skin switching, and cross-platform window utilities.

```python
from prismqml import setSkin, Skin
setSkin(Skin.NEOBRUTALISM)   # switch the whole app's design language in one line
```

## ✨ Features

- **🎨 Multi-skin engine**: same components, `setSkin()` switches Fluent Design / Neobrutalism / Vintage Ticket / Neumorphism, all with light/dark
- **🧩 Token-driven architecture**: colors, geometry, shadows all via tokens — new skins drop in with **near-zero component changes**
- **⚡ Pure QML rendering**: no frame-rate cap, 120fps+ smooth animations
- **🐍 PySide6-native**: business logic stays on the Python side; application UI code does not need C++
- **📦 180+ QML types**: buttons / inputs / cards / dialogs / tables / charts / navigation and more
- **💾 Config system**: JSON persistence + atomic writes + QML Property bridging
- **🔄 Reactive state**: fine-grained Store state management with watch / batch modes
- **🪟 Window management**: multiple layouts + lazy loading + Mica effect + system tray
- **🌍 Cross-platform**: Windows, macOS, Linux

## 📦 Installation

```bash
pip install prismqml
```

> Note: the PyPI package name and import name are both `prismqml`.
> Runtime requirements: Python 3.9+ and PySide6 6.9+ (Qt 6.9+).
> Windows hosts select D3D11 before the first `QQuickWindow`; macOS and Linux
> retain Qt's platform-default graphics backend.

Development install:

```bash
git clone https://github.com/aki-riko/PrismQML.git
cd PrismQML
pip install -e ".[dev]"
```

## 🚀 Quick Start

```python
from prismqml import App, WindowType

app = App()
window = app.create_window(WindowType.BAR)
window.setWindowTitle("My App")
window.resize(1200, 800)

window.show()
app.exec()
```

Add application page classes, factories, or instances with
`window.addPage(PageClass, icon, title)`. Use `AsyncQmlPage` for asynchronously
incubated QML pages.

## 🏗️ Architecture

```
prismqml/
├── PrismQML/              # QML components (module name: PrismQML)
│   ├── controls/           # UI controls
│   ├── _internal/          # internal window implementation
│   └── PrismEnums/        # enums & constants
└── python/                 # Python modules
    ├── config/             # configuration management
    ├── core/               # core engine (theme/logging/icons/shadow)
    ├── runtime/            # runtime composition (registration/appearance persistence)
    ├── window/             # window management (lazy load/Mica/tray)
    ├── state/              # reactive state store
    ├── providers/          # feature providers (SVG/QR code/color picker)
    └── models/             # data models (high-performance tables)
```

## 📐 Window Types

| Type | Value | Description |
|------|-------|-------------|
| `WindowType.BAR` | 1 | Compact side navigation (default) |
| `WindowType.SPLIT` | 0 | Expandable side navigation |
| `WindowType.LEFT_NAVIGATION` | 2 | Expanded left navigation (WinUI Left) |

```python
from prismqml import App, WindowType

app = App()

# Compact side navigation (default)
window = app.create_window(WindowType.BAR)

# Expandable side navigation
window = app.create_window(WindowType.SPLIT)
```

## 🎨 Skin System

The skin controls the design language while the theme controls light/dark;
the two dimensions are independent.

```python
from prismqml import setSkin, Skin

setSkin(Skin.FLUENT)          # Fluent Design
setSkin(Skin.NEOBRUTALISM)    # Neobrutalism
setSkin(Skin.VINTAGE_TICKET)  # Vintage Ticket
setSkin(Skin.NEUMORPHISM)     # Neumorphism
```

### Local skin scopes

Keep the application globally Fluent while applying another design language to
one subtree. `SkinScope` never calls `setSkin()` and never changes the user's
saved appearance:

```qml
import PrismQML as Fluent

Fluent.SkinScope {
    skin: "vintage_ticket"

    Fluent.Card {
        Fluent.Button { text: "Copy invite" }
    }
}
```

`SkinScope` inherits the global light/dark state and base accent. An empty
`skin` follows the nearest parent scope. Cards, buttons, labels, separators,
ticket paper, dialogs, and popups inherit automatically. A popup declared
outside the scope can receive `skinContext: scope.context` explicitly.

## 🌗 Theme System

### Switching themes

```python
from prismqml import setTheme, Theme

setTheme(Theme.LIGHT)   # light
setTheme(Theme.DARK)    # dark
setTheme(Theme.AUTO)    # follow system
```

### Custom accent color

```python
from prismqml import setAccentColor, getAccentColor

setAccentColor("#0078d4")
print(getAccentColor())  # "#0078d4"
```

### Using in QML

```qml
import PrismQML as Fluent

// Primary button (style_primary automatically uses the global accent color)
Fluent.Button {
    text: "OK"
    style: Fluent.Enums.button.style_primary
}

// Access every theme token through Enums
Rectangle {
    color: Fluent.Enums.accentColor
}
```

> `ComboBox` and `Slider` are registered by the top-level `PrismQML` module. After
> `import PrismQML as Fluent`, use `Fluent.ComboBox` / `Fluent.Slider` directly;
> do not import QtQuick.Controls or internal directories.

## ⚙️ Config System

The config system uses a five-layer architecture: `Validator` → `SettingEntry` → `SettingsCore` → `AppConfig` → `ConfigManager`

- **JSON persistence**: stored at `~/.prismqml/app.json` by default
- **Atomic writes**: write to a temp file then replace, preventing data loss on power failure
- **QML bridging**: exposed as QML Properties via the `ConfigManager` singleton

```python
from prismqml.python.config import AppConfig, getConfigManager

# Read config values
config = getConfigManager()
print(config.lazyLoading)   # True
print(config.dpiScale)      # 0 (follow system)

# Update config (auto-saved to JSON)
config.setDpiScale(150)
```

### Custom config items

```python
from typing import ClassVar
from prismqml.python.config import (
    SettingsCore, SettingEntry, EnumEntry,
    Validator,
)


class MyAppConfig(SettingsCore):
    auto_save: ClassVar[SettingEntry] = SettingEntry(
        group="Editor", name="AutoSave",
        default=True, validator=Validator.boolean(),
    )
    font_size: ClassVar[EnumEntry] = EnumEntry(
        group="Editor", name="FontSize",
        default=14,
        validator=Validator.choice([12, 14, 16, 18, 20, 24]),
    )
```

## 📊 State Management

`Store` provides reactive state storage with fine-grained watch and batch updates:

```python
from prismqml import Store

class AppStore(Store):
    def __init__(self):
        super().__init__("app")
        self.define("user", None)
        self.define("count", 0)

store = AppStore()

# Watch changes
store.watch("count", lambda new, old: print(f"{old} → {new}"))

# Set a value
store.set("count", 1)     # prints: 0 → 1

# Batch updates (notifications coalesced)
with store.batch():
    store.set("count", 10)
    store.set("user", "Alice")
# Notified once on exiting the with block

# Dict-style syntax
store["count"] = 20
print(store["count"])      # 20
```

## 🔔 System Tray

```python
from prismqml import SystemTrayIcon, Icon

tray = SystemTrayIcon(icon="AppIcon.png", toolTip="My App")
tray.addAction(text="Show", icon="Visibility", triggered=window.show)
tray.addSeparator()
tray.addAction(text="Quit", icon="Power", triggered=app.quit)
tray.show()
```

## 🧩 UI Components

### Controls
Button · Card · CheckBox · ToggleSwitch · LineEdit · ComboBox · Slider · ProgressBar · SpinBox · TableView · ListView · TreeView

### Navigation
NavigationBar · NavigationView · Pivot · Breadcrumb · Windows

### Effects
Shadow · ShadowedRectangle · ColorOverlay · GaussianBlur

> See the [online component documentation](https://aki-riko.github.io/PrismQML/en/components/)
> for the full list. `ComboBox` and `Slider` are registered by the top-level
> `PrismQML` module; use `Fluent.ComboBox` / `Fluent.Slider` after importing the alias.

## 🧰 Development artifacts

Local build outputs and caches are now kept under the repository root `.artifacts/`, grouped by purpose:

- `.artifacts/cpp/`: CMake desktop, Android, and iOS build trees
- `.artifacts/python/`: Python builds, distributions, pytest cache, and bytecode cache
- `.artifacts/rust/`: Cargo target directory
- `.artifacts/docs/`: MkDocs site

Historical scattered directories were moved under each category's `legacy/` folder and are not used as new build entry points. Set `PRISM_ARTIFACT_ROOT` to place artifacts outside the repository; C++ scripts also support `PRISM_DESKTOP_BUILD_DIR` and `PRISM_ANDROID_BUILD_DIR` for per-build overrides.

## 🧪 Testing

```bash
python scripts/test_process.py --qt-platform offscreen --timeout 480 -- python -m pytest
python scripts/test_process.py --qt-platform offscreen --timeout 180 -- python -X utf8 tests/qml/probe_all_components.py
```

The pytest and QML-probe commands above force `offscreen`. On Windows, the runner places the complete test process tree in a private desktop and a kill-on-close Job Object, so test UI cannot appear on the interactive desktop; it polls for persistent visible Job windows, fails with 126 when one is detected, and waits for all descendants to exit. Native Mica CTest deliberately uses the `windows` platform. Do not bypass the runner for automated tests. Individually executed manual window-test scripts may still show UI. See [`cpp/README.md`](cpp/README.md#运行测试) for the native Windows Mica/CTest behavior.

## 📄 License

PrismQML is licensed under the [MIT License](./LICENSE).

Copyright © 2026 aki-riko.

## 🙏 Credits

- Design inspired by the Microsoft Fluent Design System.
- Icons from [Microsoft Fluent UI System Icons](https://github.com/microsoft/fluentui-system-icons) (MIT License).
