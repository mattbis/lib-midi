#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) mtz and Contributors - Free Software (GNU GPLv3)
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_ROOT"

cargo build -p mtz-midi-tools --release --offline

mkdir -p var/dist
cp -f target/release/midi-repair var/dist/midi-repair
cp -f target/release/midi-transform var/dist/midi-transform
cp -f target/release/midi-probe var/dist/midi-probe

if [[ -f target/release/libmtz_midi_tools.so ]]; then
    cp -f target/release/libmtz_midi_tools.so var/dist/libmtz_midi_tools.so
elif [[ -f target/release/libmtz_midi_tools.dylib ]]; then
    cp -f target/release/libmtz_midi_tools.dylib var/dist/libmtz_midi_tools.dylib
fi

echo "Built and staged var/dist/midi-repair, midi-transform, and mtz_midi_tools shared library"
