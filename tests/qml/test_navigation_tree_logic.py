# coding: utf-8
# SPDX-License-Identifier: MIT
# This file is part of PrismQML, licensed under MIT.
# 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

"""NavigationTree pure-logic probe. 导航树纯逻辑探针（临时验证，不入库）。"""

import sys
from pathlib import Path

from _test_process_bootstrap import configure_qml_test_process

configure_qml_test_process()

from PySide6.QtCore import QCoreApplication  # noqa: E402
from PySide6.QtQml import QJSEngine  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
TREE_JS = ROOT / "prismqml" / "PrismQML" / "navigation" / "_internal" / "NavigationTree.js"


def _load_namespace(engine: QJSEngine) -> None:
    """Evaluate the library and expose it as a global NavTree namespace.

    QML `.pragma library` scripts export declarations rather than a value, so the
    probe wraps the source in a function scope and hand-builds the namespace from
    the exported names. 探针把库源码包进函数作用域, 再按导出名手工组装命名空间。
    """
    source = TREE_JS.read_text(encoding="utf-8").replace(".pragma library", "")
    names = [
        "MAX_DEPTH",
        "safeList",
        "isVisible",
        "parentOf",
        "textOf",
        "childMap",
        "childrenOf",
        "hasChildren",
        "isKnownParent",
        "isRootRow",
        "depthOf",
        "buildRows",
        "visibleRows",
        "rowIndexForModel",
        "modelIndexForRow",
        "ancestorTexts",
        "expandedSetFor",
        "isGroupItem",
        "pageIndexForModelIndex",
        "modelIndexForPageIndex",
        "pageCount",
        "pageItems",
        "carrierRowMap",
        "carriesPage",
        "appearingRows",
        "shiftsRows",
        "toggledGroups",
    ]
    exports = ", ".join(f'{name}: {name}' for name in names)
    wrapped = (
        "(function() {\n"
        f"{source}\n"
        f"return {{ {exports} }};\n"
        "})()"
    )
    result = engine.evaluate(wrapped, str(TREE_JS))
    if result.isError():
        raise RuntimeError(f"NavigationTree load failed: {result.toString()}")
    engine.globalObject().setProperty("NavTree", result)


