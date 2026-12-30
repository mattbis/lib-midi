# `lib-midi`

Multi-tool MIDI DSP, conversion, and plugin workspace by **mtz**.

## Repository Layout

- **[`src-rs.dev/`](src-rs.dev)**: Rust workspace crates and plugins.
  - **[`src-rs.dev/midi-core`](src-rs.dev/midi-core)**: **`mtz-midi-core`** — Zero-dependency shared MIDI theory, scales, chords, pitch math, and 14-bit CC/RPN/NRPN primitives (`rlib`).
  - **[`src-rs.dev/smf`](src-rs.dev/smf)**: **`mtz-smf`** — Zero-dependency bidirectional Standard MIDI File (SMF) AST, tolerant/strict codec, `TempoMap`, Format 0 ↔ 1 converter, and PPQN rescaler (`rlib`).
  - **[`src-rs.dev/midi-tools`](src-rs.dev/midi-tools)**: **`mtz-midi-tools`** — SMF auto-repair (`midi-repair`) and musical/structural transformer (`midi-transform`) library, C ABI (`cdylib`), and CLIs.
  - **[`src-rs.dev/realtime-midi`](src-rs.dev/realtime-midi)**: **`mtz-realtime-midi`** — Real-time 2-channel FX bus Audio-to-MIDI VST3, CLAP, and `.dll` converter plugin.
  - **[`src-rs.dev/midi-validate`](src-rs.dev/midi-validate)**: **`mtz-midi-validate`** — Zero-dependency Standard MIDI File (SMF) integrity, convention, and bum-note validator (`rlib`, `cdylib` C ABI, and `midi-validate` CLI).
  - **[`src-rs.dev/xtask`](src-rs.dev/xtask)**: `nih_plug_xtask` bundler utility for building VST3/CLAP plugin packages.
- **[`src-py3.dev/`](src-py3.dev)**: Python 3 `lib-agent` bindings (`ctypes` -> `mtz_midi_validate.dll`).
- **[`src-mjs.dev/`](src-mjs.dev)** & **[`src-mjs.testing/`](src-mjs.testing)**: Node.js MJS `lib-agent` bindings and `node --test` suite.
- **[`local/sh/`](local/sh)**: PowerShell (`.ps1`), `cmd.exe` (`.cmd`), and POSIX bash (`.sh`) CLI wrappers and build scripts.
- **[`doc/`](doc)**: Per-tool documentation, architecture notes, and changelogs.
  - **[`doc/midi-validate/README.md`](doc/midi-validate/README.md)**: Usage guide and multi-language API reference for `midi-validate`.
  - **[`doc/realtime-midi/README.md`](doc/realtime-midi/README.md)**: User guide, DAW routing instructions, and build reference for `mtz-realtime-midi`.
  - **[`doc/realtime-midi/architecture.md`](doc/realtime-midi/architecture.md)**: Real-time DSP pipeline, YIN/Harmonic Sieve algorithms, and latency breakdown.
  - **[`doc/realtime-midi/changelog.md`](doc/realtime-midi/changelog.md)**: Version history for `mtz-realtime-midi`.

## Quick Build Commands

```powershell
# Run all unit tests (Rust, Python, Node)
cargo test --workspace --offline
python -B -m unittest discover -s src-py3.dev -p "test_*.py" -v
node --test src-mjs.testing/libmidi_midi_validate.test.mjs

# Build and stage midi-validate.exe + mtz_midi_validate.dll into var/dist/
.\local\sh\build-midi-validate.cmd

# Build and stage midi-repair.exe, midi-transform.exe + mtz_midi_tools.dll into var/dist/
.\local\sh\build-midi-tools.cmd

# Bundle mtz-realtime-midi (.vst3 and .clap)
cargo xtask bundle mtz-realtime-midi --release
```
