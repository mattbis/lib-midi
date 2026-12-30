# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

# 1p
from __future__ import annotations
import ctypes
from dataclasses import dataclass
import json
import os
from pathlib import Path
import subprocess
import sys
from typing import Any, Sequence

# 2p
# (standalone module)

# 3p
# (zero external dependencies)

_LIB_CACHE: ctypes.CDLL | None = None


@dataclass(frozen=True, slots=True)
class MidiDiagnostic:
    severity: str
    code: str
    track: int | None
    tick: int | None
    offset: int | None
    message: str


@dataclass(frozen=True, slots=True)
class MidiStats:
    file_size: int
    format: int
    declared_tracks: int
    parsed_tracks: int
    division_raw: int
    ppqn: int | None
    total_events: int
    note_on_count: int
    note_off_count: int
    stuck_note_count: int
    bum_note_count: int
    tempo_events: int
    time_sig_events: int
    key_sig_events: int
    detected_key: str | None
    duration_ticks: int


@dataclass(frozen=True, slots=True)
class MidiValidationReport:
    valid: bool
    error_count: int
    warning_count: int
    info_count: int
    stats: MidiStats
    diagnostics: tuple[MidiDiagnostic, ...]


def _lib_filename() -> str:
    if sys.platform.startswith("win"):
        return "mtz_midi_validate.dll"
    if sys.platform == "darwin":
        return "libmtz_midi_validate.dylib"
    return "libmtz_midi_validate.so"


def midi_validate_resolve_lib() -> Path:
    env_path = os.environ.get("MTZ_MIDI_VALIDATE_LIB")
    if env_path:
        p = Path(env_path)
        if p.is_file():
            return p
    root = Path(__file__).resolve().parent.parent
    name = _lib_filename()
    candidates = (
        root / "var" / "dist" / name,
        root / "target" / "release" / name,
        root / "target" / "debug" / name,
    )
    for c in candidates:
        if c.is_file():
            return c
    raise FileNotFoundError(
        f"Could not locate {name}. Build with: cargo build -p mtz-midi-validate --release"
    )


def _load_lib() -> ctypes.CDLL:
    global _LIB_CACHE
    if _LIB_CACHE is not None:
        return _LIB_CACHE
    lib_path = midi_validate_resolve_lib()
    lib = ctypes.CDLL(str(lib_path))
    lib.mtz_midi_version.argtypes = []
    lib.mtz_midi_version.restype = ctypes.c_char_p
    lib.mtz_midi_validate_bytes.argtypes = [
        ctypes.POINTER(ctypes.c_uint8),
        ctypes.c_size_t,
        ctypes.c_int,
        ctypes.c_int,
        ctypes.c_char_p,
        ctypes.c_char_p,
    ]
    lib.mtz_midi_validate_bytes.restype = ctypes.c_void_p
    lib.mtz_midi_validate_file.argtypes = [
        ctypes.c_char_p,
        ctypes.c_int,
        ctypes.c_int,
        ctypes.c_char_p,
        ctypes.c_char_p,
    ]
    lib.mtz_midi_validate_file.restype = ctypes.c_void_p
    lib.mtz_midi_free_string.argtypes = [ctypes.c_void_p]
    lib.mtz_midi_free_string.restype = None
    _LIB_CACHE = lib
    return lib


def _consume_c_json(lib: ctypes.CDLL, ptr: int | None) -> dict[str, Any]:
    if not ptr:
        raise RuntimeError("mtz_midi_validate returned NULL pointer")
    try:
        raw = ctypes.cast(ptr, ctypes.c_char_p).value
        if raw is None:
            raise RuntimeError("mtz_midi_validate returned empty C string")
        return json.loads(raw.decode("utf-8"))
    finally:
        lib.mtz_midi_free_string(ptr)


def _report_from_dict(data: dict[str, Any]) -> MidiValidationReport:
    st = data.get("stats", {})
    stats = MidiStats(
        file_size=int(st.get("file_size", 0)),
        format=int(st.get("format", 0)),
        declared_tracks=int(st.get("declared_tracks", 0)),
        parsed_tracks=int(st.get("parsed_tracks", 0)),
        division_raw=int(st.get("division_raw", 0)),
        ppqn=st.get("ppqn"),
        total_events=int(st.get("total_events", 0)),
        note_on_count=int(st.get("note_on_count", 0)),
        note_off_count=int(st.get("note_off_count", 0)),
        stuck_note_count=int(st.get("stuck_note_count", 0)),
        bum_note_count=int(st.get("bum_note_count", 0)),
        tempo_events=int(st.get("tempo_events", 0)),
        time_sig_events=int(st.get("time_sig_events", 0)),
        key_sig_events=int(st.get("key_sig_events", 0)),
        detected_key=st.get("detected_key"),
        duration_ticks=int(st.get("duration_ticks", 0)),
    )
    diags = tuple(
        MidiDiagnostic(
            severity=str(d["severity"]),
            code=str(d["code"]),
            track=d.get("track"),
            tick=d.get("tick"),
            offset=d.get("offset"),
            message=str(d["message"]),
        )
        for d in data.get("diagnostics", [])
    )
    return MidiValidationReport(
        valid=bool(data["valid"]),
        error_count=int(data["error_count"]),
        warning_count=int(data["warning_count"]),
        info_count=int(data["info_count"]),
        stats=stats,
        diagnostics=diags,
    )


