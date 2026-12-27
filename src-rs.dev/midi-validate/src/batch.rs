// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

// 1p
use std::fmt::Write as FmtWrite;
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::Instant;

// 2p
use crate::pdf::write_pdf_report;
use crate::{midi_validate_bytes, ValidateOptions};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    Json,
    Csv,
    Pdf,
    Xml,
}

impl OutputFormat {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "json" => Some(Self::Json),
            "csv" => Some(Self::Csv),
            "pdf" => Some(Self::Pdf),
            "xml" => Some(Self::Xml),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BatchConfig {
    pub roots: Vec<PathBuf>,
    pub out_dir: PathBuf,
    pub formats: Vec<OutputFormat>,
    pub workers: usize,
    pub max_file_bytes: u64,
    pub pdf_max_rows: usize,
    pub errors_only: bool,
    pub all_files: bool,
    pub validate_opts: ValidateOptions,
}

impl Default for BatchConfig {
    fn default() -> Self {
        let workers = thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
        Self {
            roots: Vec::new(),
            out_dir: PathBuf::from("."),
            formats: vec![OutputFormat::Json],
            workers,
            max_file_bytes: 64 * 1024 * 1024,
            pdf_max_rows: 5000,
            errors_only: false,
            all_files: false,
            validate_opts: ValidateOptions::default(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct BatchSummary {
    pub total_files: u64,
    pub passed: u64,
    pub failed: u64,
    pub io_errors: u64,
    pub skipped_oversize: u64,
    pub total_errors: u64,
    pub total_warnings: u64,
    pub total_bum_notes: u64,
    pub total_stuck_notes: u64,
    pub elapsed_ms: u64,
}

struct BatchRecord {
    path: String,
    valid: bool,
    error_count: usize,
    warning_count: usize,
    info_count: usize,
    format: u16,
    tracks: u16,
    note_on_count: usize,
    stuck_note_count: usize,
    bum_note_count: usize,
    detected_key: String,
    top_codes: String,
    io_error: bool,
    oversize: bool,
}

fn is_midi_ext(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    ext.eq_ignore_ascii_case("mid") || ext.eq_ignore_ascii_case("midi")
}

fn walk_roots_streaming(roots: &[PathBuf], all_files: bool, tx: &mpsc::SyncSender<PathBuf>) {
    let mut stack: Vec<PathBuf> = roots.iter().rev().cloned().collect();
    while let Some(cur) = stack.pop() {
        let Ok(meta) = fs::symlink_metadata(&cur) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_file() {
            if all_files || is_midi_ext(&cur) {
                let _ = tx.send(cur);
            }
            continue;
        }
        if meta.is_dir() {
            let Ok(entries) = fs::read_dir(&cur) else {
                continue;
            };
            for entry in entries.flatten() {
                let p = entry.path();
                if let Ok(ft) = entry.file_type() {
                    if ft.is_symlink() {
                        continue;
                    }
                    if ft.is_dir() {
                        stack.push(p);
                    } else if ft.is_file() && (all_files || is_midi_ext(&p)) {
                        if tx.send(p).is_err() {
                            return;
                        }
                    }
                }
            }
        }
    }
}

fn process_one_file(path: &Path, cfg: &BatchConfig) -> BatchRecord {
    let path_str = path.to_string_lossy().into_owned();
    let meta = match fs::metadata(path) {
        Ok(m) => m,
        Err(e) => {
            return BatchRecord {
                path: path_str,
                valid: false,
                error_count: 1,
                warning_count: 0,
                info_count: 0,
                format: 0,
                tracks: 0,
                note_on_count: 0,
                stuck_note_count: 0,
                bum_note_count: 0,
                detected_key: String::new(),
                top_codes: format!("E_IO:{}", e),
                io_error: true,
                oversize: false,
            };
        }
    };
    if meta.len() > cfg.max_file_bytes {
        return BatchRecord {
            path: path_str,
            valid: false,
            error_count: 1,
            warning_count: 0,
            info_count: 0,
            format: 0,
            tracks: 0,
            note_on_count: 0,
            stuck_note_count: 0,
            bum_note_count: 0,
            detected_key: String::new(),
            top_codes: format!("E_OVERSIZE_SKIPPED({}B)", meta.len()),
            io_error: false,
            oversize: true,
        };
    }
    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            return BatchRecord {
                path: path_str,
                valid: false,
                error_count: 1,
                warning_count: 0,
                info_count: 0,
                format: 0,
                tracks: 0,
                note_on_count: 0,
                stuck_note_count: 0,
                bum_note_count: 0,
                detected_key: String::new(),
                top_codes: format!("E_IO:{}", e),
                io_error: true,
                oversize: false,
            };
        }
    };
    let report = midi_validate_bytes(&bytes, &cfg.validate_opts);
    let mut codes = String::new();
    for (i, d) in report.diagnostics.iter().take(4).enumerate() {
        if i > 0 {
            codes.push(';');
        }
        codes.push_str(d.code);
    }
    BatchRecord {
        path: path_str,
        valid: report.valid,
        error_count: report.error_count,
        warning_count: report.warning_count,
        info_count: report.info_count,
        format: report.stats.format,
        tracks: report.stats.parsed_tracks,
        note_on_count: report.stats.note_on_count,
        stuck_note_count: report.stats.stuck_note_count,
        bum_note_count: report.stats.bum_note_count,
        detected_key: report.stats.detected_key.unwrap_or_default(),
        top_codes: codes,
        io_error: false,
        oversize: false,
    }
}

fn esc_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04X}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

fn esc_csv(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') || s.contains('\r') {
        let mut out = String::with_capacity(s.len() + 4);
        out.push('"');
        for ch in s.chars() {
            if ch == '"' {
                out.push_str("\"\"");
            } else {
                out.push(ch);
            }
        }
        out.push('"');
        out
    } else {
        s.to_string()
    }
}

fn esc_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if (c as u32) < 0x20 && c != '\n' && c != '\r' && c != '\t' => {}
            c => out.push(c),
        }
    }
    out
}

