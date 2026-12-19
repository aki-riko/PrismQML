// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

#pragma once

#include "rust/cxx.h"

#include <QString>
#include <QList>
#include <QMap>
#include <QStringList>
#include <QVariant>
#include <QHash>
#include <QVariantMap>
#include <cstddef>
#include <cstdint>
#include <vector>
#include <memory>

namespace prism {
class App;
class Window;
class WindowCloseEvent;
class Store;
class BatchGuard;
class SingleInstance;
class SystemTrayIcon;
class Updater;
class TableListModel;
class SqlListModel;
}
class QObject;
class QQuickWindow;
struct BottomClickedCallback;
struct SqlRouterCallback;
struct CurrentPageChangedCallback;
struct CaptionActionCallback;
struct ClosingCallback;
struct PauseCallback;
struct ResumeCallback;
struct WatchCallback;
struct GlobalWatchCallback;
struct SecondInstanceCallback;
struct ActivateRequestedCallback;
struct ActionTriggeredCallback;
struct TrayActivatedCallback;
struct AboutToShowCallback;
struct MessageClickedCallback;
struct UpdateAvailableCallback;
struct UpToDateCallback;
struct CheckFailedCallback;
struct DownloadProgressCallback;
struct DownloadFinishedCallback;
struct DownloadFailedCallback;
struct PreparationFinishedCallback;
struct PreparationFailedCallback;

// Typed Rust host facade over prism::App / prism::Window.
// prism::App / prism::Window 的类型化 Rust 宿主门面。
std::unique_ptr<prism::App> prism_app_new(const QString &importPath,
                                          const QString &configPath,
                                          bool persist,
                                          bool hasPersist);
std::size_t prism_app_create_window(prism::App &app, int kind);
int prism_app_exec(prism::App &app);
void prism_app_pump_events(const std::unique_ptr<prism::App> &app, int timeoutMs);

// Install-strategy entry hook and slot launch (UpdateSlots_p.h implementations
// in prism_host_shim.cpp). Mirrors Python's App auto_update_slot_redirect.
// `arguments` forward to the target slot process (Python's sys.argv[1:]) and
// `slotRedirectEnabled` mirrors Python's constructor parameter of the same
// name, defaulting to enabled.
// 安装策略入口钩子与槽启动（prism_host_shim.cpp 里的 UpdateSlots_p.h 实现）。
// 镜像 Python 的 App auto_update_slot_redirect。`arguments` 转发给目标槽进程
// （Python 的 sys.argv[1:]）；`slotRedirectEnabled` 镜像 Python 的同名构造参数，
// 默认开启。
bool prism_app_redirect_to_active_update_slot(const QStringList &arguments,
                                              bool slotRedirectEnabled);
bool prism_app_start_slot_executable(const QString &targetPath,
                                     const QStringList &arguments);
// Handle-table forms: these return monotonically increasing ids (0 when
// nothing was found), never raw addresses. Implemented in prism_host_shim.cpp
// on top of the shared table in shim_rootqml.cpp.
// 句柄表形式：返回单调递增 id（未找到时为 0），绝不返回裸地址。实现位于
// prism_host_shim.cpp，建立在 shim_rootqml.cpp 的共享句柄表上。
std::size_t prism_app_find_item(const std::unique_ptr<prism::App> &app, const QString &name);
bool prism_app_item_property_bool(const std::unique_ptr<prism::App> &app,
                                  std::size_t handle, const QString &prop);
std::size_t prism_app_root_object(const std::unique_ptr<prism::App> &app);
bool prism_app_register_object(prism::App &app, const QString &name,
                               QObject &object);

// ==================== Application-owned root QML 应用根 QML ====================
// Load one application root document through App::engine()->load() (the C++/
// Python `engine().load(url)` counterpart). Handles are raw addresses: they
// stay valid while the App lives and the object is not destroyed; a QtObject
// root's window lives below it as a QObject child.
// 经 App::engine()->load() 加载一个应用根文档（对应 C++/Python 的
// engine().load(url)）。句柄是裸地址：只要 App 存活且对象未销毁即有效；
// QtObject 根的窗口作为其 QObject 子对象位于它之下。
bool prism_app_load_root(std::size_t app, const QString &url);
std::size_t prism_app_child_at_id(std::size_t parentHandle, int index);
std::size_t prism_app_root_handle(std::size_t app);
bool prism_object_is_alive(std::size_t handle);
QString prism_object_object_name(std::size_t handle);

