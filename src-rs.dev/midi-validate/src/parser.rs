// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

// 1p
// (std only)

// 2p
use crate::types::{Diagnostic, RootKey, ScaleType, Severity};

#[derive(Debug, Clone)]
pub enum ParsedEventKind {
    NoteOn { channel: u8, note: u8, velocity: u8 },
    NoteOff { channel: u8, note: u8, velocity: u8 },
    ControlChange { channel: u8, controller: u8, value: u8 },
    ChannelVoice { status: u8 },
    SysEx,
    MetaTempo { micros_per_quarter: u32 },
    MetaTimeSig { num: u8, den_pow: u8, clocks: u8, thirty_seconds: u8 },
    MetaKeySig { root: RootKey, scale: ScaleType },
    MetaEndOfTrack,
    MetaOther { meta_type: u8 },
}

#[derive(Debug, Clone)]
pub struct ParsedEvent {
    pub tick: u64,
    pub offset: usize,
    pub kind: ParsedEventKind,
}

#[derive(Debug, Clone)]
pub struct ParsedTrack {
    pub index: u16,
    pub events: Vec<ParsedEvent>,
    pub has_eot: bool,
    pub total_ticks: u64,
}

#[derive(Debug, Clone)]
pub struct ParsedMidi {
    pub format: u16,
    pub declared_tracks: u16,
    pub division_raw: u16,
    pub ppqn: Option<u16>,
    pub tracks: Vec<ParsedTrack>,
}

fn push_err(diags: &mut Vec<Diagnostic>, code: &'static str, track: Option<u16>, tick: Option<u64>, offset: Option<usize>, msg: impl Into<String>) {
    diags.push(Diagnostic {
        severity: Severity::Error,
        code,
        track,
        tick,
        offset,
        message: msg.into(),
    });
}

fn push_warn(diags: &mut Vec<Diagnostic>, code: &'static str, track: Option<u16>, tick: Option<u64>, offset: Option<usize>, msg: impl Into<String>) {
    diags.push(Diagnostic {
        severity: Severity::Warning,
        code,
        track,
        tick,
        offset,
        message: msg.into(),
    });
}

fn read_u16_be(data: &[u8], pos: usize) -> Option<u16> {
    let b0 = *data.get(pos)?;
    let b1 = *data.get(pos + 1)?;
    Some(u16::from_be_bytes([b0, b1]))
}

fn read_u32_be(data: &[u8], pos: usize) -> Option<u32> {
    let b0 = *data.get(pos)?;
    let b1 = *data.get(pos + 1)?;
    let b2 = *data.get(pos + 2)?;
    let b3 = *data.get(pos + 3)?;
    Some(u32::from_be_bytes([b0, b1, b2, b3]))
}

fn read_vlq(data: &[u8], pos: &mut usize) -> Result<u32, &'static str> {
    let mut val: u32 = 0;
    for i in 0..4 {
        let byte = *data.get(*pos).ok_or("unexpected EOF inside VLQ")?;
        *pos += 1;
        val = (val << 7) | u32::from(byte & 0x7F);
        if (byte & 0x80) == 0 {
            if i > 0 && val == 0 {
                return Err("overlong VLQ encoding");
            }
            return Ok(val);
        }
    }
    Err("VLQ exceeds 4 bytes")
}

