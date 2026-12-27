# `midi-validate`

Zero-dependency Standard MIDI File (SMF) integrity, convention, and "no bum notes" validator by **mtz**, built as a shared Rust library + C ABI (`.dll`/`.so`/`.dylib`) + CLI, with `lib-agent` bindings for **PowerShell**, **`cmd.exe`**, **Python 3**, and **Node.js (MJS)**.

## What It Checks

1. **Structural Integrity & Corruption (`E_*`)**:
   - `MThd` header magic, length, format (`0`, `1`, `2`), track count, and PPQN/SMPTE division.
   - `MTrk` chunk headers, declared vs. actual byte lengths, trailing bytes, and `FF 2F 00` End of Track.
   - Variable-Length Quantities (VLQ), running status rules, channel voice data bytes (`0x00..=0x7F`), SysEx bounds, and Meta event lengths (`FF 51` Tempo, `FF 58` Time Signature, `FF 59` Key Signature).
2. **SMF Conventions (`W_*` / `I_*`)**:
   - Format 0 single-track and Format 1 Track 0 conductor conventions.
   - Stuck/hanging notes (`NoteOn` without `NoteOff` before End of Track), orphan `NoteOff`, duplicate overlapping `NoteOn`, and missing Tempo / Time Signature metadata.
3. **Musical "No Bum Notes" (`W_BUM_*`)**:
   - Out-of-key notes against `--key` / `--scale`, the file's `FF 59` Key Signature, or inferred key profile (GM Percussion Channel 10 is automatically exempted).
   - Extreme pitches (outside MIDI `21..=108` A0..C8), zero/micro-duration glitch notes, rapid double-trigger bounces, and ultra-low ghost velocities (`1..=3`).

## Quick Start

### Build & Stage Shared Artifacts

```cmd
local\sh\build-midi-validate.cmd
```

```bash
./local/sh/build-midi-validate.sh
```

This builds `var/dist/midi-validate` (`.exe` on Windows) and `mtz_midi_validate` shared library (`.dll` / `.so` / `.dylib`) offline using `cargo build -p mtz-midi-validate --release --offline`.

### PowerShell / `cmd.exe` / Bash (`*nix`)

```powershell
.\local\sh\midi-validate.ps1 song.mid --strict --key C --scale major
$report = .\local\sh\midi-validate.ps1 song.mid -AsObject
```

```cmd
local\sh\midi-validate.cmd song.mid --strict --key C --scale major
```

```bash
./local/sh/midi-validate.sh song.mid --strict --key C --scale major
```

### Python 3 (in-process C ABI via `ctypes`)

```python
from src_py3_dev import libmidi_midi_validate  # or add src-py3.dev to PYTHONPATH
```

```powershell
python -B src-py3.dev\libmidi_midi_validate.py song.mid --strict --key C --scale major
```

### Node.js (MJS)

```javascript
import { midi_validate_file, libmidi_MidiValidator } from './src-mjs.dev/libmidi_midi_validate.mjs'

const report= midi_validate_file('song.mid', { strict: true, key: 'C', scale: 'major' })
```

```powershell
node src-mjs.dev\libmidi_midi_validate.mjs song.mid --strict
```

## Industrial Batch Runner (10M+ MIDI Files)

Designed for multi-million-file collections with O(1) streaming memory, bounded worker channels, live progress (`midi-validate-progress.json`), and detached background execution:

```powershell
# PowerShell: validate a massive library in the background, writing JSON + CSV + PDF + XML to D:\reports
.\local\sh\midi-validate.ps1 batch D:\midi-archive --out-dir D:\reports --format json,csv,pdf,xml --background

# cmd.exe: write CSV report to current working directory
local\sh\midi-validate.cmd batch D:\midi-archive --format csv --errors-only

# Python / Node:
# midi_validate_batch(["D:/midi-archive"], out_dir="D:/reports", formats=("json", "csv", "pdf", "xml"), background=True)
```
