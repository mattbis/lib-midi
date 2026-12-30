# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

# 1p
from __future__ import annotations
from pathlib import Path
import tempfile
import unittest

# 2p
from libmidi_midi_validate import (
    midi_validate_batch,
    midi_validate_bytes,
    midi_validate_file,
    midi_validate_version,
)

# 3p
# (none)


def _build_smf(fmt: int, ntrks: int, div: int, track: bytes) -> bytes:
    return (
        b"MThd"
        + (6).to_bytes(4, "big")
        + fmt.to_bytes(2, "big")
        + ntrks.to_bytes(2, "big")
        + div.to_bytes(2, "big")
        + b"MTrk"
        + len(track).to_bytes(4, "big")
        + track
    )


class TestLibagMidiValidate(unittest.TestCase):
    def test_version_nonempty(self) -> None:
        ver = midi_validate_version()
        self.assertTrue(len(ver) > 0)

    def test_valid_smf0(self) -> None:
        track = bytes([
            0x00, 0xFF, 0x51, 0x03, 0x07, 0xA1, 0x20,
            0x00, 0xFF, 0x58, 0x04, 0x04, 0x02, 0x18, 0x08,
            0x00, 0xFF, 0x59, 0x02, 0x00, 0x00,
            0x00, 0x90, 60, 100,
            0x60, 0x80, 60, 0,
            0x00, 0xFF, 0x2F, 0x00,
        ])
        report = midi_validate_bytes(_build_smf(0, 1, 480, track))
        self.assertTrue(report.valid)
        self.assertEqual(report.error_count, 0)
        self.assertEqual(report.warning_count, 0)
        self.assertEqual(report.stats.note_on_count, 1)

    def test_corrupted_bytes(self) -> None:
        report = midi_validate_bytes(b"BAD_MIDI_DATA_12345")
        self.assertFalse(report.valid)
        self.assertGreater(report.error_count, 0)

    def test_bum_note_and_file_roundtrip(self) -> None:
        track = bytes([
            0x00, 0xFF, 0x59, 0x02, 0x00, 0x00,
            0x00, 0x90, 61, 90,
            0x60, 0x80, 61, 0,
            0x00, 0xFF, 0x2F, 0x00,
        ])
        data = _build_smf(0, 1, 480, track)
        with tempfile.TemporaryDirectory() as tmp:
            mid_path = Path(tmp) / "bum.mid"
            mid_path.write_bytes(data)
            report = midi_validate_file(mid_path, strict=True, key="C", scale="major")
            self.assertFalse(report.valid)
            self.assertEqual(report.stats.bum_note_count, 1)
            self.assertTrue(any(d.code == "W_BUM_NOTE_SCALE" for d in report.diagnostics))

    def test_batch_all_formats(self) -> None:
        track = bytes([0x00, 0x90, 60, 100, 0x60, 0x80, 60, 0, 0x00, 0xFF, 0x2F, 0x00])
        with tempfile.TemporaryDirectory() as tmp:
            in_dir = Path(tmp) / "in"
            out_dir = Path(tmp) / "out"
            in_dir.mkdir()
            (in_dir / "ok.mid").write_bytes(_build_smf(0, 1, 480, track))
            (in_dir / "bad.mid").write_bytes(b"NOT_MIDI")
            summary = midi_validate_batch([in_dir], out_dir=out_dir, formats=("json", "csv", "pdf", "xml"), workers=2)
            self.assertEqual(summary["total_files"], 2)
            self.assertEqual(summary["passed"], 1)
            self.assertEqual(summary["failed"], 1)
            for ext in ("json", "csv", "pdf", "xml"):
                self.assertTrue((out_dir / f"midi-validate-report.{ext}").is_file())


if __name__ == "__main__":
    unittest.main()
