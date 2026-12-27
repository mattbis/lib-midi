// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

// 1p
// (std only)

// 2p
use crate::parser::{ParsedEventKind, ParsedMidi};
use crate::types::{
    note_name, Diagnostic, MidiStats, RootKey, ScaleType, Severity, ValidateOptions,
};

const GM_PERCUSSION_CH: u8 = 9;
const MAX_BUM_NOTE_WARNINGS: usize = 32;

struct ActiveNote {
    start_tick: u64,
    start_offset: usize,
    active: bool,
    last_off_tick: Option<u64>,
}

impl Default for ActiveNote {
    fn default() -> Self {
        Self {
            start_tick: 0,
            start_offset: 0,
            active: false,
            last_off_tick: None,
        }
    }
}

fn push_diag(
    diags: &mut Vec<Diagnostic>,
    severity: Severity,
    code: &'static str,
    track: Option<u16>,
    tick: Option<u64>,
    offset: Option<usize>,
    msg: String,
) {
    diags.push(Diagnostic {
        severity,
        code,
        track,
        tick,
        offset,
        message: msg,
    });
}

fn infer_key_from_histogram(pc_counts: &[usize; 12]) -> Option<(RootKey, ScaleType)> {
    let total: usize = pc_counts.iter().sum();
    if total < 8 {
        return None;
    }
    const ROOTS: [RootKey; 12] = [
        RootKey::C, RootKey::Cs, RootKey::D, RootKey::Ds, RootKey::E, RootKey::F,
        RootKey::Fs, RootKey::G, RootKey::Gs, RootKey::A, RootKey::As, RootKey::B,
    ];
    let mut best_score: i64 = i64::MIN;
    let mut best: Option<(RootKey, ScaleType)> = None;
    for root in ROOTS {
        for scale in [ScaleType::Major, ScaleType::NaturalMinor] {
            let mask = scale.mask();
            let mut in_key = 0i64;
            let mut out_key = 0i64;
            for (pc, &cnt) in pc_counts.iter().enumerate() {
                let rel = ((pc as i32) - (root as i32)).rem_euclid(12) as u16;
                if (mask & (1 << rel)) != 0 {
                    in_key += cnt as i64;
                } else {
                    out_key += cnt as i64;
                }
            }
            let score = in_key - out_key * 2;
            if score > best_score {
                best_score = score;
                best = Some((root, scale));
            }
        }
    }
    best
}

fn check_format_conventions(midi: &ParsedMidi, diags: &mut Vec<Diagnostic>) {
    if midi.format == 0 && midi.tracks.len() > 1 {
        push_diag(
            diags,
            Severity::Warning,
            "W_FORMAT0_MULTI_TRACK",
            None,
            None,
            None,
            format!("SMF Format 0 should have 1 track, found {}", midi.tracks.len()),
        );
    }
    if midi.format == 1 && midi.tracks.len() > 1 {
        let t0_has_notes = midi.tracks[0].events.iter().any(|e| {
            matches!(e.kind, ParsedEventKind::NoteOn { .. })
        });
        if t0_has_notes {
            push_diag(
                diags,
                Severity::Info,
                "I_FORMAT1_NOTES_IN_CONDUCTOR",
                Some(0),
                None,
                None,
                "SMF Format 1 Track 0 contains Note events (conventionally reserved for tempo/time-sig conductor track)".to_string(),
            );
        }
    }
}

