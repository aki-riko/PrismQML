// coding: utf-8
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// PrismQML C++ 宿主 - CrashReporter 实现
//
// Async-signal-safety contract 异步信号安全契约:
// runCrash() and everything below it executes inside an SEH filter or a
// POSIX signal handler, so it uses only: raw Win32 / POSIX file calls, the
// Windows Sym* family (reads loaded-module tables into our fixed static
// buffers), hand-written formatting into one fixed static buffer, and the
// exception information handed to us. No CRT malloc, no locks, no Qt calls
// (install() snapshots app name/version and the record path as plain UTF-8
// first), no std::string, no localtime on Windows. All QString / QFile work
// lives in the non-signal API surface.
// runCrash() 及其以下全部运行在 SEH filter 或 POSIX 信号处理器内，因此只用：
// 裸 Win32/POSIX 文件调用、Windows Sym*（只读已加载模块表进我们的固定静态
// 缓冲）、手写格式化进单一固定静态缓冲、以及交给我们的异常信息。无 CRT
// malloc、无锁、无 Qt 调用（install() 先把应用名/版本与记录路径快照为纯
// UTF-8）、无 std::string、Windows 上无 localtime。QString/QFile 的工作全部
// 在非信号 API 面。
#include "prism/CrashReporter.h"

#include "prism/Logger.h"

#include <QCoreApplication>
#include <QDir>
#include <QFile>
#include <QRegularExpression>
#include <QStandardPaths>

#include <algorithm>
#include <cstdarg>
#include <cstdio>
#include <cstring>
#include <ctime>

#if defined(_WIN32)
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <dbghelp.h>
#else
#include <fcntl.h>
#include <signal.h>
#include <sys/stat.h>
#include <unistd.h>
#
#// backtrace()/backtrace_symbols() ship with glibc; Android Bionic and
#// musl/wasm targets must stay off this path (see stageBacktracePosix).
#// backtrace()/backtrace_symbols() 由 glibc 提供；Android Bionic 与
#// musl/wasm 目标必须避开该路径（见 stageBacktracePosix）。
#if defined(__GLIBC__) && !defined(__ANDROID__)
#include <execinfo.h>
#endif
#endif

