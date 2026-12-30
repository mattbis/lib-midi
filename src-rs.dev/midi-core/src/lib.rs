// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

#![deny(unsafe_op_in_unsafe_fn)]
#![deny(clippy::unwrap_used)]

pub mod cc;
pub mod theory;

pub use cc::{
    combine_14bit, rpn_events, nrpn_events, split_14bit, CcNumber, GM_PERCUSSION_CHANNEL,
};
pub use theory::{
    freq_to_midi_float, midi_to_freq_hz, note_name, parse_note_name, quantize_note_to_scale,
    quantize_pitch, ChordType, RootKey, ScaleType,
};
