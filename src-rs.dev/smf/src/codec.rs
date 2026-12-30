// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

// 2p
use crate::ast::{
    ChannelMsg, Division, EventKind, MetaMsg, ParseOptions, ParseStats, Smf, SmfError, SmfFormat,
    Track, TrackEvent, WriteOptions,
};

pub fn parse_smf(data: &[u8]) -> Result<Smf, SmfError> {
    parse_smf_with_options(data, ParseOptions { tolerant: false }).map(|(s, _)| s)
}

pub fn parse_smf_with_options(
    data: &[u8],
    opts: ParseOptions,
) -> Result<(Smf, ParseStats), SmfError> {
    if data.len() < 14 || &data[0..4] != b"MThd" {
        return Err(SmfError::new("Missing or truncated MThd header", 0));
    }
    let hdr_len = u32::from_be_bytes([data[4], data[5], data[6], data[7]]) as usize;
    if hdr_len < 6 || data.len() < 8 + hdr_len {
        return Err(SmfError::new("Invalid MThd header length", 4));
    }
    let fmt_raw = u16::from_be_bytes([data[8], data[9]]);
    let format = SmfFormat::from_u16(fmt_raw)
        .ok_or_else(|| SmfError::new(format!("Unsupported SMF format {fmt_raw}"), 8))?;
    let declared_tracks = u16::from_be_bytes([data[10], data[11]]) as usize;
    let div_raw = u16::from_be_bytes([data[12], data[13]]);
    let division = Division::from_raw(div_raw);

    let mut pos = 8 + hdr_len;
    let mut tracks = Vec::with_capacity(declared_tracks);
    let mut stats = ParseStats::default();

    while pos + 8 <= data.len() {
        let tag = &data[pos..pos + 4];
        let len = u32::from_be_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]])
            as usize;
        pos += 8;
        let end = pos.saturating_add(len);
        let actual_end = if end > data.len() {
            if !opts.tolerant {
                return Err(SmfError::new("Truncated chunk body", pos));
            }
            stats.recovered_truncated_tracks += 1;
            data.len()
        } else {
            end
        };
        if tag == b"MTrk" {
            let track = parse_track(&data[pos..actual_end], pos, opts, &mut stats)?;
            tracks.push(track);
        }
        pos = actual_end;
    }

    if pos < data.len() {
        if !opts.tolerant {
            return Err(SmfError::new("Trailing bytes after tracks", pos));
        }
        stats.skipped_trailing_bytes = data.len() - pos;
    }

    Ok((
        Smf {
            format,
            division,
            tracks,
        },
        stats,
    ))
}

