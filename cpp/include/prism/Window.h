// coding: utf-8
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// PrismQML C++ 宿主 - Window 门面 (镜像 Python window/window_core.py + _page_manager.py)
#pragma once

#include <QString>
#include <QList>
#include <QHash>
#include <QObject>
#include <functional>
#include <memory>
#include <vector>

class QQmlEngine;
class QQmlComponent;
class QQmlIncubator;
class QObject;
class QQuickItem;
class QQuickCloseEvent;
class QTimer;
class QUrl;

// Defined by the splash-semantics contract test; see the friend below.
// 由启动画面语义契约测试定义；见下方友元声明。
struct SplashProbeAccess;

namespace prism {

class Window;

// NavBridge - 中转 QML currentPageChanged 信号到 Window (QML 信号无 C++ PMF, 需 slot)
class NavBridge : public QObject {
    Q_OBJECT
public:
    NavBridge(Window *owner, QObject *parent) : QObject(parent), m_owner(owner) {}
    // The Window this bridge forwards to; null once ~Window has run.
    // 本桥接转发的目标 Window; ~Window 执行后为空。
    Window *owner() const { return m_owner; }
    // Called by ~Window. The bridge is a child of the root window, which lives on
    // until its deferred delete runs, so every slot and every timer that uses the
    // bridge as context must stop reaching the Window from here on.
    // 由 ~Window 调用。桥接是根窗口的子对象, 根窗口要等延迟删除执行才释放, 因此从这里
    // 开始, 所有槽函数和以桥接为上下文的定时器都不得再访问该 Window。
    void detachOwner() { m_owner = nullptr; }
public slots:
    void onChanged(int index);
    void onBottomItemClicked(int index);  // 底部导航项点击(含纯功能项) -> 用户回调
    void onCaptionActionTriggered();  // 通用标题栏动作 -> 用户回调
    void onClosing(QQuickCloseEvent *event);  // 原生关闭请求 -> goBack / 用户回调 / 放行
    void onCloseRequested();  // QML requestClose() -> 用户回调 (无原生关闭事件)
private:
    Window *m_owner;
};

// WindowCloseEvent - 可取消的关闭事件 (镜像 Python window_core.py WindowCloseEvent)
//
// 默认接受关闭; 宿主可 ignore() 取消这次关闭让窗口继续存活。requestHideOnClose()
// 声明这次已接受的关闭要「带动画隐藏而非销毁」(收进托盘): 关闭动画照播, 收尾时
// 隐藏窗口并复位关闭状态, 之后仍可再次 show/close。
//
// 与 Python 的差异(有意, 不改既有行为):
//   Python 的 closeEvent 写回 closeRequestAccepted 是同步的, 因此宿主可以在
//   closeEvent 返回「之后」再改 accepted; C++ 侧写回紧随 closeEvent 返回执行,
//   故取消关闭必须在 closeEvent 内直接调用 ignore()。
class WindowCloseEvent {
public:
    WindowCloseEvent() = default;

    bool isAccepted() const { return m_accepted; }
    // 仅当事件已被接受时生效: 被取消的关闭不会隐藏窗口。
    bool hideOnCloseRequested() const { return m_accepted && m_hideOnClose; }

    void accept() { m_accepted = true; }
    void ignore() { m_accepted = false; }
    void requestHideOnClose();

private:
    bool m_accepted = true;
    bool m_hideOnClose = false;
};

// WindowType - 窗口类型枚举 (值对齐 Python WindowType IntEnum)
enum class WindowType { Split = 0, Bar = 1, LeftNavigation = 2 };

// NavPosition - 导航项位置 (镜像 Python addPage position 参数)
enum class NavPosition { Top, Bottom };

// Window - 窗口门面 (镜像 Python Window/WindowCore)
// 用字符串拼 QML 加载 Windows* 顶层窗口, addPage 注入导航项 + page_N 容器,
// 监听 currentPageChanged 懒加载页面 QML 组件并挂入对应容器。
class Window {
public:
    Window(QQmlEngine *engine, const QString &importPath, WindowType type);
    ~Window();

