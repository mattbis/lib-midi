// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

// 1p
use std::fmt::Write;

// 2p
use crate::types::{Diagnostic, MidiStats, ValidationReport};

fn push_json_str(out: &mut String, s: &str) {
    out.push('"');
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
    out.push('"');
}

fn push_opt_u16(out: &mut String, v: Option<u16>) {
    match v {
        Some(n) => {
            let _ = write!(out, "{}", n);
        }
        None => out.push_str("null"),
    }
}

fn push_opt_u64(out: &mut String, v: Option<u64>) {
    match v {
        Some(n) => {
            let _ = write!(out, "{}", n);
        }
        None => out.push_str("null"),
    }
}

fn push_opt_usize(out: &mut String, v: Option<usize>) {
    match v {
        Some(n) => {
            let _ = write!(out, "{}", n);
        }
        None => out.push_str("null"),
    }
}

fn push_opt_str(out: &mut String, v: Option<&str>) {
    match v {
        Some(s) => push_json_str(out, s),
        None => out.push_str("null"),
    }
}

fn push_stats(out: &mut String, s: &MidiStats) {
    out.push('{');
    let _ = write!(out, "\"file_size\":{},", s.file_size);
    let _ = write!(out, "\"format\":{},", s.format);
    let _ = write!(out, "\"declared_tracks\":{},", s.declared_tracks);
    let _ = write!(out, "\"parsed_tracks\":{},", s.parsed_tracks);
    let _ = write!(out, "\"division_raw\":{},", s.division_raw);
    out.push_str("\"ppqn\":");
    push_opt_u16(out, s.ppqn);
    let _ = write!(out, ",\"total_events\":{},", s.total_events);
    let _ = write!(out, "\"note_on_count\":{},", s.note_on_count);
    let _ = write!(out, "\"note_off_count\":{},", s.note_off_count);
    let _ = write!(out, "\"stuck_note_count\":{},", s.stuck_note_count);
    let _ = write!(out, "\"bum_note_count\":{},", s.bum_note_count);
    let _ = write!(out, "\"tempo_events\":{},", s.tempo_events);
    let _ = write!(out, "\"time_sig_events\":{},", s.time_sig_events);
    let _ = write!(out, "\"key_sig_events\":{},", s.key_sig_events);
    out.push_str("\"detected_key\":");
    push_opt_str(out, s.detected_key.as_deref());
    let _ = write!(out, ",\"duration_ticks\":{}", s.duration_ticks);
    out.push('}');
}

fn push_diagnostic(out: &mut String, d: &Diagnostic) {
    out.push('{');
    out.push_str("\"severity\":");
    push_json_str(out, d.severity.as_str());
    out.push_str(",\"code\":");
    push_json_str(out, d.code);
    out.push_str(",\"track\":");
    push_opt_u16(out, d.track);
    out.push_str(",\"tick\":");
    push_opt_u64(out, d.tick);
    out.push_str(",\"offset\":");
    push_opt_usize(out, d.offset);
    out.push_str(",\"message\":");
    push_json_str(out, &d.message);
    out.push('}');
}

pub fn report_to_json(report: &ValidationReport) -> String {
    let mut out = String::with_capacity(512 + report.diagnostics.len() * 128);
    out.push('{');
    let _ = write!(out, "\"valid\":{},", report.valid);
    let _ = write!(out, "\"error_count\":{},", report.error_count);
    let _ = write!(out, "\"warning_count\":{},", report.warning_count);
    let _ = write!(out, "\"info_count\":{},", report.info_count);
    out.push_str("\"stats\":");
    push_stats(&mut out, &report.stats);
    out.push_str(",\"diagnostics\":[");
    for (idx, d) in report.diagnostics.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        push_diagnostic(&mut out, d);
    }
    out.push_str("]}");
    out
}