def main() -> int:
    app = QCoreApplication.instance() or QCoreApplication(sys.argv)
    engine = QJSEngine()
    _load_namespace(engine)

    failures = []

    def check(label, js_expr, expected):
        got = engine.evaluate(js_expr)
        if got.isError():
            failures.append(f"{label}: JS error {got.toString()}")
            return
        actual = got.toString()
        status = "OK" if actual == expected else "FAIL"
        print(f"{status} {label} = {actual}")
        if actual != expected:
            failures.append(f"{label}: expected {expected}, got {actual}")

    # Flat model must reproduce itself exactly: this is the no-regression guarantee.
    check(
        "flat_identical",
        """
        (function(){
            var flat=[{text:"A"},{text:"B"},{text:"C"}];
            var rows=NavTree.buildRows(flat,{});
            var ok=rows.length===3;
            for(var i=0;i<rows.length;i++){
                if(rows[i].modelIndex!==i||rows[i].depth!==0
                   ||rows[i].hasChildren!==false||rows[i].text!==flat[i].text) ok=false;
            }
            return ok?"true":"false:"+JSON.stringify(rows);
        })()
        """,
        "true",
    )
    check(
        "flat_row_count",
        'NavTree.buildRows([{text:"A"},{text:"B"}],{}).length',
        "2",
    )

    # Grouping: collapsed shows only roots, expanded inserts children in place.
    check(
        "collapsed",
        """
        (function(){
            var g=[{text:"G1"},{text:"c1",parent:"G1"},
                   {text:"G2"},{text:"c2",parent:"G2"}];
            return NavTree.buildRows(g,{}).map(function(r){
                return r.text+":"+r.depth+":"+r.hasChildren;
            }).join(",");
        })()
        """,
        "G1:0:true,G2:0:true",
    )
    check(
        "expanded_g1",
        """
        (function(){
            var g=[{text:"G1"},{text:"c1",parent:"G1"},
                   {text:"G2"},{text:"c2",parent:"G2"}];
            return NavTree.buildRows(g,{G1:true}).map(function(r){
                return r.text+":"+r.depth;
            }).join(",");
        })()
        """,
        "G1:0,c1:1,G2:0",
    )

    # A hidden parent still owns its children, so they ride with its expansion
    # state instead of silently becoming extra root rows.
    # 隐藏父项依旧是子项的归属, 子项跟随它的展开状态, 不会悄悄变成额外的根行。
    check(
        "hidden_parent_owns_children",
        """
        (function(){
            var h=[{text:"P",visible:false},{text:"child",parent:"P"}];
            var collapsed=NavTree.buildRows(h,{}).map(function(r){return r.text;}).join(",");
            var expanded=NavTree.buildRows(h,{P:true}).map(function(r){return r.text;}).join(",");
            var childIsRoot=NavTree.isRootRow(h,{text:"child",parent:"P"});
            return collapsed+" | "+expanded+" | root="+childIsRoot;
        })()
        """,
        "P | P,child | root=false",
    )

    # Orphaned children fall back to root rows instead of vanishing.
    check(
        "orphan_as_root",
        """
        (function(){
            var o=[{text:"x",parent:"Missing"},{text:"y"}];
            return NavTree.buildRows(o,{}).map(function(r){
                return r.text+":"+r.depth;
            }).join(",");
        })()
        """,
        "x:0,y:0",
    )

    # Depth is capped at MAX_DEPTH so a cyclic or over-deep model cannot loop.
    # Rows beyond the cap stay in the model and reappear if shallower groups open.
    # 深度上限为 MAX_DEPTH; 超过上限的行仍留在模型里, 浅层分组展开后会再次出现。
    check(
        "depth_cap",
        """
        (function(){
            var d=[{text:"L1"},{text:"L2",parent:"L1"},
                   {text:"L3",parent:"L2"},{text:"L4",parent:"L3"}];
            var all=NavTree.buildRows(d,{L1:true,L2:true,L3:true});
            var maxDepth=0;
            for(var i=0;i<all.length;i++){
                if(all[i].depth>maxDepth) maxDepth=all[i].depth;
            }
            return NavTree.MAX_DEPTH+"|"+maxDepth;
        })()
        """,
        "3|2",
    )

    # Ancestor expansion set must include every enclosing group. Compare as a set:
    # property order is not the contract, membership is.
    # 祖先展开集合必须包含每一层父分组; 按集合比较, 属性顺序不是契约。
    check(
        "expanded_set_for",
        """
        (function(){
            var d=[{text:"L1"},{text:"L2",parent:"L1"},
                   {text:"L3",parent:"L2"},{text:"L4",parent:"L3"}];
            var set=NavTree.expandedSetFor(d,d[2]);
            var keys=Object.keys(set).sort().join(",");
            var allTrue=true;
            for(var k in set){ if(set[k]!==true) allTrue=false; }
            return keys+"|"+allTrue;
        })()
        """,
        "L1,L2|true",
    )

    # Row/model index helpers.
    check(
        "row_for_model",
        """
        (function(){
            var g=[{text:"G1"},{text:"c1",parent:"G1"},{text:"G2"}];
            var rows=NavTree.buildRows(g,{G1:true});
            return NavTree.rowIndexForModel(rows,1)+":"+NavTree.modelIndexForRow(rows,1);
        })()
        """,
        "1:1",
    )
    check(
        "row_for_hidden_model",
        """
        (function(){
            var g=[{text:"G1"},{text:"c1",parent:"G1"},{text:"G2"}];
            return NavTree.rowIndexForModel(NavTree.buildRows(g,{}),1);
        })()
        """,
        "-1",
    )

    # A self-referencing item must still render as a row instead of vanishing.
    check(
        "self_reference_as_root",
        """
        (function(){
            var s=[{text:"self",parent:"self"}];
            return NavTree.buildRows(s,{self:true}).map(function(r){
                return r.text+":"+r.depth;
            }).join(",");
        })()
        """,
        "self:0",
    )

    # A parent cycle must terminate instead of recursing forever, and both of its
    # items must stay visible as root rows, each listed exactly once.
    # 成环的 parent 链必须终止而非无限递归, 且环上两项都必须作为根行可见, 各只出现一次。
    check(
        "cycle_terminates",
        """
        (function(){
            var c=[{text:"A",parent:"B"},{text:"B",parent:"A"},{text:"C"}];
            function list(open){
                return NavTree.buildRows(c,open).map(function(r){
                    return r.text+":"+r.depth+":"+r.visible;
                }).join(",");
            }
            return list({})+" | "+list({A:true,B:true})
                +" | root="+NavTree.isRootRow(c,c[0])+","+NavTree.isRootRow(c,c[1]);
        })()
        """,
        "A:0:true,B:0:true,C:0:true | A:0:true,B:0:true,C:0:true | root=true,true",
    )
    # A child hanging off a cycle is a child, not a root. 挂在环上的子项仍是子项, 不是根。
    check(
        "cycle_child_stays_child",
        """
        (function(){
            var c=[{text:"A",parent:"B"},{text:"B",parent:"A"},{text:"x",parent:"A"}];
            return NavTree.buildRows(c,{A:true}).map(function(r){
                return r.text+":"+r.depth;
            }).join(",")+" | root="+NavTree.isRootRow(c,c[2]);
        })()
        """,
        "A:0,x:1,B:0 | root=false",
    )

    # Nested groups expand only when every enclosing group is open.
    check(
        "nested_needs_all_open",
        """
        (function(){
            var n=[{text:"L1"},{text:"L2",parent:"L1"},{text:"L3",parent:"L2"}];
            var none=NavTree.buildRows(n,{}).map(function(r){return r.text;}).join(",");
            var outerOnly=NavTree.buildRows(n,{L1:true}).map(function(r){return r.text;}).join(",");
            var both=NavTree.buildRows(n,{L1:true,L2:true}).map(function(r){return r.text;}).join(",");
            return none+" | "+outerOnly+" | "+both;
        })()
        """,
        "L1 | L1,L2 | L1,L2,L3",
    )

    # Group headers must not consume a page slot: page indices count only
    # page-bearing rows, so inserting a header never renumbers existing pages.
    # 分组头不占页面槽位: 页面索引只统计携带页面的行, 插入表头不会重编号既有页面。
    check(
        "group_header_skips_page_slot",
        """
        (function(){
            var m=[
                {text:"Header", isGroup:true},
                {text:"A"},
                {text:"B"},
                {text:"Header2", isGroup:true},
                {text:"C"}
            ];
            var pages=[];
            for(var i=0;i<m.length;i++) pages.push(NavTree.pageIndexForModelIndex(m,i));
            return pages.join(",");
        })()
        """,
        "-1,0,1,-1,2",
    )
    check(
        "page_count_excludes_groups",
        'NavTree.pageCount([{isGroup:true},{},{},{}])',
        "3",
    )
    check(
        "model_from_page_index",
        """
        (function(){
            var m=[{text:"H",isGroup:true},{text:"A"},{text:"B"}];
            return NavTree.modelIndexForPageIndex(m,0)+":"+NavTree.modelIndexForPageIndex(m,1)
                 +":"+NavTree.modelIndexForPageIndex(m,5);
        })()
        """,
        "1:2:-1",
    )

    # With no group headers the page index must equal the model index exactly.
    # 没有分组头时, 页面索引必须与模型下标完全一致。
    check(
        "flat_page_index_identity",
        """
        (function(){
            var m=[{text:"A"},{text:"B"},{text:"C"}];
            var pages=[];
            for(var i=0;i<m.length;i++) pages.push(NavTree.pageIndexForModelIndex(m,i));
            return pages.join(",");
        })()
        """,
        "0,1,2",
    )

    # Rows carry pageIndex so the shells can route clicks to pages directly.
    # 显示行携带 pageIndex, 便于外壳把点击直接路由到页面。
    check(
        "rows_carry_page_index",
        """
        (function(){
            var m=[{text:"H",isGroup:true},{text:"A",parent:"H"}];
            var rows=NavTree.buildRows(m,{H:true});
            return rows.map(function(r){return r.text+":"+r.pageIndex;}).join(",");
        })()
        """,
        "H:-1,A:0",
    )

    # Flat hosts list page items only, so a position equals its page index.
    # 平铺型宿主只列页面项, 位置即页面索引。
    check(
        "page_items_drop_group_headers",
        """
        (function(){
            var m=[{text:"H",isGroup:true},{text:"A",parent:"H"},{text:"B"},
                   {text:"H2",isGroup:true},{text:"C",parent:"H2"}];
            return NavTree.pageItems(m).map(function(i){return i.text;}).join(",")
                 +"|"+NavTree.pageItems(null).length;
        })()
        """,
        "A,B,C|0",
    )

    # The indicator lands on the row that carries the page: the page row when it
    # is shown, else its nearest displayed ancestor. Hidden pages keep their own
    # row so they still show no indicator.
    # 指示条落在承载该页的行上: 页面行已显示时就是它, 否则是最近的已显示祖先。隐藏
    # 页面保留自身的行, 因此仍不显示指示条。
    check(
        "carrier_rows_follow_expansion",
        """
        (function(){
            var m=[{text:"H",isGroup:true},{text:"A",parent:"H"},{text:"B",parent:"H"},
                   {text:"Top"},{text:"Hidden",visible:false}];
            var closed=NavTree.carrierRowMap(m,NavTree.buildRows(m,{}));
            var open=NavTree.carrierRowMap(m,NavTree.buildRows(m,{H:true}));
            return closed.join(",")+"|"+open.join(",");
        })()
        """,
        "0,0,3,4|1,2,3,4",
    )
    check(
        "carrier_rows_nested_and_flat",
        """
        (function(){
            var n=[{text:"L1",isGroup:true},{text:"L2",isGroup:true,parent:"L1"},
                   {text:"leaf",parent:"L2"}];
            var outer=NavTree.carrierRowMap(n,NavTree.buildRows(n,{L1:true}));
            var flat=[{text:"A"},{text:"B"}];
            return outer.join(",")+"|"
                 +NavTree.carrierRowMap(flat,NavTree.buildRows(flat,{})).join(",");
        })()
        """,
        "1|0,1",
    )
    # Only the row carrying the page reads as selected: the collapsed header for
    # a page inside it, never a header that carries nothing, never a bottom page.
    # 只有承载该页的行算选中: 页面在折叠分组内时是分组头; 不承载的分组头与底部页都不算。
    check(
        "carries_page_marks_only_the_carrier",
        """
        (function(){
            var m=[{text:"H",isGroup:true},{text:"A",parent:"H"},{text:"Top"}];
            var c=NavTree.carrierRowMap(m,NavTree.buildRows(m,{}));
            return [NavTree.carriesPage(c,0,0),NavTree.carriesPage(c,0,1),
                    NavTree.carriesPage(c,1,0),NavTree.carriesPage(c,1,2),
                    NavTree.carriesPage(c,5,0),NavTree.carriesPage(null,0,0)].join(",");
        })()
        """,
        "true,false,false,true,false,false",
    )

    # A toggle names exactly the rows that gain and lose a visible slot.
    # 一次开合恰好给出获得与失去可见槽位的行。
    check(
        "appearing_rows_on_toggle",
        """
        (function(){
            var m=[{text:"H",isGroup:true},{text:"A",parent:"H"},
                   {text:"Gone",parent:"H",visible:false},{text:"T"}];
            var closed=NavTree.buildRows(m,{});
            var next=NavTree.toggledGroups({},"H");
            var open=NavTree.buildRows(m,next);
            return NavTree.appearingRows(closed,open).join(",")+"|"
                 +NavTree.appearingRows(open,closed).join(",")+"|"
                 +Object.keys(NavTree.toggledGroups(next,"H")).length;
        })()
        """,
        "1||0",
    )
    # Toggling a group with rows after it shifts them; a tail group (or one
    # followed only by hidden rows) shifts nothing.
    # 开合后面还有行的分组会挤动它们; 末尾分组(或后面只剩隐藏行)不挤动任何行。
    check(
        "shifts_rows_only_when_rows_follow",
        """
        (function(){
            var m=[{text:"H",isGroup:true},{text:"A",parent:"H"},{text:"T"},
                   {text:"L",isGroup:true},{text:"B",parent:"L"},{text:"X",visible:false}];
            var shut=NavTree.buildRows(m,{});
            var head=NavTree.buildRows(m,{H:true});
            var tail=NavTree.buildRows(m,{L:true});
            return [NavTree.shiftsRows(shut,head),NavTree.shiftsRows(head,shut),
                    NavTree.shiftsRows(shut,tail),NavTree.shiftsRows(tail,shut),
                    NavTree.shiftsRows(null,tail)].join(",");
        })()
        """,
        "true,true,false,false,false",
    )

    # Null and malformed input must not throw. A null entry keeps its slot because
    # model indices are page slots, so it must not shift the rows after it.
    # 空输入不得抛错; null 条目保留槽位, 因为模型下标就是页面槽位, 不能让它挤掉后续行。
    check(
        "null_safe",
        """
        (function(){
            var a=NavTree.buildRows(null,{}).length;
            var b=NavTree.buildRows(undefined,null).length;
            var c=NavTree.buildRows([null,{text:"ok"}],{}).length;
            var d=NavTree.buildRows([null,{text:"ok"}],{})[1].modelIndex;
            return a+":"+b+":"+c+":"+d;
        })()
        """,
        "0:0:2:1",
    )

    # Default-expanded groups: absence from the override map falls back to the
    # component default, and toggling stores only deviations.
    # 默认展开: 未记录覆盖的分组回退到组件默认值, 切换只保存偏离默认值的项。
    check(
        "default_expanded_groups",
        """
        (function(){
            var m=[{text:"H",isGroup:true},{text:"A",parent:"H"},{text:"T"}];
            var open=NavTree.buildRows(m,{},true).filter(function(r){return r.visible!==false;});
            var closed=NavTree.buildRows(m,{H:false},true).filter(function(r){return r.visible!==false;});
            var next=NavTree.toggledGroups({},"H",true);
            var back=NavTree.toggledGroups(next,"H",true);
            var fallback=NavTree.buildRows(m,{},{});
            return open.length+":"+open[0].expanded+":"+closed.length+":"+closed[0].expanded
                 +":"+next.H+":"+Object.keys(back).length+":"+fallback.length;
        })()
        """,
        "3:true:2:false:false:0:2",
    )

    if failures:
        print("\nFAILURES:")
        for item in failures:
            print(" -", item)
        return 1
    print("\nALL_NAVIGATION_TREE_CHECKS_PASSED")
    assert app is QCoreApplication.instance()
    return 0


if __name__ == "__main__":
    sys.exit(main())