fn analyze_track_notes(
    midi: &ParsedMidi,
    opts: &ValidateOptions,
    stats: &mut MidiStats,
    diags: &mut Vec<Diagnostic>,
    pc_counts: &mut [usize; 12],
    file_key: &mut Option<(RootKey, ScaleType)>,
) {
    let mut non_drum_notes: Vec<(u16, u64, usize, u8, u8)> = Vec::new();

    for track in &midi.tracks {
        let mut active: Vec<ActiveNote> = (0..16 * 128).map(|_| ActiveNote::default()).collect();
        let mut track_notes = 0usize;

        for ev in &track.events {
            stats.total_events += 1;
            match ev.kind {
                ParsedEventKind::MetaTempo { .. } => {
                    stats.tempo_events += 1;
                    if midi.format == 1 && track.index != 0 {
                        push_diag(diags, Severity::Warning, "W_TEMPO_NOT_TRACK0", Some(track.index), Some(ev.tick), Some(ev.offset), "Tempo event on non-zero track in SMF Format 1".to_string());
                    }
                }
                ParsedEventKind::MetaTimeSig { .. } => stats.time_sig_events += 1,
                ParsedEventKind::MetaKeySig { root, scale } => {
                    stats.key_sig_events += 1;
                    if file_key.is_none() {
                        *file_key = Some((root, scale));
                    }
                }
                ParsedEventKind::NoteOn { channel, note, velocity } => {
                    stats.note_on_count += 1;
                    track_notes += 1;
                    let idx = (channel as usize) * 128 + (note as usize);
                    let slot = &mut active[idx];
                    if slot.active {
                        push_diag(diags, Severity::Warning, "W_DUPLICATE_NOTE_ON", Some(track.index), Some(ev.tick), Some(ev.offset), format!("Overlapping NoteOn on ch={} {} before NoteOff", channel + 1, note_name(note)));
                    } else if let Some(prev_off) = slot.last_off_tick {
                        if opts.check_bum_notes && ev.tick.saturating_sub(prev_off) <= u64::from(opts.double_trigger_ticks) && ev.tick > prev_off {
                            stats.bum_note_count += 1;
                            push_diag(diags, Severity::Warning, "W_BUM_DOUBLE_TRIGGER", Some(track.index), Some(ev.tick), Some(ev.offset), format!("Rapid re-trigger ({} ticks) on ch={} {}", ev.tick - prev_off, channel + 1, note_name(note)));
                        }
                    }
                    slot.active = true;
                    slot.start_tick = ev.tick;
                    slot.start_offset = ev.offset;

                    if opts.check_bum_notes && channel != GM_PERCUSSION_CH {
                        pc_counts[(note % 12) as usize] += 1;
                        non_drum_notes.push((track.index, ev.tick, ev.offset, channel, note));
                        if note < opts.min_pitch || note > opts.max_pitch {
                            stats.bum_note_count += 1;
                            push_diag(diags, Severity::Warning, "W_BUM_EXTREME_PITCH", Some(track.index), Some(ev.tick), Some(ev.offset), format!("Extreme pitch {} on ch={} (outside {}..={})", note_name(note), channel + 1, opts.min_pitch, opts.max_pitch));
                        }
                        if velocity <= 3 {
                            stats.bum_note_count += 1;
                            push_diag(diags, Severity::Warning, "W_BUM_GHOST_VELOCITY", Some(track.index), Some(ev.tick), Some(ev.offset), format!("Ultra-low ghost velocity {} on ch={} {}", velocity, channel + 1, note_name(note)));
                        }
                    }
                }
                ParsedEventKind::NoteOff { channel, note, .. } => {
                    stats.note_off_count += 1;
                    let idx = (channel as usize) * 128 + (note as usize);
                    let slot = &mut active[idx];
                    if !slot.active {
                        push_diag(diags, Severity::Warning, "W_ORPHAN_NOTE_OFF", Some(track.index), Some(ev.tick), Some(ev.offset), format!("NoteOff without active NoteOn on ch={} {}", channel + 1, note_name(note)));
                    } else {
                        let dur = ev.tick.saturating_sub(slot.start_tick);
                        if dur < u64::from(opts.min_note_ticks) {
                            stats.bum_note_count += 1;
                            push_diag(diags, Severity::Warning, "W_BUM_SHORT_NOTE", Some(track.index), Some(slot.start_tick), Some(slot.start_offset), format!("Zero/micro-duration note ({} ticks) on ch={} {}", dur, channel + 1, note_name(note)));
                        }
                        slot.active = false;
                        slot.last_off_tick = Some(ev.tick);
                    }
                }
                ParsedEventKind::ControlChange { channel, controller: 123, .. } => {
                    for note in 0..128 {
                        active[(channel as usize) * 128 + note].active = false;
                    }
                }
                _ => {}
            }
        }

        for (idx, slot) in active.iter().enumerate() {
            if slot.active {
                let ch = (idx / 128) as u8;
                let note = (idx % 128) as u8;
                stats.stuck_note_count += 1;
                push_diag(diags, Severity::Warning, "W_STUCK_NOTE", Some(track.index), Some(slot.start_tick), Some(slot.start_offset), format!("Stuck/hanging note ch={} {} (missing NoteOff before End of Track)", ch + 1, note_name(note)));
            }
        }

        if track_notes == 0 && track.events.len() <= 2 && !(midi.format == 1 && track.index == 0) {
            push_diag(diags, Severity::Info, "I_EMPTY_TRACK", Some(track.index), None, None, "Track contains no musical note events".to_string());
        }
        if track.total_ticks > stats.duration_ticks {
            stats.duration_ticks = track.total_ticks;
        }
    }

    if opts.check_bum_notes {
        check_scale_bum_notes(&non_drum_notes, pc_counts, *file_key, opts, stats, diags);
    }
}