// Value-typed context properties, registered before load_root like any other
// context property. Registering a name that already holds another value type
// returns false instead of changing the type.
// 值类型上下文属性；与任何上下文属性一样必须在 load_root 之前注册。同名已持有
// 其他值类型时返回 false，而不是改类型。
bool prism_app_register_context_string(std::size_t app,
                                       const QString &name,
                                       const QString &value);
bool prism_app_register_context_bool(std::size_t app,
                                     const QString &name, bool value);
bool prism_app_register_context_int(std::size_t app,
                                    const QString &name, int value);
bool prism_app_register_context_real(std::size_t app,
                                     const QString &name, double value);
bool prism_app_register_context_string_list(std::size_t app,
                                            const QString &name,
                                            const QStringList &values);
bool prism_app_register_context_map(std::size_t app,
                                    const QString &name,
                                    const QVariantMap &values);
QString prism_app_context_string(std::size_t app,
                                 const QString &name);
bool prism_app_context_bool(std::size_t app,
                            const QString &name);
int prism_app_context_int(std::size_t app,
                          const QString &name);
double prism_app_context_real(std::size_t app,
                              const QString &name);
QStringList prism_app_context_string_list(std::size_t app,
                                          const QString &name);
QVariantMap prism_app_context_map(std::size_t app,
                                  const QString &name);

// ==================== Opaque QObject handles 不透明 QObject 句柄 ====================
//
// Host functions hand out monotonically increasing ids backed by QPointer
// entries in the handle table (shim_rootqml.cpp). Every entry below resolves
// the id through the table first and fails observably (false / invalid
// QVariant / no-op) when the App is gone or the object was destroyed — a
// destroyed object is never a dangling dereference. The Rust facade wraps an
// id in the opaque QmlObject type; raw addresses no longer cross this API.
// 宿主函数发出单调递增 id，由句柄表（shim_rootqml.cpp）的 QPointer 条目支撑。
// 下方每个入口先经句柄表解析 id，App 已销毁或对象已销毁时可观测地失败
// （false / 无效 QVariant / 空操作）——销毁的对象绝不是悬空解引用。Rust 门面把
// id 包进不透明 QmlObject 类型；裸地址不再过这套 API。
//
// Handle-table lifecycle: the Rust App sets the alive flag after construction
// and calls prism_handles_clear() from its Drop (which also clears the flag).
// 句柄表生命周期：Rust App 构造后置顶存活标志，Drop 时调
// prism_handles_clear()（同时清标志）。
QObject *prism_resolve_handle(std::size_t handle);

// C-ABI resolver for hosts outside the typed facade (iOS probe executable).
// Present only when build.rs defines PRISM_HOST_IOS_PROBE (the cargo
// `ios-probe` feature), so regular builds do not expose the symbol.
// 类型化门面之外宿主使用的 C ABI 解析器（iOS 探针可执行体）。仅当 build.rs
// 定义 PRISM_HOST_IOS_PROBE（cargo `ios-probe` feature）时存在，常规构建不
// 暴露该符号。
#ifdef PRISM_HOST_IOS_PROBE
extern "C" QObject *prism_host_resolve_object(std::size_t handle);
#endif
std::size_t prism_register_handle(QObject *object);

// Self-check only: deliver pending DeferredDelete events (see
// shim_rootqml.cpp). Declared only under PRISM_HOST_SELFCHECK.
// 仅自检使用：投递挂起的 DeferredDelete 事件（见 shim_rootqml.cpp）。仅在
// PRISM_HOST_SELFCHECK 下声明。
#ifdef PRISM_HOST_SELFCHECK
void prism_selfcheck_flush_deferred_delete();

#endif

void prism_handles_set_app_alive(bool alive);
void prism_handles_clear();

// One meta-object call with an optional single QVariant argument; returns
// whether the method was found and invoked. Also reads one object property
// as a QVariant. Implemented in shim_rootqml.cpp.
// 零个或一个 QVariant 参数的元对象调用；返回方法是否被找到并调用。另把一个对象
// 属性读为 QVariant。实现位于 shim_rootqml.cpp。
bool prism_object_invoke_qarg(std::size_t handle, const QString &name,
                              bool hasArg, const QVariant *arg);
QVariant prism_object_property_qvariant(std::size_t handle,
                                        const QString &prop);
void prism_object_set_property_bool(std::size_t handle, const QString &prop,
                                    bool value);
void prism_object_set_property_int(std::size_t handle, const QString &prop,
                                   int value);
void prism_object_set_property_real(std::size_t handle, const QString &prop,
                                    double value);
void prism_object_set_property_string(std::size_t handle, const QString &prop,
                                      const QString &value);

