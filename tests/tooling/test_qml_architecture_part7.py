# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
"""Domain bucket 7/7 of the former test_qml_architecture.py."""
import pytest  # noqa: F401
from qml_architecture_shared import *
from qml_architecture_shared import (
    _source,
    _declaration_indent,
    _assert_modularized,
    _CHART_INTERNAL,
    _CHART_MATH,
    _PICKER_INTERNAL,
    _PICKER_HSV,
    _PICKER_DIALOG,
    _PICKER_DROPDOWN,
)

def test_viewport_detection_has_exactly_one_owner():
    """视口检测算法只允许 ViewportMixin 一处实现, 消费者只能委托。

    Skeleton, ProgressBarImpl and ProgressRingImpl each carried a line-for-line
    copy of the ancestor walk and the in-viewport arithmetic. They now delegate to
    ViewportMixin. This gate blocks a fourth copy from reappearing anywhere in the
    QML tree.
    """
    owner = "prismqml/PrismQML/controls/utils/ViewportMixin.qml"
    consumers = (
        "prismqml/PrismQML/controls/feedback/State/Skeleton.qml",
        "prismqml/PrismQML/controls/feedback/Progress/_internal/"
        "ProgressBarImpl.qml",
        "prismqml/PrismQML/controls/feedback/Progress/_internal/"
        "ProgressRingImpl.qml",
    )

    reimplementers = []
    for path in sorted(QML_ROOT.rglob("*.qml")):
        relative = path.relative_to(ROOT).as_posix()
        source = path.read_text(encoding="utf-8")
        if "function _updateViewport()" in source and relative != owner:
            reimplementers.append(relative)

    assert reimplementers == []

    owner_source = _source(owner).read_text(encoding="utf-8")
    assert "function _updateViewport()" in owner_source
    assert "function _findFlickable()" in owner_source

    for relative in consumers:
        source = _source(relative).read_text(encoding="utf-8")
        assert "ViewportMixin {" in source, relative
        assert "readonly property bool _isInViewport: viewport.isInViewport" in (
            source
        ), relative
        assert "function _findFlickable()" not in source, relative

def test_tree_traversal_has_exactly_one_owner():
    """树遍历算法只允许 ComboBoxTreeNodes.js 一处实现。

    ComboBoxTree and ComboBoxMultiTree each carried an identical node-id scheme,
    search-match rule and walk order, differing only in how a visible row is
    emitted. The walk now lives in one pure library that takes an emit callback.
    """
    owner_path = (
        QML_ROOT / "controls" / "inputs" / "ComboBox" / "_internal"
        / "ComboBoxTreeNodes.js"
    )
    assert owner_path.exists()
    owner_source = owner_path.read_text(encoding="utf-8")

    # Pure shared library, so it must not reach for QML objects.
    # 纯共享库，因此不得触碰 QML 对象。
    assert ".pragma library" in owner_source
    assert "function flatten(" in owner_source
    assert "function hasMatchingDescendants(" in owner_source
    assert "function collectExpandable(" in owner_source
    assert "function toggleExpanded(" in owner_source
    assert "control." not in owner_source
    assert "Qt." not in owner_source

    consumers = (
        "prismqml/PrismQML/controls/inputs/ComboBox/ComboBoxTree.qml",
        "prismqml/PrismQML/controls/inputs/ComboBox/ComboBoxMultiTree.qml",
    )
    for relative in consumers:
        source = _source(relative).read_text(encoding="utf-8")
        assert 'import "_internal/ComboBoxTreeNodes.js" as TreeNodes' in source, (
            relative
        )
        assert "TreeNodes.flatten(" in source, relative
        assert "function _flattenTree(" not in source, relative
        assert "function _hasMatchingDescendants(" not in source, relative

    # No third copy anywhere in the tree. 整棵树不得出现第三份副本。
    reimplementers = []
    for path in sorted(QML_ROOT.rglob("*.qml")):
        source = path.read_text(encoding="utf-8")
        if "function _hasMatchingDescendants(" in source:
            reimplementers.append(path.relative_to(ROOT).as_posix())

    assert reimplementers == []

