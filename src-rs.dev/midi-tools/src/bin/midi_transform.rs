// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

// 1p
use std::env;
use std::path::PathBuf;
use std::process;

// 2p
use mtz_midi_core::{RootKey, ScaleType};
use mtz_midi_tools::json::{error_to_json, transform_report_to_json};
use mtz_midi_tools::{transform_smf_file, TransformOptions};
use mtz_smf::SmfFormat;

fn print_help() {
    println!(
        "midi-transform — Standard MIDI File (SMF) musical & structural transformer\n\
         USAGE:\n  midi-transform <input.mid> [-o <output.mid>] [OPTIONS]\n\
         OPTIONS:\n\
           -o, --out <file>          Output path (default: <input>.transformed.mid)\n\
           --transpose <semitones>   Transpose notes (+/- semitones)\n\
           --key <root>              Snap notes to scale root (e.g. C, F#, Bb)\n\
           --scale <name>            Scale name (major, natural_minor, blues, ...)\n\
           --grid <ticks>            Quantize NoteOn/NoteOff to tick grid\n\
           --strength <0..1>         Quantize strength (default: 1.0)\n\
           --swing <0..0.5>          Swing amount on odd grid steps (default: 0.0)\n\
           --vel-scale <float>       Multiply NoteOn velocities\n\
           --vel-offset <int>        Add offset to NoteOn velocities\n\
           --cc-thin <ticks>         Drop CC/PitchBend closer than N ticks\n\
           --bpm <float>             Override tempo BPM\n\
           --format <0|1>            Convert to SMF Format 0 or 1\n\
           --ppqn <N>                Rescale PPQN\n\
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
    let mut opts = TransformOptions::default();
    let mut key_root: Option<RootKey> = None;
    let mut scale_type = ScaleType::Major;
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
            "--transpose" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| s.parse().ok()) {
                    opts.transpose_semitones = v;
                }
            }
            "--key" => {
                i += 1;
                key_root = args.get(i).and_then(|s| RootKey::parse(s));
            }
            "--scale" => {
                i += 1;
                if let Some(sc) = args.get(i).and_then(|s| ScaleType::parse(s)) {
                    scale_type = sc;
                }
            }
            "--grid" => {
                i += 1;
                opts.grid_ticks = args.get(i).and_then(|s| s.parse().ok());
            }
            "--strength" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| s.parse().ok()) {
                    opts.quantize_strength = v;
                }
            }
            "--swing" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| s.parse().ok()) {
                    opts.swing = v;
                }
            }
            "--vel-scale" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| s.parse().ok()) {
                    opts.velocity_scale = v;
                }
            }
            "--vel-offset" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| s.parse().ok()) {
                    opts.velocity_offset = v;
                }
            }
            "--cc-thin" => {
                i += 1;
                opts.cc_thin_ticks = args.get(i).and_then(|s| s.parse().ok());
            }
            "--bpm" => {
                i += 1;
                opts.override_bpm = args.get(i).and_then(|s| s.parse().ok());
            }
            "--format" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| s.parse::<u16>().ok()) {
                    opts.target_format = SmfFormat::from_u16(v);
                }
            }
            "--ppqn" => {
                i += 1;
                opts.target_ppqn = args.get(i).and_then(|s| s.parse().ok());
            }
            "--json" => json_out = true,
            s if !s.starts_with('-') && input.is_none() => input = Some(PathBuf::from(s)),
            other => {
                eprintln!("Unknown argument: {other}");
                process::exit(2);
            }
        }
        i += 1;
    }

    opts.quantize_key = key_root.map(|r| (r, scale_type));

    let Some(inp) = input else {
        eprintln!("Missing input file.");
        process::exit(2);
    };
    let outp = output.unwrap_or_else(|| {
        let mut p = inp.clone();
        p.set_extension("transformed.mid");
        p
    });

    match transform_smf_file(&inp, &outp, &opts) {
        Ok(report) if json_out => println!("{}", transform_report_to_json(&report)),
        Ok(report) => println!(
            "Transformed {} -> {} (transposed={}, scale_snapped={}, quantized={}, cc_thinned={})",
            inp.display(),
            outp.display(),
            report.notes_transposed,
            report.notes_scale_snapped,
            report.notes_quantized,
            report.cc_thinned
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