fn parse_track(
    chunk: &[u8],
    base_off: usize,
    opts: ParseOptions,
    stats: &mut ParseStats,
) -> Result<Track, SmfError> {
    let mut pos = 0usize;
    let mut abs_tick = 0u64;
    let mut running_status: Option<u8> = None;
    let mut events = Vec::new();
    let mut saw_eot = false;

    while pos < chunk.len() {
        let delta = match read_vlq(chunk, &mut pos) {
            Ok(v) => v,
            Err(e) if opts.tolerant => {
                let _ = e;
                break;
            }
            Err(e) => return Err(SmfError::new(e.message, base_off + e.offset)),
        };
        abs_tick = abs_tick.saturating_add(delta as u64);
        if pos >= chunk.len() {
            break;
        }
        let b = chunk[pos];
        if b == 0xFF {
            pos += 1;
            running_status = None;
            match parse_meta(chunk, &mut pos) {
                Ok(meta) => {
                    if matches!(meta, MetaMsg::EndOfTrack) {
                        saw_eot = true;
                    }
                    events.push(TrackEvent {
                        abs_tick,
                        kind: EventKind::Meta(meta),
                    });
                    if saw_eot {
                        break;
                    }
                }
                Err(_) if opts.tolerant => break,
                Err(e) => return Err(SmfError::new(e.message, base_off + e.offset)),
            }
        } else if b == 0xF0 || b == 0xF7 {
            pos += 1;
            running_status = None;
            let len = match read_vlq(chunk, &mut pos) {
                Ok(v) => v as usize,
                Err(_) if opts.tolerant => break,
                Err(e) => return Err(SmfError::new(e.message, base_off + e.offset)),
            };
            let end = pos.saturating_add(len).min(chunk.len());
            if end < pos + len && !opts.tolerant {
                return Err(SmfError::new("Truncated SysEx event", base_off + pos));
            }
            events.push(TrackEvent {
                abs_tick,
                kind: EventKind::SysEx {
                    is_escape: b == 0xF7,
                    data: chunk[pos..end].to_vec(),
                },
            });
            pos = end;
        } else {
            let status = if (b & 0x80) != 0 {
                pos += 1;
                running_status = Some(b);
                b
            } else if let Some(rs) = running_status {
                rs
            } else if opts.tolerant {
                pos += 1;
                continue;
            } else {
                return Err(SmfError::new("Data byte without running status", base_off + pos));
            };
            match parse_channel(status, chunk, &mut pos, opts, stats) {
                Ok((channel, msg)) => events.push(TrackEvent {
                    abs_tick,
                    kind: EventKind::Channel { channel, msg },
                }),
                Err(_) if opts.tolerant => break,
                Err(e) => return Err(SmfError::new(e.message, base_off + e.offset)),
            }
        }
    }

    if !saw_eot && opts.tolerant {
        stats.inserted_end_of_track += 1;
        events.push(TrackEvent {
            abs_tick,
            kind: EventKind::Meta(MetaMsg::EndOfTrack),
        });
    }

    Ok(Track { events })
}

fn parse_meta(chunk: &[u8], pos: &mut usize) -> Result<MetaMsg, SmfError> {
    if *pos >= chunk.len() {
        return Err(SmfError::new("Truncated meta type", *pos));
    }
    let meta_type = chunk[*pos];
    *pos += 1;
    let len = read_vlq(chunk, pos)? as usize;
    if *pos + len > chunk.len() {
        return Err(SmfError::new("Truncated meta payload", *pos));
    }
    let payload = &chunk[*pos..*pos + len];
    *pos += len;

    let msg = match meta_type {
        0x00 if len == 2 => MetaMsg::SequenceNumber(u16::from_be_bytes([payload[0], payload[1]])),
        0x01..=0x07 => MetaMsg::Text(meta_type, payload.to_vec()),
        0x20 if len == 1 => MetaMsg::ChannelPrefix(payload[0]),
        0x21 if len == 1 => MetaMsg::MidiPort(payload[0]),
        0x2F => MetaMsg::EndOfTrack,
        0x51 if len == 3 => {
            MetaMsg::Tempo(((payload[0] as u32) << 16) | ((payload[1] as u32) << 8) | (payload[2] as u32))
        }
        0x54 if len == 5 => {
            MetaMsg::SmpteOffset([payload[0], payload[1], payload[2], payload[3], payload[4]])
        }
        0x58 if len == 4 => MetaMsg::TimeSignature {
            numerator: payload[0],
            denominator_pow2: payload[1],
            clocks_per_click: payload[2],
            thirty_seconds: payload[3],
        },
        0x59 if len == 2 => MetaMsg::KeySignature {
            sf: payload[0] as i8,
            is_minor: payload[1] != 0,
        },
        0x7F => MetaMsg::SequencerSpecific(payload.to_vec()),
        _ => MetaMsg::Unknown {
            meta_type,
            data: payload.to_vec(),
        },
    };
    Ok(msg)
}

fn read_data_byte(
    chunk: &[u8],
    pos: &mut usize,
    opts: ParseOptions,
    stats: &mut ParseStats,
) -> Result<u8, SmfError> {
    if *pos >= chunk.len() {
        return Err(SmfError::new("Truncated channel data byte", *pos));
    }
    let raw = chunk[*pos];
    *pos += 1;
    if raw > 0x7F {
        if !opts.tolerant {
            return Err(SmfError::new("Channel data byte > 0x7F", *pos - 1));
        }
        stats.clamped_data_bytes += 1;
        Ok(raw & 0x7F)
    } else {
        Ok(raw)
    }
}

