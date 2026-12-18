// coding: utf-8
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// PrismQML C++ 宿主 - Window 启动画面配置语义契约
// PrismQML C++ host - Window splash configuration semantics contract
//
// 覆盖两种语义的区别：setSplash 无条件覆盖 icon/title/subtitle，因此传空串会清掉
// 此前配好的值；showSplash 逐字段判断非空后才覆盖，因此可以只改一项而保留其余；
// setSplashEnabled 只切换开关，三项一个都不动。镜像 Python 的 showSplash /
// setSplashEnabled（window_core.py）。全部在 offscreen 平台跑，只做零交互回归。
// Covers the difference between two semantics: setSplash overwrites
// icon/title/subtitle unconditionally, so an empty argument wipes what was
// configured before; showSplash overwrites each field only when non-empty, so one
// field can change while the rest survive; setSplashEnabled toggles only the
// switch and touches none of the three. Mirrors Python's showSplash /
// setSplashEnabled (window_core.py). Runs on the offscreen platform as a
// zero-interaction regression only.
#include "prism/App.h"
#include "TestProcess.h"

#include <QApplication>
#include <QDebug>
#include <QString>

// Declared as a friend in prism/Window.h so this test can read the recorded
// fields without `#define private public`.
// 在 prism/Window.h 中声明为友元，使本测试无需 `#define private public`
// 即可读取已记录的字段。
struct SplashProbeAccess {
    static bool enabled(const prism::Window &w) { return w.m_splashEnabled; }
    static const QString &icon(const prism::Window &w) { return w.m_splashIcon; }
    static const QString &title(const prism::Window &w) { return w.m_splashTitle; }
    static const QString &subtitle(const prism::Window &w) {
        return w.m_splashSubtitle;
    }
    static bool titleTranslated(const prism::Window &w) {
        return w.m_splashTitleTranslated;
    }
    static bool subtitleTranslated(const prism::Window &w) {
        return w.m_splashSubtitleTranslated;
    }
};

static int g_failed = 0;
#define CHECK(cond, name) do { \
    if (cond) qInfo() << "  PASS:" << name; \
    else { qCritical() << "  FAIL:" << name; std::fprintf(stderr, "FAIL: %s\n", name); ++g_failed; } \
} while (0)

int main(int argc, char *argv[]) {
    if (!prism::test::configureNonInteractiveProcess())
        return 2;
    prism::App app(argc, argv);
    using namespace prism;

    qInfo() << "=== Window splash configuration semantics (C++ host) ===";

    Window &window = app.createWindow(WindowType::Bar);
    window.showSplash(QStringLiteral("probe-icon.svg"),
                      QStringLiteral("原标题"), QStringLiteral("原副标题"));
    CHECK(::SplashProbeAccess::enabled(window), "showSplash ensures the surface is on");
    CHECK(::SplashProbeAccess::icon(window) == QLatin1String("probe-icon.svg")
              && ::SplashProbeAccess::title(window) == QString::fromUtf8("原标题")
              && ::SplashProbeAccess::subtitle(window) == QString::fromUtf8("原副标题"),
          "showSplash records all three values");

    // The switch alone leaves every recorded value in place.
    // 只切开关时三个已记录值一个都不动。
    window.setSplashEnabled(false);
    CHECK(!::SplashProbeAccess::enabled(window), "setSplashEnabled(false) turns it off");
    CHECK(::SplashProbeAccess::icon(window) == QLatin1String("probe-icon.svg")
              && ::SplashProbeAccess::title(window) == QString::fromUtf8("原标题")
              && ::SplashProbeAccess::subtitle(window) == QString::fromUtf8("原副标题"),
          "setSplashEnabled leaves all three values untouched");
    window.setSplashEnabled(true);
    CHECK(::SplashProbeAccess::enabled(window), "setSplashEnabled(true) turns it back on");

    // Empty arguments keep their recorded values; only the title changes. This
    // is the case the unconditional overwrite got wrong.
    // 空参数保留各自已记录的值，只有标题改变。这正是无条件覆盖做错的那一处。
    window.showSplash(QString(), QStringLiteral("新标题"), QString());
    CHECK(::SplashProbeAccess::icon(window) == QLatin1String("probe-icon.svg"),
          "showSplash with empty icon keeps the previous icon");
    CHECK(::SplashProbeAccess::title(window) == QString::fromUtf8("新标题"),
          "showSplash replaces a non-empty title");
    CHECK(::SplashProbeAccess::subtitle(window) == QString::fromUtf8("原副标题"),
          "showSplash with empty subtitle keeps the previous subtitle");
    CHECK(::SplashProbeAccess::enabled(window), "showSplash after disabling turns it on again");

    // A literal passed over a previously translated key must clear that field's
    // translation flag: build() renders it through qmlTextExpression(), which
    // would otherwise emit Translator.tr("<literal>") and show the key lookup
    // result instead of the string the caller passed.
    // 盖在先前已翻译 key 之上的字面量必须清掉该项的翻译标志：build() 经
    // qmlTextExpression() 渲染它，否则会发出 Translator.tr("<字面量>")，显示的是
    // key 查找结果而不是调用方传入的字符串。
    window.setTranslatedSplash(true, QStringLiteral("probe-icon.svg"),
                               QStringLiteral("gallery_bd0935ebd5850f3c"),
                               QStringLiteral("gallery_ad1c50c9367c756d"));
    CHECK(::SplashProbeAccess::titleTranslated(window) && ::SplashProbeAccess::subtitleTranslated(window),
          "setTranslatedSplash marks both keys as translated");
    window.showSplash(QString(), QStringLiteral("新标题"), QString());
    CHECK(!::SplashProbeAccess::titleTranslated(window),
          "showSplash over a translated key clears its translation flag");
    CHECK(::SplashProbeAccess::title(window) == QString::fromUtf8("新标题"),
          "showSplash over a translated key stores the literal title");
    CHECK(::SplashProbeAccess::subtitleTranslated(window),
          "showSplash leaves an untouched translated subtitle flagged");

    // Contrast: the four-argument overload still overwrites unconditionally, so
    // existing C++ host callers keep behaving exactly as before.
    // 对照：四参重载仍然无条件覆盖，因此既有 C++ 宿主调用方行为完全不变。
    window.setSplash(true, QString(), QStringLiteral("被清空"), QString());
    CHECK(::SplashProbeAccess::icon(window).isEmpty() && ::SplashProbeAccess::subtitle(window).isEmpty(),
          "four-argument setSplash still overwrites unconditionally");

    qInfo() << "";
    if (g_failed == 0)
        qInfo() << "ALL_TESTS_PASSED";
    else
        qCritical() << "TESTS_FAILED:" << g_failed;
    return g_failed == 0 ? 0 : 1;
}