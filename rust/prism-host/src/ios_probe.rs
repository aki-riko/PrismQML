//! iOS simulator launch probe (library module): carries the check state
//! machine of the probe .app; the Qt half (ios_probe/main.cpp) links the
//! static library and drives it through the C bridge below.
//! iOS 模拟器启动探针（库模块）：承载探针 .app 的检查状态机；Qt 半边
//! （ios_probe/main.cpp）链接静态库并经下方 C 桥驱动。
//!
//! Checks (each prints `RUST_HOST_IOS check=<name> result=OK`; the first
//! failure prints `result=FAIL`; the final line is
//! `RUST_HOST_IOS summary total=5 ok=N result=OK|FAIL`):
//! - `app`: prism::App created (Qt application + QML engine).
//! - `window`: page created and window shown (addPage index >= 0).
//! - `page`: the probe page (IosProbePage.qml) loaded into the shell — its
//!   object `probeIosPage` exists under the window's content items. The Rust
//!   facade has no objectName query (window.rs exposes root_object only;
//!   C++ Window::findChildByName exists at WindowNavigation.cpp:381 but is
//!   not exported through the bridge), so the walk happens in C++ next to
//!   the root object and reports back via prism_ios_probe_page.
//! - `qml`: PrismQML window root object created from the qrc module.
//! - `frame`: the root window saw a frame swap (first frame rendered).

use std::cell::RefCell;

use crate::{App, NavPosition, WindowType};

/// The probe page URL: the page ships inside prism's generated qrc (alias
/// `qt/qml/IosProbePage.qml`, pinned in build.rs as IOS_PROBE_QRC_ALIAS);
/// WindowNavigation.cpp:312 accepts qrc: URLs as-is.
/// 探针页 URL：页面随 prism 生成的 qrc 打包（alias `qt/qml/IosProbePage.qml`，
/// build.rs 的 IOS_PROBE_QRC_ALIAS 钉死）；WindowNavigation.cpp:312 原样接受
/// qrc: URL。
const PAGE_QML_URL: &str = "qrc:/qt/qml/IosProbePage.qml";

/// prism::App 只允许构造一次；失败即打印 FAIL 并终止进程。
/// prism::App may only be constructed once; failures print FAIL and exit.
fn require_app() -> App {
    match App::new(None, None, None) {
        Ok(app) => app,
        Err(reason) => {
            println!("RUST_HOST_IOS check=app result=FAIL error={reason}");
            std::process::exit(2);
        }
    }
}

/// 探针状态：跨 main 帧共享，由 Qt main.cpp 的命令驱动。
/// Probe state: shared across the main frame, driven by main.cpp commands.
///
/// 生命周期依据（rustc 实测，非推断）：`Window<'a>` 存 `&'a mut App`；
/// 从 `&mut Probe` 出发，无论经由 `RefCell` 重借还是直接读 `&'static mut`
/// 字段，`create_window` 的返回生命周期都被压到本次 `&mut self` 的 `'1`，
/// `'1: 'static` 不成立——自引用结构体在安全 Rust 写不出来。因此 `window`
/// 不存句柄，只在构建时把 `root_object()` 的句柄表 id 经句柄表解析成根对象
/// 的 QObject* 数值存下（C ABI 导出值，无生命周期）；对象由 prism::App 持有，
/// 窗口活到进程结束，指针全程有效。
/// Lifetime rationale (rustc-verified, not inferred): `Window<'a>` holds a
/// `&'a mut App`; from `&mut Probe`, whether reborrowed through `RefCell` or
/// read from a `&'static mut` field, `create_window`'s result lifetime is
/// always the `'1` of this `&mut self`, and `'1: 'static` fails — a
/// self-referential struct is not writable in safe Rust. So `window` stores
/// no handle: at build time the `root_object()` table id is resolved through
/// the handle table into the root's QObject* as a number (the C ABI export
/// value, lifetime-free); the object is owned by prism::App and the window
/// lives until process exit, so the pointer stays valid throughout.
struct Probe {
    /// 进程级 App（`Box::leak` 得 `'static` 借用）：prism::App 本就只允许
    /// 构造一次，探针进程也不会在 finish 后复用。
    /// Process-level App (a `'static` borrow via `Box::leak`): prism::App may
    /// only be constructed once and the probe process is not reused after
    /// finish.
    app: &'static mut App,
    /// 窗口根对象的 QObject* 数值（C ABI 导出值）；非 0 即 PrismQML 组件
    /// 加载成功。main.cpp 把它当指针 reinterpret，故必须是真指针而不是句柄表
    /// id。不存 Window 句柄，原因见结构体注释。
    /// The window root's QObject* as a number (the C ABI export value);
    /// non-zero means the PrismQML component loaded. main.cpp reinterprets
    /// it as a pointer, so it must be a real pointer, not a handle-table id.
    /// No Window handle is kept (see the struct doc).
    root: usize,
    /// 探针页对象是否已在根对象子树中找到（page 检查；由 C++ 侧
    /// prism_ios_probe_page 报告）。/ Whether the probe page object was
    /// found under the root object's subtree (the page check; reported by
    /// prism_ios_probe_page from the C++ side).
    page: bool,
    /// (检查名, 是否通过) 顺序即打印顺序。/ (check name, passed) in print order.
    checks: Vec<(&'static str, bool)>,
    /// finish 之后禁止再次 start/window。/ After finish, no start/window.
    finished: bool,
}

impl Probe {
    fn start(&mut self) -> bool {
        if self.finished {
            return true; // 重复 start 视为幂等成功。/ Repeat start is idempotent.
        }
        // App 已在构造期创建（require_app 失败即 exit(2)）；start 即报告
        // app 检查，结果取真实构造状态。
        // The App was constructed at require_app (failure exits with code 2);
        // start reports the app check with its real construction state.
        self.record("app", true)
    }

