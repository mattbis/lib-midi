// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

pub const GM_PERCUSSION_CHANNEL: u8 = 9;

#[allow(non_snake_case)]
pub mod CcNumber {
    pub const BANK_SELECT_MSB: u8 = 0;
    pub const MODULATION_WHEEL: u8 = 1;
    pub const BREATH_CONTROLLER: u8 = 2;
    pub const FOOT_CONTROLLER: u8 = 4;
    pub const PORTAMENTO_TIME: u8 = 5;
    pub const DATA_ENTRY_MSB: u8 = 6;
    pub const CHANNEL_VOLUME: u8 = 7;
    pub const BALANCE: u8 = 8;
    pub const PAN: u8 = 10;
    pub const EXPRESSION: u8 = 11;
    pub const BANK_SELECT_LSB: u8 = 32;
    pub const DATA_ENTRY_LSB: u8 = 38;
    pub const SUSTAIN_PEDAL: u8 = 64;
    pub const PORTAMENTO_ON_OFF: u8 = 65;
    pub const SOSTENUTO: u8 = 66;
    pub const SOFT_PEDAL: u8 = 67;
    pub const NRPN_LSB: u8 = 98;
    pub const NRPN_MSB: u8 = 99;
    pub const RPN_LSB: u8 = 100;
    pub const RPN_MSB: u8 = 101;
    pub const ALL_SOUND_OFF: u8 = 120;
    pub const RESET_ALL_CONTROLLERS: u8 = 121;
    pub const ALL_NOTES_OFF: u8 = 123;
}

#[inline]
pub const fn combine_14bit(msb: u8, lsb: u8) -> u16 {
    (((msb & 0x7F) as u16) << 7) | ((lsb & 0x7F) as u16)
}

#[inline]
pub const fn split_14bit(val: u16) -> (u8, u8) {
    let clamped = if val > 16383 { 16383 } else { val };
    (((clamped >> 7) & 0x7F) as u8, (clamped & 0x7F) as u8)
}

pub fn rpn_events(rpn_msb: u8, rpn_lsb: u8, value_14bit: u16) -> [(u8, u8); 4] {
    let (data_msb, data_lsb) = split_14bit(value_14bit);
    [
        (CcNumber::RPN_MSB, rpn_msb & 0x7F),
        (CcNumber::RPN_LSB, rpn_lsb & 0x7F),
        (CcNumber::DATA_ENTRY_MSB, data_msb),
        (CcNumber::DATA_ENTRY_LSB, data_lsb),
    ]
}

pub fn nrpn_events(nrpn_msb: u8, nrpn_lsb: u8, value_14bit: u16) -> [(u8, u8); 4] {
    let (data_msb, data_lsb) = split_14bit(value_14bit);
    [
        (CcNumber::NRPN_MSB, nrpn_msb & 0x7F),
        (CcNumber::NRPN_LSB, nrpn_lsb & 0x7F),
        (CcNumber::DATA_ENTRY_MSB, data_msb),
        (CcNumber::DATA_ENTRY_LSB, data_lsb),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_14bit_roundtrip() {
        assert_eq!(combine_14bit(0x40, 0x00), 8192);
        assert_eq!(split_14bit(8192), (0x40, 0x00));
        assert_eq!(split_14bit(20000), (0x7F, 0x7F));
    }

    #[test]
    fn test_rpn_sequence() {
        let evs = rpn_events(0, 0, 8192);
        assert_eq!(evs[0], (101, 0));
        assert_eq!(evs[1], (100, 0));
        assert_eq!(evs[2], (6, 64));
        assert_eq!(evs[3], (38, 0));
    }
}
