// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// PrismQML C++ 宿主 - 崩溃上报实现（镜像 Python core/crash_reporter.py）。
//
// The pinned sentry-native runtime is loaded dynamically, exactly like
// Python's ctypes path: no link-time dependency, missing files log and
// return false. Directory convention (reported to stage 5): `<exe directory>/
// crash/` on Windows/Linux and `Contents/Frameworks/crash/` inside a macOS
// .app bundle; PRISM_CRASH_RUNTIME_DIR overrides it for development/tests.
// 固定版本 sentry-native 运行时按 Python ctypes 同样方式动态加载：无链接期
// 依赖，文件缺失记日志并返回 false。目录约定（已报阶段 5）：Windows/Linux
// 为 `<可执行文件目录>/crash/`，macOS .app 内为 `Contents/Frameworks/crash/`；
// PRISM_CRASH_RUNTIME_DIR 供开发/测试覆盖。
#include "prism/CrashReporter.h"

#include "prism/Logger.h"

#include <QCoreApplication>
#include <QDir>
#include <QFileInfo>
#include <QRegularExpression>
#include <QSet>
#include <QStandardPaths>

#include <mutex>

#if defined(_WIN32)
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#else
#include <dlfcn.h>
#endif

namespace prism {
namespace crash {

// Mirrors crash_reporter.py constants.
// 镜像 crash_reporter.py 常量。
namespace {

constexpr const char *kRuntimeDirEnv = "PRISM_CRASH_RUNTIME_DIR";
constexpr const char *kDatabaseSubdir = "crashpad";
// SENTRY_CACHE_KEEP_ALWAYS makes the cache_max_* limits govern crash reports
// (sentry.h 0.17.5, SENTRY_CACHE_KEEP_ALWAYS = 2).
// SENTRY_CACHE_KEEP_ALWAYS 使 cache_max_* 上限作用于崩溃报告（sentry.h 0.17.5 中值为 2）。
constexpr int kCacheKeepAlways = 2;
constexpr long long kSecondsPerDay = 24LL * 60LL * 60LL;
constexpr long long kBytesPerMb = 1024LL * 1024LL;
// Interpreter names; every script run by that interpreter would share them.
// 解释器名；由它运行的所有脚本都会共用。
const QRegularExpression kInterpreterName(
        QStringLiteral("^pythonw?(\\d+(\\.\\d+)?)?$"),
        QRegularExpression::CaseInsensitiveOption);

struct SentrySymbols {
    void *(*optionsNew)();
    void (*setPathUtf16)(void *, const wchar_t *);   // ..._database_pathw / _pathw
    void (*setPathUtf8)(void *, const char *);       // ..._path (POSIX)
    void (*setBool)(void *, int);                    // auto_session_tracking etc.
    void (*setSizeT)(void *, size_t);                // cache_max_items/_size
    void (*setInt64)(void *, long long);             // cache_max_age
    int (*init)(void *);
    void (*close)();
};

SentrySymbols g_symbols;
QString g_installedDir;
// The sentry library handle retained at install time so the capture path can
// resolve its exported functions without re-searching the load path.
// 安装期保留的 sentry 库句柄，使捕获路径无需重搜加载路径即可解析其导出函数。
void *g_libraryHandle = nullptr;

// Single conversion point for every dlsym/GetProcAddress result: clang rejects
// static_cast from void* to function pointers while MSVC allows it, so all
// symbol casts go through this template.
// 每个 dlsym/GetProcAddress 结果的唯一转换点：clang 拒绝 void* 到函数指针的
// static_cast 而 MSVC 容忍，故全部符号转换经此模板。
template <class Fn>
Fn symbolAs(void *pointer) {
    return reinterpret_cast<Fn>(pointer);
}
QString executableDirectory() {
    const QString path = QCoreApplication::applicationFilePath();
    return path.isEmpty() ? QDir::currentPath() : QFileInfo(path).absolutePath();
}

// Fallback names Qt derives when no application name was set, mirroring
// Python's _fallback_names(): program path and arguments()[0], by file name
// and stem.
// Qt 未设置应用名时推导的回退名，镜像 Python 的 _fallback_names()：程序路径与
// arguments()[0]，取文件名与词干。
QSet<QString> fallbackNames() {
    QSet<QString> names;
    QStringList programs;
    const QString exe = QCoreApplication::applicationFilePath();
    if (!exe.isEmpty())
        programs << exe;
    const QStringList args = QCoreApplication::arguments();
    if (args.size() > 1)
        programs << args.at(1);
    for (const QString &program : programs) {
        const QFileInfo info(program);
        if (!info.fileName().isEmpty())
            names.insert(info.fileName().toLower());
        if (!info.completeBaseName().isEmpty())
            names.insert(info.completeBaseName().toLower());
    }
    return names;
}

void closeAtExit() {
    if (g_symbols.close != nullptr)
        g_symbols.close();
}

}  // namespace

QString databaseDirectory() {
    const QString name = QCoreApplication::applicationName().trimmed();
    if (name.isEmpty() || kInterpreterName.match(name).hasMatch()
            || fallbackNames().contains(name.toLower()))
        return QString();
    const QString location = QStandardPaths::writableLocation(
            QStandardPaths::AppLocalDataLocation);
    if (location.isEmpty())
        return QString();
    return QDir(location).filePath(QString::fromUtf8(kDatabaseSubdir));
}

QString runtimeDirectory() {
    const QString configured = QString::fromLocal8Bit(qgetenv(kRuntimeDirEnv));
    if (!configured.isEmpty())
        return QDir(configured).absolutePath();
#if defined(__APPLE__)
    // Inside a .app bundle the executable lives in Contents/MacOS/, so the
    // runtime directory is two levels up plus crash/.
    // .app 包内可执行文件在 Contents/MacOS/，运行时目录为上两级下的 crash/。
    // QDir::path() returns the clean absolute path of this directory; absolutePath(String) is a QObject-member overload that does not apply here.
    // QDir::path() 返回本目录的整洁绝对路径；absolutePath(String) 是QObject 成员重载，此处不适用。
    return QDir(QDir(executableDirectory()).filePath(
                   QStringLiteral("../../Frameworks/crash"))).path();
#else
    return QDir(executableDirectory()).filePath(QStringLiteral("crash"));
#endif
}

bool install(const Options &options) {
    static std::mutex mutex;
    std::lock_guard<std::mutex> guard(mutex);
    if (!g_installedDir.isEmpty()) {
        log::warning(QStringLiteral("[CrashReporter] 已在 %1 启用，忽略重复调用")
                             .arg(g_installedDir));
        return true;
    }
    if (options.maxReports < 0 || options.maxAgeDays < 0 || options.maxSizeMb < 0) {
        log::error(QStringLiteral("[CrashReporter] 限额必须非负"));
        return false;
    }

#if !defined(_WIN32) && !defined(__APPLE__) && !defined(__linux__)
    // Android/iOS/WASM: the out-of-process Crashpad pair is not packaged for
    // these targets; record the gap instead of failing silently at a lower
    // level. Documented in the README platform notes.
    // Android/iOS/WASM：进程外 Crashpad 组合未随这些目标打包；直接记录缺口而
    // 不在底层静默失败。README 平台说明已记录。
    log::warning(QStringLiteral("[CrashReporter] 不支持的平台，跳过安装"));
    return false;
#else
    const QString database = databaseDirectory();
    if (database.isEmpty()) {
        log::error(QStringLiteral(
                "[CrashReporter] 未设置专属应用名且未传 database_dir，拒绝启用"));
        return false;
    }
    QDir().mkpath(database);

    const QString runtime = runtimeDirectory();
#if defined(_WIN32)
    const QString libraryName = QStringLiteral("sentry.dll");
    const QString handlerName = QStringLiteral("crashpad_handler.exe");
#elif defined(__APPLE__)
    const QString libraryName = QStringLiteral("libsentry.dylib");
    const QString handlerName = QStringLiteral("crashpad_handler");
#else
    const QString libraryName = QStringLiteral("libsentry.so");
    const QString handlerName = QStringLiteral("crashpad_handler");
#endif
    const QString libraryPath = QDir(runtime).filePath(libraryName);
    const QString handlerPath = QDir(runtime).filePath(handlerName);
    if (!QFileInfo::exists(libraryPath) || !QFileInfo::exists(handlerPath)) {
        log::warning(QStringLiteral("[CrashReporter] 未找到崩溃运行时: %1").arg(runtime));
        return false;
    }

    void *handle = nullptr;
#if defined(_WIN32)
    handle = reinterpret_cast<void *>(LoadLibraryW(
            reinterpret_cast<const wchar_t *>(libraryPath.utf16())));
#else
    // glibc requires exactly one binding mode; RTLD_NOW surfaces missing
    // symbols at load time instead of at first call.
    // glibc 要求 mode 恰好带一个绑定方式；RTLD_NOW 在加载期而非首次调用时
    // 暴露缺失符号。
    handle = dlopen(libraryPath.toUtf8().constData(), RTLD_NOW | RTLD_LOCAL);
#endif
    if (handle != nullptr)
        g_libraryHandle = handle;
    if (handle == nullptr) {
#if !defined(_WIN32)
        const char *detail = dlerror();
        log::error(QStringLiteral("[CrashReporter] 加载 %1 失败: %2")
                           .arg(libraryPath)
                           .arg(detail != nullptr ? QString::fromUtf8(detail)
                                                    : QStringLiteral("unknown")));
#else
        log::error(QStringLiteral("[CrashReporter] 加载 %1 失败 ( GetLastError=%2 )")
                           .arg(libraryPath)
                           .arg(GetLastError()));
#endif
        return false;
    }

    auto resolve = [handle](const char *name) -> void * {
#if defined(_WIN32)
        return reinterpret_cast<void *>(
                GetProcAddress(static_cast<HMODULE>(handle), name));
#else
        return dlsym(handle, name);
#endif
    };
    // clang rejects static_cast<void*(*)()>(void*); reinterpret_cast is the
    // portable form on both MSVC and clang.
    // clang 拒绝 static_cast<void*(*)()>(void*)；reinterpret_cast 在 MSVC 与
    // clang 上均可移植。

    SentrySymbols symbols;
    symbols.optionsNew =
            symbolAs<void *(*)()>(resolve("sentry_options_new"));
    // Declared before the platform split: both branches assign it.
    // 在平台分支前声明：两个分支都对其赋值。
    void *handlerSetter = nullptr;
#if defined(_WIN32)
    symbols.setPathUtf16 = symbolAs<void (*)(void *, const wchar_t *)>(
            resolve("sentry_options_set_database_pathw"));
    handlerSetter = resolve("sentry_options_set_handler_pathw");
#else
    symbols.setPathUtf8 =
            symbolAs<void (*)(void *, const char *)>(
                    resolve("sentry_options_set_database_path"));
    handlerSetter = resolve("sentry_options_set_handler_path");
#endif
    void *keepSetter = resolve("sentry_options_set_cache_keep");
    symbols.setSizeT = symbolAs<void (*)(void *, size_t)>(resolve(
            "sentry_options_set_cache_max_items"));
    symbols.setInt64 =
            symbolAs<void (*)(void *, long long)>(resolve(
                    "sentry_options_set_cache_max_age"));
    void *sizeSetter = resolve("sentry_options_set_cache_max_size");
    symbols.setBool =
            symbolAs<void (*)(void *, int)>(resolve(
                    "sentry_options_set_auto_session_tracking"));
    symbols.init = symbolAs<int (*)(void *)>(resolve("sentry_init"));
    symbols.close = symbolAs<void (*)()>(resolve("sentry_close"));
    if (symbols.optionsNew == nullptr || symbols.setPathUtf16 == nullptr
            || symbols.setPathUtf8 == nullptr || handlerSetter == nullptr
            || keepSetter == nullptr || symbols.setSizeT == nullptr
            || symbols.setInt64 == nullptr || sizeSetter == nullptr
            || symbols.setBool == nullptr || symbols.init == nullptr) {
        log::error(QStringLiteral("[CrashReporter] sentry 符号解析失败"));
        return false;
    }

    void *opts = symbols.optionsNew();
    if (opts == nullptr) {
        log::error(QStringLiteral("[CrashReporter] sentry_options_new 失败"));
        return false;
    }
#if defined(_WIN32)
    const wchar_t *databaseWide =
            reinterpret_cast<const wchar_t *>(database.utf16());
    const wchar_t *handlerWide =
            reinterpret_cast<const wchar_t *>(handlerPath.utf16());
    symbols.setPathUtf16(opts, databaseWide);
    symbolAs<void (*)(void *, const wchar_t *)>(handlerSetter)(opts, handlerWide);
#else
    symbols.setPathUtf8(opts, database.toUtf8().constData());
    symbolAs<void (*)(void *, const char *)>(handlerSetter)(
            opts, handlerPath.toUtf8().constData());
#endif
    // Mirror Python's _configure(): session tracking off, cache_keep makes the
    // limits govern crash reports, then the three limits.
    // 镜像 Python 的 _configure()：关会话跟踪、cache_keep 使上限作用于崩溃报告，
    // 再设三项限额。
    symbols.setBool(opts, 0);
    symbolAs<void (*)(void *, int)>(keepSetter)(opts, kCacheKeepAlways);
    symbols.setSizeT(opts, static_cast<size_t>(options.maxReports));
    symbols.setInt64(opts, static_cast<long long>(options.maxAgeDays) * kSecondsPerDay);
    symbolAs<void (*)(void *, size_t)>(sizeSetter)(
            opts, static_cast<size_t>(options.maxSizeMb)
                          * static_cast<size_t>(kBytesPerMb));
    // sentry_init takes ownership of options, also on failure.
    // 无论成败 options 都归 sentry_init。
    const int status = symbols.init(opts);
    if (status != 0) {
        log::error(QStringLiteral("[CrashReporter] sentry_init 返回 %1").arg(status));
        return false;
    }
    g_symbols = symbols;
    g_installedDir = database;
    std::atexit(&closeAtExit);
    log::info(QStringLiteral("[CrashReporter] 崩溃转储已启用: %1").arg(database));
    return true;
#endif  // platform support gate
}

// ==================== Panic event capture panic 事件捕获 ====================

namespace {

// Render one instruction address as "module+offset". dli_fname/dli_sname
// come from the dynamic loader tables: best effort, and this runs inside the
// panic hook (heap already in play there), not a raw OS signal handler.
// Windows keeps the symbol unresolved on purpose - the minidump carries the
// stack; dbghelp resolution would need extra heap work during teardown.
// 把一个指令地址渲染为"模块+偏移"。dli_fname/dli_sname 来自动态加载器表：
// 尽力而为；运行在 panic hook 内（该处本就使用堆），不在裸 OS 信号处理器内。
// Windows 刻意不解析符号——minidump 自带栈；dbghelp 解析需在拆解期做额外堆工作。
#if defined(_WIN32)
QString describeFrame(void *address) {
    return QStringLiteral("0x")
            + QString::number(
                    reinterpret_cast<unsigned long long>(address), 16);
}
#else
QString describeFrame(void *address) {
    Dl_info info;
    std::memset(&info, 0, sizeof(info));
    if (dladdr(address, &info) != 0) {
        const char *name = info.dli_sname != nullptr ? info.dli_sname : info.dli_fname;
        if (name != nullptr && name[0] != '\0') {
            const long long offset = reinterpret_cast<long long>(address)
                    - reinterpret_cast<long long>(
                            info.dli_saddr != nullptr ? info.dli_saddr : info.dli_fbase);
            return QString::fromUtf8(name) + QStringLiteral("+0x")
                    + QString::number(offset < 0 ? -offset : offset, 16);
        }
    }
    return QString();
}
#endif

}  // namespace


// ==================== Runtime symbol resolution 运行时符号解析 ====================

void *resolveRuntimeSymbol(const char *name) {
    if (name == nullptr || g_libraryHandle == nullptr)
        return nullptr;
#if defined(_WIN32)
    return reinterpret_cast<void *>(
            GetProcAddress(static_cast<HMODULE>(g_libraryHandle), name));
#else
    return dlsym(g_libraryHandle, name);
#endif
}

void capturePanicEventAndAbort(const QString &text, void **frames, int frameCount) {
    // Frames first: the capture path allocates, abort() ends everything.
    // 先取帧：捕获路径会分配内存，abort() 结束一切。
    QStringList rendered;
    if (frames != nullptr) {
        for (int index = 0; index < frameCount; ++index) {
            const QString frame = describeFrame(frames[index]);
            if (!frame.isEmpty())
                rendered << frame;
        }
    }
    // Minimal event: message text, platform marker, and one extra per frame.
    // 最小事件：消息文本、平台标记，以及每帧一条附加信息。
    if (!g_installedDir.isEmpty()) {
        using ValueNewObjectFn = void *(*)();
        using ValueNewStringFn = void *(*)(const char *);
        using ValueSetKeyFn = int (*)(void *, const char *, void *);
        using CaptureEventFn = void *(*)(void *);
        // reinterpret_cast, not static_cast: clang rejects void* -> function
        // pointer conversions through static_cast (MSVC tolerates them).
        // 用 reinterpret_cast 而非 static_cast：clang 拒绝经 static_cast 的
        // void* 到函数指针转换（MSVC 容忍）。
        auto newValueObject = symbolAs<ValueNewObjectFn>(
                resolveRuntimeSymbol("sentry_value_new_object"));
        auto newValueString = symbolAs<ValueNewStringFn>(
                resolveRuntimeSymbol("sentry_value_new_string"));
        auto setByKey = symbolAs<ValueSetKeyFn>(
                resolveRuntimeSymbol("sentry_value_set_by_key"));
        auto captureEvent = symbolAs<CaptureEventFn>(
                resolveRuntimeSymbol("sentry_capture_event"));
        if (newValueObject != nullptr && newValueString != nullptr
                && setByKey != nullptr && captureEvent != nullptr) {
            const QByteArray textUtf8 = text.toUtf8();
            void *event = newValueObject();
            if (event != nullptr) {
                void *messageValue = newValueString(textUtf8.constData());
                if (messageValue != nullptr)
                    setByKey(event, "message", messageValue);
                void *platform = newValueString("rust_panic");
                if (platform != nullptr)
                    setByKey(event, "platform", platform);
                for (const QString &frame : rendered) {
                    const QByteArray frameUtf8 = frame.toUtf8();
                    void *item = newValueString(frameUtf8.constData());
                    if (item != nullptr)
                        setByKey(event, "crash_frames_json", item);
                }
                captureEvent(event);
            }
        }
    }
    std::abort();
}

}  // namespace crash
}  // namespace prism