    /// 记录一项检查：`passed` 由调用方传入真实判定，禁止恒真。
    /// Record one check: `passed` is the caller's real verdict; never
    /// hard-code it true.
    fn record(&mut self, check: &'static str, passed: bool) -> bool {
        self.checks.push((check, passed));
        println!("RUST_HOST_IOS check={check} result={}", if passed { "OK" } else { "FAIL" });
        passed
    }

    fn build_window(&mut self) -> bool {
        if self.root != 0 || self.finished {
            return self.root != 0; // 幂等。/ Idempotent.
        }
        // Rust 侧 App 即 QApplication（shim 用固定 argv 构造），main.cpp
        // 不再另建 prism::App。
        // The Rust-side App IS the QApplication (the shim constructs it with
        // fixed argv); main.cpp does not create another prism::App.
        let mut window = self.app.create_window(WindowType::Split);
        window.set_window_title("Rust host iOS probe");
        // addPage 返回页面索引（分组头为 -1，见 WindowNavigation.cpp）；
        // 非负即页面创建成功。
        // addPage returns the page index (-1 for group headers, see
        // WindowNavigation.cpp); a non-negative value means success.
        let page_index = window.add_page_simple(
            PAGE_QML_URL,
            "",
            "iOS",
            NavPosition::Top,
        );
        window.show();
        // The C ABI export must hand main.cpp a real QObject* — it
        // reinterprets the exported value as a pointer everywhere (qmlEngine,
        // setParent, frameSwapped connection), not just for the non-zero
        // check. Resolve the handle-table id back to the pointer here, once,
        // while the object is certainly alive; a dead id yields 0 and the Qt
        // side already treats 0 as failure everywhere.
        // C ABI 导出必须交给 main.cpp 真正的 QObject*——它在所有位置都把导出值按
        // 指针 reinterpret（qmlEngine、setParent、frameSwapped 连接），不只是做
        // 非零判断。此处趁对象必然存活时把句柄表 id 解析回指针一次；id 已失效则
        // 返回 0，Qt 侧各处都已把 0 当作失败处理。
        let root_id = window.root_object().map_or(0, |handle| handle.id());
        let root: usize = if root_id == 0 {
            0
        } else {
            // Safety: the shim resolves the id through its QPointer table;
            // the raw pointer is dereferenced immediately to obtain its
            // address and is not retained beyond this expression.
            // 安全性：shim 经其 QPointer 句柄表解析该 id；裸指针仅在本表达式内立即
            // 取地址使用，不在表达式之外保留。
            unsafe { crate::bridge_root::ffi_root::prism_host_resolve_object(root_id) as usize }
        };
        self.root = root;
        // 页面索引与根对象双条件即 window 检查；root 记录在此处，qml 检查
        // 由 root() 另行判定。
        // The page index and the root object together are the window check;
        // root() judges the qml check separately.
        self.record("window", page_index >= 0 && root != 0)
    }

    /// 根对象地址；非空即证明 PrismQML 组件加载成功（qrc 模块）。
    /// Root object address; non-null proves the PrismQML component loaded
    /// (qrc module). The qml check is recorded here on first success.
    fn root(&mut self) -> usize {
        if self.root != 0 && !self.checks.iter().any(|(name, _)| *name == "qml") {
            self.record("qml", true);
        }
        self.root
    }

