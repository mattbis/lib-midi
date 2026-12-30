// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

// 2p
use crate::ast::{Division, EventKind, MetaMsg, Smf, SmfError, SmfFormat, Track, TrackEvent};

pub fn convert_format(smf: &Smf, target: SmfFormat) -> Result<Smf, SmfError> {
    match target {
        SmfFormat::Format0 => {
            let mut merged: Vec<TrackEvent> = Vec::new();
            for tr in &smf.tracks {
                for ev in &tr.events {
                    if !matches!(ev.kind, EventKind::Meta(MetaMsg::EndOfTrack)) {
                        merged.push(ev.clone());
                    }
                }
            }
            merged.sort_by_key(|e| e.abs_tick);
            let last_tick = merged.last().map(|e| e.abs_tick).unwrap_or(0);
            merged.push(TrackEvent {
                abs_tick: last_tick,
                kind: EventKind::Meta(MetaMsg::EndOfTrack),
            });
            Ok(Smf {
                format: SmfFormat::Format0,
                division: smf.division,
                tracks: vec![Track { events: merged }],
            })
        }
        SmfFormat::Format1 => {
            let mut conductor = Vec::new();
            let mut channels: [Vec<TrackEvent>; 16] = Default::default();
            let mut other = Vec::new();

            for tr in &smf.tracks {
                for ev in &tr.events {
                    match &ev.kind {
                        EventKind::Meta(MetaMsg::EndOfTrack) => {}
                        EventKind::Meta(_) => conductor.push(ev.clone()),
                        EventKind::Channel { channel, .. } => {
                            channels[(*channel as usize) & 0x0F].push(ev.clone());
                        }
                        EventKind::SysEx { .. } => other.push(ev.clone()),
                    }
                }
            }

            let mut tracks = Vec::new();
            conductor.sort_by_key(|e| e.abs_tick);
            let c_last = conductor.last().map(|e| e.abs_tick).unwrap_or(0);
            conductor.push(TrackEvent {
                abs_tick: c_last,
                kind: EventKind::Meta(MetaMsg::EndOfTrack),
            });
            tracks.push(Track { events: conductor });

            for mut ch_evs in channels {
                if !ch_evs.is_empty() {
                    ch_evs.sort_by_key(|e| e.abs_tick);
                    let last = ch_evs.last().map(|e| e.abs_tick).unwrap_or(0);
                    ch_evs.push(TrackEvent {
                        abs_tick: last,
                        kind: EventKind::Meta(MetaMsg::EndOfTrack),
                    });
                    tracks.push(Track { events: ch_evs });
                }
            }

            if !other.is_empty() {
                other.sort_by_key(|e| e.abs_tick);
                let last = other.last().map(|e| e.abs_tick).unwrap_or(0);
                other.push(TrackEvent {
                    abs_tick: last,
                    kind: EventKind::Meta(MetaMsg::EndOfTrack),
                });
                tracks.push(Track { events: other });
            }

            Ok(Smf {
                format: SmfFormat::Format1,
                division: smf.division,
                tracks,
            })
        }
        SmfFormat::Format2 => Err(SmfError::new("Conversion to Format 2 is not supported", 0)),
    }
}

pub fn rescale_ppqn(smf: &Smf, new_ppqn: u16) -> Result<Smf, SmfError> {
    if new_ppqn == 0 || new_ppqn > 0x7FFF {
        return Err(SmfError::new("Invalid target PPQN", 0));
    }
    let old_ppqn = match smf.division {
        Division::Ppqn(p) if p > 0 => p,
        _ => return Err(SmfError::new("Cannot rescale non-PPQN division", 0)),
    };
    if old_ppqn == new_ppqn {
        return Ok(smf.clone());
    }
    let mut out = smf.clone();
    out.division = Division::Ppqn(new_ppqn);
    for tr in &mut out.tracks {
        for ev in &mut tr.events {
            ev.abs_tick = (((ev.abs_tick as u128 * new_ppqn as u128) + (old_ppqn as u128 / 2))
                / old_ppqn as u128) as u64;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::{ChannelMsg, EventKind, MetaMsg, WriteOptions};
    use crate::codec::{parse_smf, write_smf};
    use crate::tempo::TempoMap;

    #[test]
    fn test_smf_roundtrip_and_tempo_map() {
        let smf = Smf {
            format: SmfFormat::Format0,
            division: Division::Ppqn(480),
            tracks: vec![Track {
                events: vec![
                    TrackEvent {
                        abs_tick: 0,
                        kind: EventKind::Meta(MetaMsg::Tempo(500_000)),
                    },
                    TrackEvent {
                        abs_tick: 0,
                        kind: EventKind::Channel {
                            channel: 0,
                            msg: ChannelMsg::NoteOn { key: 60, vel: 100 },
                        },
                    },
                    TrackEvent {
                        abs_tick: 480,
                        kind: EventKind::Channel {
                            channel: 0,
                            msg: ChannelMsg::NoteOff { key: 60, vel: 0 },
                        },
                    },
                    TrackEvent {
                        abs_tick: 480,
                        kind: EventKind::Meta(MetaMsg::EndOfTrack),
                    },
                ],
            }],
        };

        let bytes = write_smf(&smf, WriteOptions::default()).expect("write_smf");
        let parsed = parse_smf(&bytes).expect("parse_smf");
        assert_eq!(parsed, smf);

        let tmap = TempoMap::from_smf(&parsed);
        assert!((tmap.tick_to_seconds(480) - 0.5).abs() < 1e-6);
        assert_eq!(tmap.seconds_to_tick(0.5), 480);
        assert_eq!(tmap.tick_to_bar_beat_tick(480), (1, 2, 0));
    }

    #[test]
    fn test_format_convert_and_ppqn_rescale() {
        let smf = Smf {
            format: SmfFormat::Format0,
            division: Division::Ppqn(480),
            tracks: vec![Track {
                events: vec![
                    TrackEvent {
                        abs_tick: 0,
                        kind: EventKind::Meta(MetaMsg::Tempo(500_000)),
                    },
                    TrackEvent {
                        abs_tick: 0,
                        kind: EventKind::Channel {
                            channel: 0,
                            msg: ChannelMsg::NoteOn { key: 60, vel: 100 },
                        },
                    },
                    TrackEvent {
                        abs_tick: 480,
                        kind: EventKind::Channel {
                            channel: 0,
                            msg: ChannelMsg::NoteOff { key: 60, vel: 0 },
                        },
                    },
                ],
            }],
        };
        let f1 = convert_format(&smf, SmfFormat::Format1).expect("to format 1");
        assert_eq!(f1.tracks.len(), 2);
        let rescaled = rescale_ppqn(&f1, 960).expect("rescale");
        assert_eq!(rescaled.tracks[1].events[1].abs_tick, 960);
    }
}