// Window control for an app-owned root window, mirroring Python's
// WindowCompatMixin forwards over the QQuickWindow found below one handle
// (implemented in shim_rootqml.cpp). `close` accepts the close directly;
// there is no Rust on_closing callback on this path yet.
// 自定义根窗口的窗口控制：对某个句柄之下找到的 QQuickWindow 转发 Python
// WindowCompatMixin 的同组调用（实现位于 shim_rootqml.cpp）。close 直接接受
// 关闭；此路径暂无 Rust 侧 on_closing 回调。
void prism_quick_window_show(std::size_t handle);
void prism_quick_window_activate(std::size_t handle);
void prism_quick_window_raise(std::size_t handle);
void prism_quick_window_hide(std::size_t handle);
bool prism_quick_window_close(std::size_t handle);
void prism_quick_window_show_maximized(std::size_t handle);
void prism_quick_window_show_minimized(std::size_t handle);
void prism_quick_window_show_normal(std::size_t handle);
bool prism_quick_window_is_visible(std::size_t handle);
bool prism_quick_window_is_maximized(std::size_t handle);
bool prism_quick_window_is_minimized(std::size_t handle);
void prism_quick_window_set_minimum_size(std::size_t object, int width,
                                         int height);
void prism_quick_window_set_maximum_size(std::size_t object, int width,
                                         int height);
QString prism_quick_window_title(std::size_t handle);
void prism_quick_window_resize(std::size_t object, int width, int height);

// QApplication-level values (mirrors of Python's App.processEvents and the
// setApplicationName/setApplicationVersion/setOrganizationName/
// setApplicationDisplayName passthroughs). Implemented in shim_rootqml.cpp.
// QApplication 级取值（对应 Python 的 App.processEvents 与
// setApplicationName/setApplicationVersion/setOrganizationName/
// setApplicationDisplayName 转发）。实现位于 shim_rootqml.cpp。
QString prism_qapp_application_name();
QString prism_qapp_application_version();
QString prism_qapp_organization_name();
QString prism_qapp_application_display_name();
void prism_qapp_process_events();
void prism_qapp_set_application_name(const QString &name);
void prism_qapp_set_application_version(const QString &version);
void prism_qapp_set_organization_name(const QString &name);
void prism_qapp_set_application_display_name(const QString &name);

void prism_window_set_title(prism::Window &window, const QString &title);
void prism_window_resize(prism::Window &window, int width, int height);
void prism_window_set_splash(prism::Window &window, bool enabled,
                             const QString &icon, const QString &title,
                             const QString &subtitle);
// The two semantics Python distinguishes, forwarded one-to-one so both hosts
// share a single authoritative implementation. prism_window_set_splash_enabled
// toggles only the switch; prism_window_configure_splash overwrites each of the
// three values only when non-empty and turns the surface on. The latter is
// deliberately not called show_splash: bridge_root.rs already declares a
// prism_window_show_splash taking an object handle, and both bridge modules
// merge into one C++ translation unit where cxx emits one symbol per name.
// Python 区分的两种语义，逐一对应转发，使两个宿主共用同一份权威实现。
// prism_window_set_splash_enabled 只切开关；prism_window_configure_splash 三项
// 分别只在非空时覆盖并确保开启。后者刻意不叫 show_splash：bridge_root.rs 已有
// 一个收对象句柄的同名声明，两个桥接模块合并进同一 C++ 翻译单元后 cxx 按名字
// 生成单一符号。
void prism_window_set_splash_enabled(prism::Window &window, bool enabled);
void prism_window_configure_splash(prism::Window &window, const QString &icon,
                                   const QString &title,
                                   const QString &subtitle);
int prism_window_add_page(prism::Window &window, const QString &url,
                          const QString &icon, const QString &text,
                          int position, bool selectable, bool visible,
                          const QString &parentText);
void prism_window_navigate_to(prism::Window &window, int index);
void prism_window_show(prism::Window &window);

// 排队建页与页面查询的转发（宿主没有 Python 侧 PageManager，须在导航之外建页）。
// Forwarding for queued creation and page queries (a host without the
// Python-side PageManager creates pages outside of navigation).
bool prism_window_ensure_page(prism::Window &window, int index);
bool prism_window_has_page(prism::Window &window, int index);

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
std::size_t prism_window_root_object(prism::Window &window);
// Grab the window's rendered scene and save it to path. false when the root
// is not a QQuickWindow; otherwise the save result is not asserted —
// QImage::save fails on a null image (qtbase v6.11.1
// src/gui/image/qimage.cpp:3951-3957 isNull() early-return,
// src/gui/image/qimagewriter.cpp:671-678 InvalidImageError), while the C++
// gallery prints its marker line without checking (cpp/gallery/main.cpp:126-
// 138). The Rust caller validates the file itself via image_size.
// Implementation lives in shim_window_events.cpp.
// 抓取窗口渲染场景并存到 path。根对象不是 QQuickWindow 返回 false；否则不对
// save 的结果下断言——QImage::save 对空图片报失败（qtbase v6.11.1
// src/gui/image/qimage.cpp:3951-3957 的 isNull() 早退、
// src/gui/image/qimagewriter.cpp:671-678 的 InvalidImageError），而 C++ 画廊
// 不检查两者照打标记行（cpp/gallery/main.cpp:126-138）。Rust 调用方自行用
// image_size 验证文件。实现位于 shim_window_events.cpp。
bool prism_window_grab_save(prism::Window &window, const QString &path);

