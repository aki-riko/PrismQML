// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.

import QtQuick
import PrismQML
import PrismQML as Fluent

// InputFilterBarShowcase - Gallery card for FilterBar 筛选栏展示卡
// Extracted from InputPage so that page stays inside its line budget.
// 从 InputPage 抽出, 使该页面保持在行数预算内。
// Every FilterBar is controlled: the request handlers write the selection back.
// 每个 FilterBar 都是受控型: 由请求信号处理器回写选中项。
ExampleCard {
    id: showcase

    title: Fluent.Translator.tr("gallery_4aaccba26873ebc2", Fluent.Translator._v)
    description: "FilterBar (text / icon / icon+text)"

    // ==================== Content 内容 ====================
    Column {
        spacing: Enums.spacing.xl
        Row {
            spacing: Enums.spacing.l
            Text {
                text: Fluent.Translator.tr("gallery_f9124b40e8ccbeab", Fluent.Translator._v);
                font.pixelSize: Enums.typography.body;
                font.family: Enums.fontFamily
                color: Enums.textColor.primary
                width: 80
                topPadding: Enums.spacing.s
            }
            FilterBar { items: ["All", "Apps", "Document", "Web", "People", "IMG"]; currentIndex: 2; onItemClicked: (index) => currentIndex = index }
        }
        Row {
            spacing: Enums.spacing.l
            Text {
                text: Fluent.Translator.tr("gallery_9232c621254bb0d8", Fluent.Translator._v);
                font.pixelSize: Enums.typography.body;
                font.family: Enums.fontFamily
                color: Enums.textColor.primary
                width: 80
                topPadding: Enums.spacing.s
            }
            FilterBar { items: ["Home", "Apps", "Document", "Globe", "People", "Image"]; currentIndex: 0; onItemClicked: (index) => currentIndex = index }
        }
        Row {
            spacing: Enums.spacing.l
            Text {
                text: Fluent.Translator.tr("gallery_8813a2458fd4724c", Fluent.Translator._v);
                font.pixelSize: Enums.typography.body;
                font.family: Enums.fontFamily
                color: Enums.textColor.primary
                width: 80
                topPadding: Enums.spacing.s
            }
            FilterBar {
                items: [
                    { icon: "Home", text: Fluent.Translator.tr("gallery_203c08e0d44ac375", Fluent.Translator._v) },
                    { icon: "Apps", text: Fluent.Translator.tr("gallery_63c73c4730f4473e", Fluent.Translator._v) },
                    { icon: "Document", text: Fluent.Translator.tr("gallery_2687ccdbb1d2288a", Fluent.Translator._v) },
                    { icon: "Globe", text: Fluent.Translator.tr("gallery_005074b65962188c", Fluent.Translator._v) }
                ]
                currentIndex: 1
                onItemClicked: (index) => currentIndex = index
            }
        }
        Row {
            spacing: Enums.spacing.l
            Text {
                text: Fluent.Translator.tr("gallery_0b03d8a35cda2f98", Fluent.Translator._v);
                font.pixelSize: Enums.typography.body;
                font.family: Enums.fontFamily
                color: Enums.textColor.primary
                width: 80
                topPadding: Enums.spacing.s
            }
            FilterBar {
                exclusive: false
                items: [
                    "All",
                    { icon: "Image", text: Fluent.Translator.tr("gallery_d24c10d37db0feea", Fluent.Translator._v) },
                    { icon: "Video", text: Fluent.Translator.tr("gallery_c20f7618d330a854", Fluent.Translator._v) },
                    { icon: "MusicNote1", text: Fluent.Translator.tr("gallery_db95142124934467", Fluent.Translator._v) }
                ]
                selectedIndices: [0, 1]
                onSelectionRequested: (indices) => selectedIndices = indices
            }
        }
    }
}
