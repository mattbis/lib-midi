// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

#![deny(unsafe_op_in_unsafe_fn)]
#![deny(clippy::unwrap_used)]

pub mod batch;
pub mod conventions;
pub mod ffi;
pub mod json;
pub mod parser;
pub mod pdf;
pub mod types;

// 1p
use std::fs;
use std::io;
use std::path::Path;

// 2p
use conventions::analyze_conventions;
use parser::parse_smf;
pub use types::{
    Diagnostic, MidiStats, RootKey, ScaleType, Severity, ValidateOptions, ValidationReport,
};

pub fn midi_validate_bytes(data: &[u8], opts: &ValidateOptions) -> ValidationReport {
    let mut diagnostics = Vec::new();
    let mut stats = MidiStats {
        file_size: data.len(),
        ..MidiStats::default()
    };

    if let Some(parsed) = parse_smf(data, &mut diagnostics) {
        stats.format = parsed.format;
        stats.declared_tracks = parsed.declared_tracks;
        stats.parsed_tracks = parsed.tracks.len() as u16;
        stats.division_raw = parsed.division_raw;
        stats.ppqn = parsed.ppqn;
        analyze_conventions(&parsed, opts, &mut stats, &mut diagnostics);
    }

    let mut error_count = 0usize;
    let mut warning_count = 0usize;
    let mut info_count = 0usize;
    for d in &diagnostics {
        match d.severity {
            Severity::Error => error_count += 1,
            Severity::Warning => warning_count += 1,
            Severity::Info => info_count += 1,
        }
    }
    let valid = error_count == 0 && (!opts.strict || warning_count == 0);

    ValidationReport {
        valid,
        error_count,
        warning_count,
        info_count,
        stats,
        diagnostics,
    }
}