// Android probe: the raw root object pointer as usize (0 = nullptr,
// before show()); the cxx bridge cannot carry raw pointers.
// Android 探针：根对象裸指针以 usize 表示（0 = 空，show() 前）；cxx 桥
// 不支持裸指针。
std::size_t prism_window_root_ptr(prism::Window &window);

// Android probe page check: recursively look for a QQuickItem with the
// given objectName under the window root (mirrors
// prism::Window::findChildByName, WindowNavigation.cpp:381-398; that
// method is not exported through the Rust facade). childItems() only,
// not children().
// Android 探针页检查：在窗口根子树中递归查找指定 objectName 的
// QQuickItem（镜像 prism::Window::findChildByName，
// WindowNavigation.cpp:381-398；该方法未导出到 Rust 门面）。只走
// childItems() 而非 children()。
bool prism_window_has_item_named(prism::Window &window, const QString &name);

// Android probe page diagnostics - FAILURE-TIME forensics only: the Rust
// probe calls this from the page-FAIL branch (android_probe.rs
// poll_checks), never on the success path. It checks the qrc resource
// path, lists the qrc directory (plus every ProbePage entry in the qrc
// tree), and rebuilds the page component with the same engine and URL,
// printing its status and every error. All output goes through logcat
// directly (RUST_HOST_ANDROID tag), bypassing the Qt message handler
// chain. It located the qrc alias miss (CI run 49789353995) and stays in
// the tree for future page-load failures.
// Android 探针页诊断（CI run 49784815456：页面加载失败的原因始终没进
// logcat）。检查 qrc 资源路径、列出 qrc 目录，并用同一 engine 与 URL 重建
// 页面组件，打印其 status 与每条 error。全部经 logcat 直接输出
// （RUST_HOST_ANDROID tag），绕过 Qt 消息处理器链路。
void prism_android_probe_page_diag(prism::Window &window);

// ConfigManager singleton facade. / ConfigManager 单例门面。
void prism_config_initialize(const QString &configPath, bool persistAppearance);
// Like prism_config_initialize but resolves the path through prism's own
// resolveConfigFilePath first, so hosts created with an empty config path
// (like the Rust gallery) can attach without a fatal path conflict.
// 与 prism_config_initialize 相同, 但先用 prism 的 resolveConfigFilePath
// 解析路径; 供以空配置路径创建的宿主（如 Rust 画廊）挂接而不触发致命冲突。
void prism_config_initialize_resolved(const QString &configPath, bool persistAppearance);
QString prism_config_path();
int prism_config_window_type();
bool prism_config_appearance_persistence_enabled();
bool prism_config_persistence_pending();
bool prism_config_wait_for_persistence(int timeoutMs);
QString prism_config_theme();
void prism_config_set_theme(const QString &value);
bool prism_config_lazy_loading();
void prism_config_set_lazy_loading(bool value);
QString prism_config_accent_color();
void prism_config_set_accent_color(const QString &value);

// Icon helpers from prism::Icon / prism::IconProvider.
// prism::Icon / prism::IconProvider 的图标助手。
QString prism_icon_path(const QString &name, int theme);
QString prism_icon_provider_path(const QString &name);
bool prism_icon_is_valid(const QString &name);
QString prism_icon_resolve_color(int theme, bool reverse);
void prism_icon_set_resource_root(const QString &root);

std::size_t prism_app_create_system_tray(prism::App &app, const QString &icon,
                                         const QString &tooltip,
                                         bool menuOnLeftClick);
void prism_tray_set_icon(prism::SystemTrayIcon &tray, const QString &icon);
void prism_tray_set_tool_tip(prism::SystemTrayIcon &tray,
                             const QString &tooltip);
