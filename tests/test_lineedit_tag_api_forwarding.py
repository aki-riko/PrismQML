# coding: utf-8
# Copyright 2026 aki-riko
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是PrismQML的一部分，采用MIT许可证授权。
"""Regression test for LineEdit tag-mode API forwarding.

## 背景

`LineEditCore` 是门面，tag 模式的实际实现是 `TagLineEdit`（经
`_internal/LineEditVariants.qml` 加载）。历史上门面只转发了
`tags`/`suggestions`/`allowCustomTags` 与四个信号，**三个能力整层丢失**：

1. `showSearchButton` / `tagIcon` —— 两个属性根本没声明
2. `addTag` / `clearTags` / `clear` / `selectAll` / `undo` / `redo` /
   `copy` / `cut` / `paste` —— 九个方法不可达
3. `showAllSuggestions()` —— 只存在于内部 `keyboardController`，
   `TagLineEdit` 自己也没上提，业务侧无法实现「聚焦即展开全部候选」

本测试锁住这三组转发，防止后续重构再次丢失。
"""
from __future__ import annotations

import os
import sys
from pathlib import Path

import pytest
from PySide6.QtCore import QUrl
from PySide6.QtQml import QQmlApplicationEngine, QQmlExpression

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))

import prismqml  # noqa: F401  确保资源/导入路径生效
from prismqml import register_types
from prismqml.python.core.theme import ThemeManager


@pytest.fixture(scope="module")
def app(qapp):
    # Reuse the session QApplication 复用会话级 QApplication
    yield qapp


@pytest.fixture(scope="module")
def theme():
    # QML 里的 Enums 通过 ThemeManager 上下文属性取值；必须先实例化并
    # register_types，否则每个 Enums 绑定都会 ReferenceError。
    manager = ThemeManager()
    yield manager
    del manager


def _load_qml(app, source: str, name: str):
    engine = QQmlApplicationEngine()
    register_types(engine)
    engine.addImportPath(str(ROOT / "prismqml"))
    # Compile from memory under a virtual URL that is never written to disk. The scenes
    # only use module imports, so the URL just names the scene in QML warnings.
    # 以从不落盘的虚拟 URL 从内存编译。场景只用模块导入，URL 仅用于在 QML 告警中标识场景。
    scene_url = QUrl.fromLocalFile(str(ROOT / "tests" / f"{name}.qml"))
    engine.loadData(source.encode("utf-8"), scene_url)
    roots = engine.rootObjects()
    assert roots, "QML failed to load: " + source
    return engine, roots[0]


TAG_QML = """
import QtQuick
import PrismQML as Fluent

Fluent.LineEdit {
    id: picker
    objectName: "picker"
    inputType: Fluent.Enums.input.type_tag
    placeholderText: "search..."
    suggestions: ["alpha", "beta", "gamma"]
    allowCustomTags: false
    tags: ["alpha"]
}
"""


def _picker(app, theme):
    del theme  # 仅为确保 ThemeManager 先于引擎创建 Only to order ThemeManager first
    engine, root = _load_qml(app, TAG_QML, "lineedit_tag_api")
    # 引擎必须保持引用，否则对象可能被回收  Keep a reference to the engine
    # 根对象本身就是 LineEdit：objectName 在 QML 根对象上不一定可查，直接用它。
    assert root is not None, "QML 根对象为空"
    return engine, root


FORWARDED_METHODS = [
    "addTag",
    "clearTags",
    "showAllSuggestions",
    # Standard edit commands stay on InputCore; they must still be reachable.
    # 标准编辑命令沿用 InputCore，但仍必须可达。
    "clear",
    "selectAll",
    "undo",
    "redo",
    "copy",
    "cut",
    "paste",
]


@pytest.mark.parametrize("method", FORWARDED_METHODS)
def test_tag_methods_are_forwarded(app, theme, method):
    """标签方法 + 标准编辑命令都必须可从门面调用。"""
    _engine, picker = _picker(app, theme)
    meta = picker.metaObject()
    names = {
        meta.method(index).name().data().decode()
        for index in range(meta.methodCount())
    }
    assert method in names, f"LineEditCore 未转发方法 {method}()"


def test_standard_edit_commands_are_not_shadowed():
    """clear/selectAll/undo/redo/copy/cut/paste 不得在门面重新声明。

    这些命令属于 `InputCore`，由它经 `editActionTarget` 分发；两种模式都覆盖。
    在 `LineEditCore` 重新声明会遮蔽基类实现，普通模式下静默失效
    （实测 `clear()` 返回 false 且文本不变）。
    """
    path = (
        ROOT
        / "prismqml"
        / "PrismQML"
        / "controls"
        / "inputs"
        / "LineEdit"
        / "LineEditCore.qml"
    )
    source = path.read_text(encoding="utf-8")
    for command in (
        "clear",
        "selectAll",
        "undo",
        "redo",
        "copy",
        "cut",
        "paste",
    ):
        assert f"function {command}(" not in source, (
            f"LineEditCore 不得重新声明 {command}()：会遮蔽 InputCore 的分发实现"
        )


