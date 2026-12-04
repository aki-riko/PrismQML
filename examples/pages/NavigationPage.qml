// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import QtQuick.Effects

// Import components 导入组件
import PrismQML
import PrismQML as Fluent
import "_internal"

// Navigation components page 导航组件页面
Item {
    id: root

    // ==================== Internal Props 内部属性 ====================
    // Command palette result shown inside a card; the card may be created on demand.
    // 卡片内显示的命令面板结果；卡片可能按需创建。
    property string paletteStatusText: ""

    // ==================== Public Methods 公开方法 ====================
    function iconPath(name) {
        return Fluent.Enums.iconPath + name + ".svg"
    }

    ScrollArea {
        anchors.fill: parent
        
        Column {
            width: parent ? parent.width : 0
            spacing: Fluent.Enums.spacing.xxl
            
            // Page title 页面标题
            Column {
                width: parent ? parent.width : 0
                spacing: Fluent.Enums.spacing.xs
                Text { text: Fluent.Translator.tr("gallery_416a19daaaa5e27a", Fluent.Translator._v); font.pixelSize: Fluent.Enums.typography.displayLarge; font.bold: true; color: Fluent.Enums.textColor.primary; font.family: Fluent.Enums.fontFamily }
            }
            
            // Breadcrumbs 面包屑
            ViewportLoader {
                width: parent ? parent.width : 0
                ExampleCard {
                    title: Fluent.Translator.tr("gallery_6c3f7b6a12a97468", Fluent.Translator._v)
                    description: Fluent.Translator.tr("gallery_aefd232185a863d6", Fluent.Translator._v)
                    Column {
                        spacing: Fluent.Enums.spacing.l
                    
                        // Basic breadcrumb 基础面包屑
                        ComponentCard {
                            label: Fluent.Translator.tr("gallery_71fd13b9ab679678", Fluent.Translator._v)
                            Column {
                                spacing: Fluent.Enums.spacing.m
                                Breadcrumb { 
                                    id: basicBreadcrumb
                                    showIcons: false
                                    Component.onCompleted: {
                                        addItem("home", Fluent.Translator.tr("gallery_203c08e0d44ac375", Fluent.Translator._v))
                                        addItem("docs", Fluent.Translator.tr("gallery_2687ccdbb1d2288a", Fluent.Translator._v))
                                        addItem("components", Fluent.Translator.tr("gallery_783d638053ea1897", Fluent.Translator._v))
                                        addItem("navigation", Fluent.Translator.tr("gallery_e72622fe470d04bc", Fluent.Translator._v))
                                    }
                                    onCurrentItemChanged: (key) => basicText.text = Fluent.Translator.tr("gallery_6245bfb449a7e29a") + key
                                }
                                Row {
                                    spacing: Fluent.Enums.spacing.s
                                    Button { text: Fluent.Translator.tr("gallery_9f63b859185cc52e", Fluent.Translator._v); onClicked: basicBreadcrumb.addItem("sub" + basicBreadcrumb.count, Fluent.Translator.tr("gallery_6fc800788812ce20") + basicBreadcrumb.count) }
                                    Button { text: Fluent.Translator.tr("gallery_6e280f54e3f9a1b5", Fluent.Translator._v); onClicked: basicBreadcrumb.popItem() }
                                }
                                Text { id: basicText; text: Fluent.Translator.tr("gallery_af28875a2bfd7a3c", Fluent.Translator._v); font.pixelSize: Fluent.Enums.typography.caption; color: Fluent.Enums.textColor.secondary; font.family: Fluent.Enums.fontFamily }
                            }
                        }
                    
                        // Breadcrumb with icons 带图标面包屑
                        ComponentCard {
                            label: Fluent.Translator.tr("gallery_098537ecdc81e809", Fluent.Translator._v)
                            Column {
                                spacing: Fluent.Enums.spacing.m
                                Breadcrumb { 
                                    id: iconBreadcrumb
                                    showIcons: true
                                    Component.onCompleted: {
                                        addItem("home", Fluent.Translator.tr("gallery_203c08e0d44ac375", Fluent.Translator._v), Fluent.Enums.icon.home)
                                        addItem("folder", Fluent.Translator.tr("gallery_7c7802d8adaed72e", Fluent.Translator._v), Fluent.Enums.icon.folder)
                                        addItem("docs", Fluent.Translator.tr("gallery_2687ccdbb1d2288a", Fluent.Translator._v), Fluent.Enums.icon.document)
                                        addItem("file", Fluent.Translator.tr("gallery_39932f24fe11a6ba", Fluent.Translator._v), Fluent.Enums.icon.document_text)
                                    }
                                    onCurrentItemChanged: (key) => iconText.text = Fluent.Translator.tr("gallery_6245bfb449a7e29a") + key
                                }
                                Row {
                                    spacing: Fluent.Enums.spacing.s
                                    Button { text: Fluent.Translator.tr("gallery_9f0d4e4656ee5dbc", Fluent.Translator._v); onClicked: iconBreadcrumb.addItem("img" + iconBreadcrumb.count, Fluent.Translator.tr("gallery_d24c10d37db0feea") + iconBreadcrumb.count, Fluent.Enums.icon.image) }
                                    Button { text: Fluent.Translator.tr("gallery_6e280f54e3f9a1b5", Fluent.Translator._v); onClicked: iconBreadcrumb.popItem() }
                                }
                                Text { id: iconText; text: Fluent.Translator.tr("gallery_9931589c64452c89", Fluent.Translator._v); font.pixelSize: Fluent.Enums.typography.caption; color: Fluent.Enums.textColor.secondary; font.family: Fluent.Enums.fontFamily }
                            }
                        }
                    
                        // Overflow demo 溢出演示
                        ComponentCard {
                            label: Fluent.Translator.tr("gallery_3f8772eda407feb6", Fluent.Translator._v)
                            Column {
                                spacing: Fluent.Enums.spacing.m
                                Breadcrumb { 
                                    id: overflowBreadcrumb
                                    maxVisibleItems: 4
                                    showIcons: true
                                    Component.onCompleted: {
                                        addItem("root", Fluent.Translator.tr("gallery_42ee2863b6d776ff", Fluent.Translator._v), Fluent.Enums.icon.home)
                                        addItem("level1", Fluent.Translator.tr("gallery_a64ef18ab49bdc3d", Fluent.Translator._v), Fluent.Enums.icon.folder)
                                        addItem("level2", Fluent.Translator.tr("gallery_d5335a84faaada38", Fluent.Translator._v), Fluent.Enums.icon.folder)
                                        addItem("level3", Fluent.Translator.tr("gallery_646dd7daa0ffcf85", Fluent.Translator._v), Fluent.Enums.icon.folder)
                                        addItem("level4", Fluent.Translator.tr("gallery_4f4ceee94c6d268a", Fluent.Translator._v), Fluent.Enums.icon.folder)
                                        addItem("current", Fluent.Translator.tr("gallery_6be6c8248ec61181", Fluent.Translator._v), Fluent.Enums.icon.location)
                                    }
                                }
                                Row {
                                    spacing: Fluent.Enums.spacing.s
                                    Button { text: Fluent.Translator.tr("gallery_65b1aa217f342c3b", Fluent.Translator._v); onClicked: overflowBreadcrumb.addItem("deep" + overflowBreadcrumb.count, Fluent.Translator.tr("gallery_e88300b4a20a8512") + overflowBreadcrumb.count, Fluent.Enums.icon.folder) }
                                    Button { text: Fluent.Translator.tr("gallery_6e280f54e3f9a1b5", Fluent.Translator._v); onClicked: overflowBreadcrumb.popItem() }
                                    Button { text: Fluent.Translator.tr("gallery_cb5d682bac3d1a2d", Fluent.Translator._v); onClicked: { overflowBreadcrumb.clear(); overflowBreadcrumb.addItem("root", Fluent.Translator.tr("gallery_42ee2863b6d776ff", Fluent.Translator._v), Fluent.Enums.icon.home) } }
                                }
                                Text { text: Fluent.Translator.tr("gallery_ef08bff1a9823248", Fluent.Translator._v); font.pixelSize: Fluent.Enums.typography.caption; color: Fluent.Enums.textColor.secondary; font.family: Fluent.Enums.fontFamily }
                            }
                        }
                    }
                }
            }
            
            // Vertical navigation panels 垂直导航面板
            // Window-level panels, extracted into _internal so this page stays
            // inside its line budget. 窗口级面板, 抽到 _internal 使本页保持在行数预算内。
            NavigationPanelShowcase { }

            // Segmented controls 分段控件
            ViewportLoader {
                width: parent ? parent.width : 0
                ExampleCard {
                    title: Fluent.Translator.tr("gallery_e998714a526683d7", Fluent.Translator._v)
                    description: "SegmentedControl / Pivot"
                    Column {
                        spacing: Fluent.Enums.spacing.l
                        ComponentCard { label: "SegmentedControl"; SegmentedControl { items: [Fluent.Translator.tr("gallery_96198518dab609f0", Fluent.Translator._v), Fluent.Translator.tr("gallery_5f04a01fe105bb4d", Fluent.Translator._v), Fluent.Translator.tr("gallery_74b97119bee5c66d", Fluent.Translator._v)]; onItemClicked: (index, byUser) => currentIndex = index } }
                        ComponentCard { label: "Pivot"; Pivot { items: [Fluent.Translator.tr("gallery_5c55a67935af8f45", Fluent.Translator._v), Fluent.Translator.tr("gallery_2687ccdbb1d2288a", Fluent.Translator._v), Fluent.Translator.tr("gallery_d24c10d37db0feea", Fluent.Translator._v), Fluent.Translator.tr("gallery_c20f7618d330a854", Fluent.Translator._v)]; onItemClicked: (index, byUser) => currentIndex = index } }
                    }
                }
            }
            
            // Selector bar 选择条
            // Chrome-less strip: only the selected cell carries the sliding pill.
            // 无边框条带: 只有选中项带滑动胶囊。
            ViewportLoader {
                width: parent ? parent.width : 0
                ExampleCard {
                    title: "SelectorBar"
                    description: Fluent.Translator.tr("gallery_5637778aca97fc34", Fluent.Translator._v)
                    Column {
                        spacing: Fluent.Enums.spacing.l

                        ComponentCard {
                            label: "horizontal"
                            SelectorBar {
                                objectName: "gallerySelectorBar"
                                items: [
                                    { key: "overview", text: Fluent.Translator.tr("gallery_fea405f9b01d1416", Fluent.Translator._v) },
                                    { key: "activity", text: Fluent.Translator.tr("gallery_9e9bead81498b898", Fluent.Translator._v) },
                                    { key: "settings", text: Fluent.Translator.tr("gallery_df3d58c7d84b85f2", Fluent.Translator._v), icon: "Settings" },
                                    { key: "about", text: Fluent.Translator.tr("gallery_52d25a9e30ba94f1", Fluent.Translator._v) }
                                ]
                                onItemClicked: (index, byUser) => {
                                    currentIndex = index
                                    selectorStatus.text = Fluent.Translator.tr("gallery_efd79829280946de") + index
                                }
                                onCurrentItemChanged: (key) => selectorStatus.text = Fluent.Translator.tr("gallery_3b2ee82dd97c5c96") + key
                            }
                        }

                        Text {
                            id: selectorStatus
                            text: Fluent.Translator.tr("gallery_5a3889af9e0aac4c", Fluent.Translator._v)
                            font.family: Fluent.Enums.fontFamily
                            font.pixelSize: Fluent.Enums.typography.caption
                            color: Fluent.Enums.textColor.secondary
                        }

                        // Stacked, not side by side: each demo keeps its own caption line and
                        // no strip bleeds into a neighbour's column.
                        // 纵向堆叠而非并排: 每个示例各自成行, 条带不会侵入相邻示例的列。
                        ComponentCard {
                            label: "orientation: Qt.Vertical"
                            SelectorBar {
                                objectName: "gallerySelectorBarVertical"
                                orientation: Qt.Vertical
                                items: [
                                    { key: "overview", text: Fluent.Translator.tr("gallery_fea405f9b01d1416", Fluent.Translator._v) },
                                    { key: "activity", text: Fluent.Translator.tr("gallery_9e9bead81498b898", Fluent.Translator._v) },
                                    { key: "about", text: Fluent.Translator.tr("gallery_52d25a9e30ba94f1", Fluent.Translator._v) }
                                ]
                                onItemClicked: (index, byUser) => currentIndex = index
                            }
                        }

                        // Exactly two whole cells wide, so the resting state never shows a
                        // half-cut label; selecting a far cell scrolls the least amount that
                        // fits it.
                        // 宽度正好两整格, 因此静止状态不会出现半截标签; 选远端项时按最小滚动量移入。
                        ComponentCard {
                            label: "width: 272 (overflow)"
                            SelectorBar {
                                objectName: "gallerySelectorBarNarrow"
                                width: 272
                                items: [
                                    { key: "overview", text: Fluent.Translator.tr("gallery_fea405f9b01d1416", Fluent.Translator._v) },
                                    { key: "activity", text: Fluent.Translator.tr("gallery_9e9bead81498b898", Fluent.Translator._v) },
                                    { key: "settings", text: Fluent.Translator.tr("gallery_df3d58c7d84b85f2", Fluent.Translator._v) },
                                    { key: "about", text: Fluent.Translator.tr("gallery_52d25a9e30ba94f1", Fluent.Translator._v) },
                                    { key: "extra", text: Fluent.Translator.tr("gallery_d79888094569b2a3", Fluent.Translator._v) }
                                ]
                                onItemClicked: (index, byUser) => currentIndex = index
                            }
                        }
                    }
                }
            }

            // Stepper progress bar 步骤进度条
            ViewportLoader {
                width: parent ? parent.width : 0
                ExampleCard {
                    title: Fluent.Translator.tr("gallery_ae9e675a583eeb35", Fluent.Translator._v)
                    description: Fluent.Translator.tr("gallery_e8ac692d3cae2e98", Fluent.Translator._v)
                    ComponentCard {
                        label: "Stepper"
                        Column {
                            spacing: Fluent.Enums.spacing.m
                            Stepper { 
                                id: stepProgress
                                width: 500
                                steps: [
                                    {text: Fluent.Translator.tr("gallery_3d5436ea23d2e9a2", Fluent.Translator._v), icon: "Clipboard"},
                                    {text: Fluent.Translator.tr("gallery_f5e1243b0aa8c3c3", Fluent.Translator._v), icon: "Cart"},
                                    {text: Fluent.Translator.tr("gallery_34e5636c63cc8f78", Fluent.Translator._v), icon: "Person"},
                                    {text: Fluent.Translator.tr("gallery_a662b954e297a878", Fluent.Translator._v), icon: ""},
                                    {text: Fluent.Translator.tr("gallery_5d3ba34cc66cea45", Fluent.Translator._v), icon: ""}
                                ]
                                currentStep: 2
                            }
                            Row {
                                spacing: Fluent.Enums.spacing.s
                                Button { text: Fluent.Translator.tr("gallery_da336fdc0dbd1818", Fluent.Translator._v); onClicked: stepProgress.stepBack() }
                                Button { text: Fluent.Translator.tr("gallery_acfc4e74a650e7df", Fluent.Translator._v); onClicked: stepProgress.stepNext() }
                            }
                        }
                    }
                }
            }
            
            // StackedWidget 动画类型展示
            ViewportLoader {
                width: parent ? parent.width : 0
                ExampleCard {
                    title: Fluent.Translator.tr("gallery_ee1f55ea470c1fb0", Fluent.Translator._v)
                    description: Fluent.Translator.tr("gallery_9f6fc091d21f095d", Fluent.Translator._v)
                    GalleryFlow {
                        spacing: Fluent.Enums.spacing.l
                        ComponentCard {
                            label: "opacity"
                            Column {
                                spacing: Fluent.Enums.spacing.xs
                                StackedWidget {
                                    id: opacityStack; width: 110; height: 55
                                    animationType: Fluent.Enums.animation.opacity
                                    Rectangle { color: Fluent.Enums.demoPalette.blue; Text { anchors.centerIn: parent; text: "1"; color: Fluent.Enums.accentForeground } }
                                    Rectangle { color: Fluent.Enums.demoPalette.green; Text { anchors.centerIn: parent; text: "2"; color: Fluent.Enums.accentForeground } }
                                }
                                Row {
                                    spacing: Fluent.Enums.spacing.xs
                                    Button { text: "1"; width: 26; onClicked: opacityStack.currentIndex = 0 }
                                    Button { text: "2"; width: 26; onClicked: opacityStack.currentIndex = 1 }
                                }
                            }
                        }
                        ComponentCard {
                            label: "pop (horizontal)"
                            Column {
                                spacing: Fluent.Enums.spacing.xs
                                StackedWidget {
                                    id: popHorizontalStack; width: 110; height: 55
                                    animationType: Fluent.Enums.animation.pop
                                    animationOrientation: Qt.Horizontal
                                    Rectangle { color: Fluent.Enums.demoPalette.orange; Text { anchors.centerIn: parent; text: "1"; color: Fluent.Enums.accentForeground } }
                                    Rectangle { color: Fluent.Enums.demoPalette.red; Text { anchors.centerIn: parent; text: "2"; color: Fluent.Enums.accentForeground } }
                                }
                                Row {
                                    spacing: Fluent.Enums.spacing.xs
                                    Button { text: "1"; width: 26; onClicked: popHorizontalStack.currentIndex = 0 }
                                    Button { text: "2"; width: 26; onClicked: popHorizontalStack.currentIndex = 1 }
                                }
                            }
                        }
                        ComponentCard {
                            label: "pop (vertical)"
                            Column {
                                spacing: Fluent.Enums.spacing.xs
                                StackedWidget {
                                    id: popVerticalStack; width: 110; height: 55
                                    animationType: Fluent.Enums.animation.pop
                                    animationOrientation: Qt.Vertical
                                    Rectangle { color: Fluent.Enums.demoPalette.cyan; Text { anchors.centerIn: parent; text: "1"; color: Fluent.Enums.accentForeground } }
                                    Rectangle { color: Fluent.Enums.demoPalette.teal; Text { anchors.centerIn: parent; text: "2"; color: Fluent.Enums.accentForeground } }
                                }
                                Row {
                                    spacing: Fluent.Enums.spacing.xs
                                    Button { text: "1"; width: 26; onClicked: popVerticalStack.currentIndex = 0 }
                                    Button { text: "2"; width: 26; onClicked: popVerticalStack.currentIndex = 1 }
                                }
                            }
                        }
                        ComponentCard {
                            label: "bounce (horizontal)"
                            Column {
                                spacing: Fluent.Enums.spacing.xs
                                StackedWidget {
                                    id: bounceHorizontalStack; width: 110; height: 55
                                    animationType: Fluent.Enums.animation.bounce
                                    animationOrientation: Qt.Horizontal
                                    Rectangle { color: Fluent.Enums.demoPalette.purple; Text { anchors.centerIn: parent; text: "1"; color: Fluent.Enums.accentForeground } }
                                    Rectangle { color: Fluent.Enums.demoPalette.pink; Text { anchors.centerIn: parent; text: "2"; color: Fluent.Enums.accentForeground } }
                                }
                                Row {
                                    spacing: Fluent.Enums.spacing.xs
                                    Button { text: "1"; width: 26; onClicked: bounceHorizontalStack.currentIndex = 0 }
                                    Button { text: "2"; width: 26; onClicked: bounceHorizontalStack.currentIndex = 1 }
                                }
                            }
                        }
                        ComponentCard {
                            label: "bounce (vertical)"
                            Column {
                                spacing: Fluent.Enums.spacing.xs
                                StackedWidget {
                                    id: bounceVerticalStack; width: 110; height: 55
                                    animationType: Fluent.Enums.animation.bounce
                                    animationOrientation: Qt.Vertical
                                    Rectangle { color: Fluent.Enums.demoPalette.sky; Text { anchors.centerIn: parent; text: "1"; color: Fluent.Enums.accentForeground } }
                                    Rectangle { color: Fluent.Enums.demoPalette.lime; Text { anchors.centerIn: parent; text: "2"; color: Fluent.Enums.accentForeground } }
                                }
                                Row {
                                    spacing: Fluent.Enums.spacing.xs
                                    Button { text: "1"; width: 26; onClicked: bounceVerticalStack.currentIndex = 0 }
                                    Button { text: "2"; width: 26; onClicked: bounceVerticalStack.currentIndex = 1 }
                                }
                            }
                        }
                        ComponentCard {
                            label: "slide (horizontal)"
                            Column {
                                spacing: Fluent.Enums.spacing.xs
                                StackedWidget {
                                    id: slideHorizontalStack; width: 110; height: 55
                                    animationType: Fluent.Enums.animation.slide
                                    animationOrientation: Qt.Horizontal
                                    Rectangle { color: Fluent.Enums.demoPalette.cyan; Text { anchors.centerIn: parent; text: "1"; color: Fluent.Enums.accentForeground } }
                                    Rectangle { color: Fluent.Enums.demoPalette.teal; Text { anchors.centerIn: parent; text: "2"; color: Fluent.Enums.accentForeground } }
                                }
                                Row {
                                    spacing: Fluent.Enums.spacing.xs
                                    Button { text: "1"; width: 26; onClicked: slideHorizontalStack.currentIndex = 0 }
                                    Button { text: "2"; width: 26; onClicked: slideHorizontalStack.currentIndex = 1 }
                                }
                            }
                        }
                        ComponentCard {
                            label: "slide (vertical)"
                            Column {
                                spacing: Fluent.Enums.spacing.xs
                                StackedWidget {
                                    id: slideVerticalStack; width: 110; height: 55
                                    animationType: Fluent.Enums.animation.slide
                                    animationOrientation: Qt.Vertical
                                    Rectangle { color: Fluent.Enums.demoPalette.sky; Text { anchors.centerIn: parent; text: "1"; color: Fluent.Enums.accentForeground } }
                                    Rectangle { color: Fluent.Enums.demoPalette.lime; Text { anchors.centerIn: parent; text: "2"; color: Fluent.Enums.accentForeground } }
                                }
                                Row {
                                    spacing: Fluent.Enums.spacing.xs
                                    Button { text: "1"; width: 26; onClicked: slideVerticalStack.currentIndex = 0 }
                                    Button { text: "2"; width: 26; onClicked: slideVerticalStack.currentIndex = 1 }
                                }
                            }
                        }
                        ComponentCard {
                            label: "slide_fade (horizontal)"
                            Column {
                                spacing: Fluent.Enums.spacing.xs
                                StackedWidget {
                                    id: slideFadeHorizontalStack; width: 110; height: 55
                                    animationType: Fluent.Enums.animation.slide_fade
                                    animationOrientation: Qt.Horizontal
                                    Rectangle { color: Fluent.Enums.demoPalette.blue; Text { anchors.centerIn: parent; text: "1"; color: Fluent.Enums.accentForeground } }
                                    Rectangle { color: Fluent.Enums.demoPalette.purple; Text { anchors.centerIn: parent; text: "2"; color: Fluent.Enums.accentForeground } }
                                }
                                Row {
                                    spacing: Fluent.Enums.spacing.xs
                                    Button { text: "1"; width: 26; onClicked: slideFadeHorizontalStack.currentIndex = 0 }
                                    Button { text: "2"; width: 26; onClicked: slideFadeHorizontalStack.currentIndex = 1 }
                                }
                            }
                        }
                        ComponentCard {
                            label: "slide_fade (vertical)"
                            Column {
                                spacing: Fluent.Enums.spacing.xs
                                StackedWidget {
                                    id: slideFadeVerticalStack; width: 110; height: 55
                                    animationType: Fluent.Enums.animation.slide_fade
                                    animationOrientation: Qt.Vertical
                                    Rectangle { color: Fluent.Enums.demoPalette.teal; Text { anchors.centerIn: parent; text: "1"; color: Fluent.Enums.accentForeground } }
                                    Rectangle { color: Fluent.Enums.demoPalette.pink; Text { anchors.centerIn: parent; text: "2"; color: Fluent.Enums.accentForeground } }
                                }
                                Row {
                                    spacing: Fluent.Enums.spacing.xs
                                    Button { text: "1"; width: 26; onClicked: slideFadeVerticalStack.currentIndex = 0 }
                                    Button { text: "2"; width: 26; onClicked: slideFadeVerticalStack.currentIndex = 1 }
                                }
                            }
                        }
                        ComponentCard {
                            label: "card (horizontal)"
                            Column {
                                spacing: Fluent.Enums.spacing.xs
                                StackedWidget {
                                    id: cardHorizontalStack; width: 110; height: 55
                                    animationType: Fluent.Enums.animation.card
                                    animationOrientation: Qt.Horizontal
                                    Rectangle { color: Fluent.Enums.demoPalette.cyan; Text { anchors.centerIn: parent; text: "1"; color: Fluent.Enums.accentForeground } }
                                    Rectangle { color: Fluent.Enums.demoPalette.teal; Text { anchors.centerIn: parent; text: "2"; color: Fluent.Enums.accentForeground } }
                                }
                                Row {
                                    spacing: Fluent.Enums.spacing.xs
                                    Button { text: "1"; width: 26; onClicked: cardHorizontalStack.currentIndex = 0 }
                                    Button { text: "2"; width: 26; onClicked: cardHorizontalStack.currentIndex = 1 }
                                }
                            }
                        }
                        ComponentCard {
                            label: "card (vertical)"
                            Column {
                                spacing: Fluent.Enums.spacing.xs
                                StackedWidget {
                                    id: cardVerticalStack; width: 110; height: 55
                                    animationType: Fluent.Enums.animation.card
                                    animationOrientation: Qt.Vertical
                                    Rectangle { color: Fluent.Enums.demoPalette.purple; Text { anchors.centerIn: parent; text: "1"; color: Fluent.Enums.accentForeground } }
                                    Rectangle { color: Fluent.Enums.demoPalette.pink; Text { anchors.centerIn: parent; text: "2"; color: Fluent.Enums.accentForeground } }
                                }
                                Row {
                                    spacing: Fluent.Enums.spacing.xs
                                    Button { text: "1"; width: 26; onClicked: cardVerticalStack.currentIndex = 0 }
                                    Button { text: "2"; width: 26; onClicked: cardVerticalStack.currentIndex = 1 }
                                }
                            }
                        }
                        ComponentCard {
                            label: "zoom"
                            Column {
                                spacing: Fluent.Enums.spacing.xs
                                StackedWidget {
                                    id: zoomStack; width: 110; height: 55
                                    animationType: Fluent.Enums.animation.zoom
                                    Rectangle { color: Fluent.Enums.demoPalette.sky; Text { anchors.centerIn: parent; text: "1"; color: Fluent.Enums.accentForeground } }
                                    Rectangle { color: Fluent.Enums.demoPalette.lime; Text { anchors.centerIn: parent; text: "2"; color: Fluent.Enums.accentForeground } }
                                }
                                Row {
                                    spacing: Fluent.Enums.spacing.xs
                                    Button { text: "1"; width: 26; onClicked: zoomStack.currentIndex = 0 }
                                    Button { text: "2"; width: 26; onClicked: zoomStack.currentIndex = 1 }
                                }
                            }
                        }
                    }
                }
            }
            
            // Command bar views 命令栏视图
            ViewportLoader {
                width: parent ? parent.width : 0
                ExampleCard {
                    title: Fluent.Translator.tr("gallery_1b2a34ab3faa47a8", Fluent.Translator._v)
                    description: "CommandBar (type_view)"
                    ComponentCard {
                        label: "CommandBar View"
                        CommandBar { 
                            type: Fluent.Enums.commandBar.type_view
                            primaryCommands: [{text: Fluent.Translator.tr("gallery_50ef2f4cf6a46924", Fluent.Translator._v), icon: iconPath("DocumentAdd")}, {text: Fluent.Translator.tr("gallery_c771248e511fbf93", Fluent.Translator._v), icon: iconPath("FolderOpen")}, {text: Fluent.Translator.tr("gallery_a3030bf8f16dc63c", Fluent.Translator._v), icon: iconPath("Save")}, {separator: true}, {text: Fluent.Translator.tr("gallery_410a8e8a6bf253ac", Fluent.Translator._v), icon: iconPath("Cut")}, {text: Fluent.Translator.tr("gallery_63d90d977348ab1f", Fluent.Translator._v), icon: iconPath("Copy")}]
                        }
                    }
                }
            }
            
            // CommandBar
            ViewportLoader {
                width: parent ? parent.width : 0
                ExampleCard {
                    title: Fluent.Translator.tr("gallery_7e97e91f3221fc25", Fluent.Translator._v)
                    description: "CommandBar"
                    ComponentCard {
                        label: "CommandBar"
                        CommandBar { 
                            width: 380
                            primaryCommands: [
                                {icon: iconPath("DocumentAdd"), text: Fluent.Translator.tr("gallery_50ef2f4cf6a46924", Fluent.Translator._v)},
                                {icon: iconPath("FolderOpen"), text: Fluent.Translator.tr("gallery_c771248e511fbf93", Fluent.Translator._v)},
                                {icon: iconPath("Save"), text: Fluent.Translator.tr("gallery_a3030bf8f16dc63c", Fluent.Translator._v)}
                            ]
                            secondaryCommands: [
                                {icon: iconPath("Settings"), text: Fluent.Translator.tr("gallery_df3d58c7d84b85f2", Fluent.Translator._v)},
                                {icon: iconPath("QuestionCircle"), text: Fluent.Translator.tr("gallery_a57cfcb8428da408", Fluent.Translator._v)},
                                {icon: iconPath("QuestionCircle"), text: Fluent.Translator.tr("gallery_b5857e11ccce5cae", Fluent.Translator._v)},
                                {icon: iconPath("QuestionCircle"), text: Fluent.Translator.tr("gallery_e758fedc5fa97363", Fluent.Translator._v)},
                                {icon: iconPath("QuestionCircle"), text: Fluent.Translator.tr("gallery_8bdbd7f81a95dd3f", Fluent.Translator._v)},
                                {icon: iconPath("QuestionCircle"), text: Fluent.Translator.tr("gallery_11cf409424a0de6d", Fluent.Translator._v)}
                            ]
                        }
                    }
                }
            }
            
            // Pagination 分页器
            ViewportLoader {
                width: parent ? parent.width : 0
                ExampleCard {
                    title: Fluent.Translator.tr("gallery_4bf9ffa772b28b9d", Fluent.Translator._v)
                    description: "Paginator"
                    ComponentCard {
                        label: "Paginator"
                        Paginator { totalPages: 10; currentPage: 3 }
                    }
                }
            }
            
            // Menu bar 菜单栏
            ViewportLoader {
                width: parent ? parent.width : 0
                ExampleCard {
                    title: Fluent.Translator.tr("gallery_a304cb9cd6c523bb", Fluent.Translator._v)
                    description: "MenuBar"
                    ComponentCard {
                        label: "MenuBar"
                        MenuBar {
                            width: 400
                            items: [
                                {text: Fluent.Translator.tr("gallery_39932f24fe11a6ba", Fluent.Translator._v), children: [{text: Fluent.Translator.tr("gallery_50ef2f4cf6a46924", Fluent.Translator._v)}, {text: Fluent.Translator.tr("gallery_c771248e511fbf93", Fluent.Translator._v)}, {text: Fluent.Translator.tr("gallery_a3030bf8f16dc63c", Fluent.Translator._v)}]},
                                {text: Fluent.Translator.tr("gallery_051836569928a9f9", Fluent.Translator._v), children: [{text: Fluent.Translator.tr("gallery_926a50b98ece2667", Fluent.Translator._v)}, {text: Fluent.Translator.tr("gallery_03717b6f10700f87", Fluent.Translator._v)}]},
                                {text: Fluent.Translator.tr("gallery_a57cfcb8428da408", Fluent.Translator._v), children: [{text: Fluent.Translator.tr("gallery_52d25a9e30ba94f1", Fluent.Translator._v)}]}
                            ]
                        }
                    }
                }
            }

            // Command palette 命令面板
            ViewportLoader {
                width: parent ? parent.width : 0
                ExampleCard {
                    title: "CommandPalette"
                    description: "Ctrl+K command surface"
                    ComponentCard {
                        label: "CommandPalette"
                        Column {
                            spacing: Fluent.Enums.spacing.m
                            Button {
                                text: "Open palette (Ctrl+K)"
                                onClicked: galleryPalette.open()
                            }
                            Text {
                                text: root.paletteStatusText !== "" ? root.paletteStatusText
                                    : Fluent.Translator.tr("gallery_7291782dad44666d", Fluent.Translator._v)
                                font.pixelSize: Fluent.Enums.typography.caption
                                color: Fluent.Enums.textColor.secondary
                                font.family: Fluent.Enums.fontFamily
                            }
                        }
                    }
                }
            }

            // Status bar 状态栏
            ViewportLoader {
                width: parent ? parent.width : 0
                ExampleCard {
                    title: Fluent.Translator.tr("gallery_c8592da567d69005", Fluent.Translator._v)
                    description: "message / structured items / progress"
                    Column {
                        width: parent ? parent.width : 0
                        spacing: Fluent.Enums.spacing.l
                        StatusBar {
                            width: parent ? parent.width : 0
                            message: Fluent.Translator.tr("gallery_b073db9c0bd6f2ed", Fluent.Translator._v)
                            level: Fluent.Enums.statusLevel.success
                            progress: 0.68
                            leftItems: [
                                {
                                    "text": Fluent.Translator.tr("gallery_46bcd62dbbd12358", Fluent.Translator._v),
                                    "icon": Fluent.Enums.icon.document,
                                    "level": Fluent.Enums.statusLevel.info
                                },
                                { "text": "UTF-8", "clickable": true }
                            ]
                            rightItems: [
                                {
                                    "text": Fluent.Translator.tr("gallery_b249c970347ca6af", Fluent.Translator._v),
                                    "level": Fluent.Enums.statusLevel.info
                                },
                                { "text": "100%", "clickable": true }
                            ]
                        }
                    }
                }
            }

            // Navigation profile card 导航资料卡
            ViewportLoader {
                width: parent ? parent.width : 0
                ExampleCard {
                    title: Fluent.Translator.tr("gallery_1e525ec22ad19d51", Fluent.Translator._v)
                    description: "avatar / title / subtitle / isCompacted"
                    GalleryFlow {
                        ComponentCard {
                            label: "isCompacted true"
                            NavigationProfileCard {
                                width: 200
                                title: Fluent.Translator.tr("gallery_18378af80ed97854", Fluent.Translator._v)
                                subtitle: Fluent.Translator.tr("gallery_4f409346d77a309b", Fluent.Translator._v)
                                isCompacted: true
                            }
                        }
                        ComponentCard {
                            label: "isCompacted false"
                            NavigationProfileCard {
                                width: 200
                                title: Fluent.Translator.tr("gallery_18378af80ed97854", Fluent.Translator._v)
                                subtitle: Fluent.Translator.tr("gallery_4f409346d77a309b", Fluent.Translator._v)
                                isCompacted: false
                            }
                        }
                    }
                }
            }

        }
    }

    // The palette is a modal overlay, so it lives at the page root rather than inside
    // a card: opening reparents it onto the window content item.
    // 命令面板是模态浮层, 因此挂在页面根而不是卡片里: 打开时会重挂到窗口内容项。
    CommandPalette {
        id: galleryPalette
        objectName: "galleryCommandPalette"
        shortcut: "Ctrl+K"
        placeholderText: Fluent.Translator.tr("gallery_a80c8eaa7a2ad70d", Fluent.Translator._v)
        hintText: "Up/Down navigate  Enter run  Esc close"
        items: [
            { key: "open-file", title: Fluent.Translator.tr("gallery_4c8a4e3da39e5c2a", Fluent.Translator._v), subtitle: "Ctrl+O",
              section: Fluent.Translator.tr("gallery_39932f24fe11a6ba", Fluent.Translator._v), icon: iconPath("FolderOpen") },
            { key: "save-file", title: Fluent.Translator.tr("gallery_4d8dc23ed6e1e690", Fluent.Translator._v), subtitle: "Ctrl+S",
              section: Fluent.Translator.tr("gallery_39932f24fe11a6ba", Fluent.Translator._v), icon: iconPath("Save") },
            { key: "toggle-theme", title: Fluent.Translator.tr("gallery_7a1604323e8bf3f2", Fluent.Translator._v), subtitle: Fluent.Translator.tr("gallery_1c5c067138704dda", Fluent.Translator._v),
              section: Fluent.Translator.tr("gallery_1c5c067138704dda", Fluent.Translator._v), icon: iconPath("DarkTheme"),
              keywords: ["dark", "light", "appearance"] },
            { key: "goto-navigation", title: Fluent.Translator.tr("gallery_dbe2fecffbbca250", Fluent.Translator._v), subtitle: Fluent.Translator.tr("gallery_fa96079c3b2f7341", Fluent.Translator._v),
              section: Fluent.Translator.tr("gallery_afd0b9482dfa57f0", Fluent.Translator._v), icon: iconPath("Navigation") },
            { key: "open-settings", title: Fluent.Translator.tr("gallery_37aa6ad6a36d46fa", Fluent.Translator._v), subtitle: Fluent.Translator.tr("gallery_fa96079c3b2f7341", Fluent.Translator._v),
              section: Fluent.Translator.tr("gallery_afd0b9482dfa57f0", Fluent.Translator._v), icon: iconPath("Settings") }
        ]
        onCommandTriggered: (key, item) => {
            root.paletteStatusText = Fluent.Translator.tr("gallery_120721c3f1b49aab") + key
        }
    }
}