struct StreamWriters {
    json: Option<(BufWriter<File>, bool)>,
    csv: Option<BufWriter<File>>,
    xml: Option<BufWriter<File>>,
    pdf_rows: Vec<String>,
    pdf_max_rows: usize,
    pdf_enabled: bool,
}

impl StreamWriters {
    fn open(out_dir: &Path, formats: &[OutputFormat], pdf_max_rows: usize) -> io::Result<Self> {
        fs::create_dir_all(out_dir)?;
        let mut json = None;
        let mut csv = None;
        let mut xml = None;
        let mut pdf_enabled = false;

        for &fmt in formats {
            match fmt {
                OutputFormat::Json if json.is_none() => {
                    let mut w = BufWriter::with_capacity(64 * 1024, File::create(out_dir.join("midi-validate-report.json"))?);
                    writeln!(
                        w,
                        "{{\"tool\":\"midi-validate\",\"version\":\"{}\",\"records\":[",
                        env!("CARGO_PKG_VERSION")
                    )?;
                    json = Some((w, true));
                }
                OutputFormat::Csv if csv.is_none() => {
                    let mut w = BufWriter::with_capacity(64 * 1024, File::create(out_dir.join("midi-validate-report.csv"))?);
                    writeln!(w, "path,valid,errors,warnings,info,format,tracks,notes,stuck,bum,detected_key,top_codes")?;
                    csv = Some(w);
                }
                OutputFormat::Xml if xml.is_none() => {
                    let mut w = BufWriter::with_capacity(64 * 1024, File::create(out_dir.join("midi-validate-report.xml"))?);
                    writeln!(w, "<?xml version=\"1.0\" encoding=\"UTF-8\"?>")?;
                    writeln!(
                        w,
                        "<midi_validation_run tool=\"midi-validate\" version=\"{}\">\n  <records>",
                        env!("CARGO_PKG_VERSION")
                    )?;
                    xml = Some(w);
                }
                OutputFormat::Pdf => pdf_enabled = true,
                _ => {}
            }
        }
        Ok(Self {
            json,
            csv,
            xml,
            pdf_rows: Vec::new(),
            pdf_max_rows,
            pdf_enabled,
        })
    }