fn parse_channel(
    status: u8,
    chunk: &[u8],
    pos: &mut usize,
    opts: ParseOptions,
    stats: &mut ParseStats,
) -> Result<(u8, ChannelMsg), SmfError> {
    let kind = status & 0xF0;
    let ch = status & 0x0F;
    let d1 = read_data_byte(chunk, pos, opts, stats)?;
    let msg = match kind {
        0x80 => ChannelMsg::NoteOff {
            key: d1,
            vel: read_data_byte(chunk, pos, opts, stats)?,
        },
        0x90 => ChannelMsg::NoteOn {
            key: d1,
            vel: read_data_byte(chunk, pos, opts, stats)?,
        },
        0xA0 => ChannelMsg::PolyAftertouch {
            key: d1,
            pressure: read_data_byte(chunk, pos, opts, stats)?,
        },
        0xB0 => ChannelMsg::ControlChange {
            controller: d1,
            value: read_data_byte(chunk, pos, opts, stats)?,
        },
        0xC0 => ChannelMsg::ProgramChange { program: d1 },
        0xD0 => ChannelMsg::ChannelAftertouch { pressure: d1 },
        0xE0 => {
            let d2 = read_data_byte(chunk, pos, opts, stats)?;
            ChannelMsg::PitchBend {
                value: ((d2 as u16) << 7) | (d1 as u16),
            }
        }
        _ => return Err(SmfError::new("Unsupported status byte", *pos)),
    };
    Ok((ch, msg))
}

pub fn write_smf(smf: &Smf, opts: WriteOptions) -> Result<Vec<u8>, SmfError> {
    let mut out = Vec::new();
    out.extend_from_slice(b"MThd");
    out.extend_from_slice(&6u32.to_be_bytes());
    out.extend_from_slice(&(smf.format as u16).to_be_bytes());
    out.extend_from_slice(&(smf.tracks.len() as u16).to_be_bytes());
    out.extend_from_slice(&smf.division.to_raw().to_be_bytes());

    for track in &smf.tracks {
        let body = encode_track(track, opts);
        out.extend_from_slice(b"MTrk");
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        out.extend_from_slice(&body);
    }
    Ok(out)
}

fn encode_track(track: &Track, opts: WriteOptions) -> Vec<u8> {
    let mut body = Vec::new();
    let mut prev_tick = 0u64;
    let mut running_status: Option<u8> = None;
    let mut saw_eot = false;

    for ev in &track.events {
        let delta = ev.abs_tick.saturating_sub(prev_tick) as u32;
        prev_tick = ev.abs_tick;
        write_vlq(delta, &mut body);

        match &ev.kind {
            EventKind::Channel { channel, msg } => {
                encode_channel(*channel, msg, opts.running_status, &mut running_status, &mut body);
            }
            EventKind::Meta(meta) => {
                running_status = None;
                if matches!(meta, MetaMsg::EndOfTrack) {
                    saw_eot = true;
                }
                encode_meta(meta, &mut body);
            }
            EventKind::SysEx { is_escape, data } => {
                running_status = None;
                body.push(if *is_escape { 0xF7 } else { 0xF0 });
                write_vlq(data.len() as u32, &mut body);
                body.extend_from_slice(data);
            }
        }
    }

    if opts.ensure_end_of_track && !saw_eot {
        write_vlq(0, &mut body);
        body.extend_from_slice(&[0xFF, 0x2F, 0x00]);
    }
    body
}

