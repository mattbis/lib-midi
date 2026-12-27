// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

#![deny(unsafe_op_in_unsafe_fn)]
#![deny(clippy::unwrap_used)]

// 1p
use std::env;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{self, Command, Stdio};

// 2p
use mtz_midi_validate::batch::{run_batch, BatchConfig, OutputFormat};
use mtz_midi_validate::json::report_to_json;
use mtz_midi_validate::{
    midi_validate_bytes, midi_validate_file, RootKey, ScaleType, ValidateOptions, ValidationReport,
};

struct CliArgs {
    input: Option<String>,
    json: bool,
    opts: ValidateOptions,
    show_help: bool,
    show_version: bool,
}

struct BatchCli {
    cfg: BatchConfig,
    background: bool,
    json: bool,
    show_help: bool,
}

fn print_help() {
    println!();
    println!("midi-validate {} — Standard MIDI File integrity, convention & bum-note validator", env!("CARGO_PKG_VERSION"));
    println!();
    println!("USAGE:");
    println!("  midi-validate <FILE.mid | -> [OPTIONS]");
    println!("  midi-validate batch <DIR_OR_FILE...> [BATCH OPTIONS]");
    println!();
    println!("OPTIONS:");
    println!("  --json              Output machine-readable JSON report");
    println!("  --strict            Treat warnings as validation failures (exit 2)");
    println!("  --no-bum-notes      Disable musical bum-note & scale checks");
    println!("  --key <ROOT>        Expected root key (e.g. C, C#, Db, Eb, F#, Bb)");
    println!("  --scale <SCALE>     Expected scale (major, natural_minor, harmonic_minor,");
    println!("                      pentatonic_major, pentatonic_minor, blues, dorian, chromatic)");
    println!("  --min-ticks <N>     Minimum note duration in ticks (default: 1)");
    println!("  -h, --help          Show this help");
    println!("  -V, --version       Show version");
    println!();
    println!("BATCH OPTIONS:");
    println!("  --out-dir <DIR>     Output directory for reports (default: current working dir)");
    println!("  --format <FMT>      Output format: json, csv, pdf, xml, or all (comma-separated)");
    println!("  --workers <N>       Parallel worker threads (default: CPU count)");
    println!("  --background        Detach and run in background (writes .pid & .log in --out-dir)");
    println!("  --errors-only       Only list failing/warning files in report rows");
    println!("  --all-files         Scan all files instead of only .mid/.midi");
    println!("  --max-file-mb <N>   Skip files larger than N MiB (default: 64)");
    println!("  --pdf-max-rows <N>  Max detail rows in PDF report (default: 5000)");
    println!();
}

fn parse_single_args(raw: &[String]) -> Result<CliArgs, String> {
    let mut cli = CliArgs {
        input: None,
        json: false,
        opts: ValidateOptions::default(),
        show_help: false,
        show_version: false,
    };
    let mut i = 0usize;
    while i < raw.len() {
        let arg = &raw[i];
        match arg.as_str() {
            "-h" | "--help" => cli.show_help = true,
            "-V" | "--version" => cli.show_version = true,
            "--json" => cli.json = true,
            "--strict" => cli.opts.strict = true,
            "--no-bum-notes" => cli.opts.check_bum_notes = false,
            "--key" => {
                i += 1;
                let val = raw.get(i).ok_or("--key requires a value")?;
                cli.opts.key = Some(RootKey::parse(val).ok_or_else(|| format!("Unknown key: {}", val))?);
            }
            "--scale" => {
                i += 1;
                let val = raw.get(i).ok_or("--scale requires a value")?;
                cli.opts.scale = Some(ScaleType::parse(val).ok_or_else(|| format!("Unknown scale: {}", val))?);
            }
            "--min-ticks" => {
                i += 1;
                let val = raw.get(i).ok_or("--min-ticks requires a value")?;
                cli.opts.min_note_ticks = val.parse::<u32>().map_err(|_| format!("Invalid --min-ticks: {}", val))?;
            }
            s if s.starts_with('-') && s != "-" => return Err(format!("Unknown option: {}", s)),
            _ => {
                if cli.input.is_some() {
                    return Err("Multiple input files specified".to_string());
                }
                cli.input = Some(arg.clone());
            }
        }
        i += 1;
    }
    Ok(cli)
}

fn parse_formats(val: &str, out: &mut Vec<OutputFormat>) -> Result<(), String> {
    for part in val.split(',') {
        let p = part.trim();
        if p.eq_ignore_ascii_case("all") {
            for f in [OutputFormat::Json, OutputFormat::Csv, OutputFormat::Pdf, OutputFormat::Xml] {
                if !out.contains(&f) {
                    out.push(f);
                }
            }
        } else {
            let f = OutputFormat::parse(p).ok_or_else(|| format!("Unknown format: {}", p))?;
            if !out.contains(&f) {
                out.push(f);
            }
        }
    }
    Ok(())
}

