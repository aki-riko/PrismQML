// coding: utf-8
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。
// PrismQML C++ 宿主 - 页面创建: 同步入口与点击路径分片孵化
#include "prism/Window.h"
#include "QmlIncubationController.h"

#include <QDebug>
#include <QMetaObject>
#include <QQmlComponent>
#include <QQmlContext>
#include <QQmlEngine>
#include <QQmlError>
#include <QQmlIncubator>
#include <QQuickItem>
#include <QTimer>
#include <QUrl>
#include <utility>

namespace {
// Same budget as Python AsyncQmlPage's ready deadline: a page that never
// finishes incubation must not leave the loading overlay visible forever.
// 与 Python AsyncQmlPage 的 ready 兜底一致: 孵化永不完成的页面不能让遮罩永久停留。
constexpr int kPageCreationTimeoutMs = 8000;
}

namespace prism {

class Window::PageIncubator : public QQmlIncubator {
public:
    PageIncubator(Window *owner, int index, quint64 generation)
        : QQmlIncubator(QQmlIncubator::Asynchronous),
          m_owner(owner),
          m_index(index),
          m_generation(generation) {}

    void detach() { m_owner = nullptr; }

    void statusChanged(Status status) override {
        if (status != Ready && status != Error)
            return;
        if (!m_owner)
            return;
        Window *owner = m_owner;
        m_owner = nullptr;
        owner->completeAsyncPageCreation(
            m_index, m_generation, this, status == Ready);
    }

private:
    Window *m_owner;
    int m_index;
    quint64 m_generation;
};

bool Window::resolvePageTarget(int index, QUrl *url, QQuickItem **container,
                               QString *pageQmlUrl) const {
    if (!url || !container || !pageQmlUrl)
        return false;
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
        return false;  // 纯功能项无页面

    QQuickItem *resolvedContainer = pageContainer(index);
    if (!resolvedContainer) {
        qWarning() << "prism::Window: 未找到页面容器 page_" << index;
        return false;
    }
    // qrc:/ (Android资源) 或含 scheme:// 的用 QUrl 直接构造, 否则当本地磁盘路径
    *url = (item->pageQmlUrl.startsWith(QStringLiteral("qrc:"))
            || item->pageQmlUrl.contains(QStringLiteral("://")))
               ? QUrl(item->pageQmlUrl)
               : QUrl::fromLocalFile(item->pageQmlUrl);
    *container = resolvedContainer;
    *pageQmlUrl = item->pageQmlUrl;
    return true;
}

void Window::attachPageItem(int index, QQuickItem *container,
                            QQmlComponent *component, QObject *pageObj,
                            const QString &pageQmlUrl) {
    auto *pageItem = qobject_cast<QQuickItem *>(pageObj);
    if (!pageItem) {
        qWarning() << "prism::Window: 页面根非 Item page_" << index;
        if (pageObj) pageObj->deleteLater();
        if (component) component->deleteLater();
        return;
    }
    if (!container) {
        qWarning() << "prism::Window: 未找到页面容器 page_" << index;
        pageItem->deleteLater();
        if (component) component->deleteLater();
        return;
    }
    if (component)
        component->setParent(pageItem);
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
                       << "from" << pageQmlUrl;
}

// 确保页面已创建并挂入 page_N 容器 (镜像 _create_page)。同步入口:
// 首页 build() 与编程式 navigateTo() 继续使用, 行为不变。
void Window::ensurePageCreated(int index) {
    if (m_pages.contains(index))
        return;
    // A synchronous request for a page that is already incubating finishes the
    // incubator first and must never create the page twice.
    // 同一页正在异步孵化时又收到同步请求: 先强制完成, 绝不重复创建。
    forceCompletePendingPage(index);
    if (m_pages.contains(index))
        return;

    QUrl url;
    QQuickItem *container = nullptr;
    QString pageQmlUrl;
    if (!resolvePageTarget(index, &url, &container, &pageQmlUrl))
        return;
    auto *comp = new QQmlComponent(m_engine, url);
    if (comp->isError()) {
        qWarning() << "prism::Window: 页面加载失败 page_" << index;
        for (const auto &e : comp->errors())
            qWarning().noquote() << "  " << e.toString();
        comp->deleteLater();
        return;
    }
    QObject *pageObj = comp->create();
    attachPageItem(index, container, comp, pageObj, pageQmlUrl);
}

// 点击路径异步入口: 组件在后台线程编译, 对象通过分片孵化器创建, GUI 不长时间阻塞。
void Window::ensurePageCreatedAsync(int index) {
    if (!m_root)
        return;
    if (m_pages.contains(index)) {
        finishPythonLoadingIfPending(index);
        return;
    }
    for (const auto &pending : m_pendingPages) {
        if (pending && pending->index == index)
            return;  // Already loading this page; completion finishes loading.
    }
    if (!asynchronousPageLoaderEnabled() || !m_engine
            || !m_engine->incubationController()) {
        ensurePageCreated(index);
        finishPythonLoadingIfPending(index);
        return;
    }

    QUrl url;
    QQuickItem *container = nullptr;
    QString pageQmlUrl;
    if (!resolvePageTarget(index, &url, &container, &pageQmlUrl)) {
        finishPythonLoadingIfPending(index);
        return;
    }

    auto pending = std::make_unique<PendingPage>();
    pending->index = index;
    pending->generation = ++m_nextPageGeneration;
    pending->container = container;
    pending->pageQmlUrl = pageQmlUrl;
    auto *component = new QQmlComponent(m_engine);
    pending->component = component;
    auto *watchdog = new QTimer();
    watchdog->setSingleShot(true);
    pending->watchdog = watchdog;
    const quint64 generation = pending->generation;
    m_pendingPages.push_back(std::move(pending));

    QObject::connect(watchdog, &QTimer::timeout, watchdog,
                     [this, index, generation]() {
                         onPageCreationTimeout(index, generation);
                     });
    QObject::connect(component, &QQmlComponent::statusChanged, component,
                     [this, index, generation, component](QQmlComponent::Status status) {
                         onPageComponentStatusChanged(
                             index, generation, component, int(status));
                     });
    watchdog->start(kPageCreationTimeoutMs);
    component->loadUrl(url, QQmlComponent::Asynchronous);
    // A cache hit or load error can complete synchronously inside loadUrl();
    // that path already erased the pending entry, so nothing below touches it.
    // loadUrl 内可能同步完成; 届时 pending 已被移除, 这里只做状态补查。
    const QQmlComponent::Status status = component->status();
    if (status == QQmlComponent::Ready || status == QQmlComponent::Error)
        onPageComponentStatusChanged(index, generation, component, int(status));
}

void Window::onPageComponentStatusChanged(int index, quint64 generation,
                                          QQmlComponent *component,
                                          int status) {
    PendingPage *pending = nullptr;
    for (const auto &entry : m_pendingPages) {
        if (entry && entry->index == index
                && entry->generation == generation
                && entry->component == component) {
            pending = entry.get();
            break;
        }
    }
    if (!pending)
        return;
    const auto state = static_cast<QQmlComponent::Status>(status);
    if (state == QQmlComponent::Error) {
        qWarning() << "prism::Window: 页面加载失败 page_" << index;
        for (const QQmlError &e : component->errors())
            qWarning().noquote() << "  " << e.toString();
        removePendingPage(index, generation);
        finishPythonLoadingIfPending(index);
        return;
    }
    if (state != QQmlComponent::Ready)
        return;
    auto *incubator = new PageIncubator(this, index, generation);
    pending->incubator = incubator;
    component->create(*incubator, m_engine->rootContext());
    // A C++-backed component can finish synchronously inside create(); its
    // statusChanged already erased the pending entry, so do not touch it here.
    // C++ 类型组件可能在 create() 内同步完成并移除 pending, 此处不再访问。
}

void Window::completeAsyncPageCreation(int index, quint64 generation,
                                       QQmlIncubator *incubator, bool ready) {
    std::unique_ptr<PendingPage> pending;
    for (auto it = m_pendingPages.begin(); it != m_pendingPages.end(); ++it) {
        if ((*it)->index == index && (*it)->generation == generation) {
            pending = std::move(*it);
            m_pendingPages.erase(it);
            break;
        }
    }
    if (!pending) {
        if (incubator)
            retireIncubator(static_cast<PageIncubator *>(incubator));
        return;
    }
    if (pending->watchdog) {
        pending->watchdog->stop();
        QObject::disconnect(pending->watchdog, nullptr, nullptr, nullptr);
        pending->watchdog->deleteLater();
        pending->watchdog = nullptr;
    }
    PageIncubator *ownedIncubator = pending->incubator;
    pending->incubator = nullptr;

    QQmlComponent *component = pending->component;
    pending->component = nullptr;
    if (ready) {
        QQuickItem *container = pageContainer(index);
        if (!container)
            container = pending->container;
        QObject *pageObj = incubator ? incubator->object() : nullptr;
        attachPageItem(index, container, component, pageObj,
                       pending->pageQmlUrl);
    } else {
        qWarning() << "prism::Window: 页面加载失败 page_" << index;
        if (incubator) {
            for (const QQmlError &e : incubator->errors())
                qWarning().noquote() << "  " << e.toString();
        }
        if (component)
            component->deleteLater();
    }
    finishPythonLoadingIfPending(index);
    // Retire the incubator last: its statusChanged() is still on the stack
    // until this call returns, so deletion waits for the queued reaper.
    // 最后再回收孵化器: 其 statusChanged() 仍在调用栈上, 删除交给排队回收。
    if (ownedIncubator)
        retireIncubator(ownedIncubator);
}

void Window::onPageCreationTimeout(int index, quint64 generation) {
    PendingPage *pending = nullptr;
    for (const auto &entry : m_pendingPages) {
        if (entry && entry->index == index && entry->generation == generation) {
            pending = entry.get();
            break;
        }
    }
    if (!pending)
        return;
    qWarning() << "prism::Window: 页面加载超时 page_" << index;
    removePendingPage(index, generation);
    finishPythonLoadingIfPending(index);
}

void Window::forceCompletePendingPage(int index) {
    PageIncubator *incubator = nullptr;
    for (const auto &entry : m_pendingPages) {
        if (entry && entry->index == index) {
            incubator = entry->incubator;
            break;
        }
    }
    if (incubator) {
        // Completion erases the pending entry from statusChanged(); do not
        // touch `incubator` or the pending entry after this call returns.
        // 完成回调会移除 pending; 调用返回后不得再访问 incubator/pending。
        incubator->forceCompletion();
        return;
    }
    // Still loading/compiling its component (no incubator yet): cancel that
    // attempt so the synchronous path below is the only creator.
    // 尚在加载/编译组件(未有孵化器): 取消该次尝试, 同步路径成为唯一创建者。
    removePendingPage(index, 0);
}

void Window::finishPythonLoadingIfPending(int index) {
    if (!m_root)
        return;
    const QVariant pending = m_root->property("_pythonPendingIndex");
    if (!pending.isValid() || pending.toInt() != index)
        return;
    QMetaObject::invokeMethod(m_root, "_finishPythonLoading");
}

void Window::removePendingPage(int index, quint64 generation) {
    for (auto it = m_pendingPages.begin(); it != m_pendingPages.end(); ++it) {
        PendingPage *entry = it->get();
        if (entry->index != index)
            continue;
        if (generation != 0 && entry->generation != generation)
            continue;
        std::unique_ptr<PendingPage> owned = std::move(*it);
        m_pendingPages.erase(it);
        if (owned->watchdog) {
            owned->watchdog->stop();
            QObject::disconnect(owned->watchdog, nullptr, nullptr, nullptr);
            owned->watchdog->deleteLater();
            owned->watchdog = nullptr;
        }
        if (owned->component) {
            QObject::disconnect(owned->component, nullptr, nullptr, nullptr);
            owned->component->deleteLater();
            owned->component = nullptr;
        }
        if (owned->incubator) {
            owned->incubator->detach();
            owned->incubator->clear();
            retireIncubator(owned->incubator);
            owned->incubator = nullptr;
        }
        return;
    }
}

void Window::retireIncubator(PageIncubator *incubator) {
    if (!incubator)
        return;
    incubator->detach();
    m_retiredIncubators.emplace_back(incubator);
    if (!m_reapScheduled && m_navBridge) {
        m_reapScheduled = true;
        NavBridge *bridge = m_navBridge;
        QTimer::singleShot(0, bridge, [bridge]() {
            Window *owner = bridge->owner();
            if (owner)
                owner->reapRetiredIncubators();
        });
    }
}

void Window::reapRetiredIncubators() {
    m_reapScheduled = false;
    for (PageIncubator *incubator : m_retiredIncubators)
        delete incubator;
    m_retiredIncubators.clear();
}

void Window::cancelPendingPageCreations() {
    while (!m_pendingPages.empty()) {
        std::unique_ptr<PendingPage> pending = std::move(m_pendingPages.back());
        m_pendingPages.pop_back();
        if (pending->watchdog) {
            pending->watchdog->stop();
            QObject::disconnect(pending->watchdog, nullptr, nullptr, nullptr);
            delete pending->watchdog;
            pending->watchdog = nullptr;
        }
        if (pending->component) {
            QObject::disconnect(pending->component, nullptr, nullptr, nullptr);
            pending->component->deleteLater();
            pending->component = nullptr;
        }
        if (pending->incubator) {
            pending->incubator->detach();
            pending->incubator->clear();
            delete pending->incubator;
            pending->incubator = nullptr;
        }
    }
    for (PageIncubator *incubator : m_retiredIncubators)
        delete incubator;
    m_retiredIncubators.clear();
    m_reapScheduled = false;
}

}  // namespace prism
