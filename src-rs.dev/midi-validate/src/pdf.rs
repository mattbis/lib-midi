// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

// 1p
use std::fmt::Write as FmtWrite;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;

const PAGE_W: u32 = 612;
const PAGE_H: u32 = 792;
const MARGIN_X: u32 = 36;
const TOP_Y: u32 = 756;
const LINE_H: u32 = 12;
const LINES_PER_PAGE: usize = 58;

fn escape_pdf_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        let ascii = if ch.is_ascii() && (ch as u32) >= 0x20 && (ch as u32) <= 0x7E {
            ch
        } else {
            '?'
        };
        match ascii {
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            '\\' => out.push_str("\\\\"),
            c => out.push(c),
        }
    }
    out
}

fn truncate_ascii(s: &str, max_len: usize) -> String {
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i >= max_len {
            if out.len() >= 3 {
                out.truncate(max_len - 3);
                out.push_str("...");
            }
            break;
        }
        out.push(if ch.is_ascii() && (ch as u32) >= 0x20 && (ch as u32) <= 0x7E { ch } else { '?' });
    }
    out
}

fn build_page_stream(lines: &[String]) -> Vec<u8> {
    let mut s = String::with_capacity(lines.len() * 64 + 64);
    s.push_str("BT\n/F1 8.5 Tf\n");
    let mut y = TOP_Y;
    for line in lines {
        let safe = escape_pdf_text(&truncate_ascii(line, 108));
        let _ = writeln!(s, "1 0 0 1 {} {} Tm ({}) Tj", MARGIN_X, y, safe);
        y = y.saturating_sub(LINE_H);
    }
    s.push_str("ET\n");
    s.into_bytes()
}

pub fn write_pdf_report(path: &Path, summary_lines: &[String], row_lines: &[String]) -> io::Result<()> {
    let mut all_lines: Vec<String> = Vec::with_capacity(summary_lines.len() + row_lines.len() + 2);
    all_lines.extend(summary_lines.iter().cloned());
    if !row_lines.is_empty() {
        all_lines.push(String::new());
        all_lines.extend(row_lines.iter().cloned());
    }
    if all_lines.is_empty() {
        all_lines.push("No records.".to_string());
    }

    let pages: Vec<&[String]> = all_lines.chunks(LINES_PER_PAGE).collect();
    let page_count = pages.len();

    // Object IDs: 1 = Catalog, 2 = Pages, 3 = Font (Courier), then per page: (4 + i*2) = Page, (5 + i*2) = Content
    let total_objs = 3 + page_count * 2;
    let mut offsets: Vec<usize> = vec![0; total_objs + 1];
    let file = File::create(path)?;
    let mut w = BufWriter::new(file);
    let mut pos: usize = 0;

    let hdr = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n";
    w.write_all(hdr)?;
    pos += hdr.len();

    // 1: Catalog
    offsets[1] = pos;
    let obj1 = b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n";
    w.write_all(obj1)?;
    pos += obj1.len();

    // 2: Pages
    offsets[2] = pos;
    let mut kids = String::new();
    for i in 0..page_count {
        let _ = write!(kids, "{} 0 R ", 4 + i * 2);
    }
    let obj2 = format!("2 0 obj\n<< /Type /Pages /Kids [ {}] /Count {} >>\nendobj\n", kids, page_count);
    w.write_all(obj2.as_bytes())?;
    pos += obj2.len();

    // 3: Font
    offsets[3] = pos;
    let obj3 = b"3 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Courier >>\nendobj\n";
    w.write_all(obj3)?;
    pos += obj3.len();

    for (i, chunk) in pages.iter().enumerate() {
        let page_id = 4 + i * 2;
        let content_id = page_id + 1;
        let stream = build_page_stream(chunk);

        offsets[page_id] = pos;
        let page_obj = format!(
            "{} 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>\nendobj\n",
            page_id, PAGE_W, PAGE_H, content_id
        );
        w.write_all(page_obj.as_bytes())?;
        pos += page_obj.len();

        offsets[content_id] = pos;
        let content_hdr = format!("{} 0 obj\n<< /Length {} >>\nstream\n", content_id, stream.len());
        w.write_all(content_hdr.as_bytes())?;
        w.write_all(&stream)?;
        let content_ftr = b"\nendstream\nendobj\n";
        w.write_all(content_ftr)?;
        pos += content_hdr.len() + stream.len() + content_ftr.len();
    }

    let xref_pos = pos;
    let xref_hdr = format!("xref\n0 {}\n0000000000 65535 f \n", total_objs + 1);
    w.write_all(xref_hdr.as_bytes())?;
    for off in offsets.iter().skip(1) {
        let entry = format!("{:010} 00000 n \n", off);
        w.write_all(entry.as_bytes())?;
    }
    let trailer = format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
        total_objs + 1,
        xref_pos
    );
    w.write_all(trailer.as_bytes())?;
    w.flush()
}
