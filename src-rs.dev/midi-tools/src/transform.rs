// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

// 1p
use std::fs;
use std::path::Path;

// 2p
use mtz_midi_core::{quantize_note_to_scale, RootKey, ScaleType, GM_PERCUSSION_CHANNEL};
use mtz_smf::{
    convert_format, parse_smf, rescale_ppqn, write_smf, ChannelMsg, Division, EventKind, MetaMsg,
    SmfFormat, Track, WriteOptions,
};

#[derive(Debug, Clone)]
pub struct TransformOptions {
    pub transpose_semitones: i32,
    pub quantize_key: Option<(RootKey, ScaleType)>,
    pub exempt_percussion: bool,
    pub grid_ticks: Option<u64>,
    pub quantize_strength: f32,
    pub swing: f32,
    pub velocity_scale: f32,
    pub velocity_offset: i32,
    pub velocity_min: u8,
    pub velocity_max: u8,
    pub cc_thin_ticks: Option<u64>,
    pub tempo_scale: Option<f64>,
    pub override_bpm: Option<f64>,
    pub remap_channel: Option<u8>,
    pub target_format: Option<SmfFormat>,
    pub target_ppqn: Option<u16>,
    pub running_status: bool,
}

impl Default for TransformOptions {
    fn default() -> Self {
        Self {
            transpose_semitones: 0,
            quantize_key: None,
            exempt_percussion: true,
            grid_ticks: None,
            quantize_strength: 1.0,
            swing: 0.0,
            velocity_scale: 1.0,
            velocity_offset: 0,
            velocity_min: 1,
            velocity_max: 127,
            cc_thin_ticks: None,
            tempo_scale: None,
            override_bpm: None,
            remap_channel: None,
            target_format: None,
            target_ppqn: None,
            running_status: true,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct TransformReport {
    pub input_bytes: usize,
    pub output_bytes: usize,
    pub notes_transposed: usize,
    pub notes_scale_snapped: usize,
    pub notes_quantized: usize,
    pub velocities_adjusted: usize,
    pub cc_thinned: usize,
    pub tempo_events_updated: usize,
}

pub fn transform_smf_bytes(
    data: &[u8],
    opts: &TransformOptions,
) -> Result<(Vec<u8>, TransformReport), String> {
    let mut smf = parse_smf(data).map_err(|e| e.to_string())?;
    let mut report = TransformReport {
        input_bytes: data.len(),
        ..TransformReport::default()
    };

    let ppqn = match smf.division {
        Division::Ppqn(p) if p > 0 => p as u64,
        _ => 480,
    };

    for track in &mut smf.tracks {
        transform_track(track, ppqn, opts, &mut report);
    }

    if let Some(fmt) = opts.target_format {
        smf = convert_format(&smf, fmt).map_err(|e| e.to_string())?;
    }
    if let Some(new_ppqn) = opts.target_ppqn {
        smf = rescale_ppqn(&smf, new_ppqn).map_err(|e| e.to_string())?;
    }

    let out = write_smf(
        &smf,
        WriteOptions {
            running_status: opts.running_status,
            ensure_end_of_track: true,
        },
    )
    .map_err(|e| e.to_string())?;

    report.output_bytes = out.len();
    Ok((out, report))
}

pub fn transform_smf_file(
    input: &Path,
    output: &Path,
    opts: &TransformOptions,
) -> Result<TransformReport, String> {
    let data = fs::read(input).map_err(|e| format!("Failed to read {}: {e}", input.display()))?;
    let (out, report) = transform_smf_bytes(&data, opts)?;
    fs::write(output, &out).map_err(|e| format!("Failed to write {}: {e}", output.display()))?;
    Ok(report)
}

fn transform_track(
    track: &mut Track,
    _ppqn: u64,
    opts: &TransformOptions,
    report: &mut TransformReport,
) {
    let mut last_cc_tick: [[Option<u64>; 128]; 16] = [[None; 128]; 16];
    let mut last_pb_tick: [Option<u64>; 16] = [None; 16];
    let mut out_events = Vec::with_capacity(track.events.len());

    for mut ev in track.events.drain(..) {
        if let Some(grid) = opts.grid_ticks.filter(|&g| g > 0) {
            if matches!(
                ev.kind,
                EventKind::Channel {
                    msg: ChannelMsg::NoteOn { .. } | ChannelMsg::NoteOff { .. },
                    ..
                }
            ) {
                let snapped = quantize_tick(ev.abs_tick, grid, opts.quantize_strength, opts.swing);
                if snapped != ev.abs_tick {
                    ev.abs_tick = snapped;
                    report.notes_quantized += 1;
                }
            }
        }

        match &mut ev.kind {
            EventKind::Meta(MetaMsg::Tempo(us)) => {
                if let Some(bpm) = opts.override_bpm.filter(|&b| b > 0.0) {
                    *us = (60_000_000.0 / bpm).round().clamp(1.0, 16_777_215.0) as u32;
                    report.tempo_events_updated += 1;
                } else if let Some(scale) = opts.tempo_scale.filter(|&s| s > 0.0) {
                    *us = ((*us as f64) / scale)
                        .round()
                        .clamp(1.0, 16_777_215.0) as u32;
                    report.tempo_events_updated += 1;
                }
            }
            EventKind::Channel { channel, msg } => {
                let is_perc = opts.exempt_percussion && *channel == GM_PERCUSSION_CHANNEL;
                if let Some(new_ch) = opts.remap_channel {
                    *channel = new_ch & 0x0F;
                }
                let ch_idx = (*channel as usize) & 0x0F;

                if let Some(thin) = opts.cc_thin_ticks.filter(|&t| t > 0) {
                    match msg {
                        ChannelMsg::ControlChange { controller, .. } => {
                            let cc = (*controller as usize) & 0x7F;
                            if let Some(prev) = last_cc_tick[ch_idx][cc] {
                                if ev.abs_tick.saturating_sub(prev) < thin {
                                    report.cc_thinned += 1;
                                    continue;
                                }
                            }
                            last_cc_tick[ch_idx][cc] = Some(ev.abs_tick);
                        }
                        ChannelMsg::PitchBend { .. } => {
                            if let Some(prev) = last_pb_tick[ch_idx] {
                                if ev.abs_tick.saturating_sub(prev) < thin {
                                    report.cc_thinned += 1;
                                    continue;
                                }
                            }
                            last_pb_tick[ch_idx] = Some(ev.abs_tick);
                        }
                        _ => {}
                    }
                }

                if !is_perc {
                    transform_note_msg(msg, opts, report);
                }
            }
            _ => {}
        }
        out_events.push(ev);
    }

    out_events.sort_by_key(|e| e.abs_tick);
    track.events = out_events;
}

fn transform_note_msg(msg: &mut ChannelMsg, opts: &TransformOptions, report: &mut TransformReport) {
    match msg {
        ChannelMsg::NoteOn { key, vel } => {
            apply_pitch(key, opts, report);
            if *vel > 0 {
                let old = *vel;
                let scaled = ((*vel as f32) * opts.velocity_scale).round() as i32 + opts.velocity_offset;
                let lo = opts.velocity_min.clamp(1, 127) as i32;
                let hi = opts.velocity_max.clamp(lo as u8, 127) as i32;
                *vel = scaled.clamp(lo, hi) as u8;
                if *vel != old {
                    report.velocities_adjusted += 1;
                }
            }
        }
        ChannelMsg::NoteOff { key, .. } | ChannelMsg::PolyAftertouch { key, .. } => {
            apply_pitch(key, opts, report);
        }
        _ => {}
    }
}

fn apply_pitch(key: &mut u8, opts: &TransformOptions, report: &mut TransformReport) {
    if opts.transpose_semitones != 0 {
        let shifted = (*key as i32 + opts.transpose_semitones).clamp(0, 127) as u8;
        if shifted != *key {
            *key = shifted;
            report.notes_transposed += 1;
        }
    }
    if let Some((root, scale)) = opts.quantize_key {
        let snapped = quantize_note_to_scale(*key, root, scale);
        if snapped != *key {
            *key = snapped;
            report.notes_scale_snapped += 1;
        }
    }
}

fn quantize_tick(tick: u64, grid: u64, strength: f32, swing: f32) -> u64 {
    let step = (tick + grid / 2) / grid;
    let mut target = step * grid;
    if swing > 0.0 && (step % 2) == 1 {
        let swing_offset = (grid as f32 * swing.clamp(0.0, 0.5)).round() as u64;
        target = target.saturating_add(swing_offset);
    }
    let s = strength.clamp(0.0, 1.0);
    let blended = (tick as f32) + ((target as f32) - (tick as f32)) * s;
    blended.round().max(0.0) as u64
}
