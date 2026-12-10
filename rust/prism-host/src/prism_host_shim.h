// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

#pragma once

#include "rust/cxx.h"

#include <QString>
#include <cstddef>
#include <memory>

namespace prism {
class App;
class Window;
class WindowCloseEvent;
}
class QObject;
struct BottomClickedCallback;
struct CaptionActionCallback;
struct ClosingCallback;
struct PauseCallback;
struct ResumeCallback;

// Typed Rust host facade over prism::App / prism::Window.
// prism::App / prism::Window 的类型化 Rust 宿主门面。
std::unique_ptr<prism::App> prism_app_new(const QString &importPath,
                                          const QString &configPath,
                                          bool persist,
                                          bool hasPersist);
std::size_t prism_app_create_window(prism::App &app, int kind);
int prism_app_exec(prism::App &app);
bool prism_app_register_object(prism::App &app, const QString &name,
                               QObject &object);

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

void prism_app_set_application_icon(prism::App &app, const QString &icon,
                                    bool colored);

void prism_window_set_translated_title(prism::Window &window,
                                       const QString &key);
void prism_window_set_icon(prism::Window &window, const QString &url,
                           bool colored);
void prism_window_set_caption_action(prism::Window &window,
                                     const QString &icon,
                                     const QString &tooltip, bool enabled,
                                     bool visible);
void prism_window_clear_caption_action(prism::Window &window);
int prism_window_add_translated_page(prism::Window &window, const QString &url,
                                     const QString &icon,
                                     const QString &translationKey,
                                     int position, bool selectable,
                                     bool visible, const QString &parentText);
int prism_window_add_group(prism::Window &window, const QString &text,
                           const QString &icon, int position, bool visible);
int prism_window_add_translated_group(prism::Window &window,
                                      const QString &translationKey,
                                      const QString &icon, bool visible);
void prism_window_set_translated_splash(prism::Window &window, bool enabled,
                                        const QString &icon,
                                        const QString &titleKey,
                                        const QString &subtitleKey);
bool prism_window_go_back(prism::Window &window);
bool prism_window_can_go_back(prism::Window &window);
bool prism_window_has_previous_page(prism::Window &window);
bool prism_window_is_valid(prism::Window &window);

void prism_close_event_ignore(prism::WindowCloseEvent &event);
void prism_close_event_request_hide(prism::WindowCloseEvent &event);
bool prism_window_set_bottom_callback(
    prism::Window &window, rust::Box<BottomClickedCallback> callback);
bool prism_window_set_caption_callback(
    prism::Window &window, rust::Box<CaptionActionCallback> callback);
bool prism_window_set_closing_callback(
    prism::Window &window, rust::Box<ClosingCallback> callback);
bool prism_app_set_pause_callback(prism::App &app,
                                 rust::Box<PauseCallback> callback);
bool prism_app_set_resume_callback(prism::App &app,
                                  rust::Box<ResumeCallback> callback);
void prism_host_callback_hit(int kind, int value);
int prism_host_warning_count();

void prism_set_theme(int theme);
int prism_get_theme();
void prism_set_skin(int skin);
int prism_get_skin();
bool prism_is_dark();
void prism_set_accent_color(const QString &color);
QString prism_get_accent_color();
void prism_set_reduce_motion(bool enabled);
bool prism_is_reduce_motion();

// R1 self-check: context objects, D3D11, QML -> Rust invokable, navigation,
// scene readback, ownership-checked screen grab, zero warnings.
// R1 自检：context 对象、D3D11、QML -> Rust invokable、导航、场景回读、
// 归属校验后的屏幕抓图、零告警。
int prism_host_run_selfcheck(prism::App &app, prism::Window &window,
                             int secondIndex, const QString &artifactDir,
                             const QString &backendName,
                             bool secondAppRejected);
