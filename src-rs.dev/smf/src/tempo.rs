// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

// 2p
use crate::ast::{Division, EventKind, MetaMsg, Smf};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoPoint {
    pub tick: u64,
    pub us_per_quarter: u32,
    pub cum_seconds: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSigPoint {
    pub tick: u64,
    pub numerator: u8,
    pub denominator: u8,
    pub bar_start: u32,
}

#[derive(Debug, Clone)]
pub struct TempoMap {
    pub ppqn: u16,
    pub tempos: Vec<TempoPoint>,
    pub time_sigs: Vec<TimeSigPoint>,
}

impl TempoMap {
    pub fn from_smf(smf: &Smf) -> Self {
        let ppqn = match smf.division {
            Division::Ppqn(p) if p > 0 => p,
            _ => 480,
        };
        let mut raw_tempos: Vec<(u64, u32)> = Vec::new();
        let mut raw_sigs: Vec<(u64, u8, u8)> = Vec::new();

        for track in &smf.tracks {
            for ev in &track.events {
                if let EventKind::Meta(meta) = &ev.kind {
                    match *meta {
                        MetaMsg::Tempo(us) if us > 0 => raw_tempos.push((ev.abs_tick, us)),
                        MetaMsg::TimeSignature {
                            numerator,
                            denominator_pow2,
                            ..
                        } if numerator > 0 => {
                            let den = 1u8.checked_shl(denominator_pow2 as u32).unwrap_or(4);
                            raw_sigs.push((ev.abs_tick, numerator, den));
                        }
                        _ => {}
                    }
                }
            }
        }

        raw_tempos.sort_by_key(|&(t, _)| t);
        let mut tempos = Vec::new();
        let mut prev_tick = 0u64;
        let mut prev_us = 500_000u32;
        let mut cum_sec = 0.0f64;

        if raw_tempos.first().map(|&(t, _)| t) != Some(0) {
            tempos.push(TempoPoint {
                tick: 0,
                us_per_quarter: 500_000,
                cum_seconds: 0.0,
            });
        }
        for (tick, us) in raw_tempos {
            if tick > prev_tick {
                let dt = (tick - prev_tick) as f64;
                cum_sec += (dt / ppqn as f64) * (prev_us as f64 / 1_000_000.0);
                prev_tick = tick;
            }
            prev_us = us;
            if let Some(last) = tempos.last_mut() {
                if last.tick == tick {
                    last.us_per_quarter = us;
                    continue;
                }
            }
            tempos.push(TempoPoint {
                tick,
                us_per_quarter: us,
                cum_seconds: cum_sec,
            });
        }

        raw_sigs.sort_by_key(|&(t, _, _)| t);
        let mut time_sigs = Vec::new();
        let mut cur_bar = 1u32;
        let mut prev_sig_tick = 0u64;
        let mut prev_num = 4u8;
        let mut prev_den = 4u8;

        if raw_sigs.first().map(|&(t, _, _)| t) != Some(0) {
            time_sigs.push(TimeSigPoint {
                tick: 0,
                numerator: 4,
                denominator: 4,
                bar_start: 1,
            });
        }
        for (tick, num, den) in raw_sigs {
            if tick > prev_sig_tick {
                let ticks_per_bar =
                    ((ppqn as u64) * 4 * (prev_num as u64)) / (prev_den.max(1) as u64);
                if ticks_per_bar > 0 {
                    cur_bar += ((tick - prev_sig_tick) / ticks_per_bar) as u32;
                }
                prev_sig_tick = tick;
            }
            prev_num = num;
            prev_den = den;
            time_sigs.push(TimeSigPoint {
                tick,
                numerator: num,
                denominator: den,
                bar_start: cur_bar,
            });
        }

        Self {
            ppqn,
            tempos,
            time_sigs,
        }
    }

    pub fn tick_to_seconds(&self, tick: u64) -> f64 {
        let idx = self
            .tempos
            .partition_point(|p| p.tick <= tick)
            .saturating_sub(1);
        let pt = self.tempos[idx];
        let dt = (tick.saturating_sub(pt.tick)) as f64;
        pt.cum_seconds + (dt / self.ppqn as f64) * (pt.us_per_quarter as f64 / 1_000_000.0)
    }

    pub fn seconds_to_tick(&self, seconds: f64) -> u64 {
        if seconds <= 0.0 {
            return 0;
        }
        let idx = self
            .tempos
            .partition_point(|p| p.cum_seconds <= seconds)
            .saturating_sub(1);
        let pt = self.tempos[idx];
        let ds = (seconds - pt.cum_seconds).max(0.0);
        let ticks = (ds * 1_000_000.0 / pt.us_per_quarter as f64) * self.ppqn as f64;
        pt.tick + ticks.round() as u64
    }

    pub fn bpm_at_tick(&self, tick: u64) -> f64 {
        let idx = self
            .tempos
            .partition_point(|p| p.tick <= tick)
            .saturating_sub(1);
        60_000_000.0 / self.tempos[idx].us_per_quarter as f64
    }

    pub fn tick_to_bar_beat_tick(&self, tick: u64) -> (u32, u32, u32) {
        let idx = self
            .time_sigs
            .partition_point(|p| p.tick <= tick)
            .saturating_sub(1);
        let sig = self.time_sigs[idx];
        let ticks_per_beat = ((self.ppqn as u64) * 4) / (sig.denominator.max(1) as u64);
        let ticks_per_bar = ticks_per_beat * (sig.numerator as u64);
        if ticks_per_bar == 0 || ticks_per_beat == 0 {
            return (1, 1, 0);
        }
        let rel = tick.saturating_sub(sig.tick);
        let bar = sig.bar_start + (rel / ticks_per_bar) as u32;
        let rem_bar = rel % ticks_per_bar;
        let beat = 1 + (rem_bar / ticks_per_beat) as u32;
        let sub_tick = (rem_bar % ticks_per_beat) as u32;
        (bar, beat, sub_tick)
    }
}
