// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

// WASM demo entry: the whole demo runs from the typed Rust facade, so this
// main() only calls into the staticlib's exported `wasm_demo_main` (wasm/src/lib.rs).
// The staticlib is linked through Corrosion/cxx-qt-cmake inside the CMake
// project (examples/wasm-demo), which owns the emcc final link.
// WASM 示例入口: 整个示例经类型化 Rust 门面运行, 因此本 main() 只调用
// staticlib 导出的 `wasm_demo_main`（wasm/src/lib.rs）。staticlib 在 CMake
// 工程（examples/wasm-demo）内经 Corrosion/cxx-qt-cmake 链接, emcc 终链归
// 该工程。
extern "C" void wasm_demo_main();

int main() {
    wasm_demo_main();
    return 0;
}