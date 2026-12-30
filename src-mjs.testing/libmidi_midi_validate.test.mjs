// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

// 1p
import assert from 'node:assert/strict'
import { existsSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'

// 2p
import {
    libmidi_MidiValidator,
    midi_validate_batch,
    midi_validate_bytes,
    midi_validate_report_ok
} from '../src-mjs.dev/libmidi_midi_validate.mjs'

// 3p
// (none)

function build_smf(fmt, ntrks, div, track_bytes) {
    const hdr= Buffer.alloc(14)
    hdr.write('MThd', 0, 'ascii')
    hdr.writeUInt32BE(6, 4)
    hdr.writeUInt16BE(fmt, 8)
    hdr.writeUInt16BE(ntrks, 10)
    hdr.writeUInt16BE(div, 12)

    const trk_hdr= Buffer.alloc(8)
    trk_hdr.write('MTrk', 0, 'ascii')
    trk_hdr.writeUInt32BE(track_bytes.length, 4)

    return Buffer.concat([hdr, trk_hdr, Buffer.from(track_bytes)])
}

test('valid SMF0 passes validation', () => {
    const track= [
        0x00, 0xFF, 0x51, 0x03, 0x07, 0xA1, 0x20,
        0x00, 0xFF, 0x58, 0x04, 0x04, 0x02, 0x18, 0x08,
        0x00, 0xFF, 0x59, 0x02, 0x00, 0x00,
        0x00, 0x90, 60, 100,
        0x60, 0x80, 60, 0,
        0x00, 0xFF, 0x2F, 0x00
    ]
    const report= midi_validate_bytes(build_smf(0, 1, 480, track))
    assert.equal(midi_validate_report_ok(report), true)
    assert.equal(report.error_count, 0)
    assert.equal(report.stats.note_on_count, 1)
})

test('corrupted MIDI bytes fail validation', () => {
    const report= midi_validate_bytes(Buffer.from('CORRUPT_MIDI'))
    assert.equal(midi_validate_report_ok(report), false)
    assert.equal(report.error_count > 0, true)
})

test('class wrapper detects bum note in strict mode', () => {
    const track= [
        0x00, 0xFF, 0x59, 0x02, 0x00, 0x00,
        0x00, 0x90, 61, 90,
        0x60, 0x80, 61, 0,
        0x00, 0xFF, 0x2F, 0x00
    ]
    const validator= new libmidi_MidiValidator({ strict: true, key: 'C', scale: 'major' })
    const report= validator.validate_bytes(build_smf(0, 1, 480, track))
    assert.equal(midi_validate_report_ok(report), false)
    assert.equal(report.stats.bum_note_count, 1)
})

test('batch runner produces json, csv, pdf, xml reports', () => {
    const tmp= mkdtempSync(join(tmpdir(), 'mtz-midi-mjs-batch-'))
    try {
        const track= [0x00, 0x90, 60, 100, 0x60, 0x80, 60, 0, 0x00, 0xFF, 0x2F, 0x00]
        writeFileSync(join(tmp, 'ok.mid'), build_smf(0, 1, 480, track))
        writeFileSync(join(tmp, 'bad.mid'), Buffer.from('BAD'))
        const out_dir= join(tmp, 'out')
        const summary= midi_validate_batch([tmp], {
            out_dir: out_dir,
            formats: ['json', 'csv', 'pdf', 'xml'],
            workers: 2
        })
        assert.equal(summary.total_files, 2)
        assert.equal(summary.passed, 1)
        assert.equal(summary.failed, 1)
        assert.equal(existsSync(join(out_dir, 'midi-validate-report.json')), true)
        assert.equal(existsSync(join(out_dir, 'midi-validate-report.csv')), true)
        assert.equal(existsSync(join(out_dir, 'midi-validate-report.pdf')), true)
        assert.equal(existsSync(join(out_dir, 'midi-validate-report.xml')), true)
    } finally {
        rmSync(tmp, { recursive: true, force: true })
    }
})