fn validate_header(data: &[u8], diags: &mut Vec<Diagnostic>) -> Option<(u16, u16, u16, usize)> {
    if data.len() < 14 {
        push_err(diags, "E_FILE_TOO_SMALL", None, None, Some(0), format!("File is {} bytes; minimum SMF header is 14 bytes", data.len()));
        return None;
    }
    if &data[0..4] != b"MThd" {
        push_err(diags, "E_HEADER_MAGIC", None, None, Some(0), "Missing 'MThd' header chunk magic");
        return None;
    }
    let hdr_len = read_u32_be(data, 4).unwrap_or(0) as usize;
    if hdr_len < 6 {
        push_err(diags, "E_HEADER_LENGTH", None, None, Some(4), format!("Header length {} < 6", hdr_len));
        return None;
    }
    if hdr_len > 6 {
        push_warn(diags, "W_HEADER_NONSTANDARD_LEN", None, None, Some(4), format!("Non-standard MThd length {} (expected 6)", hdr_len));
    }
    let body_end = 8usize.saturating_add(hdr_len);
    if data.len() < body_end {
        push_err(diags, "E_HEADER_TRUNCATED", None, None, Some(8), "MThd header body is truncated");
        return None;
    }
    let format = read_u16_be(data, 8).unwrap_or(u16::MAX);
    let ntrks = read_u16_be(data, 10).unwrap_or(0);
    let division = read_u16_be(data, 12).unwrap_or(0);
    if format > 2 {
        push_err(diags, "E_HEADER_FORMAT", None, None, Some(8), format!("Invalid SMF format {} (must be 0, 1, or 2)", format));
    } else if format == 2 {
        push_warn(diags, "W_FORMAT_2", None, None, Some(8), "SMF Format 2 (multi-sequence) has limited DAW support");
    }
    if ntrks == 0 {
        push_err(diags, "E_HEADER_NO_TRACKS", None, None, Some(10), "Header declares 0 tracks");
    }
    if division == 0 {
        push_err(diags, "E_HEADER_DIVISION_ZERO", None, None, Some(12), "Header time division is 0");
    } else if (division & 0x8000) != 0 {
        let fps = -((division >> 8) as i8);
        let tpf = division & 0x00FF;
        if !matches!(fps, 24 | 25 | 29 | 30) || tpf == 0 {
            push_err(diags, "E_HEADER_SMPTE", None, None, Some(12), format!("Invalid SMPTE division (fps={}, ticks/frame={})", fps, tpf));
        }
    }
    Some((format, ntrks, division, body_end))
}

fn parse_meta_event(
    chunk: &[u8],
    pos: &mut usize,
    track_idx: u16,
    tick: u64,
    ev_off: usize,
    diags: &mut Vec<Diagnostic>,
) -> Result<ParsedEventKind, ()> {
    let meta_type = match chunk.get(*pos) {
        Some(&b) => { *pos += 1; b }
        None => {
            push_err(diags, "E_META_TRUNCATED", Some(track_idx), Some(tick), Some(ev_off), "Truncated meta event type");
            return Err(());
        }
    };
    let len = match read_vlq(chunk, pos) {
        Ok(l) => l as usize,
        Err(msg) => {
            push_err(diags, "E_META_VLQ", Some(track_idx), Some(tick), Some(*pos), format!("Invalid meta event length VLQ: {}", msg));
            return Err(());
        }
    };
    let end = pos.saturating_add(len);
    if end > chunk.len() {
        push_err(diags, "E_META_TRUNCATED", Some(track_idx), Some(tick), Some(ev_off), format!("Meta event 0x{:02X} length {} exceeds track bounds", meta_type, len));
        return Err(());
    }
    let payload = &chunk[*pos..end];
    *pos = end;
    let kind = decode_meta_payload(meta_type, payload, track_idx, tick, ev_off, diags);
    Ok(kind)
}

fn decode_meta_payload(
    meta_type: u8,
    payload: &[u8],
    track_idx: u16,
    tick: u64,
    ev_off: usize,
    diags: &mut Vec<Diagnostic>,
) -> ParsedEventKind {
    match meta_type {
        0x2F => {
            if !payload.is_empty() {
                push_err(diags, "E_EOT_NONEMPTY", Some(track_idx), Some(tick), Some(ev_off), "End of Track meta event (FF 2F) must have length 0");
            }
            ParsedEventKind::MetaEndOfTrack
        }
        0x51 => {
            if payload.len() != 3 {
                push_err(diags, "E_TEMPO_LEN", Some(track_idx), Some(tick), Some(ev_off), format!("Set Tempo (FF 51) must be 3 bytes, got {}", payload.len()));
                return ParsedEventKind::MetaOther { meta_type };
            }
            let us = (u32::from(payload[0]) << 16) | (u32::from(payload[1]) << 8) | u32::from(payload[2]);
            if us == 0 {
                push_err(diags, "E_TEMPO_ZERO", Some(track_idx), Some(tick), Some(ev_off), "Set Tempo (FF 51) has 0 microseconds/quarter");
            }
            ParsedEventKind::MetaTempo { micros_per_quarter: us }
        }
        0x58 => {
            if payload.len() != 4 {
                push_err(diags, "E_TIMESIG_LEN", Some(track_idx), Some(tick), Some(ev_off), format!("Time Signature (FF 58) must be 4 bytes, got {}", payload.len()));
                return ParsedEventKind::MetaOther { meta_type };
            }
            if payload[0] == 0 || payload[1] > 7 || payload[2] == 0 || payload[3] == 0 {
                push_warn(diags, "W_TIMESIG_SUSPECT", Some(track_idx), Some(tick), Some(ev_off), format!("Unusual Time Signature bytes: {:02X?}", payload));
            }
            ParsedEventKind::MetaTimeSig { num: payload[0], den_pow: payload[1], clocks: payload[2], thirty_seconds: payload[3] }
        }
        0x59 => {
            if payload.len() != 2 {
                push_err(diags, "E_KEYSIG_LEN", Some(track_idx), Some(tick), Some(ev_off), format!("Key Signature (FF 59) must be 2 bytes, got {}", payload.len()));
                return ParsedEventKind::MetaOther { meta_type };
            }
            let sf = payload[0] as i8;
            let mi = payload[1];
            if !(-7..=7).contains(&sf) || mi > 1 {
                push_err(diags, "E_KEYSIG_RANGE", Some(track_idx), Some(tick), Some(ev_off), format!("Invalid Key Signature (sf={}, mi={})", sf, mi));
                return ParsedEventKind::MetaOther { meta_type };
            }
            let is_minor = mi == 1;
            let root = RootKey::from_midi_sf(sf, is_minor);
            let scale = if is_minor { ScaleType::NaturalMinor } else { ScaleType::Major };
            ParsedEventKind::MetaKeySig { root, scale }
        }
        _ => ParsedEventKind::MetaOther { meta_type },
    }
}