def test_normal_mode_edit_commands_still_work(app, theme):
    """行为验证：普通模式下 clear() 必须真的清空文本。

    这是遮蔽回归的真实用例 —— 只断言「方法存在」会漏掉「方法存在但静默失效」。
    门面重新声明 `clear()` 后它走了 tag 分支，普通模式返回 false 且文本不动。
    """
    del theme
    qml = """
    import QtQuick
    import PrismQML as Fluent

    Fluent.LineEdit {
        objectName: "le"
        text: "hello world"
    }
    """
    engine, root = _load_qml(app, qml, "lineedit_normal_clear")
    expression = QQmlExpression(engine.rootContext(), root, "clear()")
    result = expression.evaluate()
    value = result[0] if isinstance(result, tuple) else result
    assert value is True, f"普通模式 clear() 应返回 true，实际 {value!r}"
    assert root.property("text") == "", (
        f"普通模式 clear() 后 text 应为空，实际 {root.property('text')!r}"
    )


def test_show_search_button_property_forwarded(app, theme):
    """showSearchButton 必须有默认值且可写（原来完全不存在）。"""
    _engine, picker = _picker(app, theme)
    value = picker.property("showSearchButton")
    assert value is not None, "showSearchButton 未转发（读到 None）"
    assert isinstance(value, bool), f"showSearchButton 应为 bool，实际 {type(value)}"


def test_tag_icon_property_forwarded(app, theme):
    """tagIcon 必须有默认值（空串）且可写。"""
    _engine, picker = _picker(app, theme)
    value = picker.property("tagIcon")
    assert value is not None, "tagIcon 未转发（读到 None）"
    assert value == "", f"tagIcon 默认应为空串，实际 {value!r}"


def test_existing_forwards_still_work(app, theme):
    """既有转发不能被这次改动破坏。"""
    _engine, picker = _picker(app, theme)
    assert picker.property("tags") is not None
    assert picker.property("suggestions") is not None
    assert picker.property("allowCustomTags") is False


def test_tag_line_edit_declares_show_all_suggestions():
    """TagLineEdit 必须自己上提 showAllSuggestions（原来只在 keyboardController 上）。

    并且必须**返回布尔**：底层 `keyboardController.showAllSuggestions()` 没有
    return 语句，直接 `return` 它会得到 undefined，调用方无法判断是否生效。
    """
    path = ROOT / "prismqml" / "PrismQML" / "controls" / "inputs" / "LineEdit" / "TagLineEdit.qml"
    text = path.read_text(encoding="utf-8")
    assert "function showAllSuggestions()" in text, (
        "TagLineEdit 缺少 public showAllSuggestions()，"
        "LineEditCore 的转发会落到空处"
    )
    assert "keyboardController.showAllSuggestions()" in text
    # 必须有明确的 bool 返回，不能裸 return 无返回值的内部方法
    assert "return _filteredItems.length > 0" in text, (
        "showAllSuggestions 必须返回 bool；"
        "底层 keyboardController 方法没有 return，裸转发会得到 undefined"
    )


def test_show_all_suggestions_returns_true_when_suggestions_exist(app, theme):
    """行为验证：空输入时调用应真的展开全部候选并返回 true。

    这条是上一版遗漏的关键用例 —— 只断言「方法存在」会漏掉
    「方法存在但永远返回 undefined」这种假通过（2026-11-29 实测踩到）。
    """
    del theme
    qml = """
    import QtQuick
    import PrismQML as Fluent

    Fluent.LineEdit {
        id: picker
        objectName: "picker"
        inputType: Fluent.Enums.input.type_tag
        placeholderText: "search..."
        suggestions: ["alpha", "beta", "gamma", "delta"]
        allowCustomTags: false
        tags: []
    }
    """
    engine, root = _load_qml(app, qml, "lineedit_show_all")
    expression = QQmlExpression(engine.rootContext(), root, "showAllSuggestions()")
    result = expression.evaluate()
    value = result[0] if isinstance(result, tuple) else result
    assert value is True, (
        f"空输入下 showAllSuggestions() 应返回 true（表示有候选可展示），实际 {value!r}"
    )


