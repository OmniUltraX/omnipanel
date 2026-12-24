//! 性能基线用：本地 PTY 回显延迟测量（生产路径：spawn_local_pty + SshLink 事件流）。
//!
//! 用法：`echo_latency.exe <输出文件>`，结果同时写入文件（explorer 启动时无控制台可读）。
//! 需从交互式桌面上下文启动（Explorer / cmd 由 Explorer 拉起），否则 ConPTY 创建会失败。

use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use omnipanel_app_core::local_pty_core::TerminalConfig;
use omnipanel_app_core::{OutputPump, SshLinkEvent, spawn_local_pty};

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

fn main() {
    let out_path = std::env::args().nth(1).unwrap_or_else(|| "echo_latency.txt".into());
    let mut report = String::new();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run_bench(&mut report)));
    if let Err(err) = result {
        report.push_str(&format!("PANIC: {err:?}\n"));
    }
    let _ = std::fs::write(&out_path, &report);
    print!("{report}");
    let _ = std::io::stdout().flush();
}

fn run_bench(report: &mut String) {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .expect("runtime");
    let t_boot = Instant::now();
    let link = match spawn_local_pty(TerminalConfig::default()) {
        Ok(link) => link,
        Err(err) => {
            report.push_str(&format!("spawn_local_pty failed: {err:?}\n"));
            return;
        }
    };
    report.push_str(&format!("pty_spawn_ms={:.1}\n", t_boot.elapsed().as_secs_f64() * 1000.0));

    let mut buf: Vec<u8> = Vec::new();
    let warm = rt.block_on(async {
        let deadline = Instant::now() + Duration::from_secs(12);
        while Instant::now() < deadline {
            match tokio::time::timeout(Duration::from_millis(200), link.recv()).await {
                Ok(Some(SshLinkEvent::Data(bytes))) => {
                    buf.extend_from_slice(&bytes);
                    // 检测 PowerShell / bash / cmd 提示符
                    if contains(&buf, b">") || contains(&buf, b"$ ") || contains(&buf, b"# ") {
                        return true;
                    }
                }
                Ok(Some(SshLinkEvent::Disconnected | SshLinkEvent::Exit(_))) => return false,
                Ok(Some(_)) => {}
                Ok(None) => return false,
                Err(_) => {}
            }
        }
        false
    });
    let prompt_ms = t_boot.elapsed().as_secs_f64() * 1000.0;
    report.push_str(&format!("prompt_ready_ms={prompt_ms:.1} prompt_ok={warm}\n"));
    if !warm {
        link.close_now();
        return;
    }
    // 排空启动输出
    rt.block_on(async { tokio::time::sleep(Duration::from_millis(300)).await });
    let _ = link.try_recv_all();
    buf.clear();

    let mut samples = Vec::new();
    for i in 0..10 {
        let marker = format!("ECHO-PROBE-{i:02}");
        let cmd = format!("echo {marker}\r");
        buf.clear();
        let t0 = Instant::now();
        if let Err(err) = link.write(cmd.as_bytes()) {
            report.push_str(&format!("write failed: {err:?}\n"));
            break;
        }
        let ok = rt.block_on(async {
            let deadline = Instant::now() + Duration::from_secs(5);
            while Instant::now() < deadline {
                match tokio::time::timeout(Duration::from_millis(100), link.recv()).await {
                    Ok(Some(SshLinkEvent::Data(bytes))) => {
                        buf.extend_from_slice(&bytes);
                        if contains(&buf, marker.as_bytes()) {
                            return true;
                        }
                    }
                    Ok(Some(SshLinkEvent::Disconnected | SshLinkEvent::Exit(_))) | Ok(None) => {
                        return false;
                    }
                    Ok(Some(_)) => {}
                    Err(_) => {}
                }
            }
            false
        });
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        if ok {
            samples.push(ms);
            report.push_str(&format!("echo_{i:02}_ms={ms:.2}\n"));
        } else {
            report.push_str(&format!("echo_{i:02}_timeout\n"));
        }
        // 等待命令执行完毕与提示符输出，再进入下一轮
        rt.block_on(async { tokio::time::sleep(Duration::from_millis(120)).await });
        let _ = link.try_recv_all();
    }
    if !samples.is_empty() {
        let mut sorted = samples.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let median = sorted[sorted.len() / 2];
        report.push_str(&format!(
            "echo_samples={} echo_median_ms={median:.2} echo_min_ms={:.2} echo_max_ms={:.2}\n",
            samples.len(),
            sorted[0],
            sorted[sorted.len() - 1]
        ));
    }
    link.close_now();
    rt.block_on(async { tokio::time::sleep(Duration::from_millis(100)).await });

    run_pump_bench(&rt, report);
}

