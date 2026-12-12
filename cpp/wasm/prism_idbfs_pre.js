// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

// prism_idbfs_pre.js - Mount Emscripten IDBFS at the wasm home directory and
// populate it before main(), so Qt can read persisted config synchronously.
// prism_idbfs_pre.js - 在 wasm home 目录挂载 IDBFS 并在 main() 前回填,
// 使 Qt 能同步读取已持久化的配置。
//
// Emscripten creates /home/web_user and sets HOME to it by default
// (emscripten 4.0.7 test/core/test_env.out), and Qt's QDir::homePath() reads
// $HOME (qtbase v6.10.3 qfilesystemengine_unix.cpp:1903-1909). IDBFS stores its
// database under the mount point name (emscripten 4.0.7 src/lib/libidbfs.js),
// so /home/web_user is the database name used by the browser.
// Emscripten 默认创建 /home/web_user 并把 HOME 指向它; Qt 的 QDir::homePath()
// 读取 $HOME; IDBFS 的数据库名即挂载点, 因此浏览器里的库名为 /home/web_user。
(function () {
    function homeDirectory() {
        try {
            if (typeof ENV !== 'undefined' && ENV && ENV.HOME)
                return ENV.HOME;
            if (Module.ENV && Module.ENV.HOME)
                return Module.ENV.HOME;
        } catch (error) {
            console.error('PRISM_IDBFS home detection failed', error);
        }
        return '/home/web_user';
    }

    function flush(reason) {
        try {
            FS.syncfs(false, function (error) {
                if (error) {
                    console.error('PRISM_IDBFS flush failed reason=' + reason, error);
                } else {
                    console.log('WASM_RUNTIME check=idbfs_flush result=OK reason=' + reason);
                }
            });
        } catch (error) {
            console.error('PRISM_IDBFS flush exception reason=' + reason, error);
        }
    }

    Module['preRun'] = Module['preRun'] || [];
    Module['preRun'].push(function () {
        var home = homeDirectory();
        try {
            FS.mkdirTree(home);
            FS.mount(IDBFS, {}, home);
        } catch (error) {
            console.error('PRISM_IDBFS mount failed home=' + home, error);
            return;
        }
        // Block main() until the previous session's files are restored.
        // 在上一会话文件回填完成前阻塞 main()。
        Module.addRunDependency('prism-idbfs');
        FS.syncfs(true, function (error) {
            if (error) {
                console.error('PRISM_IDBFS populate failed', error);
                console.log('WASM_RUNTIME check=idbfs_populate result=FAIL detail=' + error);
            } else {
                console.log('WASM_RUNTIME check=idbfs_populate result=OK detail=populated');
            }
            Module.removeRunDependency('prism-idbfs');
        });
        // SQLite writes do not pass through ConfigManager, so flush on page
        // lifecycle events as a fallback. 文档: SQLite 依赖这层兜底。
        // SQLite 写入不经过 ConfigManager, 因此在页面生命周期事件上兜底回写。
        window.addEventListener('pagehide', function () {
            flush('pagehide');
        });
        document.addEventListener('visibilitychange', function () {
            if (document.visibilityState === 'hidden')
                flush('visibilitychange');
        });
    });
})();
