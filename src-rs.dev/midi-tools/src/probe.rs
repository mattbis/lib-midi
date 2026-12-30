// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortDirection {
    Input,
    Output,
}

impl PortDirection {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Input => "input",
            Self::Output => "output",
        }
    }
}

#[derive(Debug, Clone)]
pub struct MidiPortInfo {
    pub direction: PortDirection,
    pub index: u32,
    pub name: String,
    pub manufacturer_id: u16,
    pub product_id: u16,
    pub driver_version: u32,
}

#[derive(Debug, Clone)]
pub struct IdentityInfo {
    pub manufacturer_bytes: Vec<u8>,
    pub family: u16,
    pub member: u16,
    pub revision: [u8; 4],
}

#[derive(Debug, Clone)]
pub struct MidiCiInfo {
    pub source_muid: u32,
    pub category_flags: u8,
    pub supports_protocol_negotiation: bool,
    pub supports_profile_config: bool,
    pub mpe_profile_detected: bool,
}

#[derive(Debug, Clone, Default)]
pub struct MpeTrafficStats {
    pub total_messages: usize,
    pub channels_seen_mask: u16,
    pub pitch_bend_channels_mask: u16,
    pub cc74_channels_mask: u16,
    pub pressure_channels_mask: u16,
}

impl MpeTrafficStats {
    pub fn observe_short_msg(&mut self, msg: u32) {
        let status = (msg & 0xFF) as u8;
        if status < 0x80 || status >= 0xF0 {
            return;
        }
        self.total_messages += 1;
        let kind = status & 0xF0;
        let ch = status & 0x0F;
        let bit = 1u16 << ch;
        self.channels_seen_mask |= bit;
        let d1 = ((msg >> 8) & 0x7F) as u8;
        match kind {
            0xE0 => self.pitch_bend_channels_mask |= bit,
            0xB0 if d1 == 74 => self.cc74_channels_mask |= bit,
            0xD0 => self.pressure_channels_mask |= bit,
            _ => {}
        }
    }

    pub fn is_mpe_likely(&self) -> bool {
        let expr_mask =
            self.pitch_bend_channels_mask | self.cc74_channels_mask | self.pressure_channels_mask;
        expr_mask.count_ones() >= 2 && self.channels_seen_mask.count_ones() >= 2
    }
}

#[derive(Debug, Clone)]
pub struct ProbeReport {
    pub os_backend: &'static str,
    pub query: Option<String>,
    pub ports: Vec<MidiPortInfo>,
    pub input_open_ok: Option<bool>,
    pub input_status: String,
    pub output_open_ok: Option<bool>,
    pub output_status: String,
    pub protocol_guess: String,
    pub identity: Option<IdentityInfo>,
    pub midi_ci: Option<MidiCiInfo>,
    pub traffic: MpeTrafficStats,
}

pub fn build_identity_request() -> [u8; 6] {
    [0xF0, 0x7E, 0x7F, 0x06, 0x01, 0xF7]
}

pub fn build_midi_ci_discovery_request(muid: u32) -> [u8; 29] {
    let m0 = (muid & 0x7F) as u8;
    let m1 = ((muid >> 7) & 0x7F) as u8;
    let m2 = ((muid >> 14) & 0x7F) as u8;
    let m3 = ((muid >> 21) & 0x7F) as u8;
    [
        0xF0, 0x7E, 0x7F, 0x0D, 0x70, 0x02, // Universal SysEx, MIDI-CI Discovery (v1.2)
        m0, m1, m2, m3, // Source MUID
        0x7F, 0x7F, 0x7F, 0x7F, // Broadcast Destination MUID
        0x7D, 0x00, 0x00, // Manufacturer ID (Educational/Research)
        0x00, 0x00, // Device Family
        0x00, 0x00, // Device Model
        0x01, 0x00, 0x00, 0x00, // Software Revision
        0x0E, // CI Category: Protocol Neg (0x02) + Profile (0x04) + Property (0x08)
        0x00, 0x01, // Max SysEx = 128 bytes
        0xF7,
    ]
}

pub fn parse_identity_reply(sysex: &[u8]) -> Option<IdentityInfo> {
    if sysex.len() < 15 || sysex[0] != 0xF0 || sysex[1] != 0x7E || sysex[3] != 0x06 || sysex[4] != 0x02 {
        return None;
    }
    let (mfr, off) = if sysex[5] == 0x00 && sysex.len() >= 17 {
        (vec![sysex[5], sysex[6], sysex[7]], 8usize)
    } else {
        (vec![sysex[5]], 6usize)
    };
    if sysex.len() < off + 8 {
        return None;
    }
    let family = (sysex[off] as u16) | ((sysex[off + 1] as u16) << 7);
    let member = (sysex[off + 2] as u16) | ((sysex[off + 3] as u16) << 7);
    let revision = [
        sysex[off + 4],
        sysex[off + 5],
        sysex[off + 6],
        sysex[off + 7],
    ];
    Some(IdentityInfo {
        manufacturer_bytes: mfr,
        family,
        member,
        revision,
    })
}

pub fn parse_midi_ci_reply(sysex: &[u8]) -> Option<MidiCiInfo> {
    // MIDI-CI Discovery Reply: F0 7E <dev_id> 0D 71 <ver> <src_muid:4> <dst_muid:4> ... <ci_cat> ... F7
    if sysex.len() < 26 || sysex[0] != 0xF0 || sysex[1] != 0x7E || sysex[3] != 0x0D || sysex[4] != 0x71 {
        return None;
    }
    let src_muid = (sysex[6] as u32)
        | ((sysex[7] as u32) << 7)
        | ((sysex[8] as u32) << 14)
        | ((sysex[9] as u32) << 21);
    let ci_cat = sysex[25];
    Some(MidiCiInfo {
        source_muid: src_muid,
        category_flags: ci_cat,
        supports_protocol_negotiation: (ci_cat & 0x02) != 0,
        supports_profile_config: (ci_cat & 0x04) != 0,
        mpe_profile_detected: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_identity_reply_and_midi_ci() {
        let id_reply = [
            0xF0, 0x7E, 0x00, 0x06, 0x02, 0x00, 0x20, 0x29, 0x01, 0x00, 0x02, 0x00, 1, 2, 3, 4,
            0xF7,
        ];
        let id = parse_identity_reply(&id_reply).expect("identity");
        assert_eq!(id.manufacturer_bytes, vec![0x00, 0x20, 0x29]);
        assert_eq!(id.family, 1);
        assert_eq!(id.member, 2);

        let ci_reply = [
            0xF0, 0x7E, 0x7F, 0x0D, 0x71, 0x02, 1, 0, 0, 0, 2, 0, 0, 0, 0x7D, 0, 0, 0, 0, 0, 0,
            1, 0, 0, 0, 0x06, 0, 1, 0xF7,
        ];
        let ci = parse_midi_ci_reply(&ci_reply).expect("midi_ci");
        assert!(ci.supports_protocol_negotiation);
        assert!(ci.supports_profile_config);
    }

    #[test]
    fn test_mpe_traffic_heuristic() {
        let mut stats = MpeTrafficStats::default();
        // Channel 1 + Channel 2 pitch bend -> MPE likely
        stats.observe_short_msg(0x00_40_00_E1);
        stats.observe_short_msg(0x00_40_00_E2);
        assert!(stats.is_mpe_likely());
    }
}
