// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

// 1p
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmfFormat {
    Format0 = 0,
    Format1 = 1,
    Format2 = 2,
}

impl SmfFormat {
    pub fn from_u16(v: u16) -> Option<Self> {
        match v {
            0 => Some(Self::Format0),
            1 => Some(Self::Format1),
            2 => Some(Self::Format2),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Division {
    Ppqn(u16),
    Smpte { fps: i8, ticks_per_frame: u8 },
}

impl Division {
    pub fn from_raw(raw: u16) -> Self {
        if (raw & 0x8000) == 0 {
            Self::Ppqn(raw)
        } else {
            let hi = ((raw >> 8) as u8) as i8;
            let lo = (raw & 0xFF) as u8;
            Self::Smpte {
                fps: hi,
                ticks_per_frame: lo,
            }
        }
    }

    pub fn to_raw(self) -> u16 {
        match self {
            Self::Ppqn(p) => p & 0x7FFF,
            Self::Smpte {
                fps,
                ticks_per_frame,
            } => (((fps as u8) as u16) << 8) | (ticks_per_frame as u16),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChannelMsg {
    NoteOff { key: u8, vel: u8 },
    NoteOn { key: u8, vel: u8 },
    PolyAftertouch { key: u8, pressure: u8 },
    ControlChange { controller: u8, value: u8 },
    ProgramChange { program: u8 },
    ChannelAftertouch { pressure: u8 },
    PitchBend { value: u16 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetaMsg {
    SequenceNumber(u16),
    Text(u8, Vec<u8>),
    ChannelPrefix(u8),
    MidiPort(u8),
    EndOfTrack,
    Tempo(u32),
    SmpteOffset([u8; 5]),
    TimeSignature {
        numerator: u8,
        denominator_pow2: u8,
        clocks_per_click: u8,
        thirty_seconds: u8,
    },
    KeySignature {
        sf: i8,
        is_minor: bool,
    },
    SequencerSpecific(Vec<u8>),
    Unknown {
        meta_type: u8,
        data: Vec<u8>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventKind {
    Channel { channel: u8, msg: ChannelMsg },
    Meta(MetaMsg),
    SysEx { is_escape: bool, data: Vec<u8> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackEvent {
    pub abs_tick: u64,
    pub kind: EventKind,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Track {
    pub events: Vec<TrackEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Smf {
    pub format: SmfFormat,
    pub division: Division,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ParseOptions {
    pub tolerant: bool,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ParseStats {
    pub clamped_data_bytes: usize,
    pub recovered_truncated_tracks: usize,
    pub inserted_end_of_track: usize,
    pub skipped_trailing_bytes: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct WriteOptions {
    pub running_status: bool,
    pub ensure_end_of_track: bool,
}

impl Default for WriteOptions {
    fn default() -> Self {
        Self {
            running_status: true,
            ensure_end_of_track: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmfError {
    pub message: String,
    pub offset: usize,
}

impl SmfError {
    pub fn new(message: impl Into<String>, offset: usize) -> Self {
        Self {
            message: message.into(),
            offset,
        }
    }
}

impl fmt::Display for SmfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (offset 0x{:X})", self.message, self.offset)
    }
}

impl std::error::Error for SmfError {}
