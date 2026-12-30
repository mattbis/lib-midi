// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

// 1p
use std::env;
use std::path::PathBuf;
use std::process;

// 2p
use mtz_midi_tools::json::{error_to_json, repair_report_to_json};
use mtz_midi_tools::{repair_smf_file, RepairOptions};
use mtz_smf::SmfFormat;

fn print_help() {
    println!(
        "midi-repair — Standard MIDI File (SMF) auto-repair & normalizer\n\
         USAGE:\n  midi-repair <input.mid> [-o <output.mid>] [OPTIONS]\n\
         OPTIONS:\n\
           -o, --out <file>          Output path (default: <input>.repaired.mid)\n\
           --min-note-ticks <N>      Remove notes shorter than N ticks (default: 4)\n\
           --debounce-ticks <N>      Remove bounce NoteOns closer than N ticks (default: 4)\n\
           --format <0|1>            Convert to SMF Format 0 or 1\n\
           --ppqn <N>                Rescale PPQN\n\
           --strip-empty-tracks      Drop tracks with no events\n\
           --json                    Print JSON report\n\
           -h, --help                Show help"
    );
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| a == "-h" || a == "--help") {
        print_help();
        return;
    }

    let mut input: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut opts = RepairOptions::default();
    let mut json_out = false;
    let mut i = 0;

    while i < args.len() {
        match args[i].as_str() {
            "-o" | "--out" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    output = Some(PathBuf::from(v));
                }
            }
            "--min-note-ticks" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| s.parse().ok()) {
                    opts.min_note_ticks = v;
                }
            }
            "--debounce-ticks" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| s.parse().ok()) {
                    opts.debounce_ticks = v;
                }
            }
            "--format" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| s.parse::<u16>().ok()) {
                    opts.target_format = SmfFormat::from_u16(v);
                }
            }
            "--ppqn" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| s.parse().ok()) {
                    opts.target_ppqn = Some(v);
                }
            }
            "--strip-empty-tracks" => opts.strip_empty_tracks = true,
            "--json" => json_out = true,
            s if !s.starts_with('-') && input.is_none() => input = Some(PathBuf::from(s)),
            other => {
                eprintln!("Unknown argument: {other}");
                process::exit(2);
            }
        }
        i += 1;
    }

    let Some(inp) = input else {
        eprintln!("Missing input file.");
        process::exit(2);
    };
    let outp = output.unwrap_or_else(|| {
        let mut p = inp.clone();
        p.set_extension("repaired.mid");
        p
    });

    match repair_smf_file(&inp, &outp, &opts) {
        Ok(report) if json_out => println!("{}", repair_report_to_json(&report)),
        Ok(report) => println!(
            "Repaired {} -> {} ({} -> {} bytes, closed_stuck={}, glitch={}, bounce={}, orphan_off={})",
            inp.display(),
            outp.display(),
            report.input_bytes,
            report.output_bytes,
            report.closed_stuck_notes,
            report.removed_glitch_notes,
            report.removed_bounce_notes,
            report.removed_orphan_note_offs
        ),
        Err(e) if json_out => {
            println!("{}", error_to_json(&e));
            process::exit(1);
        }
        Err(e) => {
            eprintln!("Error: {e}");
            process::exit(1);
        }
    }
}