    fn write_record(&mut self, r: &BatchRecord) -> io::Result<()> {
        if let Some((ref mut w, ref mut first)) = self.json {
            if !*first {
                w.write_all(b",\n")?;
            }
            *first = false;
            write!(
                w,
                "  {{\"path\":\"{}\",\"valid\":{},\"errors\":{},\"warnings\":{},\"info\":{},\"format\":{},\"tracks\":{},\"notes\":{},\"stuck\":{},\"bum\":{},\"detected_key\":\"{}\",\"top_codes\":\"{}\"}}",
                esc_json(&r.path),
                r.valid,
                r.error_count,
                r.warning_count,
                r.info_count,
                r.format,
                r.tracks,
                r.note_on_count,
                r.stuck_note_count,
                r.bum_note_count,
                esc_json(&r.detected_key),
                esc_json(&r.top_codes)
            )?;
        }
        if let Some(ref mut w) = self.csv {
            writeln!(
                w,
                "{},{},{},{},{},{},{},{},{},{},{},{}",
                esc_csv(&r.path),
                r.valid,
                r.error_count,
                r.warning_count,
                r.info_count,
                r.format,
                r.tracks,
                r.note_on_count,
                r.stuck_note_count,
                r.bum_note_count,
                esc_csv(&r.detected_key),
                esc_csv(&r.top_codes)
            )?;
        }
        if let Some(ref mut w) = self.xml {
            writeln!(
                w,
                "    <file path=\"{}\" valid=\"{}\" errors=\"{}\" warnings=\"{}\" info=\"{}\" format=\"{}\" tracks=\"{}\" notes=\"{}\" stuck=\"{}\" bum=\"{}\" key=\"{}\" codes=\"{}\" />",
                esc_xml(&r.path),
                r.valid,
                r.error_count,
                r.warning_count,
                r.info_count,
                r.format,
                r.tracks,
                r.note_on_count,
                r.stuck_note_count,
                r.bum_note_count,
                esc_xml(&r.detected_key),
                esc_xml(&r.top_codes)
            )?;
        }
        if self.pdf_enabled && self.pdf_rows.len() < self.pdf_max_rows {
            let st = if r.valid { "PASS" } else { "FAIL" };
            self.pdf_rows.push(format!(
                "{} E={} W={} B={} S={} | {}",
                st, r.error_count, r.warning_count, r.bum_note_count, r.stuck_note_count, r.path
            ));
        }
        Ok(())
    }

    fn finish(mut self, out_dir: &Path, summary: &BatchSummary) -> io::Result<()> {
        if let Some((ref mut w, _)) = self.json {
            writeln!(
                w,
                "\n],\"summary\":{{\"total_files\":{},\"passed\":{},\"failed\":{},\"io_errors\":{},\"skipped_oversize\":{},\"total_errors\":{},\"total_warnings\":{},\"total_bum_notes\":{},\"total_stuck_notes\":{},\"elapsed_ms\":{}}}}}",
                summary.total_files,
                summary.passed,
                summary.failed,
                summary.io_errors,
                summary.skipped_oversize,
                summary.total_errors,
                summary.total_warnings,
                summary.total_bum_notes,
                summary.total_stuck_notes,
                summary.elapsed_ms
            )?;
            w.flush()?;
        }
        if let Some(ref mut w) = self.csv {
            w.flush()?;
        }
        if let Some(ref mut w) = self.xml {
            writeln!(w, "  </records>")?;
            writeln!(
                w,
                "  <summary total_files=\"{}\" passed=\"{}\" failed=\"{}\" io_errors=\"{}\" skipped_oversize=\"{}\" total_errors=\"{}\" total_warnings=\"{}\" total_bum_notes=\"{}\" total_stuck_notes=\"{}\" elapsed_ms=\"{}\" />",
                summary.total_files,
                summary.passed,
                summary.failed,
                summary.io_errors,
                summary.skipped_oversize,
                summary.total_errors,
                summary.total_warnings,
                summary.total_bum_notes,
                summary.total_stuck_notes,
                summary.elapsed_ms
            )?;
            writeln!(w, "</midi_validation_run>")?;
            w.flush()?;
        }
        if self.pdf_enabled {
            let summary_lines = vec![
                format!("midi-validate {} — Batch Validation Report", env!("CARGO_PKG_VERSION")),
                format!("Total files: {} | Passed: {} | Failed: {}", summary.total_files, summary.passed, summary.failed),
                format!("IO errors: {} | Oversize skipped: {} | Elapsed: {} ms", summary.io_errors, summary.skipped_oversize, summary.elapsed_ms),
                format!("Errors: {} | Warnings: {} | Bum notes: {} | Stuck notes: {}", summary.total_errors, summary.total_warnings, summary.total_bum_notes, summary.total_stuck_notes),
                format!("Detail rows shown: {} (cap={})", self.pdf_rows.len(), self.pdf_max_rows),
            ];
            write_pdf_report(&out_dir.join("midi-validate-report.pdf"), &summary_lines, &self.pdf_rows)?;
        }
        Ok(())
    }
}

