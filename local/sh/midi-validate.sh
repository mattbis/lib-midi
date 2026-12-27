#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) mtz and Contributors — Free Software (GNU GPLv3)

set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/../.." && pwd)"
BIN=""

if [[ -n "${MTZ_MIDI_VALIDATE_BIN:-}" && -x "${MTZ_MIDI_VALIDATE_BIN}" ]]; then
    BIN="${MTZ_MIDI_VALIDATE_BIN}"
elif [[ -x "$REPO_ROOT/var/dist/midi-validate" ]]; then
    BIN="$REPO_ROOT/var/dist/midi-validate"
elif [[ -x "$REPO_ROOT/target/release/midi-validate" ]]; then
    BIN="$REPO_ROOT/target/release/midi-validate"
elif [[ -x "$REPO_ROOT/target/debug/midi-validate" ]]; then
    BIN="$REPO_ROOT/target/debug/midi-validate"
fi

if [[ -z "$BIN" ]]; then
    echo "error: midi-validate binary not found. Run: ./local/sh/build-midi-validate.sh" >&2
    exit 3
fi

exec "$BIN" "$@"
