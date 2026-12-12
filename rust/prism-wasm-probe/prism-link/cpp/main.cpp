// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

// Stage 4 entry: construct prism::App (which registers every context object and
// pulls the prism archive in), then load the cxx-qt QML module. Linking this
// executable is the real test; it is never run here.
// 阶段 4 入口: 构造 prism::App(注册全部 context 对象并拉入 prism 归档),
// 再加载 cxx-qt QML 模块。真正的测试是链接本身; 这里从不运行它。
#include "prism/App.h"

#include <QQmlApplicationEngine>
#include <QUrl>

int main(int argc, char *argv[]) {
    prism::App app(argc, argv, QStringLiteral("qrc:/qt/qml/PrismQML"), true);

    QQmlApplicationEngine *engine = app.engine();
    engine->load(QUrl(QStringLiteral(
        "qrc:/qt/qml/com/prismqml/wasm_probe/qml/main.qml")));
    if (engine->rootObjects().isEmpty())
        return 1;
    return app.exec();
}