pub fn midi_validate_file(path: &Path, opts: &ValidateOptions) -> io::Result<ValidationReport> {
    let data = fs::read(path)?;
    Ok(midi_validate_bytes(&data, opts))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_smf(format: u16, ntrks: u16, division: u16, track_bodies: &[&[u8]]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"MThd");
        out.extend_from_slice(&6u32.to_be_bytes());
        out.extend_from_slice(&format.to_be_bytes());
        out.extend_from_slice(&ntrks.to_be_bytes());
        out.extend_from_slice(&division.to_be_bytes());
        for body in track_bodies {
            out.extend_from_slice(b"MTrk");
            out.extend_from_slice(&(body.len() as u32).to_be_bytes());
            out.extend_from_slice(body);
        }
        out
    }

    #[test]
    fn valid_smf0_c_major_passes() {
        let track: &[u8] = &[
            0x00, 0xFF, 0x51, 0x03, 0x07, 0xA1, 0x20, // 120 BPM
            0x00, 0xFF, 0x58, 0x04, 0x04, 0x02, 0x18, 0x08, // 4/4
            0x00, 0xFF, 0x59, 0x02, 0x00, 0x00, // C major
            0x00, 0x90, 60, 100, // C4 on
            0x60, 0x80, 60, 0, // C4 off
            0x00, 0x90, 64, 100, // E4 on
            0x60, 0x90, 64, 0, // E4 off (vel=0)
            0x00, 0x90, 67, 100, // G4 on
            0x60, 0x80, 67, 0, // G4 off
            0x00, 0xFF, 0x2F, 0x00, // EOT
        ];
        let smf = build_smf(0, 1, 480, &[track]);
        let report = midi_validate_bytes(&smf, &ValidateOptions::default());
        assert!(report.valid);
        assert_eq!(report.error_count, 0);
        assert_eq!(report.warning_count, 0);
        assert_eq!(report.stats.note_on_count, 3);
        assert_eq!(report.stats.note_off_count, 3);
        assert_eq!(report.stats.stuck_note_count, 0);
        assert_eq!(report.stats.bum_note_count, 0);
    }

    #[test]
    fn detects_corrupted_header_and_truncated_track() {
        let bad_magic = b"NOTMIDI12345678";
        let r1 = midi_validate_bytes(bad_magic, &ValidateOptions::default());
        assert!(!r1.valid);
        assert!(r1.diagnostics.iter().any(|d| d.code == "E_HEADER_MAGIC"));

        let mut trunc = build_smf(0, 1, 480, &[&[0x00, 0x90, 60, 100, 0x00, 0xFF, 0x2F, 0x00]]);
        trunc.truncate(trunc.len() - 3);
        let r2 = midi_validate_bytes(&trunc, &ValidateOptions::default());
        assert!(!r2.valid);
        assert!(r2.diagnostics.iter().any(|d| d.code == "E_CHUNK_TRUNCATED"));
    }

    #[test]
    fn detects_stuck_note_and_bum_scale_note() {
        let track: &[u8] = &[
            0x00, 0xFF, 0x59, 0x02, 0x00, 0x00, // C major
            0x00, 0x90, 60, 90, // C4 on
            0x60, 0x80, 60, 0, // C4 off
            0x00, 0x90, 61, 90, // C#4 on (bum note in C major + stuck!)
            0x00, 0xFF, 0x2F, 0x00, // EOT
        ];
        let smf = build_smf(0, 1, 480, &[track]);
        let report = midi_validate_bytes(&smf, &ValidateOptions::default());
        assert!(report.valid); // no structural errors
        assert_eq!(report.stats.stuck_note_count, 1);
        assert_eq!(report.stats.bum_note_count, 1);
        assert!(report.diagnostics.iter().any(|d| d.code == "W_STUCK_NOTE"));
        assert!(report.diagnostics.iter().any(|d| d.code == "W_BUM_NOTE_SCALE"));

        let mut strict_opts = ValidateOptions::default();
        strict_opts.strict = true;
        let strict_report = midi_validate_bytes(&smf, &strict_opts);
        assert!(!strict_report.valid);
    }

    #[test]
    fn exempts_gm_percussion_channel_from_scale_bum_notes() {
        let track: &[u8] = &[
            0x00, 0xFF, 0x59, 0x02, 0x00, 0x00, // C major
            0x00, 0x99, 37, 100, // Ch 10 (index 9) C#2 side stick
            0x60, 0x89, 37, 0,
            0x00, 0xFF, 0x2F, 0x00,
        ];
        let smf = build_smf(0, 1, 480, &[track]);
        let report = midi_validate_bytes(&smf, &ValidateOptions::default());
        assert_eq!(report.stats.bum_note_count, 0);
        assert!(!report.diagnostics.iter().any(|d| d.code == "W_BUM_NOTE_SCALE"));
    }

    #[test]
    fn ffi_roundtrip_returns_valid_json() {
        let track: &[u8] = &[0x00, 0x90, 60, 100, 0x60, 0x80, 60, 0, 0x00, 0xFF, 0x2F, 0x00];
        let smf = build_smf(0, 1, 480, &[track]);
        let ptr = ffi::mtz_midi_validate_bytes(
            smf.as_ptr(),
            smf.len(),
            0,
            1,
            std::ptr::null(),
            std::ptr::null(),
        );
        assert!(!ptr.is_null());
        // SAFETY: `ptr` was returned by `mtz_midi_validate_bytes` and is valid NUL-terminated UTF-8.
        let json_str = unsafe { std::ffi::CStr::from_ptr(ptr) }.to_str().unwrap_or("");
        assert!(json_str.contains("\"valid\":true"));
        assert!(json_str.contains("\"note_on_count\":1"));
        ffi::mtz_midi_free_string(ptr);
    }

    #[test]
    fn batch_runner_writes_json_csv_pdf_xml() {
        let track: &[u8] = &[0x00, 0x90, 60, 100, 0x60, 0x80, 60, 0, 0x00, 0xFF, 0x2F, 0x00];
        let smf = build_smf(0, 1, 480, &[track]);
        let uniq = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(1);
        let root = std::env::temp_dir().join(format!("mtz_midi_batch_test_{}", uniq));
        let in_dir = root.join("in");
        let out_dir = root.join("out");
        let _ = fs::create_dir_all(&in_dir);
        let _ = fs::write(in_dir.join("good.mid"), &smf);
        let _ = fs::write(in_dir.join("bad.mid"), b"NOT_MIDI");

        let cfg = batch::BatchConfig {
            roots: vec![in_dir.clone()],
            out_dir: out_dir.clone(),
            formats: vec![
                batch::OutputFormat::Json,
                batch::OutputFormat::Csv,
                batch::OutputFormat::Pdf,
                batch::OutputFormat::Xml,
            ],
            workers: 2,
            ..batch::BatchConfig::default()
        };
        let summary = batch::run_batch(&cfg).expect("batch ok");
        assert_eq!(summary.total_files, 2);
        assert_eq!(summary.passed, 1);
        assert_eq!(summary.failed, 1);
        assert!(out_dir.join("midi-validate-report.json").is_file());
        assert!(out_dir.join("midi-validate-report.csv").is_file());
        assert!(out_dir.join("midi-validate-report.pdf").is_file());
        assert!(out_dir.join("midi-validate-report.xml").is_file());
        assert!(out_dir.join("midi-validate-progress.json").is_file());

        let pdf_bytes = fs::read(out_dir.join("midi-validate-report.pdf")).unwrap_or_default();
        assert!(pdf_bytes.starts_with(b"%PDF-1.4"));
        let _ = fs::remove_dir_all(&root);
    }
}