def test_window_page_stack_has_exactly_one_owner():
    """页面栈与懒加载 overlay 只允许 WindowsPageStack.qml 一处实现。

    WindowsLeftNavigation, WindowsSplit and WindowsBarContent each carried the
    same StackedWidget bindings and overlay Loader lifecycle, differing only in
    the navigation id they read, whether the host may be null, and where the
    loading caption comes from. Those three are now parameters on one helper.
    """
    owner = QML_ROOT / "_internal" / "WindowsPageStack.qml"
    assert owner.exists()
    owner_source = owner.read_text(encoding="utf-8")

    for prop in (
        "required property var host",
        "required property bool navAnimationEnabled",
        "required property bool overlayActive",
        "required property string overlayText",
    ):
        assert prop in owner_source, prop

    # The activation budget is measured from collapse start and LazyLoadingHelper
    # subtracts the elapsed collapse from it, so a hardcoded budget lets any
    # collapse-duration change silently squeeze the loading indicator to the
    # timer floor. It must stay derived from coverDuration.
    # 激活预算从收紧开始计算, LazyLoadingHelper 会减去已花掉的收紧时长, 所以写死
    # 预算会让任何收紧时长改动把加载指示器静默压到定时器下限。必须由
    # coverDuration 推导。
    assert (
        "Enums.lazyLoadingTransitionMetrics.coverDuration\n"
        "              + Enums.lazyLoadingTransitionMetrics."
        "loaderActivationHeadroom" in owner_source
    )
    assert "lazyActivationDelay: root.navAnimationEnabled\n" in owner_source
    assert "? Enums.duration.dialog" not in owner_source
    assert "readonly property alias stackAlias: stack" in owner_source
    assert 'objectName: "loadingOverlayLoader"' in owner_source
    # The loading state machine stays in NavigationWindowLoading.js.
    # loading 状态机仍归 NavigationWindowLoading.js。
    assert "function start(" not in owner_source
    assert "function finish(" not in owner_source

    consumers = (
        "prismqml/PrismQML/_internal/WindowsLeftNavigation.qml",
        "prismqml/PrismQML/_internal/WindowsSplit.qml",
        "prismqml/PrismQML/_internal/WindowsBarContent.qml",
    )
    for relative in consumers:
        source = _source(relative).read_text(encoding="utf-8")
        assert "WindowsPageStack {" in source, relative
        assert "property alias stackAlias: pageStack.stackAlias" in source, relative
        # No third copy of the extracted view layer. 不得留下第三份视图层副本。
        assert 'objectName: "loadingOverlayLoader"' not in source, relative
        assert "StackedWidget {" not in source, relative

    # Nothing else in the tree may declare the overlay loader either.
    # 整棵树内不得有其他文件声明该 overlay loader。
    declarers = sorted(
        path.relative_to(ROOT).as_posix()
        for path in QML_ROOT.rglob("*.qml")
        if 'objectName: "loadingOverlayLoader"' in path.read_text(encoding="utf-8")
    )
    assert declarers == ["prismqml/PrismQML/_internal/WindowsPageStack.qml"]

def test_chart_math_owns_series_statistics():
    """average/findMinMaxIndices 只允许在 ChartMath.js 内实现一次。"""
    source = _CHART_MATH.read_text(encoding="utf-8")
    assert "function average(" in source
    assert "function findMinMaxIndices(" in source
    # Contract: pure maths only, no Canvas/QML/theme coupling. 契约: 只放纯算式。
    # Checked as code, not as prose — the comments above legitimately name these.
    # 按代码而非文字检查, 因为文件注释本身会提到这些词。
    for banned in ("ctx.", "import QtQuick", "Enums.colorPicker", "Enums.chart"):
        assert banned not in source, banned