fn read_data_bytes(chunk: &[u8], pos: &mut usize, count: usize, track_idx: u16, tick: u64, ev_off: usize, diags: &mut Vec<Diagnostic>) -> Result<[u8; 2], ()> {
    let mut out = [0u8; 2];
    for slot in out.iter_mut().take(count) {
        let Some(&b) = chunk.get(*pos) else {
            push_err(diags, "E_EVENT_TRUNCATED", Some(track_idx), Some(tick), Some(ev_off), "Truncated MIDI channel event data");
            return Err(());
        };
        if (b & 0x80) != 0 {
            push_err(diags, "E_DATA_HIGH_BIT", Some(track_idx), Some(tick), Some(*pos), format!("MIDI data byte 0x{:02X} has high bit set", b));
            return Err(());
        }
        *slot = b;
        *pos += 1;
    }
    Ok(out)
}

fn parse_channel_event(
    status: u8,
    chunk: &[u8],
    pos: &mut usize,
    track_idx: u16,
    tick: u64,
    ev_off: usize,
    diags: &mut Vec<Diagnostic>,
) -> Result<ParsedEventKind, ()> {
    let msg_type = status & 0xF0;
    let channel = status & 0x0F;
    let data_count = match msg_type {
        0xC0 | 0xD0 => 1,
        0x80 | 0x90 | 0xA0 | 0xB0 | 0xE0 => 2,
        _ => return Err(()),
    };
    let bytes = read_data_bytes(chunk, pos, data_count, track_idx, tick, ev_off, diags)?;
    let kind = match msg_type {
        0x80 => ParsedEventKind::NoteOff { channel, note: bytes[0], velocity: bytes[1] },
        0x90 => {
            if bytes[1] == 0 {
                ParsedEventKind::NoteOff { channel, note: bytes[0], velocity: 0 }
            } else {
                ParsedEventKind::NoteOn { channel, note: bytes[0], velocity: bytes[1] }
            }
        }
        0xB0 => ParsedEventKind::ControlChange { channel, controller: bytes[0], value: bytes[1] },
        _ => ParsedEventKind::ChannelVoice { status },
    };
    Ok(kind)
}