    void setWindowTitle(const QString &title);
    void setTranslatedWindowTitle(const QString &translationKey);
    // setWindowIcon - 设置标题栏 app 图标 (镜像 Python windowIcon 属性)
    // iconUrl: 图标路径(qrc:/file:/磁盘路径或图标名); colored: true=彩色图标跳过着色叠加。
    void setWindowIcon(const QString &iconUrl, bool colored = true);
    // setCaptionAction - 配置系统按钮左侧的通用标题栏动作。
    // 引擎只负责位置与样式，动作语义由宿主通过回调决定；icon 为空时隐藏。
    void setCaptionAction(const QString &icon, const QString &toolTip = QString(),
                          bool enabled = true, bool visible = true);
    void clearCaptionAction();
    void resize(int width, int height);

    // addPage - 添加页面 (镜像 Python addPage)
    // pageQmlUrl: 页面 QML 文件路径(本地路径或 qrc/file url); 空则为纯功能导航项。
    // selectable: false=纯功能项(点击只触发回调不切页, 如底部 User 头像)。
    // visible: false=保留页面索引但不在导航呈现层显示。
    // parentText: 父分组头的文本(addGroup 的 text 或 addTranslatedGroup 的 key);
    //   空=顶层项。子项就地展开在父项之下, 分组只影响呈现层。
    // Returns the page index, the value navigateTo() and onBottomItemClicked use:
    // top pages are 0..N-1 counting page rows only (group headers skipped);
    // bottom pages continue after all top pages. -1 if called after show().
    // 返回页面索引, 即 navigateTo() 与 onBottomItemClicked 使用的同一坐标: 顶部页面只按
    // 携带页面的行编为 0..N-1(跳过分组头); 底部页面接在全部顶部页面之后。
    // show() 之后调用返回 -1。必须在 show() 之前调用。
    int addPage(const QString &pageQmlUrl, const QString &icon,
                const QString &text, NavPosition position = NavPosition::Top,
                bool selectable = true, bool visible = true,
                const QString &parentText = QString());
    int addTranslatedPage(const QString &pageQmlUrl, const QString &icon,
                          const QString &translationKey,
                          NavPosition position = NavPosition::Top,
                          bool selectable = true, bool visible = true,
                          const QString &parentText = QString());
    // addGroup - Add a page-less top group header. 添加不占页面槽位的顶部分组头。
    // The header renders as an expandable row and click only toggles it: page
    // indices are allocated to page-bearing rows only, so inserting a header
    // never renumbers an existing page. Always returns -1 because a header owns
    // no page index. Bottom groups are not supported: NavPosition::Bottom logs a
    // warning and adds nothing.
    // 分组头渲染成可展开的行, 点击只切换它: 页面索引只分配给携带页面的行, 因此插入
    // 表头不会让任何既有页面重新编号。分组头不持有页面索引, 故恒返回 -1。不支持底部
    // 分组: 传 NavPosition::Bottom 只输出警告, 不添加任何行。
    int addGroup(const QString &text, const QString &icon = QString(),
                 NavPosition position = NavPosition::Top, bool visible = true);
    // addTranslatedGroup - Top group header whose text is a Translator key.
    // Children name it by the same key in parentText. Always returns -1.
    // 文本为翻译 key 的顶部分组头; 子项在 parentText 中用同一 key 指向它。恒返回 -1。
    int addTranslatedGroup(const QString &translationKey,
                           const QString &icon = QString(), bool visible = true);

    // setSplash - 配置启动画面 (镜像 Python setSplash)。show() 前调用。
    // 默认开启, icon/title 空则回退 windowIcon/windowTitle。enabled=false 禁用。
    // 无条件覆盖三项：传入的空串会把此前配好的值清掉。要"只改开关"或"空串保留
    // 原值"请用下方 setSplashEnabled / showSplash，它们与 Python 同名同义。
    void setSplash(bool enabled, const QString &icon = QString(),
                   const QString &title = QString(), const QString &subtitle = QString());
    void setTranslatedSplash(bool enabled, const QString &icon = QString(),
                             const QString &titleKey = QString(),
                             const QString &subtitleKey = QString());