void prism_tray_add_action(prism::SystemTrayIcon &tray, const QString &text,
                           rust::Box<ActionTriggeredCallback> callback,
                           const QString &actionId, const QString &icon,
                           const QString &shortcut, bool checkable,
                           bool checked, bool enabled, const QString &tooltip);
bool prism_tray_set_action_checked(prism::SystemTrayIcon &tray,
                                   const QString &actionId, bool checked);
bool prism_tray_set_action_enabled(prism::SystemTrayIcon &tray,
                                   const QString &actionId, bool enabled);
// Tray additions mirroring the Python SystemTray wrapper (see
// bridge.rs): C++ forwarders plus direct meta-object calls on the QML menu.
// 镜像 Python SystemTray 包装的托盘增补（见 bridge.rs）：C++ 转发器与对 QML
// 菜单的直接元对象调用。
QString prism_tray_tool_tip(const prism::SystemTrayIcon &tray);
bool prism_tray_is_visible(const prism::SystemTrayIcon &tray);
void prism_tray_set_visible(prism::SystemTrayIcon &tray, bool visible);
bool prism_tray_supports_messages();
void prism_tray_set_action_text(prism::SystemTrayIcon &tray,
                                const QString &actionId, const QString &text);
bool prism_tray_remove_action(prism::SystemTrayIcon &tray,
                              const QString &actionId);
void prism_tray_clear_actions(prism::SystemTrayIcon &tray);
bool prism_tray_update_action_property(prism::SystemTrayIcon &tray,
                                       const QString &actionId,
                                       const QString &prop,
                                       const QVariant &value);
void prism_tray_add_submenu(prism::SystemTrayIcon &tray, const QString &text,
                            const QString &icon, const QStringList &childIds,
                            const QStringList &childTexts,
                            const QStringList &childIcons);
// Store QML facade install/remove (see store_qml.rs); the generated QObject
// type comes from the bridge module's own cxx-qt header.
// Store QML 门面的安装/移除（见 store_qml.rs）；生成的 QObject 类型来自桥接
// 模块自己的 cxx-qt 头文件。
class StoreQmlFacade;
bool prism_store_facade_install(std::size_t appAddress,
                                const prism::Store &store,
                                const QString &name,
                                const StoreQmlFacade &facade);
StoreQmlFacade *prism_store_facade_create();
class StoreBinding;
std::size_t prism_store_binding_create();
bool prism_store_facade_remove(const prism::Store &store);


// QVariant-typed store access used by the QML facade invokables. QML 门面
// invokable 使用的 QVariant 型 store 访问。
QVariant prism_store_get_variant(prism::Store *store, const QString &key);
void prism_store_set_variant(prism::Store *store, const QString &key,
                             const QVariant &value, bool force);

// Per-key binding support used by Store::bind_qml (see store_qml.rs): one
// watch per (store, key) plus its teardown, mirroring Python's StoreBinding
// watch subscription and close().
// Store::bind_qml（见 store_qml.rs）使用的按键绑定支持：每个 (store, 键) 一个
// watch 及其拆除，镜像 Python 的 StoreBinding watch 订阅与 close()。
bool prism_store_binding_watch(prism::Store *store, const QString &key);
bool prism_store_binding_disconnect(prism::Store *store, const QString &key);
// Keyed by the facade's handle-table id; the implementation resolves it
// through the installed-entry tables. Returns empty containers for unknown
// handles.
// 以门面的句柄表 id 为键；实现经已安装条目表解析。未知句柄返回空容器。
// Host-shell window extensions mirroring the Python Window API (see
// bridge_root.rs and shim_rootqml.cpp); dead handles fail observably.
// 镜像 Python Window API 的宿主外壳窗口扩展（见 bridge_root.rs 与
// shim_rootqml.cpp）；失效句柄可观测地失败。
std::size_t prism_window_shell_object(std::size_t handle);
bool prism_window_set_language(std::size_t handle, const QString &language);
void prism_window_show_splash(std::size_t handle);
bool prism_window_set_parent_item(std::size_t child, std::size_t parent);
std::size_t prism_window_content_item(std::size_t windowHandle);
std::size_t prism_app_last_root_handle(std::size_t appAddress);

QMap<QString, QVariant> prism_store_facade_snapshot(prism::Store *store);

bool prism_tray_set_about_to_show_callback(
    const prism::SystemTrayIcon &tray, rust::Box<AboutToShowCallback> callback);
void prism_tray_add_separator(prism::SystemTrayIcon &tray);
void prism_tray_show_message(prism::SystemTrayIcon &tray, const QString &title,
                             const QString &message, int icon, int msecs);
