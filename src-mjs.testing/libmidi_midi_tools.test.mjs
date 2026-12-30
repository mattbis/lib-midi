// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

// 1p
import assert from 'node:assert/strict'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'

// 2p
import { midi_repair_file, midi_transform_file } from '../src-mjs.dev/libmidi_midi_tools.mjs'
import { midi_validate_file } from '../src-mjs.dev/libmidi_midi_validate.mjs'

test('midi_repair_file and midi_transform_file roundtrip', () => {
    const dir= mkdtempSync(join(tmpdir(), 'libmidi-tools-'))
    try {
        const inp= join(dir, 'broken.mid')
        const rep= join(dir, 'repaired.mid')
        const trn= join(dir, 'transformed.mid')

        const broken= Buffer.from([
            0x4d, 0x54, 0x68, 0x64, 0x00, 0x00, 0x00, 0x06,
            0x00, 0x00, 0x00, 0x01, 0x01, 0xe0,
            0x4d, 0x54, 0x72, 0x6b, 0x00, 0x00, 0x00, 0x04,
            0x00, 0x90, 0x3d, 0x64
        ])
        writeFileSync(inp, broken)

        const rep_report= midi_repair_file(inp, rep)
        assert.equal(rep_report.closed_stuck_notes, 1)
        assert.equal(rep_report.inserted_end_of_track, 1)

        const trn_report= midi_transform_file(rep, trn, {
            transpose: 2,
            key: 'C',
            scale: 'major'
        })
        assert.equal(trn_report.notes_transposed, 2)
        assert.equal(trn_report.notes_scale_snapped, 2)

        const val= midi_validate_file(trn, { strict: false, key: 'C', scale: 'major' })
        assert.equal(val.valid, true)
        assert.equal(val.stats.stuck_note_count, 0)
        assert.equal(val.stats.bum_note_count, 0)
    } finally {
        rmSync(dir, { recursive: true, force: true })
    }
})