    // setSplashEnabled - 只切换启动画面开关，不动已记录的 icon/title/subtitle。
    // 镜像 Python 的 setSplashEnabled（window_core.py）。show() 前调用。
    // setSplashEnabled - toggles only the switch, leaving the recorded
    // icon/title/subtitle untouched. Mirrors Python's setSplashEnabled
    // (window_core.py). Call before show().
    void setSplashEnabled(bool enabled);

    // showSplash - 配置 icon/title/subtitle 并确保开启，三项分别只在非空时覆盖，
    // 因此 showSplash("", "新标题", "") 只改标题。镜像 Python 的 showSplash
    // （window_core.py 的真值检查）。show() 前调用。
    // showSplash - configures icon/title/subtitle and ensures the surface is on;
    // each argument overrides its recorded value only when non-empty, so
    // showSplash("", "New title", "") changes just the title. Mirrors Python's
    // showSplash truthiness checks (window_core.py). Call before show().
    void showSplash(const QString &icon = QString(), const QString &title = QString(),
                    const QString &subtitle = QString());

    // onBottomItemClicked - 底部导航项点击回调 (镜像 QML bottomItemClicked 信号)。
    // 纯功能项(selectable=false, 如 User 头像)点击时触发, 参数为该项的索引;
    // 可选页面项点击也会触发(切页由框架处理, 回调用于额外响应)。
    void onBottomItemClicked(std::function<void(int)> cb);
    // onCaptionActionTriggered - 通用标题栏动作点击回调。
    void onCaptionActionTriggered(std::function<void()> cb);
    // onCurrentPageChanged - 当前页变化回调 (镜像 Python currentIndexChanged = Signal(int))。
    // 导航点击、返回弹栈、编程式 navigateTo() 均会触发, 参数为新页面索引;
    // 对齐 Python 的 setCurrentIndex() -> _request_page_navigation -> currentIndexChanged。
    // 编程式切换与 QML currentPageChanged 路径不会重复触发。
    // Mirrors Python's `currentIndexChanged = Signal(int)`: navigation clicks,
    // history pops and programmatic navigateTo() all fire with the new index,
    // matching Python's setCurrentIndex() -> _request_page_navigation ->
    // currentIndexChanged. Programmatic navigation and the QML
    // currentPageChanged path never dispatch twice.
    void onCurrentPageChanged(std::function<void(int)> cb);
    // onClosing - 关闭请求回调 (镜像 Python WindowCore.closeEvent)。
    // 用户点关闭按钮、系统关闭或 QML requestClose() 送达时触发, 此时窗口尚未开始
    // 收尾: 调用 event.ignore() 可取消关闭并让窗口继续存活; 调用
    // event.requestHideOnClose() 可让这次已接受的关闭以「带动画隐藏」收尾
    // (收进托盘), 窗口之后仍可再次显示与关闭。未设置回调时保持既有行为(直接关闭)。
    void onClosing(std::function<void(WindowCloseEvent &)> cb);

    void show();
    void navigateTo(int index);

    // goBack - 返回导航历史上一页 (移动端返回键惯例)。
    // 返回 true=已弹栈到上一页; false=历史栈空(调用方应退出 App)。
    // When the shell keeps its own history (WindowType::Split exposes pageHistory
    // behind its return button), these three use that history, so the return
    // button, goBack() and the mobile back key pop one stack.
    // 外壳自带历史时(WindowType::Split 返回按钮背后的 pageHistory), 这三个方法改用该
    // 历史, 返回按钮、goBack() 与移动端返回键弹的是同一个栈。
    bool goBack();
    bool canGoBack() const;
    bool hasPreviousPage() const;

    QObject *rootObject() const { return m_root; }
    bool isValid() const { return m_root != nullptr; }

