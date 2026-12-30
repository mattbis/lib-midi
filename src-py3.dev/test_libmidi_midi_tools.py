# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

# 1p
from pathlib import Path
import tempfile
import unittest

# 2p
from libmidi_midi_tools import midi_repair_file, midi_transform_file
from libmidi_midi_validate import midi_validate_file


class TestMidiTools(unittest.TestCase):
    def test_repair_and_transform_roundtrip(self) -> None:
        # Broken SMF: missing EndOfTrack, stuck NoteOn(61)
        broken = (
            b"MThd\x00\x00\x00\x06\x00\x00\x00\x01\x01\xE0"
            b"MTrk\x00\x00\x00\x04\x00\x90\x3D\x64"
        )
        with tempfile.TemporaryDirectory() as tmp:
            inp = Path(tmp) / "broken.mid"
            rep = Path(tmp) / "repaired.mid"
            trn = Path(tmp) / "transformed.mid"
            inp.write_bytes(broken)

            rep_report = midi_repair_file(inp, rep)
            self.assertEqual(rep_report["closed_stuck_notes"], 1)
            self.assertEqual(rep_report["inserted_end_of_track"], 1)

            trn_report = midi_transform_file(
                rep, trn, transpose_semitones=2, key="C", scale="major"
            )
            self.assertEqual(trn_report["notes_transposed"], 2)
            self.assertEqual(trn_report["notes_scale_snapped"], 2)

            val = midi_validate_file(trn, strict=False, key="C", scale="major")
            self.assertTrue(val.valid)
            self.assertEqual(val.stats.stuck_note_count, 0)
            self.assertEqual(val.stats.bum_note_count, 0)


if __name__ == "__main__":
    unittest.main()
