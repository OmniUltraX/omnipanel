// P1 Spike：Markdown 流式增量解析原型（独立 std，可 `rustc -O` 运行）。
// 对比「每收到一段就整篇重新解析」与「稳定块缓存 + 只重解析尾块」的正确性与耗时。
use std::time::Instant;

#[derive(Clone, Debug, PartialEq, Eq)]
enum BlockKind {
    Heading(u8),
    Paragraph,
    Code { lang: String, closed: bool },
    ListItem,
    Quote,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Block {
    kind: BlockKind,
    text: String,
}

fn parse_full(input: &str) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    let mut lines = input.lines();
    let mut in_code: Option<(String, Vec<String>)> = None;
    let mut paragraph_open = false;

    while let Some(line) = lines.next() {
        if let Some((_lang, body)) = in_code.as_mut() {
            if line.trim_start().starts_with("```") {
                let (lang, body) = in_code.take().unwrap();
                blocks.push(Block {
                    kind: BlockKind::Code { lang, closed: true },
                    text: body.join("\n"),
                });
            } else {
                body.push(line.to_string());
            }
            continue;
        }
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("```") {
            paragraph_open = false;
            in_code = Some((rest.trim().to_string(), Vec::new()));
        } else if let Some(rest) = trimmed.strip_prefix("### ") {
            paragraph_open = false;
            blocks.push(Block { kind: BlockKind::Heading(3), text: rest.to_string() });
        } else if let Some(rest) = trimmed.strip_prefix("## ") {
            paragraph_open = false;
            blocks.push(Block { kind: BlockKind::Heading(2), text: rest.to_string() });
        } else if let Some(rest) = trimmed.strip_prefix("# ") {
            paragraph_open = false;
            blocks.push(Block { kind: BlockKind::Heading(1), text: rest.to_string() });
        } else if let Some(rest) = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* ")) {
            paragraph_open = false;
            blocks.push(Block { kind: BlockKind::ListItem, text: rest.to_string() });
        } else if let Some(rest) = trimmed.strip_prefix("> ") {
            paragraph_open = false;
            blocks.push(Block { kind: BlockKind::Quote, text: rest.to_string() });
        } else if line.trim().is_empty() {
            paragraph_open = false;
            // paragraph separator: 后续非空行开启新段落
        } else if paragraph_open {
            if let Some(last) = blocks.last_mut() {
                last.text.push('\n');
                last.text.push_str(line);
            }
        } else {
            blocks.push(Block { kind: BlockKind::Paragraph, text: line.to_string() });
            paragraph_open = true;
        }
    }
    if let Some((lang, body)) = in_code {
        blocks.push(Block {
            kind: BlockKind::Code { lang, closed: false },
            text: body.join("\n"),
        });
    }
    blocks
}

/// 增量流式解析器：只在代码围栏外的空行边界提交稳定块，未稳定尾部每次重新解析。
struct StreamParser {
    committed: Vec<Block>,
    pending: String,
}

fn find_safe_cut(input: &str) -> usize {
    let mut in_fence = false;
    let mut last_cut = 0usize;
    let mut offset = 0usize;
    for line in input.split_inclusive('\n') {
        offset += line.len();
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if !in_fence && line.trim().is_empty() {
            last_cut = offset;
        }
    }
    last_cut
}

impl StreamParser {
    fn new() -> Self {
        Self { committed: Vec::new(), pending: String::new() }
    }

    /// 提交一块增量文本，返回已稳定提交的块数（调用方可只重绘其后的尾块）。
    fn push(&mut self, chunk: &str) -> usize {
        self.pending.push_str(chunk);
        let cut = find_safe_cut(&self.pending);
        if cut > 0 {
            self.committed.extend(parse_full(&self.pending[..cut]));
            self.pending = self.pending[cut..].to_string();
        }
        self.committed.len()
    }

    fn blocks(&self) -> Vec<Block> {
        let mut out = self.committed.clone();
        out.extend(parse_full(&self.pending));
        out
    }
}
fn build_document() -> String {
    let mut doc = String::new();
    for section in 0..120 {
        doc.push_str(&format!("## 第 {section} 节 标题\n\n"));
        for p in 0..4 {
            doc.push_str(&format!(
                "这是第 {section} 节的第 {p} 段说明文字，包含 **加粗** 与 `inline code`，用于模拟 AI 流式输出内容。\n\n"
            ));
        }
        if section % 3 == 0 {
            doc.push_str("```rust\nfn demo() -> i32 {\n    let x = 1;\n    x + 1\n}\n```\n\n");
        }
        for item in 0..3 {
            doc.push_str(&format!("- 列表项 {section}-{item}\n"));
        }
        doc.push_str("\n");
    }
    doc
}

fn main() {
    let doc = build_document();
    let full = parse_full(&doc);
    println!("doc_bytes={} full_blocks={}", doc.len(), full.len());

    // 正确性：按 7 字节的碎片流式喂入，最终拼出的块数应与整篇解析一致。
    let mut parser = StreamParser::new();
    let bytes = doc.as_bytes();
    let mut pos = 0;
    while pos < bytes.len() {
        let end = (pos + 7).min(bytes.len());
        // 保证不切断 UTF-8 边界
        let mut safe_end = end;
        while safe_end < bytes.len() && (bytes[safe_end] & 0b1100_0000) == 0b1000_0000 {
            safe_end += 1;
        }
        let chunk = std::str::from_utf8(&bytes[pos..safe_end]).unwrap();
        parser.push(chunk);
        pos = safe_end;
    }
    let streamed = parser.blocks();
    println!("stream_chunks_7b={}", (bytes.len() + 6) / 7);
    println!("stream_blocks={} matches_full={}", streamed.len(), streamed == full);

    // 性能：全量重解析 vs 稳定块增量（按 48 字节左右与 512 字节左右两种分片）。
    for chunk_size in [48usize, 512usize] {
        let mut chunks: Vec<&str> = Vec::new();
        let mut p = 0;
        while p < doc.len() {
            let mut e = (p + chunk_size).min(doc.len());
            while e < doc.len() && !doc.is_char_boundary(e) {
                e += 1;
            }
            chunks.push(&doc[p..e]);
            p = e;
        }
        let t_full = Instant::now();
        let mut acc = String::new();
        let mut full_blocks = 0usize;
        for c in &chunks {
            acc.push_str(c);
            full_blocks += parse_full(&acc).len();
        }
        let full_ms = t_full.elapsed().as_secs_f64() * 1000.0;

        let t_inc = Instant::now();
        let mut parser = StreamParser::new();
        let mut stable_snapshot = 0usize;
        for c in &chunks {
            stable_snapshot += parser.push(c);
        }
        let inc_ms = t_inc.elapsed().as_secs_f64() * 1000.0;
        println!(
            "chunk_size={chunk_size} chunks={} full_reparse_ms={full_ms:.2} incremental_ms={inc_ms:.2} speedup={:.1}x checksum_full={full_blocks} checksum_inc={stable_snapshot}",
            chunks.len(),
            full_ms / inc_ms.max(0.001)
        );
    }
}