    // ensurePageVisible - 确保该索引的页面已创建并挂进它的 page_N 容器。
    // 公开的 createPage / hasPage 门面: 供无 Python 侧 PageManager 的宿主
    // (Rust/C++ 直连) 在导航之外主动建页, 例如低优先级排队建页。已创建时为
    // 幂等空操作; 窗口未构建或该行不携带页面时返回 false。
    // Public ensurePage/hasPage facade: hosts without the Python-side
    // PageManager (the Rust host calling straight into this library) create a
    // page outside of navigation through it — low-priority queued creation,
    // for example. Idempotent once created; false while the window is not
    // built yet or the row holds no page.
    bool ensurePageVisible(int index);
    // hasPage - 该索引的页面实例是否已创建。索引越界或该行不携带页面时为 false。
    // Whether a page instance already exists for this slot. False out of range
    // or when the row holds no page.
    bool hasPage(int index) const;

private:
    friend class NavBridge;
    // The splash-semantics contract test reads the recorded fields directly.
    // It cannot use `#define private public`: App.h already includes this header,
    // so the macro would arrive after the class is complete, and MSVC's standard
    // library rejects macroizing `private` outright (C1189). A global-namespace
    // helper type is what that test's access goes through.
    // 启动画面语义契约测试直读已记录的字段。它不能用 `#define private public`：
    // App.h 已包含本头文件，宏会在类定义完成之后才生效；且 MSVC 标准库直接禁止
    // 把 private 宏化（C1189）。该测试的访问经由这个全局命名空间的辅助类型。
    friend struct ::SplashProbeAccess;
    struct NavItem {
        QString pageQmlUrl;
        QString icon;
        QString text;
        bool translated = false;
        NavPosition position;
        bool selectable = true;  // false=纯功能项(不切换页面, 如User头像), 仅触发回调
        bool visible = true;    // false=保留页面索引但不在导航呈现层显示
        // parentText: 父分组头的原始文本或翻译 key(空=顶层项)。分组只影响导航呈现层;
        // 子项就地展开在父项之下。
        QString parentText;
        // isGroup: 分组头不持有页面槽位, 页面索引只分配给非分组行。
        bool isGroup = false;
    };

    QQmlEngine *m_engine;
    QString m_importPath;
    WindowType m_type;
    QObject *m_root = nullptr;
    QString m_title;
    bool m_titleTranslated = false;
    QString m_windowIcon;
    bool m_windowIconColored = true;
    QString m_captionActionIcon;
    QString m_captionActionToolTip;
    bool m_captionActionEnabled = true;
    bool m_captionActionVisible = false;
    int m_width = 1000;
    int m_height = 700;
    QList<NavItem> m_navItems;          // 顶部导航
    QList<NavItem> m_bottomNavItems;    // 底部导航
    QHash<int, QObject *> m_pages;      // 已创建的页面实例
    // Asynchronous page creations started by the click path only; build() and
    // navigateTo() keep synchronous creation. Click path pending entries own
    // one QQmlComponent, one incubator and one watchdog timer each.
    // 仅点击路径启动的异步页面创建; build()/navigateTo() 保持同步创建。
    class PageIncubator;
    struct PendingPage {
        int index = -1;
        quint64 generation = 0;
        QQmlComponent *component = nullptr;
        PageIncubator *incubator = nullptr;
        QTimer *watchdog = nullptr;
        QQuickItem *container = nullptr;
        QString pageQmlUrl;
    };
    std::vector<std::unique_ptr<PendingPage>> m_pendingPages;
    std::vector<PageIncubator *> m_retiredIncubators;
    quint64 m_nextPageGeneration = 0;
    bool m_reapScheduled = false;
    // 导航历史栈(页面索引), 供 goBack; 外壳自带 pageHistory 时不使用
    QList<int> m_navHistory;
    bool m_inGoBack = false;            // goBack 期间抑制历史压栈, 防自压
    bool m_built = false;
    NavBridge *m_navBridge = nullptr;
    // 启动画面(SplashScreen): 默认开启, 图标/标题空则回退 windowIcon/windowTitle
    bool m_splashEnabled = true;
    QString m_splashIcon, m_splashTitle, m_splashSubtitle;
    bool m_splashTitleTranslated = false;
    bool m_splashSubtitleTranslated = false;
    std::function<void(int)> m_onBottomItemClicked;  // 底部项点击回调
    std::function<void()> m_onCaptionActionTriggered;  // 标题栏动作回调
    std::function<void(int)> m_onCurrentPageChanged;  // 当前页变化回调
    // 编程式 navigateTo 正在切换的索引; QML 若同步回发 currentPageChanged,
    // 该路径只做加载/历史, 不再重复分发宿主回调。
    // Index being changed by programmatic navigateTo; a synchronous QML
    // currentPageChanged echo must not dispatch the host callback twice.
    int m_pendingProgrammaticPage = -1;
    std::function<void(WindowCloseEvent &)> m_onClosing;  // 关闭请求回调

