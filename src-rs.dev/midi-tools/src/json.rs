// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

// 2p
use crate::probe::ProbeReport;
use crate::repair::RepairReport;
use crate::transform::TransformReport;

fn json_escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}

pub fn repair_report_to_json(r: &RepairReport) -> String {
    format!(
        "{{\"ok\":true,\"input_bytes\":{},\"output_bytes\":{},\"recovered_truncated_tracks\":{},\"inserted_end_of_track\":{},\"clamped_data_bytes\":{},\"skipped_trailing_bytes\":{},\"closed_stuck_notes\":{},\"removed_orphan_note_offs\":{},\"removed_glitch_notes\":{},\"removed_bounce_notes\":{},\"removed_empty_tracks\":{}}}",
        r.input_bytes,
        r.output_bytes,
        r.recovered_truncated_tracks,
        r.inserted_end_of_track,
        r.clamped_data_bytes,
        r.skipped_trailing_bytes,
        r.closed_stuck_notes,
        r.removed_orphan_note_offs,
        r.removed_glitch_notes,
        r.removed_bounce_notes,
        r.removed_empty_tracks
    )
}

pub fn transform_report_to_json(r: &TransformReport) -> String {
    format!(
        "{{\"ok\":true,\"input_bytes\":{},\"output_bytes\":{},\"notes_transposed\":{},\"notes_scale_snapped\":{},\"notes_quantized\":{},\"velocities_adjusted\":{},\"cc_thinned\":{},\"tempo_events_updated\":{}}}",
        r.input_bytes,
        r.output_bytes,
        r.notes_transposed,
        r.notes_scale_snapped,
        r.notes_quantized,
        r.velocities_adjusted,
        r.cc_thinned,
        r.tempo_events_updated
    )
}

pub fn error_to_json(msg: &str) -> String {
    let escaped = json_escape(msg);
    format!("{{\"ok\":false,\"error\":\"{escaped}\"}}")
}

pub fn probe_report_to_json(r: &ProbeReport) -> String {
    let ports_json: Vec<String> = r
        .ports
        .iter()
        .map(|p| {
            format!(
                "{{\"direction\":\"{}\",\"index\":{},\"name\":\"{}\",\"manufacturer_id\":{},\"product_id\":{}}}",
                p.direction.as_str(),
                p.index,
                json_escape(&p.name),
                p.manufacturer_id,
                p.product_id
            )
        })
        .collect();
    let q_json = match &r.query {
        Some(q) => format!("\"{}\"", json_escape(q)),
        None => "null".to_owned(),
    };
    let in_ok = match r.input_open_ok {
        Some(b) => b.to_string(),
        None => "null".to_owned(),
    };
    let out_ok = match r.output_open_ok {
        Some(b) => b.to_string(),
        None => "null".to_owned(),
    };
    format!(
        "{{\"ok\":true,\"os_backend\":\"{}\",\"query\":{},\"input_open_ok\":{},\"input_status\":\"{}\",\"output_open_ok\":{},\"output_status\":\"{}\",\"protocol_guess\":\"{}\",\"has_identity\":{},\"has_midi_ci\":{},\"mpe_likely\":{},\"live_messages\":{},\"ports\":[{}]}}",
        json_escape(r.os_backend),
        q_json,
        in_ok,
        json_escape(&r.input_status),
        out_ok,
        json_escape(&r.output_status),
        json_escape(&r.protocol_guess),
        r.identity.is_some(),
        r.midi_ci.is_some(),
        r.traffic.is_mpe_likely(),
        r.traffic.total_messages,
        ports_json.join(",")
    )
}
