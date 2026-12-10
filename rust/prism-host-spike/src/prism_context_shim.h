// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

#pragma once

class QQmlApplicationEngine;

// Mirror prism::configureQmlEnvironment(true): allow QML XHR local file reads.
// 镜像 prism::configureQmlEnvironment(true)：允许 QML XHR 读取本地文件。
void configure_prism_qml_environment();

// R0 probe: create the minimal PrismQML context objects and inject them.
// R0 探针：创建最小 PrismQML context 对象并注入。
void install_prism_context(QQmlApplicationEngine& engine);