    void build();
    // Register a row; returns its page index or -1. 登记导航行, 返回页面索引或 -1。
    int appendNavItem(const NavItem &item, const char *caller);
    // Shell-owned page history (Split pageHistory), or null. 外壳自带的页面历史, 没有则为空。
    QObject *shellPageHistory() const;
    void recordVisit(int index);  // 记入 C++ 历史栈; 外壳自带历史时不记
    void handleBottomItemClicked(int localIndex);  // NavBridge 转发的底部项点击(局部索引→全局)
    void handleCaptionActionTriggered();  // NavBridge 转发的通用标题栏动作
    // 分发一次关闭请求给所有回调并写回 QML 决定, 返回事件是否仍被接受。
    bool dispatchClose(WindowCloseEvent &event);
    void ensurePageCreated(int index);
    // Async click-path entry: sliced incubation (falls back to synchronous
    // ensurePageCreated when sliced incubation is disabled, e.g. Windows 6.11.1).
    // 点击路径异步入口: 分片孵化 (分片被禁用时回退同步 ensurePageCreated)。
    void ensurePageCreatedAsync(int index);
    void cancelPendingPageCreations();
    void forceCompletePendingPage(int index);
    void finishPythonLoadingIfPending(int index);
    bool resolvePageTarget(int index, QUrl *url, QQuickItem **container,
                           QString *pageQmlUrl) const;
    void attachPageItem(int index, QQuickItem *container,
                        QQmlComponent *component, QObject *pageObj,
                        const QString &pageQmlUrl);
    void onPageComponentStatusChanged(int index, quint64 generation,
                                      QQmlComponent *component,
                                      int status);
    void completeAsyncPageCreation(int index, quint64 generation,
                                   QQmlIncubator *incubator, bool ready);
    void onPageCreationTimeout(int index, quint64 generation);
    void removePendingPage(int index, quint64 generation);
    void retireIncubator(PageIncubator *incubator);
    void reapRetiredIncubators();
    // The page_N container: in the visual tree once the shell's content loader
    // has moved it in, otherwise still staged in the shell's `pages` list.
    // page_N 容器: 外壳内容 Loader 迁入后在可视树中, 之前仍暂存在外壳的 pages 列表里。
    QQuickItem *pageContainer(int index) const;
    QQuickItem *findChildByName(const QString &name) const;
    // Internal page-change handling: history, lazy page creation, host callback.
    // 内部页面切换处理: 历史、懒加载页面与宿主回调。
    void handleCurrentPageChanged(int index);
    // dispatchCurrentPageChanged - 向宿主回调分发一次当前页索引 (含异常兜底)。
    // dispatchCurrentPageChanged - dispatch one current-page index to the host callback.
    void dispatchCurrentPageChanged(int index);

    static QString escapeQml(const QString &text);
    static QString qmlTextExpression(const QString &text, bool translated);
    static QString qmlComponentName(WindowType type);
    // Count page-bearing rows; group headers hold no page slot.
    // 统计携带页面的行数; 分组头不占页面槽位。
    static int pageSlotCount(const QList<NavItem> &items);
    // QML expression for a top row's parent, translated when the named row is.
    // 顶部行 parent 的 QML 表达式; 所指父行是翻译项时同样走 Translator.tr()。
    QString parentExpression(const QString &parentText) const;
    QString navItemsJson(const QList<NavItem> &items, int indexOffset, bool isBottom = false) const;
};

// WindowCore - 窗口核心类型别名 (镜像 Python window_core.py 的 WindowCore)。
// Python 中 WindowCore 是核心实现 (QObject+Builder+PageManager mixin), Window 是其门面;
// C++ 侧 Window 已内聚全部门面+核心逻辑, WindowCore 作为对称别名指向同一类型,
// 使 prism::WindowCore 可与 Python 逐字对称引用。
using WindowCore = Window;

}  // namespace prism
