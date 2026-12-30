// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

// 1p
use std::collections::HashSet;
use std::fs;
use std::path::Path;

// 2p
use mtz_smf::{
    convert_format, parse_smf_with_options, rescale_ppqn, write_smf, ChannelMsg, EventKind,
    MetaMsg, ParseOptions, SmfFormat, Track, TrackEvent, WriteOptions,
};

#[derive(Debug, Clone)]
pub struct RepairOptions {
    pub close_stuck_notes: bool,
    pub strip_orphan_note_offs: bool,
    pub min_note_ticks: u64,
    pub debounce_ticks: u64,
    pub strip_empty_tracks: bool,
    pub target_format: Option<SmfFormat>,
    pub target_ppqn: Option<u16>,
    pub running_status: bool,
}

impl Default for RepairOptions {
    fn default() -> Self {
        Self {
            close_stuck_notes: true,
            strip_orphan_note_offs: true,
            min_note_ticks: 4,
            debounce_ticks: 4,
            strip_empty_tracks: false,
            target_format: None,
            target_ppqn: None,
            running_status: true,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct RepairReport {
    pub input_bytes: usize,
    pub output_bytes: usize,
    pub recovered_truncated_tracks: usize,
    pub inserted_end_of_track: usize,
    pub clamped_data_bytes: usize,
    pub skipped_trailing_bytes: usize,
    pub closed_stuck_notes: usize,
    pub removed_orphan_note_offs: usize,
    pub removed_glitch_notes: usize,
    pub removed_bounce_notes: usize,
    pub removed_empty_tracks: usize,
}

pub fn repair_smf_bytes(data: &[u8], opts: &RepairOptions) -> Result<(Vec<u8>, RepairReport), String> {
    let (mut smf, parse_stats) = parse_smf_with_options(data, ParseOptions { tolerant: true })
        .map_err(|e| format!("SMF header unrecoverable: {e}"))?;

    let mut report = RepairReport {
        input_bytes: data.len(),
        recovered_truncated_tracks: parse_stats.recovered_truncated_tracks,
        inserted_end_of_track: parse_stats.inserted_end_of_track,
        clamped_data_bytes: parse_stats.clamped_data_bytes,
        skipped_trailing_bytes: parse_stats.skipped_trailing_bytes,
        ..RepairReport::default()
    };

    for track in &mut smf.tracks {
        repair_track(track, opts, &mut report);
    }

    if opts.strip_empty_tracks {
        let before = smf.tracks.len();
        smf.tracks.retain(|t| {
            t.events
                .iter()
                .any(|e| !matches!(e.kind, EventKind::Meta(MetaMsg::EndOfTrack)))
        });
        report.removed_empty_tracks = before.saturating_sub(smf.tracks.len());
    }

    if let Some(fmt) = opts.target_format {
        smf = convert_format(&smf, fmt).map_err(|e| e.to_string())?;
    }
    if let Some(ppqn) = opts.target_ppqn {
        smf = rescale_ppqn(&smf, ppqn).map_err(|e| e.to_string())?;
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

pub fn repair_smf_file(
    input: &Path,
    output: &Path,
    opts: &RepairOptions,
) -> Result<RepairReport, String> {
    let data = fs::read(input).map_err(|e| format!("Failed to read {}: {e}", input.display()))?;
    let (out, report) = repair_smf_bytes(&data, opts)?;
    fs::write(output, &out).map_err(|e| format!("Failed to write {}: {e}", output.display()))?;
    Ok(report)
}

fn repair_track(track: &mut Track, opts: &RepairOptions, report: &mut RepairReport) {
    let mut active: [[Option<usize>; 128]; 16] = [[None; 128]; 16];
    let mut last_note_on: [[Option<u64>; 128]; 16] = [[None; 128]; 16];
    let mut drop_indices: HashSet<usize> = HashSet::new();
    let mut max_tick = 0u64;

    for (idx, ev) in track.events.iter().enumerate() {
        max_tick = max_tick.max(ev.abs_tick);
        let EventKind::Channel { channel, msg } = &ev.kind else {
            continue;
        };
        let ch = (*channel as usize) & 0x0F;
        match *msg {
            ChannelMsg::NoteOn { key, vel } if vel > 0 => {
                let k = (key as usize) & 0x7F;
                if let Some(prev_t) = last_note_on[ch][k] {
                    if opts.debounce_ticks > 0
                        && ev.abs_tick.saturating_sub(prev_t) < opts.debounce_ticks
                        && active[ch][k].is_none()
                    {
                        drop_indices.insert(idx);
                        report.removed_bounce_notes += 1;
                        continue;
                    }
                }
                if let Some(prev_idx) = active[ch][k] {
                    // Duplicate overlapping NoteOn: close previous right before this one
                    if opts.close_stuck_notes {
                        let _ = prev_idx;
                    }
                }
                active[ch][k] = Some(idx);
                last_note_on[ch][k] = Some(ev.abs_tick);
            }
            ChannelMsg::NoteOff { key, .. } | ChannelMsg::NoteOn { key, vel: 0 } => {
                let k = (key as usize) & 0x7F;
                if let Some(on_idx) = active[ch][k].take() {
                    let dur = ev.abs_tick.saturating_sub(track.events[on_idx].abs_tick);
                    if opts.min_note_ticks > 0 && dur < opts.min_note_ticks {
                        drop_indices.insert(on_idx);
                        drop_indices.insert(idx);
                        report.removed_glitch_notes += 1;
                    }
                } else if opts.strip_orphan_note_offs {
                    drop_indices.insert(idx);
                    report.removed_orphan_note_offs += 1;
                }
            }
            _ => {}
        }
    }

    if !drop_indices.is_empty() {
        let mut kept = Vec::with_capacity(track.events.len());
        for (idx, ev) in track.events.drain(..).enumerate() {
            if !drop_indices.contains(&idx) {
                kept.push(ev);
            }
        }
        track.events = kept;
    }

    if opts.close_stuck_notes {
        close_remaining_notes(track, max_tick, opts.min_note_ticks.max(1), report);
    }
}

fn close_remaining_notes(
    track: &mut Track,
    max_tick: u64,
    min_dur: u64,
    report: &mut RepairReport,
) {
    let mut active: [[Option<u64>; 128]; 16] = [[None; 128]; 16];
    for ev in &track.events {
        if let EventKind::Channel { channel, msg } = &ev.kind {
            let ch = (*channel as usize) & 0x0F;
            match *msg {
                ChannelMsg::NoteOn { key, vel } if vel > 0 => {
                    active[ch][(key as usize) & 0x7F] = Some(ev.abs_tick);
                }
                ChannelMsg::NoteOff { key, .. } | ChannelMsg::NoteOn { key, vel: 0 } => {
                    active[ch][(key as usize) & 0x7F] = None;
                }
                _ => {}
            }
        }
    }

    let mut closers = Vec::new();
    let mut new_max_tick = max_tick;
    for (ch, keys) in active.iter().enumerate() {
        for (k, &on_tick_opt) in keys.iter().enumerate() {
            if let Some(on_tick) = on_tick_opt {
                report.closed_stuck_notes += 1;
                let close_tick = if max_tick > on_tick {
                    max_tick
                } else {
                    on_tick.saturating_add(min_dur)
                };
                new_max_tick = new_max_tick.max(close_tick);
                closers.push(TrackEvent {
                    abs_tick: close_tick,
                    kind: EventKind::Channel {
                        channel: ch as u8,
                        msg: ChannelMsg::NoteOff {
                            key: k as u8,
                            vel: 0,
                        },
                    },
                });
            }
        }
    }

    if closers.is_empty() {
        return;
    }
    let eot_pos = track
        .events
        .iter()
        .position(|e| matches!(e.kind, EventKind::Meta(MetaMsg::EndOfTrack)));
    if let Some(pos) = eot_pos {
        track.events[pos].abs_tick = track.events[pos].abs_tick.max(new_max_tick);
        track.events.splice(pos..pos, closers);
    } else {
        track.events.extend(closers);
    }
}
