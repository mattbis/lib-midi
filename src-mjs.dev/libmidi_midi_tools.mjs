// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

// 1p
import { spawnSync } from 'node:child_process'
import { existsSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

// 2p
// (standalone module)

// 3p
// (none - zero external npm dependencies)

const __dirname= dirname(fileURLToPath(import.meta.url))
const REPO_ROOT= resolve(__dirname, '..')

function resolve_bin(name) {
    const exe= process.platform === 'win32' ? `${name}.exe` : name
    const candidates= [
        resolve(REPO_ROOT, 'var', 'dist', exe),
        resolve(REPO_ROOT, 'target', 'release', exe),
        resolve(REPO_ROOT, 'target', 'debug', exe)
    ]
    for (const c of candidates) {
        if (existsSync(c)) {
            return c
        }
    }
    throw new Error(`Could not locate ${exe}. Run local/sh/build-midi-tools.cmd`)
}

function run_tool(bin_name, args) {
    const bin= resolve_bin(bin_name)
    const res= spawnSync(bin, args, { encoding: 'utf8' })
    if (res.error) {
        throw res.error
    }
    const payload= JSON.parse(res.stdout.trim())
    if (!payload.ok) {
        throw new Error(payload.error || `${bin_name} failed`)
    }
    return payload
}

export function midi_repair_file(input_path, output_path, opts= {}) {
    const args= [input_path, '-o', output_path, '--json']
    if (opts.min_note_ticks !== undefined) {
        args.push('--min-note-ticks', String(opts.min_note_ticks))
    }
    if (opts.debounce_ticks !== undefined) {
        args.push('--debounce-ticks', String(opts.debounce_ticks))
    }
    if (opts.format !== undefined) {
        args.push('--format', String(opts.format))
    }
    if (opts.ppqn !== undefined) {
        args.push('--ppqn', String(opts.ppqn))
    }
    if (opts.strip_empty_tracks) {
        args.push('--strip-empty-tracks')
    }
    return run_tool('midi-repair', args)
}

export function midi_transform_file(input_path, output_path, opts= {}) {
    const args= [input_path, '-o', output_path, '--json']
    if (opts.transpose !== undefined) {
        args.push('--transpose', String(opts.transpose))
    }
    if (opts.key) {
        args.push('--key', String(opts.key))
    }
    if (opts.scale) {
        args.push('--scale', String(opts.scale))
    }
    if (opts.grid !== undefined) {
        args.push('--grid', String(opts.grid))
    }
    if (opts.cc_thin !== undefined) {
        args.push('--cc-thin', String(opts.cc_thin))
    }
    if (opts.bpm !== undefined) {
        args.push('--bpm', String(opts.bpm))
    }
    return run_tool('midi-transform', args)
}