def test_tag_add_and_clear_really_change_tags(app, theme):
    """行为验证：tag 模式下 addTag/clearTags 必须真的改动 tags。

    上一版只断言方法存在，漏掉了「存在但没接通」的假通过；这里用真实
    tags 列表的增删来锁定转发链路。
    """
    del theme
    qml = """
    import QtQuick
    import PrismQML as Fluent

    Fluent.LineEdit {
        objectName: "picker"
        inputType: Fluent.Enums.input.type_tag
        tags: ["alpha"]
        suggestions: ["alpha", "beta"]
    }
    """
    engine, root = _load_qml(app, qml, "lineedit_tag_mutate")

    def evaluate(expr):
        result = QQmlExpression(engine.rootContext(), root, expr).evaluate()
        return result[0] if isinstance(result, tuple) else result

    assert evaluate("tags.length") == 1
    assert evaluate("addTag('beta')") is True, "addTag 必须返回 true 并真的添加标签"
    assert evaluate("tags.length") == 2, "addTag 之后 tags 应增加"
    assert evaluate("clearTags()") is True, "clearTags 必须返回 true"
    assert evaluate("tags.length") == 0, "clearTags 之后 tags 应清空"


def test_variants_forwards_new_properties():
    """LineEditVariants 必须把两个新属性透给 TagLineEdit。"""
    path = (
        ROOT
        / "prismqml"
        / "PrismQML"
        / "controls"
        / "inputs"
        / "LineEdit"
        / "_internal"
        / "LineEditVariants.qml"
    )
    text = path.read_text(encoding="utf-8")
    assert "showSearchButton: variants.lineEditControl.showSearchButton" in text
    assert "tagIcon: variants.lineEditControl.tagIcon" in text


def test_size_helper_reads_its_own_loader_item():
    """LineEditSizeHelper 必须读自己的 loaderItem，不能写 host.loaderItem。

    `loaderItem` 是 helper 的 required property，`host`（LineEditCore）上
    **没有**这个属性，`host.loaderItem` 恒为 undefined —— 于是永远返回
    inputHeightCompact，多行标签停留在单行高度、溢出框外
    （2026-11-29 实测：tagsFlow 三行 108px，输入框仍 28px）。
    """
    path = (
        ROOT
        / "prismqml"
        / "PrismQML"
        / "controls"
        / "inputs"
        / "LineEdit"
        / "_internal"
        / "LineEditSizeHelper.qml"
    )
    text = path.read_text(encoding="utf-8")
    assert "var loaded = loaderItem" in text, (
        "必须读本对象的 loaderItem"
    )
    # 只检查代码行的误用，注释里说明历史是允许的
    code_lines = [
        line for line in text.splitlines()
        if not line.lstrip().startswith("//")
    ]
    code = "\n".join(code_lines)
    assert "host.loaderItem" not in code, (
        "host 上没有 loaderItem 属性，写 host.loaderItem 恒为 undefined"
    )


def test_tag_height_grows_with_wrapped_rows(app, theme):
    """行为验证：多行标签时输入框高度必须随之增高。

    窄框放 11 个中文标签必然换行，高度应显著高于单行（36px 左右）。
    修复前无论多少标签都恒为单行高度（2026-11-29 实测 28px）。
    """
    del theme
    qml = """
    import QtQuick
    import PrismQML as Fluent

    Item {
        width: 340
        height: 600

        Fluent.LineEdit {
            objectName: "probe"
            width: 300
            inputType: Fluent.Enums.input.type_tag
            suggestions: ["a", "b", "c"]
            allowCustomTags: false
            tags: ["大区", "门派", "等级", "宠物", "金钱", "侠行",
                   "侠行周", "资历", "通宝", "科举", "快照计时"]
        }
    }
    """
    engine, root = _load_qml(app, qml, "lineedit_height_grow")
    target = root.findChild(object, "probe")
    assert target is not None, "找不到被测 LineEdit"
    height = float(target.property("height"))

    # 单行高度是 36（inputHeight），2 行起应超过 60
    assert height > 60, (
        f"11 个中文标签在 300px 宽下必然换行，高度应显著高于单行 36px，实际 {height}"
    )


MANY_TAG_TEXTS = (
    "大区", "门派", "等级", "宠物", "金钱", "侠行",
    "侠行周", "资历", "通宝", "科举", "快照计时",
)
MANY_TAGS = "[" + ", ".join(f'"{text}"' for text in MANY_TAG_TEXTS) + "]"


def _tag_line_edit_qml(extra: str = "") -> str:
    return f"""
    import QtQuick
    import PrismQML as Fluent

    Item {{
        width: 520
        height: 500

        Fluent.LineEdit {{
            objectName: "probe"
            width: 300
            inputType: Fluent.Enums.input.type_tag
            suggestions: ["a"]
            allowCustomTags: false
            tags: {MANY_TAGS}
            {extra}
        }}
    }}
    """


