// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

// 1p
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootKey {
    C = 0,
    Cs = 1,
    D = 2,
    Ds = 3,
    E = 4,
    F = 5,
    Fs = 6,
    G = 7,
    Gs = 8,
    A = 9,
    As = 10,
    B = 11,
}

impl RootKey {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "c" => Some(Self::C),
            "c#" | "db" | "cs" => Some(Self::Cs),
            "d" => Some(Self::D),
            "d#" | "eb" | "ds" => Some(Self::Ds),
            "e" => Some(Self::E),
            "f" => Some(Self::F),
            "f#" | "gb" | "fs" => Some(Self::Fs),
            "g" => Some(Self::G),
            "g#" | "ab" | "gs" => Some(Self::Gs),
            "a" => Some(Self::A),
            "a#" | "bb" | "as" => Some(Self::As),
            "b" => Some(Self::B),
            _ => None,
        }
    }

    pub fn from_midi_sf(sf: i8, is_minor: bool) -> Self {
        // Circle of fifths: C=0, G=7, D=2, A=9, E=4, B=11, F#=6, C#=1; F=5, Bb=10, Eb=3, Ab=8, Db=1, Gb=6, Cb=11
        let major_pc = ((sf as i32) * 7).rem_euclid(12);
        let pc = if is_minor {
            (major_pc + 9).rem_euclid(12)
        } else {
            major_pc
        };
        match pc {
            0 => Self::C,
            1 => Self::Cs,
            2 => Self::D,
            3 => Self::Ds,
            4 => Self::E,
            5 => Self::F,
            6 => Self::Fs,
            7 => Self::G,
            8 => Self::Gs,
            9 => Self::A,
            10 => Self::As,
            _ => Self::B,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::C => "C",
            Self::Cs => "C#",
            Self::D => "D",
            Self::Ds => "Eb",
            Self::E => "E",
            Self::F => "F",
            Self::Fs => "F#",
            Self::G => "G",
            Self::Gs => "Ab",
            Self::A => "A",
            Self::As => "Bb",
            Self::B => "B",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScaleType {
    Chromatic,
    Major,
    NaturalMinor,
    HarmonicMinor,
    MelodicMinor,
    PentatonicMajor,
    PentatonicMinor,
    Blues,
    Dorian,
    Phrygian,
    Lydian,
    Mixolydian,
}

impl ScaleType {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().replace('-', "_").as_str() {
            "chromatic" => Some(Self::Chromatic),
            "major" | "ionian" => Some(Self::Major),
            "minor" | "natural_minor" | "aeolian" => Some(Self::NaturalMinor),
            "harmonic_minor" => Some(Self::HarmonicMinor),
            "melodic_minor" => Some(Self::MelodicMinor),
            "pentatonic_major" | "major_pentatonic" => Some(Self::PentatonicMajor),
            "pentatonic_minor" | "minor_pentatonic" => Some(Self::PentatonicMinor),
            "blues" => Some(Self::Blues),
            "dorian" => Some(Self::Dorian),
            "phrygian" => Some(Self::Phrygian),
            "lydian" => Some(Self::Lydian),
            "mixolydian" => Some(Self::Mixolydian),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Chromatic => "chromatic",
            Self::Major => "major",
            Self::NaturalMinor => "natural_minor",
            Self::HarmonicMinor => "harmonic_minor",
            Self::MelodicMinor => "melodic_minor",
            Self::PentatonicMajor => "pentatonic_major",
            Self::PentatonicMinor => "pentatonic_minor",
            Self::Blues => "blues",
            Self::Dorian => "dorian",
            Self::Phrygian => "phrygian",
            Self::Lydian => "lydian",
            Self::Mixolydian => "mixolydian",
        }
    }

    pub fn mask(self) -> u16 {
        // Bit `i` (0..12) = semitone offset from root
        match self {
            Self::Chromatic => 0b1111_1111_1111,
            Self::Major => 0b1010_1011_0101,
            Self::NaturalMinor => 0b0101_1010_1101,
            Self::HarmonicMinor => 0b1001_1010_1101,
            Self::MelodicMinor => 0b1010_1010_1101,
            Self::PentatonicMajor => 0b0010_1001_0101,
            Self::PentatonicMinor => 0b0100_1010_1001,
            Self::Blues => 0b0100_1110_1001,
            Self::Dorian => 0b0110_1010_1101,
            Self::Phrygian => 0b0101_1010_1011,
            Self::Lydian => 0b1010_1101_0101,
            Self::Mixolydian => 0b0110_1011_0101,
        }
    }

    pub fn contains(self, root: RootKey, midi_note: u8) -> bool {
        let rel = ((midi_note as i32) - (root as i32)).rem_euclid(12) as u16;
        (self.mask() & (1 << rel)) != 0
    }
}

#[derive(Debug, Clone)]
pub struct ValidateOptions {
    pub strict: bool,
    pub check_bum_notes: bool,
    pub key: Option<RootKey>,
    pub scale: Option<ScaleType>,
    pub min_note_ticks: u32,
    pub double_trigger_ticks: u32,
    pub min_pitch: u8,
    pub max_pitch: u8,
}

impl Default for ValidateOptions {
    fn default() -> Self {
        Self {
            strict: false,
            check_bum_notes: true,
            key: None,
            scale: None,
            min_note_ticks: 1,
            double_trigger_ticks: 8,
            min_pitch: 21,
            max_pitch: 108,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub severity: Severity,
    pub code: &'static str,
    pub track: Option<u16>,
    pub tick: Option<u64>,
    pub offset: Option<usize>,
    pub message: String,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.severity.as_str().to_uppercase(), self.code)?;
        if let Some(t) = self.track {
            write!(f, " track={}", t)?;
        }
        if let Some(tk) = self.tick {
            write!(f, " tick={}", tk)?;
        }
        if let Some(off) = self.offset {
            write!(f, " @0x{:X}", off)?;
        }
        write!(f, ": {}", self.message)
    }
}

#[derive(Debug, Clone, Default)]
pub struct MidiStats {
    pub file_size: usize,
    pub format: u16,
    pub declared_tracks: u16,
    pub parsed_tracks: u16,
    pub division_raw: u16,
    pub ppqn: Option<u16>,
    pub total_events: usize,
    pub note_on_count: usize,
    pub note_off_count: usize,
    pub stuck_note_count: usize,
    pub bum_note_count: usize,
    pub tempo_events: usize,
    pub time_sig_events: usize,
    pub key_sig_events: usize,
    pub detected_key: Option<String>,
    pub duration_ticks: u64,
}

#[derive(Debug, Clone)]
pub struct ValidationReport {
    pub valid: bool,
    pub error_count: usize,
    pub warning_count: usize,
    pub info_count: usize,
    pub stats: MidiStats,
    pub diagnostics: Vec<Diagnostic>,
}

pub fn note_name(note: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
    ];
    let pc = (note % 12) as usize;
    let octave = (note as i32 / 12) - 1;
    format!("{}{} ({})", NAMES[pc], octave, note)
}