fn parse_batch_args(raw: &[String]) -> Result<BatchCli, String> {
    let mut b = BatchCli {
        cfg: BatchConfig::default(),
        background: false,
        json: false,
        show_help: false,
    };
    let mut formats: Vec<OutputFormat> = Vec::new();
    let mut i = 0usize;
    while i < raw.len() {
        let arg = &raw[i];
        match arg.as_str() {
            "-h" | "--help" => b.show_help = true,
            "--background" => b.background = true,
            "--json" => b.json = true,
            "--strict" => b.cfg.validate_opts.strict = true,
            "--no-bum-notes" => b.cfg.validate_opts.check_bum_notes = false,
            "--errors-only" => b.cfg.errors_only = true,
            "--all-files" => b.cfg.all_files = true,
            "--out-dir" => {
                i += 1;
                let val = raw.get(i).ok_or("--out-dir requires a path")?;
                b.cfg.out_dir = PathBuf::from(val);
            }
            "--format" => {
                i += 1;
                let val = raw.get(i).ok_or("--format requires a value")?;
                parse_formats(val, &mut formats)?;
            }
            "--workers" => {
                i += 1;
                let val = raw.get(i).ok_or("--workers requires a number")?;
                b.cfg.workers = val.parse::<usize>().map_err(|_| format!("Invalid --workers: {}", val))?.max(1);
            }
            "--max-file-mb" => {
                i += 1;
                let val = raw.get(i).ok_or("--max-file-mb requires a number")?;
                let mb = val.parse::<u64>().map_err(|_| format!("Invalid --max-file-mb: {}", val))?;
                b.cfg.max_file_bytes = mb.saturating_mul(1024 * 1024);
            }
            "--pdf-max-rows" => {
                i += 1;
                let val = raw.get(i).ok_or("--pdf-max-rows requires a number")?;
                b.cfg.pdf_max_rows = val.parse::<usize>().map_err(|_| format!("Invalid --pdf-max-rows: {}", val))?;
            }
            "--key" => {
                i += 1;
                let val = raw.get(i).ok_or("--key requires a value")?;
                b.cfg.validate_opts.key = Some(RootKey::parse(val).ok_or_else(|| format!("Unknown key: {}", val))?);
            }
            "--scale" => {
                i += 1;
                let val = raw.get(i).ok_or("--scale requires a value")?;
                b.cfg.validate_opts.scale = Some(ScaleType::parse(val).ok_or_else(|| format!("Unknown scale: {}", val))?);
            }
            "--min-ticks" => {
                i += 1;
                let val = raw.get(i).ok_or("--min-ticks requires a value")?;
                b.cfg.validate_opts.min_note_ticks = val.parse::<u32>().map_err(|_| format!("Invalid --min-ticks: {}", val))?;
            }
            s if s.starts_with('-') => return Err(format!("Unknown batch option: {}", s)),
            _ => b.cfg.roots.push(PathBuf::from(arg)),
        }
        i += 1;
    }
    if !formats.is_empty() {
        b.cfg.formats = formats;
    }
    Ok(b)
}

fn print_human(report: &ValidationReport, target: &str) {
    let status = if report.valid { "PASS" } else { "FAIL" };
    println!();
    println!(
        "midi-validate {} | {}: {} (errors={}, warnings={}, info={})",
        env!("CARGO_PKG_VERSION"),
        status,
        target,
        report.error_count,
        report.warning_count,
        report.info_count
    );
    let s = &report.stats;
    println!(
        "  SMF format={} tracks={}/{} size={}B events={} notes={}/{} stuck={} bum={}",
        s.format, s.parsed_tracks, s.declared_tracks, s.file_size, s.total_events, s.note_on_count, s.note_off_count, s.stuck_note_count, s.bum_note_count
    );
    if let Some(ref k) = s.detected_key {
        println!("  Key context: {}", k);
    }
    for d in &report.diagnostics {
        println!("  {}", d);
    }
    println!();
}