void prism_tray_show(prism::SystemTrayIcon &tray);
void prism_tray_hide(prism::SystemTrayIcon &tray);
bool prism_tray_is_available();
bool prism_tray_uses_prism_menu(const prism::SystemTrayIcon &tray);
bool prism_tray_set_activated_callback(
    const prism::SystemTrayIcon &tray, rust::Box<TrayActivatedCallback> callback);
bool prism_tray_set_message_clicked_callback(
    const prism::SystemTrayIcon &tray, rust::Box<MessageClickedCallback> callback);
int prism_host_run_tray_checks(prism::SystemTrayIcon &tray);
int prism_host_callback_count(int kind);

prism::Updater *prism_app_enable_auto_update(std::size_t appAddress,
                                             const QString &repo,
                                             const QString &currentVersion,
                                             const QString &assetKeyword);
void prism_updater_set_api_base_url(prism::Updater &updater,
                                    const QString &url);
QString prism_updater_api_base_url(const prism::Updater &updater);
QString prism_updater_repository(const prism::Updater &updater);
QString prism_updater_current_version(const prism::Updater &updater);
bool prism_updater_require_artifact_digest(const prism::Updater &updater);
void prism_updater_set_require_artifact_digest(prism::Updater &updater,
                                               bool required);
void prism_updater_check_for_update(prism::Updater &updater);
void prism_updater_download_update(prism::Updater &updater, const QString &url);
bool prism_updater_open_in_browser(prism::Updater &updater, const QString &url);
bool prism_updater_run_installer_and_quit(prism::Updater &updater,
                                          const QString &installerPath,
                                          const QString &silentArgs);
bool prism_updater_set_update_available_callback(
    const prism::Updater &updater, rust::Box<UpdateAvailableCallback> callback);
bool prism_updater_set_up_to_date_callback(
    const prism::Updater &updater, rust::Box<UpToDateCallback> callback);
bool prism_updater_set_check_failed_callback(
    const prism::Updater &updater, rust::Box<CheckFailedCallback> callback);
bool prism_updater_set_download_progress_callback(
    const prism::Updater &updater, rust::Box<DownloadProgressCallback> callback);
bool prism_updater_set_download_finished_callback(
    const prism::Updater &updater, rust::Box<DownloadFinishedCallback> callback);
bool prism_updater_set_download_failed_callback(
    const prism::Updater &updater, rust::Box<DownloadFailedCallback> callback);

// Install-strategy support (stage-2 parity): validate one strategy string,
// set it on the updater, stage an installer for the next launch, and listen
// to the dual-slot preparation signals. Implemented in shim_services.cpp on
// top of prism::Updater / update_slots.
// 安装策略支持（阶段 2 对齐）：校验策略字符串、在更新器上设置策略、把安装包
// 暂存到下次启动，以及监听双槽准备信号。实现位于 shim_services.cpp，构建在
// prism::Updater / update_slots 之上。
bool prism_updater_install_strategy(const QString &strategy);
QString prism_updater_get_install_strategy(const prism::Updater &updater);
void prism_updater_set_install_strategy(const prism::Updater &updater,
                                        const QString &strategy);
bool prism_updater_stage_installer_for_next_launch(
    const prism::Updater &updater, const QString &installerPath,
    const QString &silentArgs);
bool prism_updater_set_preparation_finished_callback(
    const prism::Updater &updater,
    rust::Box<PreparationFinishedCallback> callback);
bool prism_updater_set_preparation_failed_callback(
    const prism::Updater &updater, rust::Box<PreparationFailedCallback> callback);

// Updater runtime verification helpers. Implemented in shim_updater_runtime.cpp
// and compiled only with the `selfcheck` feature.
// 更新器运行时验证助手；实现位于 shim_updater_runtime.cpp，仅在 `selfcheck`
// feature 下编译。
bool prism_host_selfcheck_install_browser_handler();
void prism_host_selfcheck_uninstall_browser_handler();
QString prism_host_selfcheck_captured_browser_url();
int prism_host_selfcheck_browser_handler_invocations();
bool prism_host_selfcheck_browser_handler_installed();
bool prism_host_selfcheck_post_updater_check(prism::Updater &updater);

std::unique_ptr<prism::TableListModel> prism_table_model_new();
void prism_table_model_set_items(prism::TableListModel &model,
                                 const QList<QVariant> &items);
int prism_table_model_count(const prism::TableListModel &model);
QMap<QString, QVariant> prism_table_model_get_row(
    const prism::TableListModel &model, int index);

std::unique_ptr<prism::SqlListModel> prism_sql_model_new();
bool prism_sql_model_open_database(prism::SqlListModel &model,
                                   const QString &path);
