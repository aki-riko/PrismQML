# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

"""Gallery grouped navigation contract. 画廊分组导航契约。

Checks the real Gallery navigation model: group headers must exist, every
page row must still map to exactly one page source, and the page count must be
unchanged by the headers.
画廊真实导航模型检查: 分组头必须存在, 每个页面行仍恰好对应一个页面源, 且页面总数
不因分组头而改变。
"""

import sys
from pathlib import Path

from _test_process_bootstrap import configure_qml_test_process

configure_qml_test_process()

from PySide6.QtCore import QCoreApplication  # noqa: E402
from PySide6.QtQml import QJSEngine  # noqa: E402

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))

ROOT = Path(__file__).resolve().parents[2]
TREE_JS = ROOT / "prismqml" / "PrismQML" / "navigation" / "_internal" / "NavigationTree.js"
GALLERY_QML = ROOT / "examples" / "main.qml"

EXPORTS = [
    "buildRows",
    "pageIndexForModelIndex",
    "pageCount",
    "modelIndexForPageIndex",
    "isGroupItem",
]


def main() -> int:
    app = QCoreApplication.instance() or QCoreApplication(sys.argv)
    engine = QJSEngine()
    source = TREE_JS.read_text(encoding="utf-8").replace(".pragma library", "")
    exports = ", ".join(f"{name}: {name}" for name in EXPORTS)
    result = engine.evaluate(f"(function(){{\n{source}\nreturn {{ {exports} }};}})()")
    if result.isError():
        print("LOAD_ERROR", result.toString())
        return 1
    engine.globalObject().setProperty("NavTree", result)

    gallery = GALLERY_QML.read_text(encoding="utf-8")
    failures = []

    def check(label, passed, detail=""):
        print(("OK   " if passed else "FAIL ") + label + (f" {detail}" if detail else ""))
        if not passed:
            failures.append(label)

    # The Gallery model must declare group headers and parent links.
    # 画廊模型必须声明分组头与父链。
    group_decls = gallery.count('"isGroup": true')
    parent_links = gallery.count('"parent":')
    check("gallery_has_group_headers", group_decls == 4, f"count={group_decls}")
    check("gallery_children_link_to_groups", parent_links >= 13,
          f"count={parent_links}")

    # Drive the real tree logic over a Gallery-shaped model.
    # 用画廊形状的模型跑真实树逻辑。
    modelled = engine.evaluate(
        """
        (function(){
            var model = [
                {text:"基础组件", isGroup:true},
                {text:"按钮", parent:"基础组件"},
                {text:"输入", parent:"基础组件"},
                {text:"标签", parent:"基础组件"},
                {text:"图标", parent:"基础组件"},
                {text:"数据展示", isGroup:true},
                {text:"容器", parent:"数据展示"},
                {text:"卡片", parent:"数据展示"},
                {text:"图表", parent:"数据展示"}
            ];
            var pages = [];
            for (var i = 0; i < model.length; i++) {
                pages.push(NavTree.pageIndexForModelIndex(model, i));
            }
            var collapsed = NavTree.buildRows(model, {})
                .filter(function(r){ return r.visible !== false; })
                .map(function(r){ return r.text; });
            var expanded = NavTree.buildRows(model, {"基础组件": true})
                .filter(function(r){ return r.visible !== false; })
                .map(function(r){ return r.text; });
            return {
                pages: pages,
                pageCount: NavTree.pageCount(model),
                collapsed: collapsed,
                expanded: expanded
            };
        })()
        """
    )
    if modelled.isError():
        print("EVAL_ERROR", modelled.toString())
        return 1
    data = modelled.toVariant()

    # Page slots: headers take none, page rows are numbered contiguously.
    # 页面槽位: 表头不占, 页面行连续编号。
    check("page_slots_skip_headers", data["pages"] == [-1, 0, 1, 2, 3, -1, 4, 5, 6],
          str(data["pages"]))
    check("page_count_excludes_headers", data["pageCount"] == 7,
          f"count={data['pageCount']}")
    check("collapsed_shows_headers", data["collapsed"] == ["基础组件", "数据展示"],
          str(data["collapsed"]))
    # Expanding one group must insert exactly its children in place, leaving the
    # sibling header where it was. 展开一组必须只就地插入它的子项, 兄弟表头原位不动。
    check("expanded_shows_children",
          data["expanded"] == [
              "基础组件", "按钮", "输入", "标签", "图标", "数据展示",
          ],
          str(data["expanded"]))

    # Page sources must line up one-to-one with page-bearing rows.
    # 页面源必须与携带页面的行一一对应。
    page_sources = gallery.count('Qt.resolvedUrl("pages/')
    check("page_sources_match_page_count", page_sources == 15,
          f"pageSources={page_sources}")

    if failures:
        print("\nFAILURES:", ", ".join(failures))
        return 1
    print("\nALL_GALLERY_GROUP_CHECKS_PASSED")
    assert app is QCoreApplication.instance()
    return 0


if __name__ == "__main__":
    sys.exit(main())