def midi_validate_version() -> str:
    lib = _load_lib()
    raw = lib.mtz_midi_version()
    return raw.decode("utf-8") if raw else "0.0.0"


def midi_validate_bytes(
    data: bytes | bytearray | memoryview,
    *,
    strict: bool = False,
    check_bum_notes: bool = True,
    key: str | None = None,
    scale: str | None = None,
) -> MidiValidationReport:
    lib = _load_lib()
    raw_bytes = bytes(data)
    buf = (ctypes.c_uint8 * len(raw_bytes)).from_buffer_copy(raw_bytes) if raw_bytes else None
    key_b = key.encode("utf-8") if key else None
    scale_b = scale.encode("utf-8") if scale else None
    ptr = lib.mtz_midi_validate_bytes(
        buf,
        len(raw_bytes),
        1 if strict else 0,
        1 if check_bum_notes else 0,
        key_b,
        scale_b,
    )
    return _report_from_dict(_consume_c_json(lib, ptr))


def midi_validate_file(
    path: str | Path,
    *,
    strict: bool = False,
    check_bum_notes: bool = True,
    key: str | None = None,
    scale: str | None = None,
) -> MidiValidationReport:
    lib = _load_lib()
    path_b = str(path).encode("utf-8")
    key_b = key.encode("utf-8") if key else None
    scale_b = scale.encode("utf-8") if scale else None
    ptr = lib.mtz_midi_validate_file(
        path_b,
        1 if strict else 0,
        1 if check_bum_notes else 0,
        key_b,
        scale_b,
    )
    return _report_from_dict(_consume_c_json(lib, ptr))


def midi_validate_resolve_bin() -> Path:
    env_bin = os.environ.get("MTZ_MIDI_VALIDATE_BIN")
    if env_bin:
        p = Path(env_bin)
        if p.is_file():
            return p
    root = Path(__file__).resolve().parent.parent
    exe = "midi-validate.exe" if sys.platform.startswith("win") else "midi-validate"
    for c in (root / "var" / "dist" / exe, root / "target" / "release" / exe, root / "target" / "debug" / exe):
        if c.is_file():
            return c
    raise FileNotFoundError(f"Could not locate {exe}. Build with: cargo build -p mtz-midi-validate --release")


def midi_validate_batch(
    roots: Sequence[str | Path],
    *,
    out_dir: str | Path = ".",
    formats: Sequence[str] = ("json",),
    workers: int | None = None,
    background: bool = False,
    errors_only: bool = False,
    strict: bool = False,
    check_bum_notes: bool = True,
    key: str | None = None,
    scale: str | None = None,
) -> dict[str, Any]:
    exe = midi_validate_resolve_bin()
    cmd = [str(exe), "batch", *[str(r) for r in roots], "--out-dir", str(out_dir), "--format", ",".join(formats), "--json"]
    if workers is not None:
        cmd.extend(["--workers", str(workers)])
    if background:
        cmd.append("--background")
    if errors_only:
        cmd.append("--errors-only")
    if strict:
        cmd.append("--strict")
    if not check_bum_notes:
        cmd.append("--no-bum-notes")
    if key:
        cmd.extend(["--key", key])
    if scale:
        cmd.extend(["--scale", scale])
    proc = subprocess.run(cmd, capture_output=True, text=True, check=False)
    if not proc.stdout.strip():
        raise RuntimeError(f"midi-validate batch failed (exit {proc.returncode}): {proc.stderr.strip()}")
    return json.loads(proc.stdout)


def _cli_main(argv: list[str]) -> int:
    if not argv or argv[0] in ("-h", "--help"):
        print("\nUsage: python libmidi_midi_validate.py <FILE.mid | batch <DIR...>> [OPTIONS]\n")
        return 0 if argv else 3
    if argv[0] == "batch":
        proc = subprocess.run([str(midi_validate_resolve_bin()), *argv], check=False)
        return proc.returncode
    path = argv[0]
    strict = "--strict" in argv
    check_bum = "--no-bum-notes" not in argv
    key = argv[argv.index("--key") + 1] if "--key" in argv and argv.index("--key") + 1 < len(argv) else None
    scale = argv[argv.index("--scale") + 1] if "--scale" in argv and argv.index("--scale") + 1 < len(argv) else None
    report = midi_validate_file(path, strict=strict, check_bum_notes=check_bum, key=key, scale=scale)
    ver = midi_validate_version()
    status = "PASS" if report.valid else "FAIL"
    print()
    print(f"midi-validate {ver} | {status}: {path} (errors={report.error_count}, warnings={report.warning_count}, info={report.info_count})")
    for d in report.diagnostics:
        print(f"  [{d.severity.upper()}] {d.code}: {d.message}")
    print()
    if report.error_count > 0:
        return 1
    if strict and report.warning_count > 0:
        return 2
    return 0


if __name__ == "__main__":
    raise SystemExit(_cli_main(sys.argv[1:]))
