// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

// 1p
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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
        let major_pc = ((sf as i32) * 7).rem_euclid(12);
        let pc = if is_minor {
            (major_pc + 9).rem_euclid(12)
        } else {
            major_pc
        };
        Self::from_semitone(pc)
    }

    #[inline]
    pub const fn from_semitone(pc: i32) -> Self {
        match pc.rem_euclid(12) {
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

    #[inline]
    pub const fn semitone_offset(self) -> i32 {
        self as i32
    }

    pub const fn name(self) -> &'static str {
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

impl fmt::Display for RootKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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

    pub const fn name(self) -> &'static str {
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

    #[inline]
    pub const fn interval_mask(self) -> u16 {
        match self {
            Self::Chromatic => 0b1111_1111_1111,
            Self::Major => (1 << 0) | (1 << 2) | (1 << 4) | (1 << 5) | (1 << 7) | (1 << 9) | (1 << 11),
            Self::NaturalMinor => (1 << 0) | (1 << 2) | (1 << 3) | (1 << 5) | (1 << 7) | (1 << 8) | (1 << 10),
            Self::HarmonicMinor => (1 << 0) | (1 << 2) | (1 << 3) | (1 << 5) | (1 << 7) | (1 << 8) | (1 << 11),
            Self::MelodicMinor => (1 << 0) | (1 << 2) | (1 << 3) | (1 << 5) | (1 << 7) | (1 << 9) | (1 << 11),
            Self::PentatonicMajor => (1 << 0) | (1 << 2) | (1 << 4) | (1 << 7) | (1 << 9),
            Self::PentatonicMinor => (1 << 0) | (1 << 3) | (1 << 5) | (1 << 7) | (1 << 10),
            Self::Blues => (1 << 0) | (1 << 3) | (1 << 5) | (1 << 6) | (1 << 7) | (1 << 10),
            Self::Dorian => (1 << 0) | (1 << 2) | (1 << 3) | (1 << 5) | (1 << 7) | (1 << 9) | (1 << 10),
            Self::Phrygian => (1 << 0) | (1 << 1) | (1 << 3) | (1 << 5) | (1 << 7) | (1 << 8) | (1 << 10),
            Self::Lydian => (1 << 0) | (1 << 2) | (1 << 4) | (1 << 6) | (1 << 7) | (1 << 9) | (1 << 11),
            Self::Mixolydian => (1 << 0) | (1 << 2) | (1 << 4) | (1 << 5) | (1 << 7) | (1 << 9) | (1 << 10),
        }
    }

    #[inline]
    pub const fn contains_note(self, root: RootKey, midi_note: u8) -> bool {
        let rel = ((midi_note as i32 - root as i32).rem_euclid(12)) as u16;
        (self.interval_mask() & (1 << rel)) != 0
    }
}

impl fmt::Display for ScaleType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChordType {
    Major,
    Minor,
    Diminished,
    Augmented,
    Sus2,
    Sus4,
    Major7,
    Minor7,
    Dominant7,
    HalfDim7,
    Dim7,
}

impl ChordType {
    pub const fn intervals(self) -> &'static [i8] {
        match self {
            Self::Major => &[0, 4, 7],
            Self::Minor => &[0, 3, 7],
            Self::Diminished => &[0, 3, 6],
            Self::Augmented => &[0, 4, 8],
            Self::Sus2 => &[0, 2, 7],
            Self::Sus4 => &[0, 5, 7],
            Self::Major7 => &[0, 4, 7, 11],
            Self::Minor7 => &[0, 3, 7, 10],
            Self::Dominant7 => &[0, 4, 7, 10],
            Self::HalfDim7 => &[0, 3, 6, 10],
            Self::Dim7 => &[0, 3, 6, 9],
        }
    }

    pub fn build_notes(self, root_midi: u8) -> Vec<u8> {
        self.intervals()
            .iter()
            .filter_map(|&off| {
                let n = root_midi as i16 + off as i16;
                if (0..=127).contains(&n) {
                    Some(n as u8)
                } else {
                    None
                }
            })
            .collect()
    }
}