def test_chart_series_statistics_have_no_second_implementation():
    """除 ChartMath.js 外, 任何 Chart 文件都不得自带这两个算法的循环实现。"""
    for path in sorted(_CHART_INTERNAL.rglob("*")):
        if not path.is_file() or path.suffix not in {".js", ".qml"}:
            continue
        if path == _CHART_MATH:
            continue
        source = path.read_text(encoding="utf-8")
        # The min/max scan and the series-sum loop are the two duplicated shapes.
        # Matched narrowly: XYMultiTooltip.qml legitimately sums one hovered point
        # across series, which is a different computation.
        # 精确匹配: XYMultiTooltip.qml 是对多系列同一悬停点求和, 属不同计算。
        assert "if (values[i] < values[minIdx])" not in source, path.name
        assert "if (values[index] < values[minIdx])" not in source, path.name
        assert "i < values.length; i++) sum += values[i]" not in source, path.name
        assert (
            "index < values.length; index++) sum += values[index]" not in source
        ), path.name

def test_color_picker_hsv_owns_conversion():
    """decompose/compose 只允许在 ColorPickerHsv.js 内实现一次, 且保持纯函数。"""
    source = _PICKER_HSV.read_text(encoding="utf-8")
    assert "function decompose(" in source
    assert "function compose(" in source
    # The hue floor must stay a caller-supplied parameter, never an Enums read
    # or a magic number here. 色相下限必须由调用方传入, 本文件不得读 Enums 或写魔数。
    assert "achromaticHue" in source
    assert "Enums." not in source
    for banned in ("import QtQuick", "signal ", "Component.onCompleted"):
        assert banned not in source, banned

def test_color_picker_consumers_delegate_hsv_conversion():
    """两处消费者都必须转发给 helper, 不得自带 HSV 读写。"""
    for path in (_PICKER_DIALOG, _PICKER_DROPDOWN):
        source = path.read_text(encoding="utf-8")
        assert 'import "ColorPickerHsv.js" as Hsv' in source, path.name
        assert "Hsv.decompose(" in source, path.name
        assert "Hsv.compose(" in source, path.name
        # No second copy of the state conversion. Presentation-only Qt.hsva calls
        # (spectrum GradientStop) are untouched on purpose.
        # 不得有第二份状态换算。呈现用的 Qt.hsva（色谱渐变）有意不动。
        assert "selectedColor = Qt.hsva(" not in source, path.name
        assert "selectedColor.hsvHue" not in source, path.name
        assert "selectedColor.hsvSaturation" not in source, path.name
        # The floor stays an Enums token at the call site, not a literal.
        assert "Enums.opacityLevel.invisible" in source, path.name

def test_color_picker_notification_and_alpha_asymmetry_preserved():
    """两处的通知契约与 alpha 回读差异是有意的, 门禁锁住不许被 helper 吞掉。"""
    dialog = _PICKER_DIALOG.read_text(encoding="utf-8")
    dropdown = _PICKER_DROPDOWN.read_text(encoding="utf-8")
    # Distinct signals. 各自的信号名。
    assert "colorUpdated(selectedColor)" in dialog
    assert "colorChanged(selectedColor)" in dropdown
    # Dialog reads alpha back into its own integer range; dropdown must not.
    # 对话框把 alpha 回读到自己的整数区间; 下拉不回读。
    assert "hsv.alpha" in dialog
    assert "hsv.alpha" not in dropdown

def test_tag_keyboard_suggestion_navigation_stays_in_private_script():
    entry = _source(
        "prismqml/PrismQML/controls/inputs/LineEdit/_internal/"
        "TagKeyboardController.qml"
    )
    helper = _source(
        "prismqml/PrismQML/controls/inputs/LineEdit/_internal/"
        "TagSuggestionKeyHandler.js"
    )
    source = entry.read_text(encoding="utf-8")
    helper_source = helper.read_text(encoding="utf-8")

    assert len(source.splitlines()) < 440
    assert helper.parent.name == "_internal"
    assert helper.suffix == ".js"
    assert len(helper_source.splitlines()) < 100
    assert ".pragma library" in helper_source
    assert 'import "TagSuggestionKeyHandler.js" as TagSuggestionKeyHandler' in source
    assert "TagSuggestionKeyHandler.handleToggle(keyboard, event)" in source
    assert "TagSuggestionKeyHandler.handleKey(keyboard, event)" in source
    for marker in (
        "function _handleSuggestionToggle(",
        "function _moveSuggestion(",
        "function _selectSuggestionBoundary(",
        "function _acceptSuggestion(",
        "function _handleSuggestionKey(",
    ):
        assert marker not in source
    assert "function handleToggle(controller, event)" in helper_source
    assert "function handleKey(controller, event)" in helper_source
    assert "Component {" not in source
    assert "property alias" not in source

