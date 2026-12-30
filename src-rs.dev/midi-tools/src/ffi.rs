// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

// 1p
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int};
use std::path::Path;

// 2p
use crate::json::{error_to_json, repair_report_to_json, transform_report_to_json};
use crate::repair::{repair_smf_file, RepairOptions};
use crate::transform::{transform_smf_file, TransformOptions};
use mtz_midi_core::{RootKey, ScaleType};
use mtz_smf::SmfFormat;

fn to_c_string(s: String) -> *mut c_char {
    match CString::new(s) {
        Ok(cs) => cs.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

unsafe fn read_cstr(ptr: *const c_char) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    // SAFETY: Caller guarantees `ptr` is a valid, NUL-terminated C string.
    let s = unsafe { CStr::from_ptr(ptr) }.to_str().ok()?;
    Some(s.to_owned())
}

#[no_mangle]
pub extern "C" fn mtz_midi_tools_version() -> *const c_char {
    c"0.1.0".as_ptr()
}

/// Frees a string allocated by `mtz_midi_tools` FFI functions.
///
/// # Safety
/// `ptr` must be null or a pointer previously returned by `mtz_midi_repair_file` or
/// `mtz_midi_transform_file` that has not already been freed.
#[no_mangle]
pub unsafe extern "C" fn mtz_midi_tools_free_string(ptr: *mut c_char) {
    if !ptr.is_null() {
        // SAFETY: `ptr` was created via `CString::into_raw` in this library.
        let _ = unsafe { CString::from_raw(ptr) };
    }
}

/// Repairs a Standard MIDI File on disk and writes the repaired file.
///
/// # Safety
/// `in_path` and `out_path` must be valid NUL-terminated UTF-8 C strings.
#[no_mangle]
pub unsafe extern "C" fn mtz_midi_repair_file(
    in_path: *const c_char,
    out_path: *const c_char,
    min_note_ticks: u64,
    debounce_ticks: u64,
    target_format: c_int,
    target_ppqn: c_int,
    strip_empty_tracks: c_int,
) -> *mut c_char {
    // SAFETY: Caller guarantees valid NUL-terminated C strings.
    let Some(inp) = (unsafe { read_cstr(in_path) }) else {
        return to_c_string(error_to_json("Invalid input path"));
    };
    // SAFETY: Caller guarantees valid NUL-terminated C strings.
    let Some(outp) = (unsafe { read_cstr(out_path) }) else {
        return to_c_string(error_to_json("Invalid output path"));
    };

    let opts = RepairOptions {
        min_note_ticks,
        debounce_ticks,
        strip_empty_tracks: strip_empty_tracks != 0,
        target_format: if target_format >= 0 {
            SmfFormat::from_u16(target_format as u16)
        } else {
            None
        },
        target_ppqn: if target_ppqn > 0 {
            Some(target_ppqn as u16)
        } else {
            None
        },
        ..RepairOptions::default()
    };

    match repair_smf_file(Path::new(&inp), Path::new(&outp), &opts) {
        Ok(report) => to_c_string(repair_report_to_json(&report)),
        Err(e) => to_c_string(error_to_json(&e)),
    }
}

/// Transforms a Standard MIDI File on disk and writes the result.
///
/// # Safety
/// `in_path`, `out_path`, `key_str`, and `scale_str` must be null or valid NUL-terminated UTF-8 C strings.
#[no_mangle]
pub unsafe extern "C" fn mtz_midi_transform_file(
    in_path: *const c_char,
    out_path: *const c_char,
    transpose_semitones: c_int,
    key_str: *const c_char,
    scale_str: *const c_char,
    grid_ticks: u64,
    velocity_scale: f32,
    cc_thin_ticks: u64,
    override_bpm: f64,
) -> *mut c_char {
    // SAFETY: Caller guarantees valid NUL-terminated C strings.
    let Some(inp) = (unsafe { read_cstr(in_path) }) else {
        return to_c_string(error_to_json("Invalid input path"));
    };
    // SAFETY: Caller guarantees valid NUL-terminated C strings.
    let Some(outp) = (unsafe { read_cstr(out_path) }) else {
        return to_c_string(error_to_json("Invalid output path"));
    };
    // SAFETY: Caller guarantees null or valid NUL-terminated C strings.
    let key = unsafe { read_cstr(key_str) }.and_then(|s| RootKey::parse(&s));
    // SAFETY: Caller guarantees null or valid NUL-terminated C strings.
    let scale = unsafe { read_cstr(scale_str) }.and_then(|s| ScaleType::parse(&s));

    let opts = TransformOptions {
        transpose_semitones,
        quantize_key: key.map(|k| (k, scale.unwrap_or(ScaleType::Major))),
        grid_ticks: if grid_ticks > 0 { Some(grid_ticks) } else { None },
        velocity_scale: if velocity_scale > 0.0 {
            velocity_scale
        } else {
            1.0
        },
        cc_thin_ticks: if cc_thin_ticks > 0 {
            Some(cc_thin_ticks)
        } else {
            None
        },
        override_bpm: if override_bpm > 0.0 {
            Some(override_bpm)
        } else {
            None
        },
        ..TransformOptions::default()
    };

    match transform_smf_file(Path::new(&inp), Path::new(&outp), &opts) {
        Ok(report) => to_c_string(transform_report_to_json(&report)),
        Err(e) => to_c_string(error_to_json(&e)),
    }
}