void prism_sql_model_set_page_size(prism::SqlListModel &model, int pageSize);
void prism_sql_model_set_cursor_columns(prism::SqlListModel &model,
                                        const QStringList &columns);
void prism_sql_model_set_query(prism::SqlListModel &model, const QString &sql,
                               const QString &countSql,
                               const QList<QVariant> &params);
void prism_sql_model_refresh(prism::SqlListModel &model);
int prism_sql_model_count(const prism::SqlListModel &model);
QMap<QString, QVariant> prism_sql_model_get_row(prism::SqlListModel &model,
                                                int index);
// Attach a Rust route callback. The bridge owns it as a QObject child of the
// model, so it outlives the model's own destructor body and is released after
// the model. `setRouter` on the C++ side does not take ownership.
// 挂接 Rust 路由回调。桥接以模型的 QObject 子对象持有它，因此它比模型自身
// 析构体存活更久，并在模型之后释放。C++ 侧 setRouter 不接管所有权。
bool prism_sql_model_set_router(prism::SqlListModel &model,
                                rust::Box<SqlRouterCallback> callback);
// Detach the router and drop its callback.
// 解绑路由并释放其回调。
void prism_sql_model_clear_router(prism::SqlListModel &model);

bool prism_app_register_table_model(prism::App &app, const QString &name,
                                    prism::TableListModel *model);
bool prism_app_register_sql_model(prism::App &app, const QString &name,
                                  prism::SqlListModel *model);
bool prism_host_create_model_probe_database(const QString &path);
// Create one router shard: ids first_id + i*step, names row_<id>.
// 创建一个路由 shard：id 为 first_id + i*step，名字为 row_<id>。
bool prism_host_create_router_shard_database(const QString &path, int firstId,
                                             int step, int rows);
int prism_host_run_model_checks(QQuickWindow *window);
void prism_host_set_warning_phase(int phase);

// Gallery smoke support: install the counting Qt message handler and point
// its warning log at <artifactDir>. Declared here because the cxx-qt
// generated bridge only includes this header; the definition lives in
// selfcheck_attachment.cpp behind the same macro.
// 画廊冒烟支持: 安装计数版 Qt 消息处理器, 并把告警日志写到
// <artifactDir>。声明必须放在本头文件——cxx-qt 生成的 bridge 只 include
// 它; 定义在 selfcheck_attachment.cpp, 由同一宏门控。
// Self-check build only (build.rs defines the macro with the feature).
// 仅 selfcheck 构建提供（build.rs 随 feature 定义该宏）。
#ifdef PRISM_HOST_SELFCHECK
void prism_host_gallery_install_warning_handler(const QString &artifactDir);
bool prism_host_gallery_register_resources(const QString &rccPath);
#endif

void prism_close_event_ignore(prism::WindowCloseEvent &event);
void prism_close_event_request_hide(prism::WindowCloseEvent &event);
bool prism_window_set_bottom_callback(
    prism::Window &window, rust::Box<BottomClickedCallback> callback);
bool prism_window_set_current_page_callback(
    prism::Window &window, rust::Box<CurrentPageChangedCallback> callback);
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

void prism_log_debug(const QString &message, const QString &tag);
void prism_log_info(const QString &message, const QString &tag);
void prism_log_warning(const QString &message, const QString &tag);
void prism_log_error(const QString &message, const QString &tag);
void prism_log_set_level(int level);

std::unique_ptr<prism::Store> prism_store_new(const QString &name);
void prism_store_define(prism::Store *store, const QString &key);
void prism_store_define_bool(prism::Store *store, const QString &key, bool value);
void prism_store_define_i32(prism::Store *store, const QString &key, int value);
void prism_store_define_i64(prism::Store *store, const QString &key,
                            std::int64_t value);
void prism_store_define_f64(prism::Store *store, const QString &key, double value);
void prism_store_define_string(prism::Store *store, const QString &key,
                               const QString &value);
void prism_store_set_bool(prism::Store *store, const QString &key, bool value,
                          bool force);
void prism_store_set_i32(prism::Store *store, const QString &key, int value,
                         bool force);
void prism_store_set_i64(prism::Store *store, const QString &key,
                         std::int64_t value, bool force);
void prism_store_set_f64(prism::Store *store, const QString &key, double value,
                         bool force);
void prism_store_set_string(prism::Store *store, const QString &key,
                            const QString &value, bool force);
void prism_store_set_null(prism::Store *store, const QString &key, bool force);
int prism_store_get_kind(const prism::Store *store, const QString &key);
bool prism_store_get_bool(const prism::Store *store, const QString &key);
int prism_store_get_i32(const prism::Store *store, const QString &key);
std::int64_t prism_store_get_i64(const prism::Store *store,
                                 const QString &key);
