// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

#[cfg(windows)]
mod winmm_impl {
    // 1p
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed};
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::{Duration, Instant};

    // 2p
    use crate::probe::{
        build_identity_request, build_midi_ci_discovery_request, parse_identity_reply,
        parse_midi_ci_reply, MidiPortInfo, MpeTrafficStats, PortDirection, ProbeReport,
    };

    const MMSYSERR_NOERROR: u32 = 0;
    const MMSYSERR_ALLOCATED: u32 = 4;
    const CALLBACK_FUNCTION: u32 = 0x0003_0000;
    const MIM_DATA: u32 = 0x3C3;
    const MIM_LONGDATA: u32 = 0x3C4;

    #[repr(C)]
    struct MidiInCapsW {
        w_mid: u16,
        w_pid: u16,
        v_driver_version: u32,
        sz_pname: [u16; 32],
        dw_support: u32,
    }

    #[repr(C)]
    struct MidiOutCapsW {
        w_mid: u16,
        w_pid: u16,
        v_driver_version: u32,
        sz_pname: [u16; 32],
        w_technology: u16,
        w_voices: u16,
        w_notes: u16,
        w_channel_mask: u16,
        dw_support: u32,
    }

    #[repr(C)]
    struct MidiHdr {
        lp_data: *mut u8,
        dw_buffer_length: u32,
        dw_bytes_recorded: u32,
        dw_user: usize,
        dw_flags: u32,
        lp_next: *mut MidiHdr,
        reserved: usize,
        dw_offset: u32,
        dw_reserved: [usize; 4],
    }

    #[link(name = "winmm")]
    extern "system" {
        fn midiInGetNumDevs() -> u32;
        fn midiInGetDevCapsW(u_device_id: usize, lp_caps: *mut MidiInCapsW, cb_caps: u32) -> u32;
        fn midiOutGetNumDevs() -> u32;
        fn midiOutGetDevCapsW(u_device_id: usize, lp_caps: *mut MidiOutCapsW, cb_caps: u32) -> u32;
        fn midiInOpen(
            lph_midi_in: *mut *mut c_void,
            u_device_id: u32,
            dw_callback: usize,
            dw_instance: usize,
            fdw_open: u32,
        ) -> u32;
        fn midiInClose(h_midi_in: *mut c_void) -> u32;
        fn midiInStart(h_midi_in: *mut c_void) -> u32;
        fn midiInStop(h_midi_in: *mut c_void) -> u32;
        fn midiInPrepareHeader(h_midi_in: *mut c_void, lp_hdr: *mut MidiHdr, cb_hdr: u32) -> u32;
        fn midiInUnprepareHeader(
            h_midi_in: *mut c_void,
            lp_hdr: *mut MidiHdr,
            cb_hdr: u32,
        ) -> u32;
        fn midiInAddBuffer(h_midi_in: *mut c_void, lp_hdr: *mut MidiHdr, cb_hdr: u32) -> u32;
        fn midiOutOpen(
            lph_midi_out: *mut *mut c_void,
            u_device_id: u32,
            dw_callback: usize,
            dw_instance: usize,
            fdw_open: u32,
        ) -> u32;
        fn midiOutClose(h_midi_out: *mut c_void) -> u32;
        fn midiOutPrepareHeader(h_midi_out: *mut c_void, lp_hdr: *mut MidiHdr, cb_hdr: u32) -> u32;
        fn midiOutUnprepareHeader(
            h_midi_out: *mut c_void,
            lp_hdr: *mut MidiHdr,
            cb_hdr: u32,
        ) -> u32;
        fn midiOutLongMsg(h_midi_out: *mut c_void, lp_hdr: *mut MidiHdr, cb_hdr: u32) -> u32;
    }

    struct CallbackState {
        traffic: MpeTrafficStats,
        sysex_replies: Vec<Vec<u8>>,
    }

    extern "system" fn midi_in_proc(
        _h_midi_in: *mut c_void,
        w_msg: u32,
        dw_instance: usize,
        dw_param1: usize,
        _dw_param2: usize,
    ) {
        if dw_instance == 0 {
            return;
        }
        // SAFETY: `dw_instance` points to a live `Mutex<CallbackState>` pinned for the duration of `midiInOpen..midiInClose`.
        let state_ref = unsafe { &*(dw_instance as *const Mutex<CallbackState>) };
        let Ok(mut guard) = state_ref.lock() else {
            return;
        };
        if w_msg == MIM_DATA {
            guard.traffic.observe_short_msg(dw_param1 as u32);
        } else if w_msg == MIM_LONGDATA && dw_param1 != 0 {
            // SAFETY: `dw_param1` is a valid `*const MidiHdr` passed by WinMM for `MIM_LONGDATA`.
            let hdr = unsafe { &*(dw_param1 as *const MidiHdr) };
            let len = hdr.dw_bytes_recorded as usize;
            if !hdr.lp_data.is_null() && len > 0 {
                // SAFETY: `lp_data` is valid for `dw_bytes_recorded` bytes.
                let slice = unsafe { std::slice::from_raw_parts(hdr.lp_data, len) };
                guard.sysex_replies.push(slice.to_vec());
            }
        }
    }

    fn utf16_to_string(buf: &[u16]) -> String {
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..end])
    }

    fn format_mm_error(code: u32) -> String {
        match code {
            MMSYSERR_NOERROR => "ok".to_owned(),
            MMSYSERR_ALLOCATED => "busy (held exclusively by another WinMM app)".to_owned(),
            other => format!("winmm error {other}"),
        }
    }

    pub fn list_ports() -> Vec<MidiPortInfo> {
        let mut out = Vec::new();
        // SAFETY: WinMM query functions with zeroed output structs.
        unsafe {
            let n_in = midiInGetNumDevs();
            for i in 0..n_in {
                let mut caps: MidiInCapsW = zeroed();
                if midiInGetDevCapsW(i as usize, &mut caps, size_of::<MidiInCapsW>() as u32)
                    == MMSYSERR_NOERROR
                {
                    out.push(MidiPortInfo {
                        direction: PortDirection::Input,
                        index: i,
                        name: utf16_to_string(&caps.sz_pname),
                        manufacturer_id: caps.w_mid,
                        product_id: caps.w_pid,
                        driver_version: caps.v_driver_version,
                    });
                }
            }
            let n_out = midiOutGetNumDevs();
            for i in 0..n_out {
                let mut caps: MidiOutCapsW = zeroed();
                if midiOutGetDevCapsW(i as usize, &mut caps, size_of::<MidiOutCapsW>() as u32)
                    == MMSYSERR_NOERROR
                {
                    out.push(MidiPortInfo {
                        direction: PortDirection::Output,
                        index: i,
                        name: utf16_to_string(&caps.sz_pname),
                        manufacturer_id: caps.w_mid,
                        product_id: caps.w_pid,
                        driver_version: caps.v_driver_version,
                    });
                }
            }
        }
        out
    }

    fn match_port<'a>(ports: &'a [MidiPortInfo], dir: PortDirection, query: &str) -> Option<&'a MidiPortInfo> {
        let q = query.trim().to_ascii_lowercase();
        if let Ok(idx) = q.parse::<u32>() {
            if let Some(p) = ports.iter().find(|p| p.direction == dir && p.index == idx) {
                return Some(p);
            }
        }
        ports
            .iter()
            .find(|p| p.direction == dir && p.name.to_ascii_lowercase() == q)
            .or_else(|| {
                ports
                    .iter()
                    .find(|p| p.direction == dir && p.name.to_ascii_lowercase().contains(&q))
            })
    }

    fn send_sysex_out(h_out: *mut c_void, payload: &[u8]) {
        let mut buf = payload.to_vec();
        // SAFETY: `hdr` points to `buf` which stays pinned and valid until `midiOutUnprepareHeader`.
        unsafe {
            let mut hdr: MidiHdr = zeroed();
            hdr.lp_data = buf.as_mut_ptr();
            hdr.dw_buffer_length = buf.len() as u32;
            if midiOutPrepareHeader(h_out, &mut hdr, size_of::<MidiHdr>() as u32) == MMSYSERR_NOERROR {
                let _ = midiOutLongMsg(h_out, &mut hdr, size_of::<MidiHdr>() as u32);
                thread::sleep(Duration::from_millis(20));
                let _ = midiOutUnprepareHeader(h_out, &mut hdr, size_of::<MidiHdr>() as u32);
            }
        }
    }

    pub fn probe_device(
        query: Option<&str>,
        send_sysex: bool,
        listen_ms: u64,
    ) -> Result<ProbeReport, String> {
        let ports = list_ports();
        let Some(q) = query else {
            return Ok(ProbeReport {
                os_backend: "winmm (Windows 10/11)",
                query: None,
                ports,
                input_open_ok: None,
                input_status: "not_requested".to_owned(),
                output_open_ok: None,
                output_status: "not_requested".to_owned(),
                protocol_guess: "list_only".to_owned(),
                identity: None,
                midi_ci: None,
                traffic: MpeTrafficStats::default(),
            });
        };

        let in_port = match_port(&ports, PortDirection::Input, q);
        let out_port = match_port(&ports, PortDirection::Output, q);
        if in_port.is_none() && out_port.is_none() {
            return Err(format!("No MIDI In/Out port matching '{q}'"));
        }

        let state = Arc::new(Mutex::new(CallbackState {
            traffic: MpeTrafficStats::default(),
            sysex_replies: Vec::new(),
        }));
        let state_ptr = Arc::as_ptr(&state) as usize;

        let mut h_in: *mut c_void = std::ptr::null_mut();
        let (input_open_ok, input_status) = if let Some(ip) = in_port {
            // SAFETY: `state_ptr` remains valid until `midiInClose` completes below.
            let rc = unsafe {
                midiInOpen(
                    &mut h_in,
                    ip.index,
                    midi_in_proc as *const () as usize,
                    state_ptr,
                    CALLBACK_FUNCTION,
                )
            };
            (Some(rc == MMSYSERR_NOERROR), format_mm_error(rc))
        } else {
            (None, "no_input_port".to_owned())
        };

        let mut h_out: *mut c_void = std::ptr::null_mut();
        let (output_open_ok, output_status) = if let Some(op) = out_port {
            // SAFETY: Standard WinMM open with null callback.
            let rc = unsafe { midiOutOpen(&mut h_out, op.index, 0, 0, 0) };
            (Some(rc == MMSYSERR_NOERROR), format_mm_error(rc))
        } else {
            (None, "no_output_port".to_owned())
        };

        let mut sysex_buf = vec![0u8; 512];
        // SAFETY: `sysex_hdr` and `sysex_buf` stay valid until `midiInStop`/`midiInUnprepareHeader`/`midiInClose`.
        let mut sysex_hdr: MidiHdr = unsafe { zeroed() };
        let mut hdr_prepared = false;

        if !h_in.is_null() {
            sysex_hdr.lp_data = sysex_buf.as_mut_ptr();
            sysex_hdr.dw_buffer_length = sysex_buf.len() as u32;
            // SAFETY: Valid `h_in` and `sysex_hdr`.
            unsafe {
                if midiInPrepareHeader(h_in, &mut sysex_hdr, size_of::<MidiHdr>() as u32)
                    == MMSYSERR_NOERROR
                {
                    hdr_prepared = true;
                    let _ = midiInAddBuffer(h_in, &mut sysex_hdr, size_of::<MidiHdr>() as u32);
                }
                let _ = midiInStart(h_in);
            }
        }

        if send_sysex && !h_out.is_null() {
            let id_req = build_identity_request();
            send_sysex_out(h_out, &id_req);
            let ci_req = build_midi_ci_discovery_request(0x0102_0304);
            send_sysex_out(h_out, &ci_req);
            thread::sleep(Duration::from_millis(250));
        }

        if listen_ms > 0 && !h_in.is_null() {
            let start = Instant::now();
            while start.elapsed() < Duration::from_millis(listen_ms) {
                thread::sleep(Duration::from_millis(25));
            }
        }

        if !h_in.is_null() {
            // SAFETY: Stop and close `h_in` before `state` drops.
            unsafe {
                let _ = midiInStop(h_in);
                if hdr_prepared {
                    let _ =
                        midiInUnprepareHeader(h_in, &mut sysex_hdr, size_of::<MidiHdr>() as u32);
                }
                let _ = midiInClose(h_in);
            }
        }
        if !h_out.is_null() {
            // SAFETY: Valid `h_out`.
            unsafe {
                let _ = midiOutClose(h_out);
            }
        }

        let guard = state.lock().map_err(|_| "Callback lock poisoned".to_owned())?;
        let identity = guard
            .sysex_replies
            .iter()
            .find_map(|s| parse_identity_reply(s));
        let midi_ci = guard
            .sysex_replies
            .iter()
            .find_map(|s| parse_midi_ci_reply(s));

        let protocol_guess = if guard.traffic.is_mpe_likely() {
            "MIDI 1.0 (MPE active)".to_owned()
        } else if let Some(ci) = &midi_ci {
            if ci.supports_protocol_negotiation {
                "MIDI 1.0 transport (hardware advertises MIDI-CI / MIDI 2.0 capable)".to_owned()
            } else {
                "MIDI 1.0 (MIDI-CI capable)".to_owned()
            }
        } else {
            "MIDI 1.0 (WinMM)".to_owned()
        };

        Ok(ProbeReport {
            os_backend: "winmm (Windows 10/11)",
            query: Some(q.to_owned()),
            ports,
            input_open_ok,
            input_status,
            output_open_ok,
            output_status,
            protocol_guess,
            identity,
            midi_ci,
            traffic: guard.traffic.clone(),
        })
    }
}

#[cfg(not(windows))]
mod winmm_impl {
    use crate::probe::{MidiPortInfo, ProbeReport};

    pub fn list_ports() -> Vec<MidiPortInfo> {
        Vec::new()
    }

    pub fn probe_device(
        _query: Option<&str>,
        _send_sysex: bool,
        _listen_ms: u64,
    ) -> Result<ProbeReport, String> {
        Err("WinMM device probe is only supported on Windows".to_owned())
    }
}

pub use winmm_impl::{list_ports, probe_device};
