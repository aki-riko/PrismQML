// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

#pragma once

#include <QString>
#include <cstddef>
#include <memory>

namespace prism {
class App;
class Window;
}
class QObject;

// Typed Rust host facade over prism::App / prism::Window.
// prism::App / prism::Window 的类型化 Rust 宿主门面。
std::unique_ptr<prism::App> prism_app_new(const QString &importPath,
                                          const QString &configPath,
                                          bool persist,
                                          bool hasPersist);
std::size_t prism_app_create_window(prism::App &app, int kind);
int prism_app_exec(prism::App &app);
bool prism_app_register_object(prism::App &app, const QString &name,
                               const QObject &object);

void prism_window_set_title(prism::Window &window, const QString &title);
void prism_window_resize(prism::Window &window, int width, int height);
void prism_window_set_splash(prism::Window &window, bool enabled,
                             const QString &icon, const QString &title,
                             const QString &subtitle);
int prism_window_add_page(prism::Window &window, const QString &url,
                          const QString &icon, const QString &text,
                          int position, bool selectable, bool visible,
                          const QString &parentText);
void prism_window_navigate_to(prism::Window &window, int index);
void prism_window_show(prism::Window &window);

// R1 self-check: context objects, D3D11, QML -> Rust invokable, navigation,
// scene readback, ownership-checked screen grab, zero warnings.
// R1 自检：context 对象、D3D11、QML -> Rust invokable、导航、场景回读、
// 归属校验后的屏幕抓图、零告警。
int prism_host_run_selfcheck(prism::App &app, prism::Window &window,
                             int secondIndex, const QString &artifactDir,
                             const QString &backendName);