double prism_store_get_f64(const prism::Store *store, const QString &key);
QString prism_store_get_string(const prism::Store *store, const QString &key);
void prism_store_reset(prism::Store *store, const QString &key);
std::unique_ptr<prism::BatchGuard> prism_store_batch(prism::Store *store);
std::uint64_t prism_store_watch(prism::Store *store, const QString &key,
                                rust::Box<WatchCallback> callback);
std::uint64_t prism_store_watch_all(prism::Store *store,
                                    rust::Box<GlobalWatchCallback> callback);
void prism_store_unwatch(std::uint64_t token);

std::unique_ptr<prism::SingleInstance> prism_single_instance_new(
    const QString &appId, rust::Box<SecondInstanceCallback> callback);
bool prism_single_instance_is_running(const prism::SingleInstance &single);
bool prism_single_instance_set_activate_callback(
    const prism::SingleInstance &single,
    rust::Box<ActivateRequestedCallback> callback);
QString prism_single_instance_app_id(const prism::SingleInstance &single);
// Quit the running QCoreApplication; a no-op when none exists.
// 退出正在运行的 QCoreApplication；没有实例时为空操作。
void prism_quit();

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
                             int secondIndex, int modelIndex,
                             const QString &artifactDir,
                             const QString &backendName,
                             bool secondAppRejected);

// ==================== Observability 观测入口 ====================
// Include-guarded because two include roots (src/ and the cxx-qt mirror at
// cxxqtbuild/include/prismqml/) expose this header under different names.
// 带包含守卫：两个 include 根（src/ 与 cxx-qt 镜像 cxxqtbuild/include/
// prismqml/）以不同名字暴露同一头文件。
#ifndef PRISM_HOST_SHIM_H
#define PRISM_HOST_SHIM_H
// Facade declarations over prism::crash / prism::obs implemented in
// shim_observability.cpp. The observation listener uses C linkage with raw
// pointers so the Rust raw_ffi declaration matches exactly.
// 建立在 shim_observability.cpp 上的 prism::crash / prism::obs 门面声明。
// 观测 listener 使用 C 链接 + 裸指针，使 Rust raw_ffi 声明精确匹配。

// Obs listener trampoline: severity, tag, rendered message (with the
// [QtContext] suffix at Warning+), category, file, line, function.
// 观测 listener trampoline：严重级别、标签、渲染后消息（Warning+ 含
// [QtContext] 后缀）、类别、文件、行号、函数。
using PrismObsCallback = void (*)(int, const QString &, const QString &,
                                  const QString &, const QString &, int,
                                  const QString &);

bool prism_crash_install(int max_reports, int max_age_days,
                         int max_size_mb);
// Store the Rust listener trampoline and (re)install prism::obs. C linkage
// with raw pointers so the Rust raw_ffi declaration matches this exact
// signature (a C++-mangled QString signature would not resolve against it).
// 存储 Rust listener trampoline 并（重新）安装 prism::obs。C 链接 + 裸指针，
// 使 Rust raw_ffi 声明与之精确匹配（C++ 修饰的 QString 签名无法对其解析）。
extern "C" void prism_obs_set_listener(void (*callback)(int, const char *,
                                                        const char *,
                                                        const char *,
                                                        const char *, int,
                                                        const char *));
// Raw C-linkage forms used by the Rust raw_ffi block; no QString construction
// on purpose. The crash reporter now delegates to a dynamically loaded
// sentry runtime, so only installation state and directory paths remain.
// Rust raw_ffi 块使用的裸 C 链接形式；刻意不依赖 QString 构造。崩溃上报器现
// 委托给动态加载的 sentry 运行时，只剩安装状态与目录路径。
extern "C" bool prism_crash_is_installed();
// Capture one panic as a sentry event and abort. The backtrace travels inside
// `text`, captured by the Rust side through std::backtrace; the C++ side takes
// no frame addresses. Defined in shim_observability.cpp.
// 把一次 panic 捕获为 sentry 事件后 abort。栈回溯随 `text` 传递（Rust 侧经
// std::backtrace 捕获）；C++ 侧不接收帧地址。定义在 shim_observability.cpp。
extern "C" void prism_host_capture_panic_event_and_abort(
        const char *text, size_t text_len);
QString prism_host_crash_runtime_dir();
QString prism_host_crash_database_dir();
QString prism_host_obs_diagnostic_snapshot();
QStringList prism_host_obs_take_collected_warnings();
int prism_host_log_resolve_level();
#endif  // PRISM_HOST_SHIM_H