#[inline]
pub fn freq_to_midi_float(freq_hz: f32, a4_hz: f32) -> f32 {
    if freq_hz <= 8.0 || a4_hz <= 0.0 {
        return 0.0;
    }
    69.0 + 12.0 * (freq_hz / a4_hz).log2()
}

#[inline]
pub fn midi_to_freq_hz(note: u8, a4_hz: f32) -> f32 {
    a4_hz * 2.0_f32.powf((note as f32 - 69.0) / 12.0)
}

#[inline]
pub fn quantize_note_to_scale(note: u8, root: RootKey, scale: ScaleType) -> u8 {
    let clamped = note.min(127);
    if scale == ScaleType::Chromatic || scale.contains_note(root, clamped) {
        return clamped;
    }
    let mut best = clamped;
    let mut best_dist = i16::MAX;
    for delta in 1i16..=6 {
        for cand in [clamped as i16 - delta, clamped as i16 + delta] {
            if (0..=127).contains(&cand) && scale.contains_note(root, cand as u8) {
                let dist = (cand - clamped as i16).abs();
                if dist < best_dist {
                    best_dist = dist;
                    best = cand as u8;
                }
            }
        }
        if best_dist < i16::MAX {
            break;
        }
    }
    best
}

#[inline]
pub fn quantize_pitch(
    raw_midi_float: f32,
    transpose_semitones: i32,
    root: RootKey,
    scale: ScaleType,
    min_note: u8,
    max_note: u8,
) -> Option<(u8, f32)> {
    let shifted = raw_midi_float + transpose_semitones as f32;
    if !(12.0..=120.0).contains(&shifted) {
        return None;
    }

    let mask = scale.interval_mask();
    let root_semi = root.semitone_offset();
    let center = shifted.round() as i32;

    let mut best_note = None;
    let mut best_dist = f32::MAX;

    for offset in -6..=6 {
        let cand = center + offset;
        if cand < min_note as i32 || cand > max_note as i32 {
            continue;
        }
        let rel = (cand - root_semi).rem_euclid(12);
        if (mask & (1 << rel)) != 0 {
            let dist = (shifted - cand as f32).abs();
            if dist < best_dist {
                best_dist = dist;
                best_note = Some(cand as u8);
            }
        }
    }

    best_note.map(|n| (n, (shifted - n as f32) * 100.0))
}

pub fn note_name(midi: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
    ];
    let pc = (midi % 12) as usize;
    let octave = (midi / 12) as i32 - 1;
    format!("{}{}", NAMES[pc], octave)
}

pub fn parse_note_name(s: &str) -> Option<u8> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(num) = trimmed.parse::<u8>() {
        return (num <= 127).then_some(num);
    }
    let bytes = trimmed.as_bytes();
    let split_idx = if bytes.len() >= 2 && (bytes[1] == b'#' || bytes[1] == b'b' || bytes[1] == b'B') {
        2
    } else {
        1
    };
    let (pitch_str, oct_str) = trimmed.split_at(split_idx);
    let root = RootKey::parse(pitch_str)?;
    let octave: i32 = oct_str.parse().ok()?;
    let midi = (octave + 1) * 12 + root.semitone_offset();
    (0..=127).contains(&midi).then_some(midi as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_note_name_roundtrip() {
        assert_eq!(note_name(60), "C4");
        assert_eq!(note_name(69), "A4");
        assert_eq!(parse_note_name("C4"), Some(60));
        assert_eq!(parse_note_name("A#3"), Some(58));
        assert_eq!(parse_note_name("Bb3"), Some(58));
        assert_eq!(parse_note_name("127"), Some(127));
        assert_eq!(parse_note_name("128"), None);
    }

    #[test]
    fn test_quantize_note_to_scale() {
        assert_eq!(
            quantize_note_to_scale(61, RootKey::C, ScaleType::Major),
            60
        );
        assert_eq!(
            quantize_note_to_scale(64, RootKey::C, ScaleType::Major),
            64
        );
    }

    #[test]
    fn test_chord_build() {
        assert_eq!(ChordType::Major.build_notes(60), vec![60, 64, 67]);
        assert_eq!(ChordType::Minor7.build_notes(69), vec![69, 72, 76, 79]);
    }
}