def test_scroll_area_nested_hit_testing_stays_in_private_script():
    entry = _source(
        "prismqml/PrismQML/controls/containers/ScrollBar/ScrollAreaDefault.qml"
    )
    helper = _source(
        "prismqml/PrismQML/controls/containers/ScrollBar/_internal/"
        "ScrollAreaNestedResolver.js"
    )
    source = entry.read_text(encoding="utf-8")
    helper_source = helper.read_text(encoding="utf-8")

    assert len(source.splitlines()) < 430
    assert helper.parent.name == "_internal"
    assert helper.suffix == ".js"
    assert len(helper_source.splitlines()) < 100
    assert ".pragma library" in helper_source
    assert (
        'import "_internal/ScrollAreaNestedResolver.js" '
        "as ScrollAreaNestedResolver"
    ) in source
    assert "ScrollAreaNestedResolver.findScrollableChild(" in source
    assert "function _findScrollableChild(rootItem," in source
    assert "function _findScrollableChildOnAxis(" not in source
    assert "function findScrollableChild(control," in helper_source
    assert "function _findScrollableChildOnAxis(control," in helper_source
    for dispatch in (
        "control._supportsScrollAxis(",
        "control._scrollViewport(",
        "control._findScrollHelper(",
        "control._isAtScrollBoundary(",
    ):
        assert dispatch in helper_source
    assert "Component {" not in source