    /// page 检查：C++ 侧在根对象子树里找到 objectName 为 probeIosPage 的
    /// 对象后调用（prism_ios_probe_page）。Rust 门面无 objectName 查询
    /// （window.rs 只有 root_object；C++ Window::findChildByName 在
    /// WindowNavigation.cpp:381 但未导出到 bridge），故遍历在 C++ 侧。
    /// 只在 found 时记录：首屏页面经 currentPageChanged 懒创建，show()
    /// 后的同步查找可能落空，C++ 侧会在首帧后复查；从未成功则由
    /// finish 补记 FAIL。
    /// The page check: called by the C++ side (prism_ios_probe_page) after
    /// it finds the object named probeIosPage under the root object's
    /// subtree. The Rust facade has no objectName query (window.rs exposes
    /// root_object only; C++ Window::findChildByName exists at
    /// WindowNavigation.cpp:381 but is not exported through the bridge), so
    /// the walk lives on the C++ side. Recorded only when found: the first
    /// page is created lazily via currentPageChanged and a synchronous
    /// lookup right after show() may miss; the C++ side re-checks after the
    /// first frame, and finish records FAIL if it never succeeds.
    fn report_page(&mut self, found: bool) {
        self.page = found;
        if found && !self.checks.iter().any(|(name, _)| *name == "page") {
            self.record("page", true);
        }
    }

    fn on_frame(&mut self) {
        if !self.checks.iter().any(|(name, _)| *name == "frame") {
            self.record("frame", true);
        }
    }

    fn finish(&mut self) {
        // page 从未成功：补记 FAIL（C++ 侧两次查找都落空或 root 为空）。
        // page never succeeded: record FAIL (both C++ lookups missed, or
        // the root was null).
        if !self.checks.iter().any(|(name, _)| *name == "page") {
            self.record("page", false);
        }
        self.finished = true;
        let total = self.checks.len();
        let ok = self.checks.iter().filter(|(_, passed)| *passed).count();
        println!(
            "RUST_HOST_IOS summary total={total} ok={ok} result={}",
            if ok == total { "OK" } else { "FAIL" }
        );
    }
}

thread_local! {
    /// 探针单例：由 Qt main.cpp 首次 `start` 时创建（QApplication 已构造）。
    /// Probe singleton: created on the first `start` from Qt main.cpp (after
    /// QApplication is constructed).
    static PROBE: RefCell<Option<Probe>> = const { RefCell::new(None) };
}

/// 首条命令（start）时创建探针。其他入口只借用，绝不静默再建 App
/// （CI 证据 run 49760225852：frame 回调撞上空的 thread_local，二次构造
/// App 报 "can only be constructed once"；修复前该回调是否在渲染线程上
/// 运行未验证——run 49764970006 的取证五个入口都是 ThreadId(1)、
/// QSG_RENDER_LOOP 未设，只能证明补 context 后回调回到主线程）。
/// Create the probe on the first command (start). Other entries only
/// borrow — they never silently build a second App (CI evidence run
/// 49760225852: a frame callback hit an empty thread_local and a second
/// App construction failed with "can only be constructed once"; whether
/// that callback ran on the render thread before the fix is unverified —
/// run 49764970006's forensics show ThreadId(1) on all five entries with
/// QSG_RENDER_LOOP unset, which only proves the callbacks return to the
/// GUI thread once the context object is supplied).
fn with_probe<F, R>(f: F) -> R
where
    F: FnOnce(&mut Probe) -> R,
{
    PROBE.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            *slot = Some(Probe {
                app: Box::leak(Box::new(require_app())),
                root: 0,
                page: false,
                checks: Vec::new(),
                finished: false,
            });
        }
        f(slot.as_mut().unwrap())
    })
}

