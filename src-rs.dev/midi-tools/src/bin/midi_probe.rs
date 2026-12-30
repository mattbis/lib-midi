// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

// 1p
use std::env;
use std::process;

// 2p
use mtz_midi_tools::json::{error_to_json, probe_report_to_json};
use mtz_midi_tools::probe_winmm::probe_device;

fn print_help() {
    println!(
        "midi-probe — Windows 10/11 WinMM MIDI device presence, port health, and protocol probe\n\
         USAGE:\n  midi-probe [--list | --device <name|index>] [OPTIONS]\n\
         OPTIONS:\n\
           --list                    List all WinMM MIDI input/output ports\n\
           -d, --device <name|idx>   Verify a device by name substring or port index\n\
           --sysex                   Send Universal Identity + MIDI-CI Discovery SysEx\n\
           --listen <ms>             Listen for live MIDI/MPE traffic for N milliseconds\n\
           --json                    Print JSON output\n\
           -h, --help                Show help"
    );
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        print_help();
        return;
    }

    let mut device: Option<String> = None;
    let mut send_sysex = false;
    let mut listen_ms = 0u64;
    let mut json_out = false;
    let mut i = 0;

    while i < args.len() {
        match args[i].as_str() {
            "--list" => device = None,
            "-d" | "--device" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    device = Some(v.clone());
                }
            }
            "--sysex" => send_sysex = true,
            "--listen" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| s.parse().ok()) {
                    listen_ms = v;
                }
            }
            "--json" => json_out = true,
            s if !s.starts_with('-') && device.is_none() => device = Some(s.to_owned()),
            other => {
                eprintln!("Unknown argument: {other}");
                process::exit(2);
            }
        }
        i += 1;
    }

    match probe_device(device.as_deref(), send_sysex, listen_ms) {
        Ok(report) if json_out => println!("{}", probe_report_to_json(&report)),
        Ok(report) => {
            if report.query.is_none() {
                println!("MIDI Ports ({}):", report.os_backend);
                for p in &report.ports {
                    println!(
                        "  [{:6}] #{:<2} {} (mid=0x{:04X}, pid=0x{:04X})",
                        p.direction.as_str(),
                        p.index,
                        p.name,
                        p.manufacturer_id,
                        p.product_id
                    );
                }
            } else {
                println!(
                    "Probe {:?} ({}):\n  Input:  {}\n  Output: {}\n  Proto:  {}",
                    report.query.as_deref().unwrap_or(""),
                    report.os_backend,
                    report.input_status,
                    report.output_status,
                    report.protocol_guess
                );
                if let Some(id) = &report.identity {
                    println!(
                        "  SysEx Identity: mfr={:02X?} family=0x{:04X} member=0x{:04X}",
                        id.manufacturer_bytes, id.family, id.member
                    );
                }
                if let Some(ci) = &report.midi_ci {
                    println!(
                        "  MIDI-CI: muid=0x{:08X} protocol_neg={} profile_cfg={}",
                        ci.source_muid, ci.supports_protocol_negotiation, ci.supports_profile_config
                    );
                }
                if report.traffic.total_messages > 0 {
                    println!(
                        "  Live Traffic: msgs={} channels=0x{:04X} mpe_likely={}",
                        report.traffic.total_messages,
                        report.traffic.channels_seen_mask,
                        report.traffic.is_mpe_likely()
                    );
                }
            }
        }
        Err(e) if json_out => {
            println!("{}", error_to_json(&e));
            process::exit(1);
        }
        Err(e) => {
            eprintln!("Error: {e}");
            process::exit(1);
        }
    }
}