/// 通过生产输出泵（`OutputPump` + `SshLink::recv().await`）再测一轮：
/// 写命令 → 泵唤醒 → 主线程 `try_drain` 看到 marker 的延迟。
fn run_pump_bench(rt: &tokio::runtime::Runtime, report: &mut String) {
    let link = match spawn_local_pty(TerminalConfig::default()) {
        Ok(link) => link,
        Err(err) => {
            report.push_str(&format!("pump_spawn_failed={err:?}\n"));
            return;
        }
    };
    let wakes = Arc::new(AtomicUsize::new(0));
    let wakes_cb = wakes.clone();
    let mut pump = OutputPump::spawn_on(&rt.handle(), link.clone(), move || {
        wakes_cb.fetch_add(1, Ordering::Relaxed);
    });
    let mut buf: Vec<u8> = Vec::new();
    let warm = rt.block_on(async {
        let deadline = Instant::now() + Duration::from_secs(12);
        while Instant::now() < deadline {
            let drained = pump.try_drain();
            for ev in drained.events {
                if let SshLinkEvent::Data(bytes) = ev {
                    buf.extend_from_slice(&bytes);
                }
            }
            if drained.closed {
                return false;
            }
            if contains(&buf, b">") || contains(&buf, b"$ ") || contains(&buf, b"# ") {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
        false
    });
    report.push_str(&format!("pump_prompt_ok={warm}\n"));
    if !warm {
        link.close_now();
        return;
    }
    rt.block_on(async { tokio::time::sleep(Duration::from_millis(300)).await });
    let _ = pump.try_drain();
    buf.clear();

    let mut samples = Vec::new();
    for i in 0..10 {
        let marker = format!("PUMP-PROBE-{i:02}");
        let cmd = format!("echo {marker}\r");
        buf.clear();
        let _ = pump.try_drain();
        let t0 = Instant::now();
        if let Err(err) = link.write(cmd.as_bytes()) {
            report.push_str(&format!("pump_write_failed={err:?}\n"));
            break;
        }
        let ok = rt.block_on(async {
            let deadline = Instant::now() + Duration::from_secs(5);
            while Instant::now() < deadline {
                let drained = pump.try_drain();
                for ev in drained.events {
                    if let SshLinkEvent::Data(bytes) = ev {
                        buf.extend_from_slice(&bytes);
                    }
                }
                if contains(&buf, marker.as_bytes()) {
                    return true;
                }
                if drained.closed {
                    return false;
                }
                // 100µs 采样模拟 GPUI 主线程被唤醒后的帧循环；实际 UI 由 marks/notify 驱动。
                tokio::time::sleep(Duration::from_micros(100)).await;
            }
            false
        });
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        if ok {
            samples.push(ms);
            report.push_str(&format!("pump_echo_{i:02}_ms={ms:.2}\n"));
        } else {
            report.push_str(&format!("pump_echo_{i:02}_timeout\n"));
        }
        rt.block_on(async { tokio::time::sleep(Duration::from_millis(120)).await });
        let _ = pump.try_drain();
    }
    if !samples.is_empty() {
        let mut sorted = samples.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let median = sorted[sorted.len() / 2];
        report.push_str(&format!(
            "pump_echo_samples={} pump_echo_median_ms={median:.2} pump_echo_min_ms={:.2} pump_echo_max_ms={:.2} pump_wake_signals={}\n",
            samples.len(),
            sorted[0],
            sorted[sorted.len() - 1],
            wakes.load(Ordering::Relaxed)
        ));
    }
    link.close_now();
    rt.block_on(async { tokio::time::sleep(Duration::from_millis(100)).await });
}