/// 非 start 入口：PROBE 为 None 即报 probe_not_started 并返回默认值。
/// Non-start entries: a None PROBE reports probe_not_started and returns
/// the default.
fn with_probe_or<F, R>(entry: &'static str, default: R, f: F) -> R
where
    F: FnOnce(&mut Probe) -> R,
{
    let started = PROBE.with(|cell| cell.borrow().is_some());
    if !started {
        println!(
            "RUST_HOST_IOS stage={entry} result=FAIL error=probe_not_started"
        );
        return default;
    }
    with_probe(f)
}

/// 取证：线程身份与 render loop。每个入口只在首次进入时打印一次
/// （frame 与 page 每帧触发——page 由 main.cpp 的 frameSwapped 回调复查，
/// run 49764970006/49774462351 两次刷屏即此因）；start/window/root/
/// finish 本来就只进一次，不受影响。
/// Evidence: thread identity and the render loop. Each entry prints only on
/// its first entry (frame and page fire every frame — page is re-checked
/// from main.cpp's frameSwapped callback; runs 49764970006/49774462351
/// flooded the log); start/window/root/finish are entered once anyway.
fn trace_thread(entry: &'static str) {
    static TRACED: [std::sync::atomic::AtomicBool; 8] =
        [const { std::sync::atomic::AtomicBool::new(false) }; 8];
    let slot = match entry {
        "start" => Some(0),
        "window" => Some(1),
        "root" => Some(2),
        "page" => Some(3),
        "frame" => Some(4),
        "finish" => Some(5),
        _ => None,
    };
    if let Some(index) = slot {
        if TRACED[index]
            .swap(true, std::sync::atomic::Ordering::Relaxed)
        {
            return;
        }
    }
    let id = std::thread::current().id();
    println!(
        "RUST_HOST_IOS thread=entry:{entry} thread_id={id:?}          qsg_render_loop={}",
        std::env::var("QSG_RENDER_LOOP").unwrap_or_else(|_| "<unset>".to_owned())
    );
}

/// C 桥入口：Qt main.cpp 经 `extern "C"` 调用。
/// C bridge entry points called by Qt main.cpp via `extern "C"`.
#[no_mangle]
extern "C" fn prism_ios_probe_start() -> bool {
    trace_thread("start");
    with_probe(|probe| probe.start())
}

#[no_mangle]
extern "C" fn prism_ios_probe_window() -> bool {
    trace_thread("window");
    with_probe_or("window", false, |probe| probe.build_window())
}

#[no_mangle]
extern "C" fn prism_ios_probe_root() -> usize {
    trace_thread("root");
    with_probe_or("root", 0, |probe| probe.root())
}

/// page 检查结果上报：Qt 侧在根对象子树里递归查找 objectName 为
/// probeIosPage 的对象后调用（找到传 true）。
/// Page check result report: called by the Qt side after it recursively
/// looks for the object named probeIosPage under the root object's subtree
/// (true when found).
#[no_mangle]
extern "C" fn prism_ios_probe_page(found: bool) {
    trace_thread("page");
    with_probe_or("page", (), |probe| probe.report_page(found));
}

/// 帧计数转发：Qt 侧每收到一次 frameSwapped 调用一次。
/// Frame tick forwarding: called once per frameSwapped from the Qt side.
#[no_mangle]
extern "C" fn prism_ios_probe_frame() {
    trace_thread("frame");
    with_probe_or("frame", (), |probe| probe.on_frame());
}

#[no_mangle]
extern "C" fn prism_ios_probe_finish() {
    trace_thread("finish");
    with_probe_or("finish", (), |probe| probe.finish());
}

/// 进入探针 App 的事件循环（CI 证据：main.cpp 引用 prism_host::exec 未定义
/// ——旧命名空间声明凭空写了 C++ 符号，Rust 侧从未导出）。
/// Enter the probe App's event loop (CI evidence: main.cpp referenced
/// prism_host::exec, which was never defined — the old namespace declaration
/// invented C++ symbols the Rust side never exported).
///
/// exec 期间不能持有 RefCell 借用：frameSwapped/finish/quit 回调会重入
/// with_probe → borrow_mut，持借用即 BorrowMutError panic。故先取出 App
/// 裸指针并释放借用，再在借用之外 exec。
/// exec must not hold the RefCell borrow: frameSwapped/finish/quit callbacks
/// re-enter with_probe → borrow_mut, so holding the borrow panics with
/// BorrowMutError. Take the App raw pointer, drop the borrow, then exec
/// outside it.
#[no_mangle]
extern "C" fn prism_ios_probe_exec() -> i32 {
    // Safety: Probe 存放在 thread_local 的 RefCell 里；exec 期间回调只经
    // with_probe 修改 Probe 的其他字段（checks/finished/root），不替换或
    // drop 整个 Probe，也不对 probe.app 取 &mut（on_frame/finish 只读
    // checks，quit 走自由函数 prismqml::quit，不经过 PROBE——
    // shim_services.cpp:269 直接查 QCoreApplication::instance）。因此
    // &mut probe.app 在借用释放后仍指向同一存活 App，exec 的重入安全。
    // Safety: the Probe lives in a thread_local RefCell; during exec the
    // callbacks only modify the Probe's other fields (checks/finished/root)
    // through with_probe — they never replace or drop the Probe, nor take
    // &mut probe.app (on_frame/finish only read checks, and quit goes
    // through the free function prismqml::quit, bypassing PROBE —
    // shim_services.cpp:269 checks QCoreApplication::instance directly).
    // The &mut probe.app therefore still points at the same live App after
    // the borrow is dropped, making re-entrant exec safe.
    let app_ptr: *mut App = with_probe(|probe| probe.app as *mut App);
    unsafe { (*app_ptr).exec() }
}

/// 退出事件循环：自由函数 prismqml::quit（app.rs:330，无 &mut），
/// C++ 侧先检查应用实例，App::new 前/销毁后调用是空操作。
/// Leave the event loop: the free function prismqml::quit (app.rs:330,
/// no &mut); the C++ side checks the application instance first, so calling
/// it before App::new or after destruction is a no-op.
#[no_mangle]
extern "C" fn prism_ios_probe_quit() {
    crate::quit();
}
