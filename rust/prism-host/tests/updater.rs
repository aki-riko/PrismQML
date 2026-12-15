// coding: utf-8
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// 本文件是 PrismQML 的一部分，采用 MIT 许可证授权。

//! R4-B acceptance: updater scenarios against a local mock HTTP service.
//! R4-B 验收：更新器场景对本机 mock HTTP 服务运行。
//!
//! The mock binds 127.0.0.1 on a random port inside this test process and is
//! stopped at the end; no external network is used.
//! mock 只在本测试进程内绑定 127.0.0.1 的随机端口，结束时停止；不访问外网。

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const GOOD_DIGEST: &str =
    "sha256:e5b64ff3f5b6a62f6fbda7fec565c1ad31355ca1dbc221cb89ce1cd8d9f4f35a";
const BAD_DIGEST: &str = "sha256:0000000000000000000000000000000000000000000000000000000000000000";
const PAYLOAD: &[u8] = b"prismqml-updater-probe-payload-v1\n";
const TIMEOUT: Duration = Duration::from_secs(60);

struct MockServer {
    port: u16,
    scenario: Arc<AtomicU8>,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl MockServer {
    fn start() -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind mock listener");
        listener
            .set_nonblocking(true)
            .expect("nonblocking mock listener");
        let port = listener.local_addr().expect("mock local addr").port();
        let scenario = Arc::new(AtomicU8::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let scenario_for_thread = Arc::clone(&scenario);
        let stop_for_thread = Arc::clone(&stop);
        let handle = std::thread::spawn(move || {
            while !stop_for_thread.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let scenario = scenario_for_thread.load(Ordering::SeqCst);
                        serve(stream, port, scenario);
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    Err(_) => break,
                }
            }
        });
        Self {
            port,
            scenario,
            stop,
            handle: Some(handle),
        }
    }

    fn set(&self, scenario: u8) {
        self.scenario.store(scenario, Ordering::SeqCst);
    }

    fn shutdown(mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn read_request_path(stream: &mut TcpStream) -> Option<String> {
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .ok()?;
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(read) => {
                buffer.extend_from_slice(&chunk[..read]);
                if buffer.windows(4).any(|window| window == b"\r\n\r\n") {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let text = String::from_utf8_lossy(&buffer);
    text.lines()
        .next()?
        .split_whitespace()
        .nth(1)
        .map(str::to_owned)
}

fn respond(mut stream: TcpStream, status: &str, content_type: &str, body: &[u8]) {
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn release_body(port: u16, tag: &str, digest: Option<&str>) -> String {
    let assets = match digest {
        Some(digest) => format!(
            // cpp/src/Updater.cpp installerSuffixes(): Windows .exe, macOS
            // .dmg/.pkg, Linux .appimage/.run/.deb; pickDownloadUrl takes the
            // first asset whose name ends with a platform suffix. Without a
            // match the probe finds no download URL on Linux/macOS.
            // cpp/src/Updater.cpp installerSuffixes(): Windows .exe、macOS
            // .dmg/.pkg、Linux .appimage/.run/.deb; pickDownloadUrl 取第一个
            // 平台后缀命中的 asset; 无命中时 Linux/macOS 探针找不到下载 URL。
            "[{{\"name\":\"ProbeSetup.exe\",\"browser_download_url\":\"http://127.0.0.1:{port}/download/ok\",\"digest\":\"{digest}\"}},{{\"name\":\"ProbeSetup.dmg\",\"browser_download_url\":\"http://127.0.0.1:{port}/download/ok\",\"digest\":\"{digest}\"}},{{\"name\":\"ProbeSetup.deb\",\"browser_download_url\":\"http://127.0.0.1:{port}/download/ok\",\"digest\":\"{digest}\"}}]"
        ),
        None => "[]".to_owned(),
    };
    format!(
        "{{\"tag_name\":\"{tag}\",\"body\":\"probe notes\",\"html_url\":\"https://example.invalid/probe\",\"assets\":{assets}}}"
    )
}

fn serve(mut stream: TcpStream, port: u16, scenario: u8) {
    // Accepted sockets can inherit the listener's non-blocking mode; reads here
    // must block up to the read timeout instead.
    // 接受的套接字可能继承监听端的非阻塞模式；这里的读取必须阻塞到读超时。
    let _ = stream.set_nonblocking(false);
    let Some(path) = read_request_path(&mut stream) else {
        return;
    };
    if path == "/download/ok" {
        respond(stream, "200 OK", "application/octet-stream", PAYLOAD);
        return;
    }
    if !path.ends_with("/releases/latest") {
        respond(stream, "404 Not Found", "text/plain", b"not found");
        return;
    }
    match scenario {
        0 => respond(
            stream,
            "200 OK",
            "application/json",
            release_body(port, "v2.0.0", Some(GOOD_DIGEST)).as_bytes(),
        ),
        1 => respond(
            stream,
            "200 OK",
            "application/json",
            release_body(port, "v1.0.0", None).as_bytes(),
        ),
        2 => respond(stream, "500 Internal Server Error", "text/plain", b"boom"),
        3 => respond(stream, "200 OK", "application/json", b"not-json"),
        _ => respond(
            stream,
            "200 OK",
            "application/json",
            release_body(port, "v2.0.0", Some(BAD_DIGEST)).as_bytes(),
        ),
    }
}

fn run_case(exe: &str, port: u16, mode: &str) -> (std::process::ExitStatus, Vec<String>) {
    let mut child: Child = Command::new(exe)
        .arg(mode)
        .arg(port.to_string())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("spawn updater probe");
    let mut stdout = child.stdout.take().expect("probe stdout");
    let reader = std::thread::spawn(move || {
        let mut lines = Vec::new();
        let mut buffer = Vec::new();
        let mut chunk = [0u8; 4096];
        loop {
            match stdout.read(&mut chunk) {
                Ok(0) => break,
                Ok(read) => {
                    buffer.extend_from_slice(&chunk[..read]);
                    while let Some(index) = buffer.iter().position(|byte| *byte == b'\n') {
                        let line = buffer.drain(..=index).collect::<Vec<_>>();
                        lines.push(
                            String::from_utf8_lossy(&line)
                                .trim_end_matches(['\r', '\n'])
                                .to_owned(),
                        );
                    }
                }
                Err(_) => break,
            }
        }
        if !buffer.is_empty() {
            lines.push(String::from_utf8_lossy(&buffer).trim().to_owned());
        }
        lines
    });
    let deadline = Instant::now() + TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if Instant::now() >= deadline {
                    // Diagnostics first: the reader thread keeps draining
                    // until EOF, so joining after the kill captures whatever
                    // the probe printed before it hung.
                    // 先诊断：reader 线程排空到 EOF 为止，kill 后 join 即可
                    // 拿到探针挂起前打印的全部内容。
                    let _ = child.kill();
                    let _ = child.wait();
                    let lines = reader.join().expect("probe reader thread");
                    panic!(
                        "updater probe mode {mode} did not exit within {TIMEOUT:?}, output={lines:?}"
                    );
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(error) => panic!("updater probe wait failed: {error}"),
        }
    };
    let lines = reader.join().expect("probe reader thread");
    (status, lines)
}

#[test]
fn updater_scenarios_against_local_mock() {
    let exe = env!("CARGO_BIN_EXE_updater_probe");
    let server = MockServer::start();

    let cases: [(u8, &str, &str); 6] = [
        (0, "newer", "CHECK updater updateAvailable PASS"),
        (1, "up_to_date", "CHECK updater upToDate PASS"),
        (2, "error", "CHECK updater checkFailed PASS"),
        (3, "bad_json", "CHECK updater checkFailed PASS"),
        (0, "download_ok", "CHECK updater downloadFinished PASS"),
        (4, "download_bad_digest", "CHECK updater downloadFailed PASS"),
    ];

    for (scenario, mode, expected) in cases {
        server.set(scenario);
        let (status, lines) = run_case(exe, server.port, mode);
        assert!(
            status.success(),
            "probe mode {mode} exited with {status:?}, output={lines:?}"
        );
        assert!(
            lines.iter().any(|line| line.starts_with(expected)),
            "probe mode {mode} missing `{expected}`, output={lines:?}"
        );
        assert!(
            lines
                .iter()
                .any(|line| line == &format!("UPDATER_PROBE_OK mode={mode}")),
            "probe mode {mode} missing OK line, output={lines:?}"
        );
        println!("[{mode}] {}", lines.join(" | "));
        if mode == "download_ok" {
            assert!(
                lines
                    .iter()
                    .any(|line| line.starts_with("CHECK updater downloadProgress PASS")),
                "probe mode {mode} missing progress line, output={lines:?}"
            );
            assert!(
                lines.iter().any(|line| line.contains("content=true")),
                "probe mode {mode} downloaded content mismatch, output={lines:?}"
            );
        }
    }

    server.shutdown();
}