fn check_scale_bum_notes(
    non_drum_notes: &[(u16, u64, usize, u8, u8)],
    pc_counts: &[usize; 12],
    file_key: Option<(RootKey, ScaleType)>,
    opts: &ValidateOptions,
    stats: &mut MidiStats,
    diags: &mut Vec<Diagnostic>,
) {
    let explicit = match (opts.key, opts.scale) {
        (Some(k), Some(s)) => Some((k, s)),
        (Some(k), None) => Some((k, ScaleType::Major)),
        (None, Some(s)) => {
            let inferred_root = file_key.map(|(r, _)| r)
                .or_else(|| infer_key_from_histogram(pc_counts).map(|(r, _)| r))
                .unwrap_or(RootKey::C);
            Some((inferred_root, s))
        }
        (None, None) => file_key,
    };

    let (root, scale, inferred) = match explicit {
        Some((r, s)) => (r, s, false),
        None => match infer_key_from_histogram(pc_counts) {
            Some((r, s)) => (r, s, true),
            None => return,
        },
    };

    stats.detected_key = Some(format!("{} {}", root.name(), scale.name()));
    if scale == ScaleType::Chromatic {
        return;
    }

    let mut out_of_scale = Vec::new();
    for &(track, tick, offset, channel, note) in non_drum_notes {
        if !scale.contains(root, note) {
            out_of_scale.push((track, tick, offset, channel, note));
        }
    }

    // If inferred without explicit key/KeySig, only flag if outliers are rare (<15% of notes)
    if inferred && !non_drum_notes.is_empty() && out_of_scale.len() * 100 >= non_drum_notes.len() * 15 {
        return;
    }

    let total_out = out_of_scale.len();
    for &(track, tick, offset, channel, note) in out_of_scale.iter().take(MAX_BUM_NOTE_WARNINGS) {
        stats.bum_note_count += 1;
        push_diag(
            diags,
            Severity::Warning,
            "W_BUM_NOTE_SCALE",
            Some(track),
            Some(tick),
            Some(offset),
            format!("Out-of-key bum note {} on ch={} (expected {} {})", note_name(note), channel + 1, root.name(), scale.name()),
        );
    }
    if total_out > MAX_BUM_NOTE_WARNINGS {
        stats.bum_note_count += total_out - MAX_BUM_NOTE_WARNINGS;
        push_diag(
            diags,
            Severity::Warning,
            "W_BUM_NOTE_SCALE_TRUNCATED",
            None,
            None,
            None,
            format!("{} additional out-of-key bum notes omitted", total_out - MAX_BUM_NOTE_WARNINGS),
        );
    }
}

pub fn analyze_conventions(midi: &ParsedMidi, opts: &ValidateOptions, stats: &mut MidiStats, diags: &mut Vec<Diagnostic>) {
    check_format_conventions(midi, diags);
    let mut pc_counts = [0usize; 12];
    let mut file_key: Option<(RootKey, ScaleType)> = None;
    analyze_track_notes(midi, opts, stats, diags, &mut pc_counts, &mut file_key);

    if stats.tempo_events == 0 {
        push_diag(diags, Severity::Info, "I_NO_TEMPO_META", None, None, None, "No Set Tempo (FF 51) meta event; SMF defaults to 120 BPM".to_string());
    }
    if stats.time_sig_events == 0 {
        push_diag(diags, Severity::Info, "I_NO_TIMESIG_META", None, None, None, "No Time Signature (FF 58) meta event; SMF defaults to 4/4".to_string());
    }
}