def test_bottom_sheet_keeps_surface_modularized():
    entry = _source(
        "prismqml/PrismQML/controls/containers/BottomSheet/BottomSheet.qml"
    )
    surface = _source(
        "prismqml/PrismQML/controls/containers/BottomSheet/_internal/"
        "BottomSheetSurface.qml"
    )
    source = entry.read_text(encoding="utf-8")
    surface_source = surface.read_text(encoding="utf-8")

    assert len(source.splitlines()) < 250
    assert surface.exists()
    assert len(surface_source.splitlines()) < 220
    assert "OverlayDialogCore {" in source
    assert 'import "_internal" as SheetInternal' in source
    assert "SheetInternal.BottomSheetSurface {" in source
    assert "sheetControl: control" in source
    assert "default property alias content: sheetSurface.content" in source
    assert "required property var sheetControl" in surface_source
    assert "default property alias content: contentItem.data" in surface_source
    assert "readonly property alias panel: panel" in surface_source
    for token in (
        "RectangularShadow {",
        "NeumorphicShadow {",
        "DragHandler {",
        "\n        id: panel\n",
        "\n            id: contentItem\n",
        "openSheets = ",
    ):
        assert token not in source

    stack = _source(
        "prismqml/PrismQML/controls/containers/BottomSheet/_internal/"
        "BottomSheetStack.qml"
    )
    stack_source = stack.read_text(encoding="utf-8")
    qmldir = _source(
        "prismqml/PrismQML/controls/containers/BottomSheet/_internal/qmldir"
    ).read_text(encoding="utf-8")
    assert len(stack_source.splitlines()) < 120
    assert "pragma Singleton" in stack_source
    assert "singleton BottomSheetStack BottomSheetStack.qml" in qmldir
    assert "SheetInternal.BottomSheetStack.push(control)" in source
    assert "SheetInternal.BottomSheetStack.remove(control)" in source

    internal = "prismqml/PrismQML/controls/containers/BottomSheet/_internal/"
    grabber = _source(internal + "BottomSheetGrabber.qml")
    grabber_source = grabber.read_text(encoding="utf-8")
    gesture = _source(internal + "BottomSheetGesture.js")
    gesture_source = gesture.read_text(encoding="utf-8")
    assert len(grabber_source.splitlines()) < 120
    assert len(gesture_source.splitlines()) < 80
    assert "BottomSheetGrabber BottomSheetGrabber.qml" in qmldir
    assert "required property var sheetControl" in grabber_source
    assert "DragHandler {" in grabber_source
    assert "BottomSheetGrabber {" in surface_source
    assert ".pragma library" in gesture_source
    # Gesture handling lives in the drag controller, not the entry
    # 手势处理归拖拽控制器所有，不在入口
    controller = _source(internal + "BottomSheetDragController.qml")
    controller_source = controller.read_text(encoding="utf-8")
    assert len(controller_source.splitlines()) < 120
    assert "BottomSheetDragController BottomSheetDragController.qml" in qmldir
    assert "required property var sheetControl" in controller_source
    assert 'import "BottomSheetGesture.js" as SheetGesture' in controller_source
    for call in ("SheetGesture.dragState(", "SheetGesture.releaseTarget(",
                 "SheetGesture.releaseDuration("):
        assert call in controller_source
        assert call not in source
    assert "SheetInternal.BottomSheetDragController {" in source
    # property var, not alias: with two aliases declared between the children,
    # onOpenedChanged never fired and no sheet entered the stack; property var in the
    # property section fixed it. The underlying cause was not pinned down.
    # 用 property var 而不是 alias：在子对象之间声明两个 alias 时 onOpenedChanged 从未
    # 触发，弹层进不了栈；改为属性区的 property var 后恢复。根本原因未查明。
    assert "readonly property var _drag: dragController" in source
    assert "property alias _drag" not in source
    assert "surface.sheetControl._drag.release(" in surface_source
    for token in ("function dragState(", "function releaseTarget(",
                  "function releaseDuration("):
        assert token in gesture_source
        assert token not in source
    assert "BottomSheetGesture.js" not in source

    # The drawn scrim follows the reveal; the base scrim only blocks input
    # 绘制的遮罩跟随显露进度；基类遮罩只拦截输入
    assert 'objectName: "bottomSheetScrim"' in surface_source
    assert "opacity: surface.sheetControl.revealProgress" in surface_source
    assert "maskColor: _skin.transparent" in source
    # Reveal duration and curve key off the Behavior target, not _isOpen
    # 显露动画的时长与曲线以 Behavior 目标值为准，不读 _isOpen
    assert "revealBehavior.targetValue > 0" in source

    # Keyboard and accessibility stay on the entry and the grabber
    # 键盘与无障碍由入口和手柄持有
    assert "Keys.onEscapePressed" in source
    assert "Enums.accessibility.role_dialog" in source
    assert "function topOf(host, sheets)" in stack_source
    assert "Enums.accessibility.role_button" in grabber_source
    assert 'Translator.tr("sheet_grabber")' in grabber_source
    assert "Accessible.onPressAction" in grabber_source


def test_viewport_loader_defers_creation_until_layout_settles():
    source = _source(
        "prismqml/PrismQML/controls/utils/ViewportLoader.qml"
    ).read_text(encoding="utf-8")

    assert len(source.splitlines()) < 200
    assert "default property Component sourceComponent" in source
    assert "readonly property bool created: loader.status === Loader.Ready" in source
    assert "function create()" in source
    # Positions are read only after a settle tick, never straight from onCompleted:
    # mid-layout every slot sits near the top and would all be created.
    # 位置只在稳定一拍后读取，不在 onCompleted 里直接判定：布局中途所有槽位都挤在顶部。
    assert "Component.onCompleted: settleTimer.restart()" in source
    # First-view slots are created in one in-order pass with an immediate polish,
    # never one per frame. 首屏槽位一次顺序遍历并立即 polish 创建，不是每帧一个。
    assert "function _createNearSiblings()" in source
    assert "host.ensurePolished()" in source
    assert "_settling" not in source
    # Created content is never unloaded, so its state survives scrolling back.
    # 已创建内容不会卸载，滚回时状态保留。
    assert "active: control._requested" in source
    assert "_requested = false" not in source
    # Must not reuse ViewportCulling: its inViewport starts true before evaluating.
    # 不得复用 ViewportCulling：其 inViewport 在判定前即为 true。
    assert "ViewportCulling {" not in source
    assert "viewportLoaderPlaceholderHeight" in source


