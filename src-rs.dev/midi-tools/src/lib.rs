// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

#![deny(unsafe_op_in_unsafe_fn)]
#![deny(clippy::unwrap_used)]

pub mod ffi;
pub mod json;
pub mod probe;
pub mod probe_winmm;
pub mod repair;
pub mod transform;

pub use repair::{repair_smf_bytes, repair_smf_file, RepairOptions, RepairReport};
pub use transform::{transform_smf_bytes, transform_smf_file, TransformOptions, TransformReport};

#[cfg(test)]
mod tests {
    use super::*;
    use mtz_midi_core::{RootKey, ScaleType};
    use mtz_smf::{
        parse_smf, write_smf, ChannelMsg, Division, EventKind, MetaMsg, Smf, SmfFormat, Track,
        TrackEvent, WriteOptions,
    };

    #[test]
    fn test_repair_closes_stuck_note_and_strips_glitch() {
        // Build a broken SMF: missing EndOfTrack, stuck NoteOn(60), plus a 1-tick glitch note(64)
        let mut raw = Vec::new();
        raw.extend_from_slice(b"MThd\x00\x00\x00\x06\x00\x00\x00\x01\x01\xE0");
        let track_body = [
            0x00, 0x90, 60, 100, // tick 0: NoteOn 60 (stuck)
            0x00, 0x90, 64, 90, // tick 0: NoteOn 64
            0x01, 0x80, 64, 0, // tick 1: NoteOff 64 (1-tick glitch)
        ];
        raw.extend_from_slice(b"MTrk");
        raw.extend_from_slice(&(track_body.len() as u32).to_be_bytes());
        raw.extend_from_slice(&track_body);

        let (repaired_bytes, report) =
            repair_smf_bytes(&raw, &RepairOptions::default()).expect("repair");
        assert_eq!(report.inserted_end_of_track, 1);
        assert_eq!(report.closed_stuck_notes, 1);
        assert_eq!(report.removed_glitch_notes, 1);

        let parsed = parse_smf(&repaired_bytes).expect("valid repaired SMF");
        assert_eq!(parsed.tracks.len(), 1);
        assert!(matches!(
            parsed.tracks[0].events.last().map(|e| &e.kind),
            Some(EventKind::Meta(MetaMsg::EndOfTrack))
        ));
    }

    #[test]
    fn test_transform_transpose_scale_quantize_and_cc_thin() {
        let smf = Smf {
            format: SmfFormat::Format0,
            division: Division::Ppqn(480),
            tracks: vec![Track {
                events: vec![
                    TrackEvent {
                        abs_tick: 15,
                        kind: EventKind::Channel {
                            channel: 0,
                            msg: ChannelMsg::NoteOn { key: 61, vel: 100 },
                        },
                    },
                    TrackEvent {
                        abs_tick: 10,
                        kind: EventKind::Channel {
                            channel: 0,
                            msg: ChannelMsg::ControlChange {
                                controller: 1,
                                value: 50,
                            },
                        },
                    },
                    TrackEvent {
                        abs_tick: 15,
                        kind: EventKind::Channel {
                            channel: 0,
                            msg: ChannelMsg::ControlChange {
                                controller: 1,
                                value: 55,
                            },
                        },
                    },
                    TrackEvent {
                        abs_tick: 470,
                        kind: EventKind::Channel {
                            channel: 0,
                            msg: ChannelMsg::NoteOff { key: 61, vel: 0 },
                        },
                    },
                ],
            }],
        };
        let bytes = write_smf(&smf, WriteOptions::default()).expect("write");
        let opts = TransformOptions {
            transpose_semitones: 2,
            quantize_key: Some((RootKey::C, ScaleType::Major)),
            grid_ticks: Some(240),
            cc_thin_ticks: Some(20),
            ..TransformOptions::default()
        };
        let (out_bytes, report) = transform_smf_bytes(&bytes, &opts).expect("transform");
        assert_eq!(report.notes_transposed, 2);
        assert_eq!(report.notes_scale_snapped, 2); // 61 + 2 = 63 (Eb) -> snapped to 62 (D) in C major
        assert_eq!(report.notes_quantized, 2);
        assert_eq!(report.cc_thinned, 1);
        let out_smf = parse_smf(&out_bytes).expect("parse transformed");
        assert!(out_smf.tracks[0]
            .events
            .iter()
            .any(|e| e.abs_tick == 0 && matches!(e.kind, EventKind::Channel { msg: ChannelMsg::NoteOn { key: 62, .. }, .. })));
    }
}