fn parse_track_body(chunk: &[u8], base_off: usize, track_idx: u16, diags: &mut Vec<Diagnostic>) -> ParsedTrack {
    let mut pos = 0usize;
    let mut tick = 0u64;
    let mut running_status: Option<u8> = None;
    let mut events = Vec::new();
    let mut has_eot = false;

    while pos < chunk.len() {
        let delta = match read_vlq(chunk, &mut pos) {
            Ok(d) => d,
            Err(msg) => {
                push_err(diags, "E_DELTA_VLQ", Some(track_idx), Some(tick), Some(base_off + pos), format!("Invalid delta-time VLQ: {}", msg));
                break;
            }
        };
        tick = tick.saturating_add(u64::from(delta));
        let ev_off = base_off + pos;
        let Some(&peek) = chunk.get(pos) else {
            push_err(diags, "E_TRACK_TRUNCATED", Some(track_idx), Some(tick), Some(ev_off), "Unexpected EOF after delta-time");
            break;
        };
        let status = if (peek & 0x80) != 0 {
            pos += 1;
            if peek < 0xF0 {
                running_status = Some(peek);
            } else {
                running_status = None;
            }
            peek
        } else {
            match running_status {
                Some(rs) => rs,
                None => {
                    push_err(diags, "E_RUNNING_STATUS", Some(track_idx), Some(tick), Some(ev_off), format!("Data byte 0x{:02X} without active running status", peek));
                    break;
                }
            }
        };
        let kind = if status == 0xFF {
            match parse_meta_event(chunk, &mut pos, track_idx, tick, ev_off, diags) {
                Ok(k) => k,
                Err(()) => break,
            }
        } else if status == 0xF0 || status == 0xF7 {
            let len = match read_vlq(chunk, &mut pos) {
                Ok(l) => l as usize,
                Err(msg) => {
                    push_err(diags, "E_SYSEX_VLQ", Some(track_idx), Some(tick), Some(base_off + pos), format!("Invalid SysEx length VLQ: {}", msg));
                    break;
                }
            };
            let end = pos.saturating_add(len);
            if end > chunk.len() {
                push_err(diags, "E_SYSEX_TRUNCATED", Some(track_idx), Some(tick), Some(ev_off), "SysEx payload exceeds track bounds");
                break;
            }
            pos = end;
            ParsedEventKind::SysEx
        } else if status >= 0xF0 {
            push_err(diags, "E_ILLEGAL_STATUS", Some(track_idx), Some(tick), Some(ev_off), format!("Illegal system status byte 0x{:02X} in SMF track", status));
            break;
        } else {
            match parse_channel_event(status, chunk, &mut pos, track_idx, tick, ev_off, diags) {
                Ok(k) => k,
                Err(()) => break,
            }
        };

        let is_eot = matches!(kind, ParsedEventKind::MetaEndOfTrack);
        events.push(ParsedEvent { tick, offset: ev_off, kind });
        if is_eot {
            has_eot = true;
            if pos < chunk.len() {
                push_warn(diags, "W_DATA_AFTER_EOT", Some(track_idx), Some(tick), Some(base_off + pos), format!("{} trailing bytes inside track after End of Track", chunk.len() - pos));
            }
            break;
        }
    }
    if !has_eot {
        push_err(diags, "E_MISSING_EOT", Some(track_idx), Some(tick), Some(base_off + pos), "Track is missing End of Track (FF 2F 00) meta event");
    }
    ParsedTrack { index: track_idx, events, has_eot, total_ticks: tick }
}

pub fn parse_smf(data: &[u8], diags: &mut Vec<Diagnostic>) -> Option<ParsedMidi> {
    let (format, declared_tracks, division_raw, mut pos) = validate_header(data, diags)?;
    let ppqn = if (division_raw & 0x8000) == 0 && division_raw > 0 {
        Some(division_raw)
    } else {
        None
    };

    let mut tracks = Vec::with_capacity(declared_tracks as usize);
    let mut track_idx: u16 = 0;

    while pos < data.len() && track_idx < declared_tracks {
        if pos + 8 > data.len() {
            push_err(diags, "E_CHUNK_HEADER_TRUNCATED", Some(track_idx), None, Some(pos), "Truncated chunk header");
            break;
        }
        let magic = &data[pos..pos + 4];
        let chunk_len = read_u32_be(data, pos + 4).unwrap_or(0) as usize;
        let body_start = pos + 8;
        let body_end = body_start.saturating_add(chunk_len);
        if body_end > data.len() {
            push_err(diags, "E_CHUNK_TRUNCATED", Some(track_idx), None, Some(pos), format!("Chunk declares {} bytes but only {} remain", chunk_len, data.len() - body_start));
            break;
        }
        if magic == b"MTrk" {
            tracks.push(parse_track_body(&data[body_start..body_end], body_start, track_idx, diags));
            track_idx += 1;
        } else {
            push_warn(diags, "W_UNKNOWN_CHUNK", None, None, Some(pos), format!("Skipping non-MTrk chunk '{:?}' ({} bytes)", magic, chunk_len));
        }
        pos = body_end;
    }

    if tracks.len() != declared_tracks as usize {
        push_err(diags, "E_TRACK_COUNT_MISMATCH", None, None, Some(pos), format!("Header declares {} tracks, but parsed {}", declared_tracks, tracks.len()));
    }
    if pos < data.len() {
        push_warn(diags, "W_TRAILING_BYTES", None, None, Some(pos), format!("{} trailing bytes after last declared track", data.len() - pos));
    }
    Some(ParsedMidi { format, declared_tracks, division_raw, ppqn, tracks })
}
