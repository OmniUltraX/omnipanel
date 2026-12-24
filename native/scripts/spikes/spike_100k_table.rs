// P1 Spike：10 万行数据模型的内存 / 构建 / 可见窗口渲染开销测量（独立 std，可 `rustc -O` 运行）。
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

struct Counting;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            let cur = LIVE.fetch_add(layout.size(), Ordering::Relaxed) + layout.size();
            let mut peak = PEAK.load(Ordering::Relaxed);
            while cur > peak {
                match PEAK.compare_exchange_weak(peak, cur, Ordering::Relaxed, Ordering::Relaxed) {
                    Ok(_) => break,
                    Err(v) => peak = v,
                }
            }
        }
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

const COLS: usize = 8;
const ROWS: usize = 100_000;
const ROW_H: f64 = 28.0;
const VIEWPORT_H: f64 = 720.0;

fn make_row(i: usize) -> [String; COLS] {
    let status = match i % 3 {
        0 => "active",
        1 => "pending",
        _ => "disabled",
    };
    [
        format!("{:07}", i),
        format!("用户_{:06}_测试", i),
        format!("user{}@example.com", i),
        status.to_string(),
        format!("2026-{:02}-{:02} 12:{:02}:00", (i % 12) + 1, (i % 28) + 1, i % 60),
        format!("{:.2}", (i as f64) * 1.37),
        format!("group-{}", i % 64),
        format!("note-{}", i),
    ]
}

fn heap_report() -> (usize, usize) {
    let live = LIVE.load(Ordering::Relaxed);
    let peak = PEAK.load(Ordering::Relaxed);
    (live / 1024 / 1024, peak / 1024)
}

fn main() {
    let base_live = LIVE.load(Ordering::Relaxed);
    let t0 = Instant::now();
    let mut rows: Vec<[String; COLS]> = Vec::with_capacity(ROWS);
    for i in 0..ROWS {
        rows.push(make_row(i));
    }
    let build = t0.elapsed();
    let live_after = LIVE.load(Ordering::Relaxed);
    let data_bytes = live_after.saturating_sub(base_live);
    println!("rows={ROWS} cols={COLS}");
    println!("build_ms={:.2}", build.as_secs_f64() * 1000.0);
    println!("heap_delta_mb={:.2}", data_bytes as f64 / 1024.0 / 1024.0);
    println!("bytes_per_row={}", data_bytes / ROWS);
    let (live_mb, peak_kb) = heap_report();
    println!("live_total_mb={live_mb} peak_total_kb={peak_kb}");

    // 1) 可见窗口：720px 视口 / 28px 行高 ≈ 26 行，每帧只触碰可见行。
    let visible_rows = (VIEWPORT_H / ROW_H).ceil() as usize;
    let frames = 600usize;
    let t1 = Instant::now();
    let mut checksum = 0usize;
    for frame in 0..frames {
        let first = (frame * 37) % (ROWS - visible_rows);
        for r in first..first + visible_rows {
            for c in 0..COLS {
                // 模拟当前 QueryDelegate::render_td 的 cell()：每次取单元格都 clone 一个 String。
                let cell: String = rows[r][c].clone();
                checksum = checksum.wrapping_add(cell.len());
            }
        }
    }
    let render = t1.elapsed();
    let per_frame_us = render.as_secs_f64() * 1_000_000.0 / frames as f64;
    println!("visible_rows={visible_rows} per_frame_cell_fetch_us={per_frame_us:.2} checksum={checksum}");

    // 2) 全表过滤扫描（每行仅检查一列）。
    let t2 = Instant::now();
    let mut hits = 0usize;
    for _ in 0..10 {
        let needle = "用户_099900";
        hits += rows.iter().filter(|r| r[1].contains(needle)).count();
    }
    let scan = t2.elapsed();
    println!(
        "filter_scan_ms_per_pass={:.2} hits_per_pass={}",
        scan.as_secs_f64() * 1000.0 / 10.0,
        hits / 10
    );

    // 3) 100k 行按第 6 列排序耗时。
    let mut order: Vec<usize> = (0..ROWS).collect();
    let t3 = Instant::now();
    order.sort_by(|&a, &b| rows[a][5].cmp(&rows[b][5]));
    let sort = t3.elapsed();
    println!("sort_100k_ms={:.2}", sort.as_secs_f64() * 1000.0);

    // 4) 只保留索引窗口（真实虚拟表格应只保留当前页/窗口行）。
    let t4 = Instant::now();
    let mut page_rows = 0usize;
    for i in 0..ROWS {
        let r = &rows[i];
        if r[3] == "active" {
            page_rows += 1;
        }
    }
    println!(
        "status_scan_ms={:.2} active_rows={page_rows}",
        t4.elapsed().as_secs_f64() * 1000.0
    );

    // 释放后仍存活报告（确认无泄漏）。
    drop(rows);
    println!("after_drop_live_kb={}", LIVE.load(Ordering::Relaxed) / 1024);
}