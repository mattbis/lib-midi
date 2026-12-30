// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

#![deny(unsafe_op_in_unsafe_fn)]
#![deny(clippy::unwrap_used)]

pub mod ast;
pub mod codec;
pub mod ops;
pub mod tempo;

pub use ast::{
    ChannelMsg, Division, EventKind, MetaMsg, ParseOptions, ParseStats, Smf, SmfError, SmfFormat,
    Track, TrackEvent, WriteOptions,
};
pub use codec::{parse_smf, parse_smf_with_options, write_smf};
pub use ops::{convert_format, rescale_ppqn};
pub use tempo::TempoMap;
