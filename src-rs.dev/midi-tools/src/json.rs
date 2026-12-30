// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

// 2p
use crate::repair::RepairReport;
use crate::transform::TransformReport;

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
    let escaped = msg
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r");
    format!("{{\"ok\":false,\"error\":\"{escaped}\"}}")
}
