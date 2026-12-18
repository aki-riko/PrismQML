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

    // The following forwarders mirror the Python SystemTray wrapper
    // (python/window/system_tray.py): toolTip read-back, visibility, the
    // QML menu object handle used by host facades to drive MenuCore actions,
    // and balloon-message support detection. Additive only; existing behavior
    // and visuals are unchanged.
    // 以下转发器镜像 Python 的 SystemTray 包装（python/window/system_tray.py）：
    // 提示文本回读、可见性、供宿主门面驱动 MenuCore 菜单项的 QML 菜单对象句柄，
    // 以及气泡消息支持探测。纯增补；既有行为与视觉不变。
    QString toolTip() const { return m_tray ? m_tray->toolTip() : QString(); }
    bool isVisible() const { return m_tray && m_tray->isVisible(); }
    void setVisible(bool visible) { if (m_tray) m_tray->setVisible(visible); }
    QObject *qmlMenuObject() const { return m_qmlMenu.data(); }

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