namespace prism {
namespace crash {

namespace {

const char kRecordFileName[] = "crash.json";
// Fixed buffers for the signal-handler path; kept independent so the record
// buffer never overflows into the backtrace staging area.
// 信号处理器路径的固定缓冲；互相独立，记录缓冲不会溢进栈回溯暂存区。
constexpr size_t kRecordCapacity = 512 * 1024;
constexpr size_t kBacktraceStagingCapacity = 64 * 1024;
constexpr size_t kPathCapacity = 4096;
constexpr size_t kMessageCapacity = 1024;

Options g_options;
long long g_startEpochMs = 0;
char g_recordBuffer[kRecordCapacity];
size_t g_recordBufferLength = 0;
char g_backtraceStaging[kBacktraceStagingCapacity];
volatile bool g_reporting = false;
char g_appNameUtf8[256] = {0};
char g_appVersionUtf8[256] = {0};
wchar_t g_recordPathWide[kPathCapacity] = {0};
size_t g_recordPathWideLength = 0;
#if !defined(_WIN32)
char g_recordPathUtf8[kPathCapacity] = {0};
struct sigaction g_previousHandlers[NSIG];
bool g_previousHandlersValid = false;
#endif

#if defined(_WIN32)
LPTOP_LEVEL_EXCEPTION_FILTER g_previousFilter = nullptr;
#endif

// ==================== Shared metadata (non-signal) 共享元数据（非信号） ====================

// Reject interpreter-style names exactly like Python's _INTERPRETER_NAME so
// both hosts refuse to record crashes for shared interpreters.
// 与 Python 的 _INTERPRETER_NAME 一致地拒绝解释器名，两个宿主都不为共享解释器
// 记录崩溃。
bool isInterpreterName(const QString &name) {
    static const QRegularExpression pattern(
            QStringLiteral("^pythonw?(\\d+(\\.\\d+)?)?$"),
            QRegularExpression::CaseInsensitiveOption);
    return pattern.match(name).hasMatch();
}

// Effective application identity; empty when it cannot identify one app.
// Semantics mirror Python's default_database_dir() (no application name or
// interpreter name -> refuse). 生效的应用身份；无法唯一标识时为空。语义镜像
// Python 的 default_database_dir()（未设应用名或为解释器名 → 拒绝）。
QString effectiveAppName() {
    const QString name = QCoreApplication::applicationName().trimmed();
    if (name.isEmpty() || isInterpreterName(name))
        return QString();
    return name;
}

void copyInto(char *dest, size_t cap, const QByteArray &data) {
    const size_t len = std::min<size_t>(static_cast<size_t>(data.size()), cap - 1);
    std::memcpy(dest, data.constData(), len);
    dest[len] = '\0';
}

}  // namespace

// Test/CI override for the per-application data directory. Production keeps
// QStandardPaths' AppLocalDataLocation; the probe suite points this at a
// scratch directory under .artifacts so real crashes never touch the user
// profile. Set before the first install() call.
// 测试/CI 用的每应用数据目录覆盖。生产环境保持 QStandardPaths 的
// AppLocalDataLocation；探针套件把它指向 .artifacts 下的临时目录，使真实
// 崩溃不触碰用户配置。须在首次 install() 之前设置。
const char kRecordRootOverrideEnv[] = "PRISM_CRASH_RECORD_DIR";

QString recordDirectory() {
    if (effectiveAppName().isEmpty())
        return QString();
    const QByteArray overrideDir = qgetenv(kRecordRootOverrideEnv).trimmed();
    if (!overrideDir.isEmpty())
        return QString::fromUtf8(overrideDir);
    const QString location =
            QStandardPaths::writableLocation(QStandardPaths::AppLocalDataLocation);
    return location.isEmpty() ? QString()
                              : QDir(location).filePath(QStringLiteral("crash"));
}

std::optional<QString> recordPath() {
    const QString dir = recordDirectory();
    if (dir.isEmpty())
        return std::nullopt;
    return QDir(dir).filePath(QString::fromLatin1(kRecordFileName));
}

// ==================== Signal-safe JSON writer 信号安全 JSON 写入器 ====================

namespace {

// Minimal async-signal-safe text sink over the fixed record buffer.
// 固定记录缓冲上的极简异步信号安全文本汇聚器。
struct TextSink {
    char *buf;
    size_t pos;
    size_t cap;
};

void put(TextSink &s, const char *text, size_t len) {
    if (len <= s.cap - s.pos - 1) {
        std::memcpy(s.buf + s.pos, text, len);
        s.pos += len;
    }
}

void putChar(TextSink &s, char c) {
    put(s, &c, 1);
}

void putLiteral(TextSink &s, const char *literal) {
    put(s, literal, std::strlen(literal));
}

// Escape a NUL-terminated UTF-8 string as a JSON string value. Control
// characters below 0x20 become u00XX escapes, matching QJsonDocument output
// closely enough that records from either writer parse identically.
// 把 NUL 结尾的 UTF-8 字符串转义为 JSON 字符串值。小于 0x20 的控制字符变为
// u00XX 转义，与 QJsonDocument 输出足够接近，两种写入器的记录可同样解析。
void putJsonStringFrom(TextSink &s, const char *text, size_t len) {
    putChar(s, '"');
    for (size_t i = 0; i < len; ++i) {
        const unsigned char c = static_cast<unsigned char>(text[i]);
        switch (c) {
            case '"':  put(s, "\\\"", 2); break;
            case '\\': put(s, "\\\\", 2); break;
            case '\n': put(s, "\\n", 2);  break;
            case '\r': put(s, "\\r", 2);  break;
            case '\t': put(s, "\\t", 2);  break;
            case '\b': put(s, "\\b", 2);  break;
            case '\f': put(s, "\\f", 2);  break;
            default:
                if (c < 0x20) {
                    static const char kHex[] = "0123456789abcdef";
                    const char esc[6] = {'\\', 'u', '0', '0',
                                         kHex[(c >> 4) & 0xF], kHex[c & 0xF]};
                    put(s, esc, 6);
                } else {
                    put(s, reinterpret_cast<const char *>(&c), 1);
                }
        }
    }
    putChar(s, '"');
}

void putJsonString(TextSink &s, const char *text) {
    putJsonStringFrom(s, text, std::strlen(text));
}

void putFieldString(TextSink &s, const char *key, const char *value) {
    putJsonString(s, key);
    putChar(s, ':');
    putJsonString(s, value);
}

// Format an integer into a stack buffer and append it as a raw number.
// 把整数格式化进栈缓冲并以裸数字追加。
void putFieldNumber(TextSink &s, const char *key, long long value) {
    char digits[24];
    const int len = std::snprintf(digits, sizeof(digits), "%lld", value);
    putJsonString(s, key);
    putChar(s, ':');
    put(s, digits, len > 0 ? static_cast<size_t>(len) : 0);
}

// Copy `len` bytes of staged backtrace lines into the record as a JSON
// string array, trimming leading indentation per line.
// 把暂存栈回溯的 len 字节按行复制进记录，作为 JSON 字符串数组，逐行去掉
// 行首缩进。
void appendBacktraceArray(TextSink &s) {
    putLiteral(s, "\"backtrace\":[");
    const char *cursor = g_backtraceStaging;
    const char *const limit = cursor + kBacktraceStagingCapacity;
    bool first = true;
    while (cursor < limit && *cursor != '\0') {
        const char *lineEnd = std::strchr(cursor, '\n');
        if (lineEnd == nullptr || lineEnd >= limit)
            lineEnd = limit;
        const char *body = cursor;
        size_t bodyLen = static_cast<size_t>(lineEnd - cursor);
        while (bodyLen > 0 && (*body == ' ' || *body == '\t')) {
            ++body;
            --bodyLen;
        }
        if (bodyLen > 0) {
            if (!first)
                putChar(s, ',');
            first = false;
            const size_t clipped = bodyLen < 500 ? bodyLen : 500;
            putJsonStringFrom(s, body, clipped);
        }
        cursor = lineEnd < limit ? lineEnd + 1 : limit;
    }
    putChar(s, ']');
}

// ==================== Signal-safe time helpers 信号安全时间助手 ====================

long long currentEpochMs() {
#if defined(_WIN32)
    // GetSystemTimeToFileTime performs no allocation on modern Windows.
    // 现代 Windows 上 GetSystemTimeToFileTime 不做分配。
    SYSTEMTIME st;
    FILETIME ft;
    GetSystemTime(&st);
    SystemTimeToFileTime(&st, &ft);
    ULARGE_INTEGER uli;
    uli.LowPart = ft.dwLowDateTime;
    uli.HighPart = ft.dwHighDateTime;
    // FILETIME epoch 1601-01-01 -> Unix epoch offset in 100ns units.
    // FILETIME 纪元 1601-01-01 到 Unix 纪元的偏移（以 100ns 计）。
    return static_cast<long long>(uli.QuadPart / 10000LL) - 11644473600000LL;
#else
    struct timespec ts;
    clock_gettime(CLOCK_REALTIME, &ts);
    return static_cast<long long>(ts.tv_sec) * 1000LL + ts.tv_nsec / 1000000LL;
#endif
}

// Epoch to local "YYYY-MM-DDTHH:MM:SS". The POSIX branch uses localtime_r
// (glibc); the Windows branch formats UTC because localtime is not on the
// async-signal-safe list - timestamp_iso is documented as best-effort local
// time on POSIX and UTC on Windows.
// 纪元转本地 "YYYY-MM-DDTHH:MM:SS"。POSIX 分支用 localtime_r（glibc）；
// Windows 分支格式化为 UTC，因为 localtime 不在异步信号安全清单中——
// timestamp_iso 在文档中标注为 POSIX 尽力本地时间、Windows 为 UTC。
void formatTimestamp(long long epochMs, char *out, size_t cap) {
    const time_t seconds = static_cast<time_t>(epochMs / 1000);
    struct tm tmBuf;
#if defined(_WIN32)
    gmtime_s(&tmBuf, &seconds);
#else
    localtime_r(&seconds, &tmBuf);
#endif
    std::snprintf(out, cap, "%04d-%02d-%02dT%02d:%02d:%02d",
                  tmBuf.tm_year + 1900, tmBuf.tm_mon + 1, tmBuf.tm_mday,
                  tmBuf.tm_hour, tmBuf.tm_min, tmBuf.tm_sec);
}

// ==================== Backtrace staging 栈回溯暂存 ====================

#if defined(_WIN32)
// Stage up to `frameCount` frames as newline-separated lines inside
// g_backtraceStaging. Returns the staged byte count.
// 把至多 frameCount 帧以换行分隔暂存进 g_backtraceStaging，返回字节数。
size_t stageBacktraceWindows(void **frames, size_t frameCount) {
    size_t used = 0;
    for (size_t i = 0; i < frameCount && used < kBacktraceStagingCapacity - 320; ++i) {
        DWORD64 address = reinterpret_cast<DWORD64>(frames[i]);
        DWORD64 displacement = 0;
        CHAR symbolBuffer[200];
        SYMBOL_INFO *symbol = reinterpret_cast<SYMBOL_INFO *>(symbolBuffer);
        symbol->SizeOfStruct = sizeof(SYMBOL_INFO);
        symbol->MaxNameLen = 140;
        if (SymFromAddr(GetCurrentProcess(), address, &displacement, symbol) &&
            symbol->NameLen > 0) {
            CHAR nameBuf[160];
            const DWORD copy = symbol->NameLen < 159 ? symbol->NameLen : 159;
            std::memcpy(nameBuf, symbol->Name, copy);
            nameBuf[copy] = '\0';
            used += static_cast<size_t>(_snprintf_s(
                    g_backtraceStaging + used, kBacktraceStagingCapacity - used,
                    _TRUNCATE, "  %zu at 0x%llx+0x%llx (%s)\n", i,
                    static_cast<unsigned long long>(address),
                    static_cast<unsigned long long>(displacement), nameBuf));
        } else {
            used += static_cast<size_t>(_snprintf_s(
                    g_backtraceStaging + used, kBacktraceStagingCapacity - used,
                    _TRUNCATE, "  %zu at 0x%llx\n", i,
                    static_cast<unsigned long long>(address)));
        }
    }
    return used;
}
#else
// Stage frames as "  i at addr" lines; full symbolization would need dlopen
// and is deliberately left out of the handler.
// 把各帧暂存为 "  i at addr" 行；完整符号化需要 dlopen，刻意不进处理器。
size_t stageBacktracePosix(void **frames, size_t frameCount) {
    size_t used = 0;
    for (size_t i = 0; i < frameCount && used < kBacktraceStagingCapacity - 64; ++i) {
        const int written = std::snprintf(
                g_backtraceStaging + used, kBacktraceStagingCapacity - used,
                "  %zu at %p\n", i, frames[i]);
        if (written <= 0)
            break;
        used += static_cast<size_t>(written);
    }
    return used;
}
#endif

// Capture up to `maxFrames` of this thread's call stack and stage them.
// 捕获本线程至多 maxFrames 帧调用栈并暂存。
size_t captureAndStageBacktrace(size_t maxFrames) {
    void *frames[64];
    // std::min collides with the <min> macro from windows.h; parenthesize.
    // std::min 与 windows.h 的 <min> 宏冲突；加括号绕过。
    const size_t frameCount = (std::min)(maxFrames, static_cast<size_t>(64));
#if defined(_WIN32)
    const DWORD obtained = CaptureStackBackTrace(
            0, static_cast<DWORD>(frameCount), frames, nullptr);
    if (obtained == 0)
        return 0;
    return stageBacktraceWindows(frames, obtained);
#elif defined(__GLIBC__) && !defined(__ANDROID__)
    // backtrace() itself is not on the formal async-signal-safe list but is
    // the only portable option without dlopen; document the caveat in the
    // README platform notes.
    // backtrace() 本身不在正式的异步信号安全清单中，但不 dlopen 就没有可移植
    // 选项；README 平台说明记录该权衡。
    const int obtained = ::backtrace(frames, static_cast<int>(frameCount));
    return obtained > 0 ? stageBacktracePosix(frames, static_cast<size_t>(obtained)) : 0;
#else
    // No backtrace facility on Bionic/musl/wasm; record an empty array.
    // Bionic/musl/wasm 无栈回溯设施；记录空数组。
    return 0;
#endif
}

// ==================== Crash record rendering 崩溃记录渲染 ====================

// Render the complete record JSON into g_recordBuffer.
// 把完整记录 JSON 渲染进 g_recordBuffer。
void renderCrashRecord(const char *kind, const char *message,
                       const char *location, int signalNumber, int signalCode,
                       long long exceptionCode, unsigned long long address,
                       long long pid, long long tid, const char *threadName,
                       const char *qmlWarningsJson) {
    TextSink s{g_recordBuffer, 0, kRecordCapacity};
    char iso[40];
    const long long nowMs = currentEpochMs();
    formatTimestamp(nowMs, iso, sizeof(iso));

    putChar(s, '{');
    putFieldString(s, "app", g_appNameUtf8);
    putChar(s, ',');
    putFieldString(s, "app_version", g_appVersionUtf8);
    putChar(s, ',');
    putFieldString(s, "kind", kind);
    putChar(s, ',');
    putFieldNumber(s, "signal", signalNumber);
    putChar(s, ',');
    putFieldNumber(s, "code", signalCode);
    putChar(s, ',');
    putFieldNumber(s, "exception_code", exceptionCode);
    putChar(s, ',');
    putFieldNumber(s, "address", static_cast<long long>(address));
    putChar(s, ',');
    putFieldString(s, "thread_name", threadName);
    putChar(s, ',');
    putFieldNumber(s, "pid", pid);
    putChar(s, ',');
    putFieldNumber(s, "tid", tid);
    putChar(s, ',');
    putFieldNumber(s, "timestamp_ms", nowMs);
    putChar(s, ',');
    putFieldString(s, "timestamp_iso", iso);
    putChar(s, ',');
    putFieldNumber(s, "uptime_ms", g_startEpochMs > 0 ? nowMs - g_startEpochMs : 0);
    putChar(s, ',');
    putFieldString(s, "message", message);
    putChar(s, ',');
    putFieldString(s, "location", location);
    putChar(s, ',');
    putLiteral(s, "\"qml_warnings\":");
    putLiteral(s, qmlWarningsJson != nullptr ? qmlWarningsJson : "[]");
    putChar(s, ',');
    appendBacktraceArray(s);
    putChar(s, '}');
    g_recordBufferLength = s.pos;
}

#if defined(_WIN32)
// Write the staged record with raw Win32 file APIs.
// 用裸 Win32 文件 API 写出暂存记录。
void writeRecordFileWindows() {
    if (g_recordPathWideLength == 0 || g_recordBufferLength == 0)
        return;
    HANDLE file = CreateFileW(g_recordPathWide, GENERIC_WRITE, 0, nullptr,
                              CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, nullptr);
    if (file == INVALID_HANDLE_VALUE)
        return;
    DWORD written = 0;
    WriteFile(file, g_recordBuffer,
              static_cast<DWORD>(std::min<size_t>(g_recordBufferLength,
                                                  0xFFFFFFFFu)),
              &written, nullptr);
    CloseHandle(file);
}
#else
// Write the staged record with POSIX open/write (O_TRUNC replaces atomically
// enough for a single record; no partial-file readers exist here).
// 用 POSIX open/write 写出暂存记录（O_TRUNC 对单记录足够原子替代；此处无
// 部分文件的读者）。
void writeRecordFilePosix() {
    if (g_recordPathUtf8[0] == '\0' || g_recordBufferLength == 0)
        return;
    const int fd = ::open(g_recordPathUtf8, O_WRONLY | O_CREAT | O_TRUNC, 0644);
    if (fd < 0)
        return;
    size_t offset = 0;
    size_t remaining = g_recordBufferLength;
    while (remaining > 0) {
        const ssize_t written =
                ::write(fd, g_recordBuffer + offset, remaining);
        if (written <= 0)
            break;
        offset += static_cast<size_t>(written);
        remaining -= static_cast<size_t>(written);
    }
    ::close(fd);
}
#endif
}  // namespace

// ==================== Record parsing (non-signal) 记录解析（非信号） ====================
// Deliberately minimal field extraction: the writer controls the format and
// escapes quotes/backslashes, so linear scans suffice and Qt's JSON stack is
// not needed on this read path.
// 刻意保持最小的字段提取：写入方控制格式且转义了引号/反斜杠，线性扫描即可，
// 此读路径不需要 Qt 的 JSON 栈。

namespace {

// Keys whose value is a string array rather than a scalar. The array keys
// are matched first so "signal" never captures the tail of "exception_
// signal"... more importantly, scanning must stop at the array boundary:
// the naive linear scan below would otherwise swallow nested string values
// that belong to earlier keys.
// 值为字符串数组的键。先匹配数组键，避免下方线性扫描把属于更早键的嵌套
// 字符串值吞进来。
bool isArrayKey(const char *key) {
    return std::strcmp(key, "backtrace") == 0 ||
           std::strcmp(key, "qml_warnings") == 0;
}

// Scan `json` for the value region following `"key":`, honouring JSON
// nesting: an object value ends at its matching closing brace and an array
// value at its matching closing bracket. Returns the raw region including
// the opening quote/brace/bracket.
// 在 json 中扫描 `"key":` 之后的值区域，尊重 JSON 嵌套：对象值止于配对的
// 右花括号，数组值止于配对的右方括号。返回含起始引号/花括号/方括号的原始
// 区域。
QByteArray findFieldValue(const QByteArray &json, const char *key) {
    const QByteArray needle = QByteArrayLiteral("\"") + key + QByteArrayLiteral("\":");
    const int start = json.indexOf(needle);
    if (start < 0)
        return QByteArray();
    int pos = start + needle.size();
    while (pos < json.size() && (json.at(pos) == ' ' || json.at(pos) == '\t' ||
                                 json.at(pos) == '\n' || json.at(pos) == '\r')) {
        ++pos;
    }
    if (pos >= json.size())
        return QByteArray();
    const char opener = json.at(pos);
    // Numbers (and any other scalar) start with a digit, '-' or '+'; only
    // quoted values and composite values are restricted further. The earlier
    // version rejected every numeric field here, which silently zeroed all
    // numbers on read-back.
    // 数字（及其他标量）以数字、'-' 或 '+' 开头；只有引号值与复合值才做进一步
    // 限制。早期版本在这里拒绝了所有数字字段，导致读回时数字静默归零。
    if (opener != '"' && opener != '{' && opener != '[' &&
        !((opener >= '0' && opener <= '9') || opener == '-' || opener == '+'))
        return QByteArray();
    // Arrays of strings and objects need depth counting; scalars end at the
    // next delimiter handled by the callers.
    // 字符串数组与对象需要深度计数；标量的结束由调用方处理的分隔符决定。
    if (isArrayKey(key)) {
        int depth = 0;
        bool inString = false;
        bool escaped = false;
        for (; pos < json.size(); ++pos) {
            const char c = json.at(pos);
            if (escaped) {
                escaped = false;
                continue;
            }
            if (c == '\\' && inString) {
                escaped = true;
                continue;
            }
            if (c == '"') {
                inString = !inString;
                continue;
            }
            if (inString)
                continue;
            if (c == '[' || c == '{')
                ++depth;
            else if (c == ']' || c == '}') {
                --depth;
                if (depth == 0)
                    return json.mid(start + needle.size(), pos + 1 - (start + needle.size()));
            }
        }
        return json.mid(start + needle.size());
    }
    if (opener == '"') {
        // String scalar: scan to the unescaped closing quote.
        // 字符串标量：扫描到未转义的闭引号。
        for (int i = pos + 1; i < json.size(); ++i) {
            const char c = json.at(i);
            if (c == '\\') {
                ++i;
                continue;
            }
            if (c == '"')
                return json.mid(start + needle.size(), i + 1 - (start + needle.size()));
        }
        return json.mid(start + needle.size());
    }
    // Numeric/object scalar: take through the next comma or closing brace.
    // 数字/对象标量：取到下一个逗号或闭花括号为止。
    int end = pos;
    while (end < json.size() && json.at(end) != ',' && json.at(end) != '}')
        ++end;
    return json.mid(start + needle.size(), end - (start + needle.size()));
}

QString extractStringField(const QByteArray &json, const char *key) {
    QByteArray rest = findFieldValue(json, key);
    if (rest.isEmpty() || rest.at(0) != '"')
        return QString();
    rest.remove(0, 1);
    if (!rest.endsWith('"'))
        return QString();
    rest.chop(1);
    QByteArray value;
    for (int i = 0; i < rest.size(); ++i) {
        const char c = rest.at(i);
        if (c == '\\') {
            if (i + 1 < rest.size()) {
                value.append(rest.at(i + 1));
                ++i;
            }
            continue;
        }
        value.append(c);
    }
    return QString::fromUtf8(value);
}

qlonglong extractNumberField(const QByteArray &json, const char *key) {
    QByteArray rest = findFieldValue(json, key).trimmed();
    if (rest.startsWith('"'))
        return 0;
    int end = 0;
    while (end < rest.size() &&
           ((rest.at(end) >= '0' && rest.at(end) <= '9') ||
            rest.at(end) == '-' || rest.at(end) == '+')) {
        ++end;
    }
    if (end == 0)
        return 0;
    return QByteArray(rest.constData(), end).toLongLong();
}

QStringList extractStringArray(const QByteArray &json, const char *key) {
    QStringList items;
    QByteArray rest = findFieldValue(json, key);
    if (rest.isEmpty() || rest.at(0) != '[')
        return items;
    rest.remove(0, 1);
    if (rest.endsWith(']'))
        rest.chop(1);
    int pos = 0;
    while (pos < rest.size()) {
        while (pos < rest.size() &&
               (rest.at(pos) == ' ' || rest.at(pos) == ',' || rest.at(pos) == '\n' ||
                rest.at(pos) == '\r' || rest.at(pos) == '\t')) {
            ++pos;
        }
        if (pos >= rest.size() || rest.at(pos) != '"')
            break;
        ++pos;
        QByteArray value;
        for (; pos < rest.size(); ++pos) {
            const char c = rest.at(pos);
            if (c == '\\') {
                if (pos + 1 < rest.size()) {
                    value.append(rest.at(pos + 1));
                    ++pos;
                }
                continue;
            }
            if (c == '"')
                break;
            value.append(c);
        }
        items.append(QString::fromUtf8(value));
    }
    return items;
}

void parseRecordFields(const QByteArray &json, Record *out) {
    out->schema = extractStringField(json, "schema");
    out->app = extractStringField(json, "app");
    out->appVersion = extractStringField(json, "app_version");
    out->kind = extractStringField(json, "kind");
    out->message = extractStringField(json, "message");
    out->location = extractStringField(json, "location");
    out->signalNumber = static_cast<int>(extractNumberField(json, "signal"));
    out->signalCode = static_cast<int>(extractNumberField(json, "code"));
    out->exceptionCode = extractNumberField(json, "exception_code");
    out->address = extractNumberField(json, "address");
    out->threadName = extractStringField(json, "thread_name");
    out->pid = extractNumberField(json, "pid");
    out->tid = extractNumberField(json, "tid");
    out->timestampMs = extractNumberField(json, "timestamp_ms");
    out->timestampIso = extractStringField(json, "timestamp_iso");
    out->uptimeMs = extractNumberField(json, "uptime_ms");
    out->backtrace = extractStringArray(json, "backtrace");
    out->qmlWarnings = extractStringArray(json, "qml_warnings");
}

// Enforce the configured caps over anything else stored in the crash
// directory (downstream tools may archive extra copies next to ours). Our
// own record is a single fixed file, so it always survives - mirroring
// Python's SENTRY_CACHE_KEEP_ALWAYS semantics.
// 对崩溃目录中其余已存内容执行配置上限（下游工具可能在我们旁边归档额外
// 副本）。我们自己的记录是单一固定文件，始终保留——镜像 Python 的
// SENTRY_CACHE_KEEP_ALWAYS 语义。
void applyRetention() {
    const QString dir = recordDirectory();
    if (dir.isEmpty())
        return;
    QDir directory(dir);
    QList<QFileInfo> entries = directory.entryInfoList(QDir::Files | QDir::NoSymLinks);
    const qint64 nowMs = QDateTime::currentDateTime().toMSecsSinceEpoch();
    const qint64 ageCutoffMs = g_options.maxAgeDays >= 0
            ? nowMs - static_cast<qint64>(g_options.maxAgeDays) * 24LL * 3600LL * 1000LL
            : 0;
    long long totalSize = 0;
    for (const QFileInfo &entry : entries)
        totalSize += entry.size();
    const long long sizeCap =
            g_options.maxSizeMb >= 0 ? g_options.maxSizeMb * 1024LL * 1024LL : -1;
    // Newest first: drop aged-out entries, then oversized tail, then keep at
    // most maxReports files. 最新优先：先删过期项，再删超额尾部，最后最多保留
    // maxReports 份。
    std::stable_sort(entries.begin(), entries.end(),
                     [](const QFileInfo &a, const QFileInfo &b) {
                         return a.lastModified() > b.lastModified();
                     });
    for (QFileInfo &entry : entries) {
        bool drop = false;
        if (g_options.maxAgeDays >= 0 &&
            entry.lastModified().toMSecsSinceEpoch() < ageCutoffMs)
            drop = true;
        if (!drop && sizeCap >= 0 && totalSize > sizeCap)
            drop = true;
        if (drop) {
            QFile::remove(entry.filePath());
            totalSize -= entry.size();
            entries.removeAll(entry);
        }
    }
    while (g_options.maxReports >= 0 &&
           static_cast<int>(entries.size()) > g_options.maxReports &&
           !entries.isEmpty()) {
        const QFileInfo oldest = entries.takeLast();
        QFile::remove(oldest.filePath());
    }
}

}  // namespace

// ==================== Handlers 处理器 ====================

#if defined(_WIN32)
// The unhandled-filter exception filter runs after the CRT has begun
// tearing itself down: the MSVC runtime then fails to load its delay-loaded
// DLLs (observed as STATUS_STACK_BUFFER_OVERRUN 0xC0000409 on abort()) and
// the process dies before the filter body ever executes. AddDllDirectory on
// the executable directory restores the default DLL search behaviour for
// that phase; it is idempotent and cheap.
// 未处理异常过滤器运行在 CRT 已开始拆解之后：MSVC 运行时此时加载其
// delay-load DLL 会失败（abort() 实测表现为 STATUS_STACK_BUFFER_OVERRUN
// 0xC0000409），进程在过滤器体执行前就死掉。对可执行目录调用
// AddDllDirectory 恢复该阶段的默认 DLL 搜索；幂等且廉价。
void ensureDelayLoadDllSearch() {
    static wchar_t executableDirectory[MAX_PATH] = {0};
    if (executableDirectory[0] == L'\0') {
        const DWORD length = GetModuleFileNameW(nullptr, executableDirectory,
                                              MAX_PATH);
        if (length > 0 && length < MAX_PATH) {
            wchar_t *slash = wcsrchr(executableDirectory, L'\\');
            if (slash != nullptr)
                *slash = L'\0';
            AddDllDirectory(executableDirectory);
        }
    }
}

// Vectored exception handler installed alongside the unhandled filter. The
// MSVC CRT turns abort() into __fastfail, which never reaches the process
// unhandled-filter chain; a vectored handler runs earlier (inside
// KiUserExceptionDispatcher), observes the faulting instruction pointer and
// writes the record before re-executing the faulting instruction so the
// original fastfail path still terminates the process.
// 与未处理过滤器一起安装的向量异常处理器。MSVC CRT 把 abort() 变为
// __fastfail，永远到不了进程未处理过滤器链；向量处理器更早运行（在
// KiUserExceptionDispatcher 内），观察故障指令指针并在重新执行故障指令前
// 写出记录，原始 fastfail 路径仍终结进程。
LONG WINAPI vectoredCrashHandler(EXCEPTION_POINTERS *info) {
    if (info == nullptr || info->ExceptionRecord == nullptr)
        return EXCEPTION_CONTINUE_SEARCH;
    if (g_reporting)
        return EXCEPTION_CONTINUE_SEARCH;
    const DWORD code = info->ExceptionRecord->ExceptionCode;
    // Only report genuine faults; ignore first-chance noise such as
    // breakpoints and C++ EH's 0xE06D7363.
    // 只报告真实故障；忽略断点与 C++ 异常 0xE06D7363 等首次机会噪声。
    switch (code) {
        case EXCEPTION_ACCESS_VIOLATION:
        case EXCEPTION_STACK_OVERFLOW:
        case EXCEPTION_ILLEGAL_INSTRUCTION:
        case EXCEPTION_DATATYPE_MISALIGNMENT:
        case EXCEPTION_FLT_DIVIDE_BY_ZERO:
        case EXCEPTION_INT_DIVIDE_BY_ZERO:
        case EXCEPTION_PRIV_INSTRUCTION:
        case EXCEPTION_NONCONTINUABLE_EXCEPTION:
            break;
        default:
            return EXCEPTION_CONTINUE_SEARCH;
    }
    g_reporting = true;
    ensureDelayLoadDllSearch();
    char message[kMessageCapacity];
    char location[256];
    char threadName[128];
    unsigned long long address = 0;
    long long exceptionCode = static_cast<long long>(code);
    std::snprintf(location, sizeof(location), "pc=0x%llx",
                  static_cast<unsigned long long>(
                          reinterpret_cast<unsigned long long>(
                                  info->ExceptionRecord->ExceptionAddress)));
    std::snprintf(threadName, sizeof(threadName), "%lu",
                  static_cast<unsigned long>(GetCurrentThreadId()));
    if (code == EXCEPTION_ACCESS_VIOLATION &&
        info->ExceptionRecord->NumberParameters >= 2) {
        address = static_cast<unsigned long long>(
                info->ExceptionRecord->ExceptionInformation[1]);
        std::snprintf(message, sizeof(message),
                      "Access violation (read=%lld at 0x%llx)",
                      static_cast<long long>(
                              info->ExceptionRecord->ExceptionInformation[0]),
                      address);
    } else {
        std::snprintf(message, sizeof(message),
                      "Unhandled exception 0x%llx",
                      static_cast<unsigned long long>(exceptionCode));
    }
    captureAndStageBacktrace(32);
    renderCrashRecord("signal", message, location, 0, 0, exceptionCode,
                      address, static_cast<long long>(GetCurrentProcessId()),
                      static_cast<long long>(GetCurrentThreadId()),
                      threadName, "[]");
    writeRecordFileWindows();
    // EXCEPTION_EXECUTE_HANDLER would skip the remaining vectored handlers
    // and jump straight to the filter; CONTINUE_SEARCH keeps the standard
    // dispatch order intact.
    // EXCEPTION_EXECUTE_HANDLER 会跳过其余向量处理器直接进过滤器；
    // CONTINUE_SEARCH 保持标准派发顺序。
    return EXCEPTION_CONTINUE_SEARCH;
}

LONG WINAPI sehUnhandledExceptionFilter(EXCEPTION_POINTERS *info) {
    ensureDelayLoadDllSearch();
    if (g_reporting)
        return EXCEPTION_EXECUTE_HANDLER;
    g_reporting = true;
    const EXCEPTION_RECORD *record = info != nullptr ? info->ExceptionRecord : nullptr;
    char message[kMessageCapacity];
    char location[512] = {0};
    char threadName[128] = {0};
    unsigned long long address = 0;
    long long exceptionCode = record != nullptr
            ? static_cast<long long>(record->ExceptionCode) : 0LL;
    const QString kind = QStringLiteral("seh");
    switch (record != nullptr ? record->ExceptionCode : 0) {
        case EXCEPTION_ACCESS_VIOLATION:
            address = record->NumberParameters >= 2
                    ? static_cast<unsigned long long>(record->ExceptionInformation[1])
                    : 0ULL;
            std::snprintf(message, sizeof(message),
                          "Access violation (read=%lld at 0x%llx)",
                          record && record->NumberParameters >= 2
                                  ? static_cast<long long>(record->ExceptionInformation[0])
                                  : -1LL,
                          address);
            break;
        case EXCEPTION_STACK_OVERFLOW:
            std::snprintf(message, sizeof(message), "Stack overflow");
            break;
        case EXCEPTION_INT_DIVIDE_BY_ZERO:
            std::snprintf(message, sizeof(message), "Integer divide by zero");
            break;
        default:
            std::snprintf(message, sizeof(message),
                          "Unhandled SEH exception 0x%llx",
                          static_cast<unsigned long long>(exceptionCode));
    }
    if (record != nullptr && record->ExceptionAddress != nullptr) {
        const unsigned long long pc =
                static_cast<unsigned long long>(
                        reinterpret_cast<unsigned long long>(
                                record->ExceptionAddress));
        if (address == 0)
            address = pc;
        std::snprintf(location, sizeof(location), "pc=0x%llx", pc);
    }
    std::snprintf(threadName, sizeof(threadName), "%lu",
                  static_cast<unsigned long>(GetCurrentThreadId()));
    const char *warningsJson = "[]";  // Rich QML collection arrives via prism::obs.
    // 丰富的 QML 收集经 prism::obs 提供。
    captureAndStageBacktrace(32);
    renderCrashRecord(kind.toUtf8().constData(), message, location, 0, 0,
                      exceptionCode, address,
                      static_cast<long long>(GetCurrentProcessId()),
                      static_cast<long long>(GetCurrentThreadId()),
                      threadName, warningsJson);
    writeRecordFileWindows();
    LPTOP_LEVEL_EXCEPTION_FILTER previous = g_previousFilter;
    if (previous != nullptr) {
        const LONG result = previous(info);
        if (result != EXCEPTION_CONTINUE_SEARCH &&
            result != EXCEPTION_EXECUTE_HANDLER)
            return result;
    }
    return EXCEPTION_EXECUTE_HANDLER;
}
#else
void signalCrashHandler(int signalNumber, siginfo_t *info, void *) {
    if (g_reporting)
        return;
    g_reporting = true;
    char message[kMessageCapacity];
    char location[512];
    char threadName[128];
    unsigned long long faultAddress = 0;
    int code = info != nullptr ? info->si_code : 0;
    switch (signalNumber) {
        case SIGSEGV:
            std::snprintf(message, sizeof(message), "Segmentation fault");
            if (info != nullptr)
                faultAddress = static_cast<unsigned long long>(
                        reinterpret_cast<unsigned long long>(info->si_addr));
            break;
        case SIGBUS:
            std::snprintf(message, sizeof(message), "Bus error");
            break;
        case SIGFPE:
            std::snprintf(message, sizeof(message), "Floating point exception");
            break;
        case SIGILL:
            std::snprintf(message, sizeof(message), "Illegal instruction");
            break;
        case SIGABRT:
            std::snprintf(message, sizeof(message), "Abort");
            break;
        default:
            std::snprintf(message, sizeof(message), "Signal %d", signalNumber);
    }
    std::snprintf(location, sizeof(location), "");
    // si_tid is a GNU extension; Bionic and musl siginfo_t lack it, so the
    // thread id falls back to the pid there.
    // si_tid 是 GNU 扩展；Bionic 与 musl 的 siginfo_t 没有该成员，这些平台
    // 以 pid 回退作为线程标识。
#if defined(__GLIBC__) && !defined(__ANDROID__)
    const int faultTid = info != nullptr ? static_cast<int>(info->si_tid) : 0;
#else
    const int faultTid = static_cast<int>(getpid());
#endif
    std::snprintf(threadName, sizeof(threadName), "tid=%d", faultTid);
    captureAndStageBacktrace(32);
    renderCrashRecord("signal", message, location, signalNumber, code, 0,
                      faultAddress, static_cast<long long>(getpid()),
                      static_cast<long long>(faultTid),
                      threadName, "[]");
    writeRecordFilePosix();
    // Restore the default disposition and re-raise so the process dies with
    // its conventional exit status and still produces a core dump.
    // 恢复默认处置并重新触发，使进程以惯例退出码死亡且仍产生 core。
    struct sigaction fallback;
    fallback.sa_handler = SIG_DFL;
    sigemptyset(&fallback.sa_mask);
    fallback.sa_flags = 0;
    sigaction(signalNumber, &fallback, nullptr);
    if (info != nullptr && info->si_code > 0) {
        // Hardware-generated signal: re-raise it directly 硬件产生的信号：直接重发
        raise(signalNumber);
    } else {
        kill(getpid(), signalNumber);
    }
}
#endif

// ==================== Non-signal API surface 非信号 API 面 ====================

std::optional<Record> readLastRecord() {
    const auto path = recordPath();
    if (!path.has_value()) {
        log::debug(QStringLiteral("[CrashReporter] readLast: 无记录路径"),
                   QStringLiteral("Crash"));
        return std::nullopt;
    }
    QFile file(*path);
    if (!file.open(QIODevice::ReadOnly)) {
        log::debug(QStringLiteral("[CrashReporter] readLast: 无法打开 %1").arg(*path),
                   QStringLiteral("Crash"));
        return std::nullopt;
    }
    const QByteArray json = file.readAll();
    Record record;
    parseRecordFields(json, &record);
    if (record.kind.isEmpty() && record.message.isEmpty() &&
        record.timestampMs == 0)
        return std::nullopt;
    return record;
}

bool writeRecord(const QString &kind, const QString &jsonText) {
    if (kind.isEmpty() || jsonText.isEmpty()) {
        log::warning(QStringLiteral("[CrashReporter] writeRecord 收到空输入"),
                     QStringLiteral("Crash"));
        return false;
    }
    const QString dir = recordDirectory();
    if (dir.isEmpty()) {
        log::warning(QStringLiteral("[CrashReporter] 未设置专属应用名，拒绝写记录"),
                     QStringLiteral("Crash"));
        return false;
    }
    QDir().mkpath(dir);
    const QString path = QDir(dir).filePath(QString::fromLatin1(kRecordFileName));
    const QString tempPath = path + QStringLiteral(".tmp");
    QFile file(tempPath);
    if (!file.open(QIODevice::WriteOnly | QIODevice::Truncate)) {
        log::error(QStringLiteral("[CrashReporter] 无法写临时文件 %1").arg(tempPath),
                   QStringLiteral("Crash"));
        return false;
    }
    const QByteArray payload = jsonText.toUtf8();
    const bool wrote = file.write(payload) == payload.size();
    file.flush();
    file.close();
    if (!wrote) {
        QFile::remove(tempPath);
        return false;
    }
    if (QFile::exists(path))
        QFile::remove(path);
    if (!QFile::rename(tempPath, path)) {
        log::error(QStringLiteral("[CrashReporter] 无法就位记录文件 %1").arg(path),
                   QStringLiteral("Crash"));
        QFile::remove(tempPath);
        return false;
    }
    applyRetention();
    return true;
}

bool install(const Options &options) {
    if (g_reporting) {
        // Already inside a crash path; installing another handler is pointless.
        // 已在崩溃路径内；再装处理器无意义。
        return true;
    }
    const QString appName = effectiveAppName();
    if (appName.isEmpty()) {
        log::error(QStringLiteral("[CrashReporter] 未设置专属应用名且无可写目录，拒绝启用"),
                   QStringLiteral("Crash"));
        return false;
    }
    const auto path = recordPath();
    if (!path.has_value()) {
        log::error(QStringLiteral("[CrashReporter] AppLocalDataLocation 不可用，拒绝启用"),
                   QStringLiteral("Crash"));
        return false;
    }
    g_options = options;
    g_startEpochMs = currentEpochMs();
    copyInto(g_appNameUtf8, sizeof(g_appNameUtf8), appName.toUtf8());
    copyInto(g_appVersionUtf8, sizeof(g_appVersionUtf8),
             QCoreApplication::applicationVersion().toUtf8());
#if defined(_WIN32)
    const int wideLength = MultiByteToWideChar(
            CP_UTF8, 0, path->toUtf8().constData(), -1, g_recordPathWide,
            static_cast<int>(kPathCapacity));
    g_recordPathWideLength = wideLength > 0
            ? static_cast<size_t>(wideLength) - 1 : 0;
#else
    copyInto(g_recordPathUtf8, sizeof(g_recordPathUtf8), path->toUtf8());
#endif
    QDir().mkpath(recordDirectory());
#if defined(_WIN32)
    g_previousFilter = SetUnhandledExceptionFilter(sehUnhandledExceptionFilter);
    // AddVectoredExceptionHandler returns the handler handle as PVOID; the
    // registration cannot fail in practice and the handle is not needed.
    // AddVectoredExceptionHandler 以 PVOID 返回句柄；实践中注册不会失败，
    // 句柄也无需保存。
    AddVectoredExceptionHandler(1, vectoredCrashHandler);
#else
    struct sigaction action;
    action.sa_sigaction = signalCrashHandler;
    sigemptyset(&action.sa_mask);
    // SA_NODEFER: let the handler re-enter for nested faults instead of
    // blocking the very signals we report.
    // SA_NODEFER：允许嵌套故障重入处理器，而不是屏蔽我们正要报告的信号。
    action.sa_flags = SA_SIGINFO | SA_NODEFER;
    for (const int number : {SIGSEGV, SIGBUS, SIGFPE, SIGILL, SIGABRT}) {
        if (number <= 0 || number >= NSIG)
            continue;
        sigaction(number, &action, &g_previousHandlers[number]);
    }
    g_previousHandlersValid = true;
#endif
    log::info(QStringLiteral("[CrashReporter] 崩溃上报已启用: %1").arg(*path),
              QStringLiteral("Crash"));
    return true;
}

}  // namespace crash
}  // namespace prism