def test_content_frame_leading_inset_stays_gated_and_single_sourced():
    """页面左侧背板让位：协议名单一来源、只在云母透明时生效、内容区不随表面移动。

    A page declares ``prismqmlLeadingBackdropInset`` so Mica can show behind its
    in-page rail. Reading the declaration lives in PageBackdropInset.js only;
    the window gates it on ``_micaTransparent`` so pages and skins without Mica
    keep the old geometry; ContentFrame moves only its surface layers.
    """
    script = _source("prismqml/PrismQML/_internal/PageBackdropInset.js").read_text(
        encoding="utf-8"
    )
    assert ".pragma library" in script
    assert 'var PROPERTY = "prismqmlLeadingBackdropInset"' in script
    assert "isFinite(value) && value > 0" in script

    core = _source("prismqml/PrismQML/NavigationWindowCore.qml").read_text(
        encoding="utf-8"
    )
    assert 'import "_internal/PageBackdropInset.js" as PageBackdropInset' in core
    assert "property bool _contentLeadingInsetSupported: false" in core
    assert (
        "readonly property real contentLeadingInset: "
        "_micaTransparent && _contentLeadingInsetSupported" in core
    )

    frame = _source("prismqml/PrismQML/_internal/ContentFrame.qml").read_text(
        encoding="utf-8"
    )
    assert "property real leadingInset: 0" in frame
    assert frame.count("anchors.leftMargin: root._leadingInset") == 2
    assert 'objectName: "contentFrameBackground"' in frame
    assert 'objectName: "contentFrameBorder"' in frame
    assert "patternOriginX: root.paperOriginX + root._leadingInset" in frame
    # A stepped-aside surface leaves the frame's own left edge unowned, so the
    # outline must redraw it: the seam plus a rounded top corner. The bottom stays
    # square, so the seam runs all the way to the bottom edge -- stopping one
    # radius short would leave a notch there.
    # 表面让位后内容框自身的左边无人认领, 轮廓必须重画: 竖线加圆角顶角。底端保持
    # 直角, 因此竖线一直画到底边; 若提前一个半径停下, 底边就会留缺口。
    assert 'objectName: "contentFrameLeadingOutline"' in frame
    assert 'objectName: "contentFrameLeadingCap"' in frame
    assert "ctx.arc(r, r, r - off, Math.PI, Math.PI * 1.5)" in frame
    # The bottom-left arc must be gone. 左下圆弧必须已移除。
    assert "ctx.arc(r, h - r, r - off, Math.PI * 0.5, Math.PI)" not in frame

    bar = _source("prismqml/PrismQML/_internal/WindowsBar.qml").read_text(
        encoding="utf-8"
    )
    assert "_contentLeadingInsetSupported:" in bar
    assert "PlatformInfo.isCompact" in bar
    split = _source("prismqml/PrismQML/_internal/WindowsSplit.qml").read_text(
        encoding="utf-8"
    )
    assert "_contentLeadingInsetSupported: true" in split
    assert "leadingInset: window.contentLeadingInset" in split
    bar_content = _source(
        "prismqml/PrismQML/_internal/WindowsBarContent.qml"
    ).read_text(encoding="utf-8")
    assert "root.hostWindow.contentLeadingInset" in bar_content

    host = _source("prismqml/PrismQML/_internal/AsyncQmlPageHost.qml").read_text(
        encoding="utf-8"
    )
    assert "readonly property real prismqmlLeadingBackdropInset: pageReady" in host

    # Nobody else may read the declaration directly. 其他文件不得直接读取该声明。
    readers = sorted(
        path.relative_to(ROOT).as_posix()
        for path in QML_ROOT.rglob("*")
        if path.suffix in (".qml", ".js")
        and "prismqmlLeadingBackdropInset" in path.read_text(encoding="utf-8")
    )
    assert readers == [
        "prismqml/PrismQML/_internal/AsyncQmlPageHost.qml",
        "prismqml/PrismQML/_internal/PageBackdropInset.js",
    ]