fn encode_channel(
    ch: u8,
    msg: &ChannelMsg,
    use_rs: bool,
    running_status: &mut Option<u8>,
    out: &mut Vec<u8>,
) {
    let c = ch & 0x0F;
    let (status, d1, d2) = match *msg {
        ChannelMsg::NoteOff { key, vel } => (0x80 | c, key & 0x7F, Some(vel & 0x7F)),
        ChannelMsg::NoteOn { key, vel } => (0x90 | c, key & 0x7F, Some(vel & 0x7F)),
        ChannelMsg::PolyAftertouch { key, pressure } => (0xA0 | c, key & 0x7F, Some(pressure & 0x7F)),
        ChannelMsg::ControlChange { controller, value } => {
            (0xB0 | c, controller & 0x7F, Some(value & 0x7F))
        }
        ChannelMsg::ProgramChange { program } => (0xC0 | c, program & 0x7F, None),
        ChannelMsg::ChannelAftertouch { pressure } => (0xD0 | c, pressure & 0x7F, None),
        ChannelMsg::PitchBend { value } => {
            let v = value.min(16383);
            (0xE0 | c, (v & 0x7F) as u8, Some(((v >> 7) & 0x7F) as u8))
        }
    };
    if !use_rs || *running_status != Some(status) {
        out.push(status);
        *running_status = Some(status);
    }
    out.push(d1);
    if let Some(b2) = d2 {
        out.push(b2);
    }
}

fn encode_meta(meta: &MetaMsg, out: &mut Vec<u8>) {
    out.push(0xFF);
    match meta {
        MetaMsg::SequenceNumber(n) => {
            out.extend_from_slice(&[0x00, 0x02]);
            out.extend_from_slice(&n.to_be_bytes());
        }
        MetaMsg::Text(t, data) => {
            out.push(*t);
            write_vlq(data.len() as u32, out);
            out.extend_from_slice(data);
        }
        MetaMsg::ChannelPrefix(ch) => out.extend_from_slice(&[0x20, 0x01, *ch]),
        MetaMsg::MidiPort(p) => out.extend_from_slice(&[0x21, 0x01, *p]),
        MetaMsg::EndOfTrack => out.extend_from_slice(&[0x2F, 0x00]),
        MetaMsg::Tempo(us) => {
            out.extend_from_slice(&[
                0x51,
                0x03,
                ((*us >> 16) & 0xFF) as u8,
                ((*us >> 8) & 0xFF) as u8,
                (*us & 0xFF) as u8,
            ]);
        }
        MetaMsg::SmpteOffset(bytes) => {
            out.extend_from_slice(&[0x54, 0x05]);
            out.extend_from_slice(bytes);
        }
        MetaMsg::TimeSignature {
            numerator,
            denominator_pow2,
            clocks_per_click,
            thirty_seconds,
        } => {
            out.extend_from_slice(&[
                0x58,
                0x04,
                *numerator,
                *denominator_pow2,
                *clocks_per_click,
                *thirty_seconds,
            ]);
        }
        MetaMsg::KeySignature { sf, is_minor } => {
            out.extend_from_slice(&[0x59, 0x02, *sf as u8, if *is_minor { 1 } else { 0 }]);
        }
        MetaMsg::SequencerSpecific(data) => {
            out.push(0x7F);
            write_vlq(data.len() as u32, out);
            out.extend_from_slice(data);
        }
        MetaMsg::Unknown { meta_type, data } => {
            out.push(*meta_type);
            write_vlq(data.len() as u32, out);
            out.extend_from_slice(data);
        }
    }
}

pub fn read_vlq(data: &[u8], pos: &mut usize) -> Result<u32, SmfError> {
    let mut val = 0u32;
    for i in 0..4 {
        if *pos >= data.len() {
            return Err(SmfError::new("Truncated VLQ", *pos));
        }
        let b = data[*pos];
        *pos += 1;
        val = (val << 7) | ((b & 0x7F) as u32);
        if (b & 0x80) == 0 {
            return Ok(val);
        }
        if i == 3 {
            return Err(SmfError::new("VLQ exceeds 4 bytes", *pos));
        }
    }
    Err(SmfError::new("VLQ overflow", *pos))
}

pub fn write_vlq(mut val: u32, out: &mut Vec<u8>) {
    let mut buf = [0u8; 4];
    let mut idx = 3usize;
    buf[idx] = (val & 0x7F) as u8;
    val >>= 7;
    while val > 0 && idx > 0 {
        idx -= 1;
        buf[idx] = ((val & 0x7F) as u8) | 0x80;
        val >>= 7;
    }
    out.extend_from_slice(&buf[idx..]);
}
