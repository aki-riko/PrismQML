// coding: utf-8
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// PrismQML C++ host - Window navigation rows, page slots, history and lazy pages
// PrismQML C++ 宿主 - Window 导航行、页面槽位、历史与懒加载页面
// (镜像 _nav_slots.py + _page_manager.py; 窗口装配见 Window.cpp)
#include "prism/Window.h"

#include <QDebug>
#include <QMetaObject>
#include <QQmlComponent>
#include <QQmlEngine>
#include <QQmlListReference>
#include <QQuickItem>
#include <QQuickWindow>
#include <QStringList>
#include <QTimer>
#include <QUrl>
#include <QVariant>
#include <exception>
#include <functional>

namespace prism {

// Register one row and return its page index, or -1 for a group header or a
// call after show(). Top pages count 0..N-1 and skip headers; bottom pages
// continue after every top page, the coordinate handleBottomItemClicked reports.
// 登记一行并返回其页面索引; 分组头或 show() 之后的调用返回 -1。顶部页面编为 0..N-1
// 并跳过表头; 底部页面接在全部顶部页面之后, 与 handleBottomItemClicked 同一坐标。
int Window::appendNavItem(const NavItem &item, const char *caller) {
    if (m_built) {
        qWarning() << "prism::Window:" << caller << "必须在 show() 之前调用";
        return -1;
    }
    if (item.position == NavPosition::Bottom) {
        m_bottomNavItems.append(item);
        return pageSlotCount(m_navItems) + pageSlotCount(m_bottomNavItems) - 1;
    }
    m_navItems.append(item);
    if (item.isGroup)
        return -1;
    return pageSlotCount(m_navItems) - 1;
}

// addPage - 添加导航项 + 页面 (镜像 Python addPage), 必须在 show() 前
int Window::addPage(const QString &pageQmlUrl, const QString &icon,
                    const QString &text, NavPosition position, bool selectable,
                    bool visible, const QString &parentText) {
    return appendNavItem(NavItem{pageQmlUrl, icon, text, false, position,
                                 selectable, visible, parentText},
                         "addPage");
}
int Window::addTranslatedPage(const QString &pageQmlUrl, const QString &icon,
                              const QString &translationKey,
                              NavPosition position, bool selectable,
                              bool visible, const QString &parentText) {
    return appendNavItem(NavItem{pageQmlUrl, icon, translationKey, true, position,
                                 selectable, visible, parentText},
                         "addTranslatedPage");
}

// Bottom groups are rejected like Python, which drops them from the bottom bar.
// 底部分组头直接拒绝, 与 Python 一致(Python 在底部栏丢弃分组头)。
int Window::addGroup(const QString &text, const QString &icon,
                     NavPosition position, bool visible) {
    if (position == NavPosition::Bottom) {
        qWarning() << "prism::Window: addGroup 只支持顶部导航, 已忽略底部分组头" << text;
        return -1;
    }
    NavItem item{QString(), icon, text, false, NavPosition::Top,
                 /*selectable=*/false, visible, /*parentText=*/QString()};
    item.isGroup = true;
    return appendNavItem(item, "addGroup");
}

int Window::addTranslatedGroup(const QString &translationKey, const QString &icon,
                               bool visible) {
    NavItem item{QString(), icon, translationKey, true, NavPosition::Top,
                 /*selectable=*/false, visible, /*parentText=*/QString()};
    item.isGroup = true;
    return appendNavItem(item, "addTranslatedGroup");
}

// NavBridge 转发的 QML bottomItemClicked 信号: 触发用户注册的回调。
// QML 传的 index 是底部数组内的局部索引; 底部不收分组头, 局部索引即底部页面序号,
// 加上顶部页面槽位数即得与 addPage 返回值同一坐标的页面索引。
// Bottom rows hold no headers, so local index + top page slots is the page index.
void Window::handleBottomItemClicked(int localIndex) {
    if (m_onBottomItemClicked)
        m_onBottomItemClicked(pageSlotCount(m_navItems) + localIndex);
}

// The parent expression must evaluate to the same string as the parent row's
// text, because NavigationTree.parentItemOf matches by text. A translated parent
// row is therefore referenced through the same Translator.tr() expression.
// parent 表达式必须求值为父行 text 的同一字符串(NavigationTree.parentItemOf 按文本
// 匹配), 因此父行是翻译项时同样输出 Translator.tr() 表达式; 按原始 key 匹配首个同名行。
QString Window::parentExpression(const QString &parentText) const {
    for (const NavItem &row : m_navItems) {
        if (row.text == parentText)
            return qmlTextExpression(parentText, row.translated);
    }
    return qmlTextExpression(parentText, false);
}

// 把导航项拼成 QML 数组字面量。底部项额外带 selectable 字段(镜像 Python:
// 底部项 selectable 控制是否切页, false=纯功能项如 User 头像); visible 保留
// 页面索引但控制导航呈现层是否显示。
// 顶部项刻意不带 key(对齐 Python): 带上会让公开的 currentKey 从项文本变成
// page_N, 属可感知行为变更。parent 与 isGroup 只表达分组关系, 不改变扁平下标与
// 页面槽位的对应 —— 页面索引只分配给非分组行。
QString Window::navItemsJson(const QList<NavItem> &items, int indexOffset, bool isBottom) const {
    QStringList parts;
    // Page slots count non-group rows only, so a header never shifts a key.
    // 页面槽位只统计非分组行, 因此表头不会挤动任何 key。
    int pageSlot = indexOffset;
    for (int i = 0; i < items.size(); ++i) {
        const NavItem &it = items.at(i);
        const QString textQml = qmlTextExpression(it.text, it.translated);
        if (isBottom) {
            parts << QStringLiteral("{ \"text\": %1, \"icon\": \"%2\", \"key\": \"page_%3\", \"selectable\": %4, \"visible\": %5 }")
                         .arg(textQml, escapeQml(it.icon))
                         .arg(pageSlot)
                         .arg(it.selectable ? QStringLiteral("true") : QStringLiteral("false"))
                         .arg(it.visible ? QStringLiteral("true") : QStringLiteral("false"));
        } else {
            parts << QStringLiteral("{ \"text\": %1, \"icon\": \"%2\", \"parent\": %3, \"isGroup\": %4, \"visible\": %5 }")
                         .arg(textQml, escapeQml(it.icon), parentExpression(it.parentText))
                         .arg(it.isGroup ? QStringLiteral("true") : QStringLiteral("false"))
                         .arg(it.visible ? QStringLiteral("true") : QStringLiteral("false"));
        }
        if (!it.isGroup)
            pageSlot += 1;
    }
    return parts.join(QStringLiteral(", "));
}

// 统计携带页面的行数 (分组头不占页面槽位)
// Count page-bearing rows; group headers hold no page slot.
int Window::pageSlotCount(const QList<NavItem> &items) {
    int count = 0;
    for (const auto &item : items) {
        if (!item.isGroup)
            count += 1;
    }
    return count;
}
// The shell's own page history (WindowsSplit.pageHistory), or null. When it
// exists it is the only history: its return button and C++ goBack must pop the
// same stack, otherwise each records the other's switch as a new visit.
// 外壳自带的页面历史(WindowsSplit.pageHistory), 没有则为空。存在时它是唯一的历史:
// 返回按钮与 C++ goBack 必须弹同一个栈, 否则双方都会把对方的切换记成一次新访问。
QObject *Window::shellPageHistory() const {
    if (!m_root)
        return nullptr;
    return m_root->property("pageHistory").value<QObject *>();
}

// Record a visit in the C++ stack, used only when the shell keeps no history.
// 把一次访问记入 C++ 栈; 仅在外壳没有自带历史时使用。
void Window::recordVisit(int index) {
    if (m_inGoBack || shellPageHistory())
        return;
    if (m_navHistory.isEmpty() || m_navHistory.last() != index)
        m_navHistory.append(index);
}

bool Window::canGoBack() const {
    if (QObject *history = shellPageHistory())
        return history->property("canGoBack").toBool();
    return m_navHistory.size() > 1;
}

bool Window::hasPreviousPage() const {
    return canGoBack();
}

void Window::navigateTo(int index) {
    if (!m_root)
        return;
    // 主动懒加载目标页: QML 的 currentPageChanged 信号仅在【点击导航项】时发,
    // 编程式 navigateTo 只改 currentIndex 不发该信号, 故这里主动确保页面创建,
    // 不依赖信号 (信号路径仍由 NavBridge 处理 UI 点击场景)。
    ensurePageCreated(index);
    recordVisit(index);
    // Python setCurrentIndex() emits currentIndexChanged even for programmatic
    // navigation; mirror that here. The pending marker suppresses a duplicate
    // dispatch if QML echoes currentPageChanged synchronously.
    // Python setCurrentIndex() 对编程式切页也会发 currentIndexChanged；这里对齐。
    // pending 标记用于抑制 QML 同步回发 currentPageChanged 造成的重复分发。
    m_pendingProgrammaticPage = index;
    QMetaObject::invokeMethod(m_root, "navigateTo", Q_ARG(QVariant, QVariant(index)));
    if (m_pendingProgrammaticPage == index)
        m_pendingProgrammaticPage = -1;
    dispatchCurrentPageChanged(index);
}

void Window::handleCurrentPageChanged(int index) {
    // 压入导航历史(供返回键 goBack); goBack 期间不压, 连续重复同页不重复压;
    // 外壳自带历史时由外壳记录, 这里不再重复压栈。
    recordVisit(index);

    // 异步懒加载(镜像 Python _async_load_page): 页面未建时先显示 loading 遮罩, 延迟
    // 16ms 让遮罩动画渲染一帧, 再建页, 完成后隐藏遮罩。避免同步建页阻塞 UI 造成卡顿。
    // 已建过的页不再重建(切换由 QML StackedWidget 处理)。
    if (index >= 0 && !m_pages.contains(index) && m_root) {
        // The context is m_navBridge, a child of m_root. ~Window only schedules
        // m_root for deferred deletion, so the bridge and this timer can outlive
        // the Window; the lambda therefore reaches the Window through the bridge,
        // which ~Window detaches, and never through a captured `this`.
        // 上下文是 m_root 的子对象 m_navBridge。~Window 只把 m_root 排入延迟删除,
        // 桥接与本定时器可能比 Window 活得久; 因此 lambda 经由桥接取得 Window
        // (~Window 会将其解绑), 不捕获 this。
        QMetaObject::invokeMethod(m_root, "_startPythonLoading",
                                  Q_ARG(QVariant, QVariant(index)));
        NavBridge *bridge = m_navBridge;
        QTimer::singleShot(16, bridge, [bridge, index]() {
            Window *owner = bridge->owner();
            if (!owner)
                return;
            owner->ensurePageCreated(index);
            if (owner->m_root)
                QMetaObject::invokeMethod(owner->m_root, "_finishPythonLoading");
        });
    }

    // Host callback last: Python emits currentIndexChanged after
    // _request_page_navigation finishes its switch/loading work, and it fires
    // for every page change, including one to an already-created page.
    // 宿主回调最后分发: Python 在 _request_page_navigation 完成切页/加载工作后
    // 才发出 currentIndexChanged, 且每次页面切换都会发出(包括切到已创建页面)。
    if (m_pendingProgrammaticPage == index) {
        // Programmatic navigateTo dispatches once after its QML invoke.
        // 编程式 navigateTo 在 QML 调用后自行分发一次。
        m_pendingProgrammaticPage = -1;
        return;
    }
    dispatchCurrentPageChanged(index);
}

// goBack - 返回上一页 (移动端返回键): 弹掉当前页, 导航到历史前一页。
// 返回 false 表示历史栈已空(只剩当前/为空), 调用方应退出 App。
// 外壳自带历史时交给它弹栈; 它发出 currentPageChanged, 懒加载照常走 handleCurrentPageChanged。
bool Window::goBack() {
    if (QObject *history = shellPageHistory()) {
        QVariant moved;
        if (!QMetaObject::invokeMethod(history, "goBack",
                                       Q_RETURN_ARG(QVariant, moved))) {
            qWarning() << "prism::Window: 调用外壳 pageHistory.goBack() 失败";
            return false;
        }
        return moved.toBool();
    }
    if (m_navHistory.size() <= 1)
        return false;  // 无更早历史, 应退出
    m_navHistory.removeLast();          // 弹掉当前页
    const int prev = m_navHistory.last();
    if (m_root) {
        m_inGoBack = true;  // 抑制本次切换的历史压栈(防自压)
        // Programmatic navigation goes through navigateTo() so a history pop
        // also reaches the host callback, like the shell's own pageHistory.
        // 编程式切页统一走 navigateTo(), 使历史弹栈同样送达宿主回调, 与外壳自带
        // pageHistory 的行为一致。
        navigateTo(prev);
        m_inGoBack = false;
    }
    return true;
}
// 确保页面已创建并挂入 page_N 容器 (镜像 _create_page)
void Window::ensurePageCreated(int index) {
    if (m_pages.contains(index))
        return;
    // `index` is a page slot: group headers are skipped, not consumed.
    // index 是页面槽位: 分组头被跳过而不是占用。
    const int topPageSlots = pageSlotCount(m_navItems);
    const NavItem *item = nullptr;
    if (index < topPageSlots) {
        int slot = 0;
        for (int i = 0; i < m_navItems.size(); ++i) {
            if (m_navItems.at(i).isGroup)
                continue;
            if (slot == index) {
                item = &m_navItems[i];
                break;
            }
            slot += 1;
        }
    } else {
        int slot = topPageSlots;
        for (int i = 0; i < m_bottomNavItems.size(); ++i) {
            if (m_bottomNavItems.at(i).isGroup)
                continue;
            if (slot == index) {
                item = &m_bottomNavItems[i];
                break;
            }
            slot += 1;
        }
    }
    if (!item || item->pageQmlUrl.isEmpty())
        return;  // 纯功能项无页面

    QQuickItem *container = pageContainer(index);
    if (!container) {
        qWarning() << "prism::Window: 未找到页面容器 page_" << index;
        return;
    }

    // 加载页面 QML 组件
    // qrc:/ (Android资源) 或含 scheme:// 的用 QUrl 直接构造, 否则当本地磁盘路径
    QUrl url = (item->pageQmlUrl.startsWith(QStringLiteral("qrc:"))
                || item->pageQmlUrl.contains(QStringLiteral("://")))
                   ? QUrl(item->pageQmlUrl)
                   : QUrl::fromLocalFile(item->pageQmlUrl);
    auto *comp = new QQmlComponent(m_engine, url);
    if (comp->isError()) {
        qWarning() << "prism::Window: 页面加载失败 page_" << index;
        for (const auto &e : comp->errors())
            qWarning().noquote() << "  " << e.toString();
        comp->deleteLater();
        return;
    }
    QObject *pageObj = comp->create();
    auto *pageItem = qobject_cast<QQuickItem *>(pageObj);
    if (!pageItem) {
        qWarning() << "prism::Window: 页面根非 Item page_" << index;
        if (pageObj) pageObj->deleteLater();
        comp->deleteLater();
        return;
    }
    comp->setParent(pageItem);
    // The container owns the page as a QObject child as well as visually, so the
    // page goes with the root window's QObject tree. comp->create() leaves no
    // QObject parent, and Qt documents that Quick items need both parents. The
    // engine treats a parented object as C++-owned, so the QML GC never frees
    // it; m_pages only keeps a lookup pointer and never deletes.
    // 容器既是页面的视觉父项, 也是其 QObject 父对象, 页面因此随根窗口的 QObject 树释放。
    // comp->create() 不设 QObject 父对象, 而 Qt 文档要求 Quick 项两者都要设置。设了父对象
    // 的对象被引擎视为 C++ 所有, QML GC 不会回收它; m_pages 只保存查找用指针, 从不 delete。
    pageItem->setParent(container);
    pageItem->setParentItem(container);
    // 绑定尺寸到容器 (镜像 Python bind_size)
    pageItem->setWidth(container->width());
    pageItem->setHeight(container->height());
    QObject::connect(container, &QQuickItem::widthChanged, pageItem,
                     [pageItem, container]() { pageItem->setWidth(container->width()); });
    QObject::connect(container, &QQuickItem::heightChanged, pageItem,
                     [pageItem, container]() { pageItem->setHeight(container->height()); });

    m_pages.insert(index, pageItem);
    qDebug().noquote() << "prism::Window 页面已创建 page_" << index
                       << "from" << item->pageQmlUrl;
}

// build() declares the page_N containers as the shell's default children, so they
// sit in its `pages` list until the content loader moves them into the stack; the
// loader starts from a timer after show(). Look in the visual tree first, then in
// that list, so page 0 can be created at build time like Python creates it at show.
// build() 把 page_N 容器声明为外壳的默认子对象, 它们留在外壳的 pages 列表里, 直到内容
// Loader 把它们迁入页面栈; 该 Loader 在 show() 之后由定时器启动。先查可视树再查该列表,
// 使第 0 页能在 build 时创建, 与 Python 在 show 时创建一致。
QQuickItem *Window::pageContainer(int index) const {
    const QString name = QStringLiteral("page_%1").arg(index);
    if (QQuickItem *placed = findChildByName(name))
        return placed;
    if (!m_root)
        return nullptr;
    QQmlListReference staged(m_root, "pages");
    if (!staged.isValid())
        return nullptr;
    for (qsizetype i = 0; i < staged.count(); ++i) {
        auto *item = qobject_cast<QQuickItem *>(staged.at(i));
        if (item && item->objectName() == name)
            return item;
    }
    return nullptr;
}

// 递归按 objectName 查找子项 (镜像 _find_child_by_name)
QQuickItem *Window::findChildByName(const QString &name) const {
    if (!m_root)
        return nullptr;
    auto *win = qobject_cast<QQuickWindow *>(m_root);
    QQuickItem *root = win ? win->contentItem() : nullptr;
    if (!root)
        return nullptr;
    std::function<QQuickItem *(QQuickItem *)> findRec = [&](QQuickItem *it) -> QQuickItem * {
        if (it->objectName() == name)
            return it;
        for (QQuickItem *child : it->childItems()) {
            if (QQuickItem *r = findRec(child))
                return r;
        }
        return nullptr;
    };
    return findRec(root);
}

// 公开的建页/查页门面。ensurePageVisible 复用 ensurePageCreated 的全部路径
// (槽位解析、容器定位、组件加载、父对象设置), 因此与导航触发的懒加载完全同形。
// Public create/query facade. ensurePageVisible reuses every step of
// ensurePageCreated (slot resolution, container location, component load,
// parenting), so a page created here is identical to one created by
// navigation-triggered lazy loading.
bool Window::ensurePageVisible(int index) {
    if (!m_root || index < 0)
        return false;
    ensurePageCreated(index);
    return m_pages.contains(index);
}

bool Window::hasPage(int index) const {
    if (index < 0)
        return false;
    return m_pages.contains(index);
}

}  // namespace prism