fn write_progress(out_dir: &Path, summary: &BatchSummary, done: bool) {
    let tmp = out_dir.join("midi-validate-progress.json.tmp");
    let dst = out_dir.join("midi-validate-progress.json");
    let body = format!(
        "{{\"tool\":\"midi-validate\",\"version\":\"{}\",\"done\":{},\"total_files\":{},\"passed\":{},\"failed\":{},\"total_errors\":{},\"total_warnings\":{},\"elapsed_ms\":{}}}\n",
        env!("CARGO_PKG_VERSION"),
        done,
        summary.total_files,
        summary.passed,
        summary.failed,
        summary.total_errors,
        summary.total_warnings,
        summary.elapsed_ms
    );
    if fs::write(&tmp, body).is_ok() {
        let _ = fs::rename(&tmp, &dst);
    }
}

pub fn run_batch(cfg: &BatchConfig) -> io::Result<BatchSummary> {
    let start = Instant::now();
    let mut writers = StreamWriters::open(&cfg.out_dir, &cfg.formats, cfg.pdf_max_rows)?;
    let (work_tx, work_rx) = mpsc::sync_channel::<PathBuf>(4096);
    let (res_tx, res_rx) = mpsc::sync_channel::<BatchRecord>(4096);
    let work_rx = Arc::new(Mutex::new(work_rx));
    let worker_count = cfg.workers.max(1);

    let mut summary = BatchSummary::default();

    thread::scope(|scope| {
        let roots = cfg.roots.clone();
        let all_files = cfg.all_files;
        scope.spawn(move || {
            walk_roots_streaming(&roots, all_files, &work_tx);
        });

        for _ in 0..worker_count {
            let rx = Arc::clone(&work_rx);
            let tx = res_tx.clone();
            scope.spawn(move || loop {
                let next_path = {
                    let Ok(guard) = rx.lock() else {
                        break;
                    };
                    guard.recv().ok()
                };
                let Some(p) = next_path else {
                    break;
                };
                let rec = process_one_file(&p, cfg);
                if tx.send(rec).is_err() {
                    break;
                }
            });
        }
        drop(res_tx);

        for rec in res_rx {
            summary.total_files += 1;
            if rec.valid {
                summary.passed += 1;
            } else {
                summary.failed += 1;
            }
            if rec.io_error {
                summary.io_errors += 1;
            }
            if rec.oversize {
                summary.skipped_oversize += 1;
            }
            summary.total_errors += rec.error_count as u64;
            summary.total_warnings += rec.warning_count as u64;
            summary.total_bum_notes += rec.bum_note_count as u64;
            summary.total_stuck_notes += rec.stuck_note_count as u64;

            if !cfg.errors_only || !rec.valid || rec.warning_count > 0 {
                let _ = writers.write_record(&rec);
            }
            if summary.total_files % 2000 == 0 {
                summary.elapsed_ms = start.elapsed().as_millis() as u64;
                write_progress(&cfg.out_dir, &summary, false);
            }
        }
    });

    summary.elapsed_ms = start.elapsed().as_millis() as u64;
    write_progress(&cfg.out_dir, &summary, true);
    writers.finish(&cfg.out_dir, &summary)?;
    Ok(summary)
}
