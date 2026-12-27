#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) mtz and Contributors — Free Software (GNU GPLv3)

set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/../.." && pwd)"

cd "$REPO_ROOT"
cargo build -p mtz-midi-validate --release --offline

mkdir -p var/dist
cp -f target/release/midi-validate var/dist/midi-validate
chmod +x var/dist/midi-validate

if [[ -f target/release/libmtz_midi_validate.so ]]; then
    cp -f target/release/libmtz_midi_validate.so var/dist/libmtz_midi_validate.so
elif [[ -f target/release/libmtz_midi_validate.dylib ]]; then
    cp -f target/release/libmtz_midi_validate.dylib var/dist/libmtz_midi_validate.dylib
fi

echo "Built and staged var/dist/midi-validate and shared library"