def test_single_line_mode_keeps_one_row_height(app, theme):
    """singleLine 模式：标签不换行，高度固定为一行。

    与默认的多行模式（同样标签会增高到 120）形成对照。
    """
    del theme
    engine, root = _load_qml(app, _tag_line_edit_qml("singleLine: true"), "lineedit_single_row")
    target = root.findChild(object, "probe")
    assert target is not None

    height = float(target.property("height"))
    assert height < 60, (
        f"singleLine 应固定一行高度（<60），实际 {height}；"
        "若接近 120 说明仍在换行增高"
    )


def test_single_line_mode_exposes_scroll_api(app, theme):
    """singleLine 模式必须提供横向滚动 API 且能真正改变滚动位置。"""
    del theme
    engine, root = _load_qml(app, _tag_line_edit_qml("singleLine: true"), "lineedit_scroll_api")
    target = root.findChild(object, "probe")

    def call(expr):
        value = QQmlExpression(engine.rootContext(), target, expr).evaluate()
        return value[0] if isinstance(value, tuple) else value

    # 标签总宽远超 300，必然溢出
    assert call("editActionTarget._canScroll") is True, "内容应溢出，可滚动"

    # 滚到 100
    assert abs(float(call("editActionTarget.scrollTo(100)")) - 100.0) < 1.0
    assert abs(float(call("editActionTarget._smoothContentX")) - 100.0) < 1.0

    # 滚到末尾后应大于 100
    end = float(call("editActionTarget.scrollToEnd()"))
    assert end > 100.0, f"末尾位置应远大于 100，实际 {end}"

    # 回起点
    assert float(call("editActionTarget.scrollToStart()")) == 0.0
    assert float(call("editActionTarget._smoothContentX")) == 0.0


def test_multi_row_mode_has_no_forced_single_row():
    """多行模式（默认）不能被单行逻辑误伤：singleLine 默认必须是 false。"""
    path = (
        ROOT
        / "prismqml"
        / "PrismQML"
        / "controls"
        / "inputs"
        / "LineEdit"
        / "LineEditCore.qml"
    )
    text = path.read_text(encoding="utf-8")
    assert "property bool singleLine: false" in text, (
        "singleLine 必须默认 false，保证既有调用方行为不变"
    )


def test_variants_forwards_single_line():
    """LineEditVariants 必须把 singleLine 透给 TagLineEdit。"""
    path = (
        ROOT
        / "prismqml"
        / "PrismQML"
        / "controls"
        / "inputs"
        / "LineEdit"
        / "_internal"
        / "LineEditVariants.qml"
    )
    text = path.read_text(encoding="utf-8")
    assert "singleLine: variants.lineEditControl.singleLine" in text


def _visual_descendants(root):
    """Return every real visual child item below ``root`` 返回真实视觉子项。"""
    result = []
    pending = list(root.childItems())
    while pending:
        child = pending.pop()
        result.append(child)
        pending.extend(child.childItems())
    return result


def test_tag_row_builds_one_tree_in_each_mode(app, theme):
    """两种模式都必须只存在一棵标签树和一个输入框。

    单行模式最初是「新加一套 Flow/Repeater/TextInput，原树只设 visible: false」，
    而 visible: false 不销毁对象，于是视觉树里同时有两个 Repeater、两个
    TextInput，标签数量直接翻倍（2 个标签被数成 4 个）。这里同时约束两种模式，
    防止任何一侧再把委托堆回去。
    """
    del theme
    from PySide6.QtCore import QCoreApplication, QEvent

    for single_line in (False, True):
        label = "singleLine" if single_line else "multiRow"
        engine, root = _load_qml(
            app,
            _tag_line_edit_qml(f"singleLine: {str(single_line).lower()}"),
            f"lineedit_one_tree_{label}",
        )
        target = root.findChild(object, "probe")
        assert target is not None, f"{label}: 找不到被测 LineEdit"

        QCoreApplication.sendPostedEvents(None, QEvent.Type.DeferredDelete)
        QCoreApplication.processEvents()

        items = _visual_descendants(target)
        text_inputs = [
            item
            for item in items
            if item.metaObject().className().startswith("QQuickTextInput")
        ]
        tag_tokens = [
            item
            for item in items
            if item.metaObject().indexOfProperty("tokenIndex") >= 0
            and item.metaObject().indexOfProperty("text") >= 0
        ]

        assert len(text_inputs) == 1, (
            f"{label}: 视觉树里应恰好 1 个 TextInput，实际 {len(text_inputs)}；"
            "多出的输入框说明另一模式的编辑器没有被真正销毁"
        )
        assert len(tag_tokens) == len(MANY_TAG_TEXTS), (
            f"{label}: {len(MANY_TAG_TEXTS)} 个标签应生成 {len(MANY_TAG_TEXTS)} 个标签项，"
            f"实际 {len(tag_tokens)}；翻倍说明两套 Repeater 同时实例化了委托"
        )


