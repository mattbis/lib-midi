// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

// 1p
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int};
use std::path::Path;
use std::slice;

// 2p
use crate::json::report_to_json;
use crate::types::{RootKey, ScaleType, ValidateOptions};
use crate::{midi_validate_bytes, midi_validate_file};

const VERSION_CSTR: &[u8] = concat!(env!("CARGO_PKG_VERSION"), "\0").as_bytes();

fn into_c_string(s: String) -> *mut c_char {
    let sanitized = s.replace('\0', "");
    match CString::new(sanitized) {
        Ok(cs) => cs.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

fn cstr_to_str<'a>(ptr: *const c_char) -> Option<&'a str> {
    if ptr.is_null() {
        return None;
    }
    // SAFETY: Caller guarantees `ptr` is null or points to a valid NUL-terminated C string.
    let cstr = unsafe { CStr::from_ptr(ptr) };
    cstr.to_str().ok()
}

fn build_options(
    strict: c_int,
    check_bum_notes: c_int,
    key_ptr: *const c_char,
    scale_ptr: *const c_char,
) -> ValidateOptions {
    let mut opts = ValidateOptions::default();
    opts.strict = strict != 0;
    opts.check_bum_notes = check_bum_notes != 0;
    if let Some(k) = cstr_to_str(key_ptr) {
        if !k.is_empty() {
            opts.key = RootKey::parse(k);
        }
    }
    if let Some(s) = cstr_to_str(scale_ptr) {
        if !s.is_empty() {
            opts.scale = ScaleType::parse(s);
        }
    }
    opts
}

#[no_mangle]
pub extern "C" fn mtz_midi_version() -> *const c_char {
    VERSION_CSTR.as_ptr() as *const c_char
}

#[no_mangle]
pub extern "C" fn mtz_midi_validate_bytes(
    data: *const u8,
    len: usize,
    strict: c_int,
    check_bum_notes: c_int,
    key: *const c_char,
    scale: *const c_char,
) -> *mut c_char {
    let bytes: &[u8] = if data.is_null() || len == 0 {
        &[]
    } else {
        // SAFETY: Caller guarantees `data` is valid for `len` readable bytes for the duration of this call.
        unsafe { slice::from_raw_parts(data, len) }
    };
    let opts = build_options(strict, check_bum_notes, key, scale);
    let report = midi_validate_bytes(bytes, &opts);
    into_c_string(report_to_json(&report))
}

#[no_mangle]
pub extern "C" fn mtz_midi_validate_file(
    path: *const c_char,
    strict: c_int,
    check_bum_notes: c_int,
    key: *const c_char,
    scale: *const c_char,
) -> *mut c_char {
    let Some(path_str) = cstr_to_str(path) else {
        return into_c_string(
            "{\"valid\":false,\"error_count\":1,\"warning_count\":0,\"info_count\":0,\"diagnostics\":[{\"severity\":\"error\",\"code\":\"E_INVALID_PATH\",\"track\":null,\"tick\":null,\"offset\":null,\"message\":\"Invalid or null UTF-8 file path\"}]}".to_string(),
        );
    };
    let opts = build_options(strict, check_bum_notes, key, scale);
    let json = match midi_validate_file(Path::new(path_str), &opts) {
        Ok(report) => report_to_json(&report),
        Err(err) => {
            let escaped = err.to_string().replace('\\', "\\\\").replace('"', "\\\"");
            format!(
                "{{\"valid\":false,\"error_count\":1,\"warning_count\":0,\"info_count\":0,\"diagnostics\":[{{\"severity\":\"error\",\"code\":\"E_IO\",\"track\":null,\"tick\":null,\"offset\":null,\"message\":\"{}\"}}]}}",
                escaped
            )
        }
    };
    into_c_string(json)
}

#[no_mangle]
pub extern "C" fn mtz_midi_free_string(ptr: *mut c_char) {
    if ptr.is_null() {
        return;
    }
    // SAFETY: `ptr` must have been allocated by `CString::into_raw` in this library and not yet freed.
    unsafe {
        drop(CString::from_raw(ptr));
    }
}
