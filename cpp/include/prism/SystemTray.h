// coding: utf-8
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// PrismQML C++ 宿主 - SystemTrayIcon (镜像 Python window/system_tray.py)
#pragma once

#include <QHash>
#include <QObject>
#include <QPointer>
#include <QString>
#include <QStringList>
#include <QtWidgets/QSystemTrayIcon>
#include <functional>

class QAction;
class QQmlComponent;
class QQmlEngine;
class QSystemTrayIcon;
class QMenu;
class QVariant;

namespace prism {

// MessageIcon - 通知图标 (值对齐 QSystemTrayIcon::MessageIcon)
enum class MessageIcon { NoIcon = 0, Information = 1, Warning = 2, Critical = 3 };

// ActivationReason - 托盘激活原因 (值对齐 QSystemTrayIcon::ActivationReason,
// 镜像 Python tray_types.ActivationReason IntEnum)。activated(int) 信号的参数
// 可直接与本枚举比对: if (reason == int(ActivationReason::Trigger)) ...
enum class ActivationReason {
    Unknown = 0,      // QSystemTrayIcon::Unknown
    Context = 1,      // 右键上下文菜单请求
    DoubleClick = 2,  // 双击
    Trigger = 3,      // 单击
    MiddleClick = 4,  // 中键点击
};

struct TrayActionOptions {
    QString actionId;
    QString icon;
    QString shortcut;
    bool checkable = false;
    bool checked = false;
    bool enabled = true;
    QString toolTip;
};

// SystemTrayIcon - 系统托盘 (镜像 Python SystemTrayIcon；优先使用 PrismQML
// 菜单，无 QML 引擎时回退原生 QMenu)
class SystemTrayIcon : public QObject {
    Q_OBJECT
public:
    explicit SystemTrayIcon(const QString &icon = QString(),
                            const QString &toolTip = QString(),
                            QObject *parent = nullptr,
                            QQmlEngine *engine = nullptr,
                            bool menuOnLeftClick = true);
    ~SystemTrayIcon() override;

    void setIcon(const QString &icon);
    void setToolTip(const QString &tip);
    void addAction(const QString &text, std::function<void()> triggered = nullptr,
                   const TrayActionOptions &options = {});
    bool setActionChecked(const QString &actionId, bool checked);
    bool setActionEnabled(const QString &actionId, bool enabled);
    void addSeparator();
    void showMenu();
    void showMessage(const QString &title, const QString &message,
                     MessageIcon icon = MessageIcon::Information, int msecs = 5000);
    void show();
    void hide();
    bool usesPrismMenu() const { return !m_qmlMenu.isNull(); }

    // The following semantic mutators mirror Python's SystemTrayMenuMixin
    // (python/window/_system_tray_menu.py). They keep both menus in sync:
    // the native QMenu bookkeeping in m_actions/m_callbacks and the PrismQML
    // MenuCore via meta-object calls, exactly like the setActionChecked /
    // setActionEnabled precedent above. The native QMenu fallback keeps its
    // existing behavior untouched.
    // 以下语义变更方法镜像 Python 的 SystemTrayMenuMixin
    // （python/window/_system_tray_menu.py）。它们同时维护两套菜单：
    // m_actions/m_callbacks 里的原生 QMenu 记账，以及经元对象调用驱动的
    // PrismQML MenuCore，与上方 setActionChecked / setActionEnabled 的先例一致。
    // 原生 QMenu 回退路径保持既有行为不变。
    void setActionText(const QString &actionId, const QString &text);
    bool removeAction(const QString &actionId);
    void clearActions();

    // Update one action's text or tooltip from host code, mirroring Python's
    // updateAction(actionId, **props). Returns false when the id is unknown
    // to the native bookkeeping (the PrismQML menu alone degrades like the
    // setActionChecked precedent does).
    // 从宿主侧更新单个动作的文本或提示，镜像 Python 的 updateAction(actionId,
    // **props)。当该 id 不在原生记账中时返回 false（仅存在 PrismQML 菜单时的
    // 降级行为与 setActionChecked 先例一致）。
    bool updateAction(const QString &actionId, const QString &property,
                      const QVariant &value);

    // Data-backed submenu with one level of children, mirroring Python's
    // addMenu: child options carry actionId/hasSubmenu flags the way
    // _addActionToQml builds them. Child ids/texts/icons arrays must be
    // index-aligned; empty entries skip that property. Children deeper than
    // one level are out of scope for this method.
    // 数据驱动的一层子菜单，镜像 Python 的 addMenu：子项选项按
    // _addActionToQml 的构造方式携带 actionId/hasSubmenu 标志。childIds/
    // childTexts/childIcons 三个数组按索引对齐；空条目跳过对应属性。
    // 比一层更深的子级不在本方法范围内。
    void addMenu(const QString &text, const QString &icon,
                 const QStringList &childIds, const QStringList &childTexts,
                 const QStringList &childIcons);

    // The remaining forwarders mirror the Python SystemTray wrapper
    // (python/window/system_tray.py): toolTip read-back, visibility, and
    // balloon-message support detection. Additive only; existing behavior
    // and visuals are unchanged.
    // 其余转发器镜像 Python 的 SystemTray 包装
    // （python/window/system_tray.py）：提示文本回读、可见性与气泡消息
    // 支持探测。纯增补；既有行为与视觉不变。
    QString toolTip() const { return m_tray ? m_tray->toolTip() : QString(); }
    bool isVisible() const { return m_tray && m_tray->isVisible(); }
    void setVisible(bool visible) { if (m_tray) m_tray->setVisible(visible); }

    // 托盘是否可用 (无托盘环境返回 false)。
    // wasm 与移动端没有系统托盘, isAvailable() 恒返回 false: show()/hide()/
    // showMessage() 不产生系统托盘效果, showMenu() 仍会调用 PrismQML 菜单。
    // 调用方应按本方法判断是否启用托盘。
    // Whether a system tray is available; false without one. wasm and mobile
    // have no system tray, so isAvailable() is always false there: show(),
    // hide() and showMessage() have no tray effect, while showMenu() still
    // opens the PrismQML menu. Callers should gate tray usage on this method.
    static bool isAvailable();

    // Whether the platform tray supports balloon messages, mirroring Python's
    // SystemTray.supportsMessages() (QSystemTrayIcon::supportsMessages()).
    // 平台托盘是否支持气泡消息，镜像 Python 的 SystemTray.supportsMessages()
    // （QSystemTrayIcon::supportsMessages()）。
    static bool supportsMessages() { return QSystemTrayIcon::supportsMessages(); }

signals:
    // 托盘被激活。reason 值对齐 QSystemTrayIcon::ActivationReason,
    // 可与 prism::ActivationReason 枚举比对 (如 int(ActivationReason::Trigger))。
    void activated(int reason);
    void messageClicked();
    void aboutToShow();

private slots:
    void onQmlActionTriggered(const QString &actionId);

private:
    bool createPrismMenu(QQmlEngine *engine);
    bool initializePrismMenu();
    void destroyPrismMenu(bool forceReset);
    void addActionToPrismMenu(const QString &text,
                              const TrayActionOptions &options);
    void updatePrismAction(const QString &actionId, const QString &property,
                           const QVariant &value);

    QSystemTrayIcon *m_tray = nullptr;
    QMenu *m_menu = nullptr;
    QQmlComponent *m_qmlComponent = nullptr;
    QPointer<QObject> m_qmlMenu;
    QHash<QString, QAction *> m_actions;
    QHash<QString, std::function<void()>> m_callbacks;
    bool m_menuOnLeftClick = true;
};

}  // namespace prism