fn spawn_background_batch(raw_args: &[String], out_dir: &Path, json_out: bool) -> io::Result<()> {
    fs::create_dir_all(out_dir)?;
    let exe = env::current_exe()?;
    let log_path = out_dir.join("midi-validate-batch.log");
    let pid_path = out_dir.join("midi-validate-batch.pid");
    let log_out = File::create(&log_path)?;
    let log_err = log_out.try_clone()?;

    let mut cmd = Command::new(exe);
    for a in raw_args {
        if a != "--background" {
            cmd.arg(a);
        }
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::from(log_out))
        .stderr(Stdio::from(log_err));

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(DETACHED_PROCESS | CREATE_NO_WINDOW);
    }

    let child = cmd.spawn()?;
    let pid = child.id();
    fs::write(&pid_path, format!("{}\n", pid))?;

    if json_out {
        println!(
            "{{\"tool\":\"midi-validate\",\"version\":\"{}\",\"background\":true,\"pid\":{},\"out_dir\":\"{}\",\"log\":\"{}\"}}",
            env!("CARGO_PKG_VERSION"),
            pid,
            out_dir.to_string_lossy().replace('\\', "\\\\"),
            log_path.to_string_lossy().replace('\\', "\\\\")
        );
    } else {
        println!();
        println!("midi-validate {} | BACKGROUND BATCH STARTED (pid={})", env!("CARGO_PKG_VERSION"), pid);
        println!("  out_dir:  {}", out_dir.display());
        println!("  progress: {}", out_dir.join("midi-validate-progress.json").display());
        println!("  log:      {}", log_path.display());
        println!();
    }
    Ok(())
}

fn run_batch_cli(raw_args: &[String]) {
    let b = match parse_batch_args(&raw_args[1..]) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {}", e);
            process::exit(3);
        }
    };
    if b.show_help {
        print_help();
        return;
    }
    if b.cfg.roots.is_empty() {
        eprintln!("error: batch requires at least one directory or file path");
        process::exit(3);
    }
    if b.background {
        if let Err(e) = spawn_background_batch(raw_args, &b.cfg.out_dir, b.json) {
            eprintln!("error: failed to launch background batch: {}", e);
            process::exit(3);
        }
        return;
    }
    let summary = match run_batch(&b.cfg) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: batch failed: {}", e);
            process::exit(3);
        }
    };
    if b.json {
        println!(
            "{{\"tool\":\"midi-validate\",\"version\":\"{}\",\"total_files\":{},\"passed\":{},\"failed\":{},\"io_errors\":{},\"total_errors\":{},\"total_warnings\":{},\"total_bum_notes\":{},\"total_stuck_notes\":{},\"elapsed_ms\":{}}}",
            env!("CARGO_PKG_VERSION"),
            summary.total_files,
            summary.passed,
            summary.failed,
            summary.io_errors,
            summary.total_errors,
            summary.total_warnings,
            summary.total_bum_notes,
            summary.total_stuck_notes,
            summary.elapsed_ms
        );
    } else {
        println!();
        println!(
            "midi-validate {} | BATCH COMPLETE: total={} passed={} failed={} io_errors={} elapsed={}ms",
            env!("CARGO_PKG_VERSION"),
            summary.total_files,
            summary.passed,
            summary.failed,
            summary.io_errors,
            summary.elapsed_ms
        );
        println!(
            "  errors={} warnings={} bum_notes={} stuck_notes={} out_dir={}",
            summary.total_errors,
            summary.total_warnings,
            summary.total_bum_notes,
            summary.total_stuck_notes,
            b.cfg.out_dir.display()
        );
        println!();
    }
    if summary.failed > 0 {
        process::exit(1);
    }
}

fn main() {
    let raw_args: Vec<String> = env::args().skip(1).collect();
    if raw_args.first().map(|s| s.as_str()) == Some("batch") {
        run_batch_cli(&raw_args);
        return;
    }

    let cli = match parse_single_args(&raw_args) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {}", e);
            process::exit(3);
        }
    };
    if cli.show_help {
        print_help();
        return;
    }
    if cli.show_version {
        println!();
        println!("midi-validate {}", env!("CARGO_PKG_VERSION"));
        println!();
        return;
    }
    let Some(input) = cli.input else {
        eprintln!("error: missing input MIDI file (use --help for usage)");
        process::exit(3);
    };

    let report = if input == "-" {
        let mut buf = Vec::new();
        if let Err(e) = io::stdin().read_to_end(&mut buf) {
            eprintln!("error: failed reading stdin: {}", e);
            process::exit(3);
        }
        midi_validate_bytes(&buf, &cli.opts)
    } else {
        match midi_validate_file(Path::new(&input), &cli.opts) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("error: failed reading '{}': {}", input, e);
                process::exit(3);
            }
        }
    };

    if cli.json {
        println!("{}", report_to_json(&report));
    } else {
        print_human(&report, &input);
    }

    if report.error_count > 0 {
        process::exit(1);
    }
    if cli.opts.strict && report.warning_count > 0 {
        process::exit(2);
    }
}
