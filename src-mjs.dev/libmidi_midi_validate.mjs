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

export const MIDI_VALIDATE_FLAGS= Object.freeze({
    strict: 0x01,
    bum_notes: 0x02
})

function arg_get_opt(opts, key, fallback) {
    if (!opts || typeof opts !== 'object') {
        return fallback
    }
    return Object.hasOwn(opts, key) && opts[key] !== undefined ? opts[key] : fallback
}

export function midi_validate_resolve_bin() {
    const env_bin= process.env.MTZ_MIDI_VALIDATE_BIN
    if (env_bin && existsSync(env_bin)) {
        return env_bin
    }
    const exe= process.platform === 'win32' ? 'midi-validate.exe' : 'midi-validate'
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
    throw new Error(`Could not locate ${exe}. Build with: cargo build -p mtz-midi-validate --release`)
}

function build_cli_args(target, opts) {
    const args= [target, '--json']
    if (arg_get_opt(opts, 'strict', false)) {
        args.push('--strict')
    }
    if (!arg_get_opt(opts, 'check_bum_notes', true)) {
        args.push('--no-bum-notes')
    }
    const key= arg_get_opt(opts, 'key', null)
    if (key) {
        args.push('--key', String(key))
    }
    const scale= arg_get_opt(opts, 'scale', null)
    if (scale) {
        args.push('--scale', String(scale))
    }
    return args
}

function run_validator(args, input_buf= null) {
    const bin= midi_validate_resolve_bin()
    const res= spawnSync(bin, args, {
        input: input_buf,
        encoding: 'utf8',
        windowsHide: true
    })
    if (res.error) {
        throw res.error
    }
    if (!res.stdout || res.stdout.trim().length === 0) {
        throw new Error(`midi-validate failed (exit ${res.status}): ${res.stderr || 'no output'}`)
    }
    return JSON.parse(res.stdout)
}

export function midi_validate_bytes(bytes, opts= Object.create(null)) {
    const buf= Buffer.isBuffer(bytes) ? bytes : Buffer.from(bytes)
    const args= build_cli_args('-', opts)
    return run_validator(args, buf)
}

export function midi_validate_file(file_path, opts= Object.create(null)) {
    const args= build_cli_args(String(file_path), opts)
    return run_validator(args, null)
}

export function midi_validate_report_ok(report) {
    return Boolean(report && report.valid === true)
}

export function midi_validate_batch(roots, opts= Object.create(null)) {
    const root_list= Array.isArray(roots) ? roots : [roots]
    const args= ['batch', ...root_list.map((r) => String(r)), '--json']
    const out_dir= arg_get_opt(opts, 'out_dir', null)
    if (out_dir) {
        args.push('--out-dir', String(out_dir))
    }
    const formats= arg_get_opt(opts, 'formats', null)
    if (formats) {
        args.push('--format', Array.isArray(formats) ? formats.join(',') : String(formats))
    }
    const workers= arg_get_opt(opts, 'workers', null)
    if (workers !== null && workers !== undefined) {
        args.push('--workers', String(workers))
    }
    if (arg_get_opt(opts, 'background', false)) {
        args.push('--background')
    }
    if (arg_get_opt(opts, 'errors_only', false)) {
        args.push('--errors-only')
    }
    if (arg_get_opt(opts, 'strict', false)) {
        args.push('--strict')
    }
    if (!arg_get_opt(opts, 'check_bum_notes', true)) {
        args.push('--no-bum-notes')
    }
    const key= arg_get_opt(opts, 'key', null)
    if (key) {
        args.push('--key', String(key))
    }
    const scale= arg_get_opt(opts, 'scale', null)
    if (scale) {
        args.push('--scale', String(scale))
    }
    return run_validator(args, null)
}

export class libmidi_MidiValidator {
    #ctx

    constructor(opts= Object.create(null)) {
        this.#ctx= {
            strict: Boolean(arg_get_opt(opts, 'strict', false)),
            check_bum_notes: Boolean(arg_get_opt(opts, 'check_bum_notes', true)),
            key: arg_get_opt(opts, 'key', null),
            scale: arg_get_opt(opts, 'scale', null)
        }
    }

    validate_bytes(bytes) {
        return midi_validate_bytes(bytes, this.#ctx)
    }

    validate_file(file_path) {
        return midi_validate_file(file_path, this.#ctx)
    }
}

const is_cli= process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)
if (is_cli) {
    const argv= process.argv.slice(2)
    if (argv.length === 0 || argv.includes('-h') || argv.includes('--help')) {
        console.log('\nUsage: node libmidi_midi_validate.mjs <FILE.mid | batch <DIR...>> [OPTIONS]\n')
        process.exit(argv.length === 0 ? 3 : 0)
    }
    if (argv[0] === 'batch') {
        const res= spawnSync(midi_validate_resolve_bin(), argv, { stdio: 'inherit', windowsHide: true })
        process.exit(res.status ?? 1)
    }
    const target= argv[0]
    const strict= argv.includes('--strict')
    const check_bum= !argv.includes('--no-bum-notes')
    const k_idx= argv.indexOf('--key')
    const s_idx= argv.indexOf('--scale')
    const report= midi_validate_file(target, {
        strict: strict,
        check_bum_notes: check_bum,
        key: k_idx >= 0 ? argv[k_idx + 1] : null,
        scale: s_idx >= 0 ? argv[s_idx + 1] : null
    })
    console.log(JSON.stringify(report, null, 2))
    if (report.error_count > 0) {
        process.exit(1)
    }
    if (strict && report.warning_count > 0) {
        process.exit(2)
    }
}
