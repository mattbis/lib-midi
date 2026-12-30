# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

# 1p
from __future__ import annotations
import ctypes
import json
import os
from pathlib import Path
from typing import Any

# 2p
# (standalone module)

# 3p
# (zero external dependencies)

_LIB_CACHE: ctypes.CDLL | None = None


def _resolve_lib_path() -> Path:
    env_path = os.environ.get("MTZ_MIDI_TOOLS_LIB")
    if env_path and Path(env_path).is_file():
        return Path(env_path)
    repo_root = Path(__file__).resolve().parent.parent
    if os.name == "nt":
        names = ("mtz_midi_tools.dll",)
    elif os.uname().sysname == "Darwin":
        names = ("libmtz_midi_tools.dylib",)
    else:
        names = ("libmtz_midi_tools.so",)
    for base in (
        repo_root / "var" / "dist",
        repo_root / "target" / "release",
        repo_root / "target" / "debug",
    ):
        for name in names:
            cand = base / name
            if cand.is_file():
                return cand
    raise FileNotFoundError(
        "Could not locate mtz_midi_tools shared library. Run local/sh/build-midi-tools.cmd"
    )


def _get_lib() -> ctypes.CDLL:
    global _LIB_CACHE
    if _LIB_CACHE is not None:
        return _LIB_CACHE
    lib = ctypes.CDLL(str(_resolve_lib_path()))
    lib.mtz_midi_tools_free_string.argtypes = [ctypes.c_void_p]
    lib.mtz_midi_tools_free_string.restype = None

    lib.mtz_midi_repair_file.argtypes = [
        ctypes.c_char_p,
        ctypes.c_char_p,
        ctypes.c_uint64,
        ctypes.c_uint64,
        ctypes.c_int,
        ctypes.c_int,
        ctypes.c_int,
    ]
    lib.mtz_midi_repair_file.restype = ctypes.c_void_p

    lib.mtz_midi_transform_file.argtypes = [
        ctypes.c_char_p,
        ctypes.c_char_p,
        ctypes.c_int,
        ctypes.c_char_p,
        ctypes.c_char_p,
        ctypes.c_uint64,
        ctypes.c_float,
        ctypes.c_uint64,
        ctypes.c_double,
    ]
    lib.mtz_midi_transform_file.restype = ctypes.c_void_p

    _LIB_CACHE = lib
    return lib


def _consume_json_ptr(lib: ctypes.CDLL, ptr: int) -> dict[str, Any]:
    if not ptr:
        raise RuntimeError("mtz_midi_tools returned null pointer")
    try:
        raw = ctypes.cast(ptr, ctypes.c_char_p).value
        if raw is None:
            raise RuntimeError("mtz_midi_tools returned empty string")
        payload = json.loads(raw.decode("utf-8"))
    finally:
        lib.mtz_midi_tools_free_string(ptr)
    if not payload.get("ok", False):
        raise RuntimeError(payload.get("error", "Unknown error"))
    return payload


def midi_repair_file(
    input_path: str | Path,
    output_path: str | Path,
    *,
    min_note_ticks: int = 4,
    debounce_ticks: int = 4,
    target_format: int = -1,
    target_ppqn: int = 0,
    strip_empty_tracks: bool = False,
) -> dict[str, Any]:
    lib = _get_lib()
    ptr = lib.mtz_midi_repair_file(
        str(input_path).encode("utf-8"),
        str(output_path).encode("utf-8"),
        min_note_ticks,
        debounce_ticks,
        target_format,
        target_ppqn,
        1 if strip_empty_tracks else 0,
    )
    return _consume_json_ptr(lib, ptr)


def midi_transform_file(
    input_path: str | Path,
    output_path: str | Path,
    *,
    transpose_semitones: int = 0,
    key: str | None = None,
    scale: str | None = None,
    grid_ticks: int = 0,
    velocity_scale: float = 1.0,
    cc_thin_ticks: int = 0,
    override_bpm: float = 0.0,
) -> dict[str, Any]:
    lib = _get_lib()
    ptr = lib.mtz_midi_transform_file(
        str(input_path).encode("utf-8"),
        str(output_path).encode("utf-8"),
        transpose_semitones,
        key.encode("utf-8") if key else None,
        scale.encode("utf-8") if scale else None,
        grid_ticks,
        velocity_scale,
        cc_thin_ticks,
        override_bpm,
    )
    return _consume_json_ptr(lib, ptr)
