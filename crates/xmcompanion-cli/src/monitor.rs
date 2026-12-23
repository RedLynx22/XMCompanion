//! Long-lived raw traffic monitor: proves what the headset does on a long session.
//!
//! It bypasses `MdrLink` on purpose so that *every* wire frame (ACK frames included)
//! is visible, and it tests the two recovery paths an app would try after the
//! headset goes silent: re-handshake on the same socket, then a fresh socket.

use std::time::{Duration, Instant};
use xmcompanion_core::commands;
use xmcompanion_core::models::{AncMode, HeadphoneModel, ProtocolVersion};
use xmcompanion_core::protocol::MdrFrame;
use xmcompanion_windows::{open_control_channel, ControlChannel, WindowsBluetoothManager};

use xmcompanion_core::protocol::{
    DATA_TYPE_ACK, WIRE_END_MARKER, WIRE_ESCAPE_BYTE, WIRE_START_MARKER,
};

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

const SILENCE_THRESHOLD: Duration = Duration::from_secs(20);
const QUERY_INTERVAL: Duration = Duration::from_secs(5);

pub async fn run(seconds: u64) -> Result<(), Box<dyn std::error::Error>> {
    let devices = WindowsBluetoothManager::discover_paired_sony_devices().await?;
    let device = devices
        .iter()
        .find(|d| d.is_connected)
        .or(devices.first())
        .ok_or("No paired Sony headphone found")?;
    let model = HeadphoneModel::from_device_name(&device.name);
    let prefer_v2 = model.protocol_version() == ProtocolVersion::V2;
    println!(
        "monitor start device={} mac={:012X} prefer_v2={} for {}s",
        device.name, device.mac_address, prefer_v2, seconds
    );

    let mut channel = open_control_channel(device.mac_address, prefer_v2)?;
    let start = Instant::now();
    let mut last_rx = start;
    let mut next_query = start;
    let mut rx_count: u64 = 0;
    let mut tx_count: u64 = 0;
    let mut battery: Option<u8> = None;
    let mut seq: u8 = 0;
    let mut buf = [0u8; 512];
    let mut current: Vec<u8> = Vec::with_capacity(64);
    let mut in_frame = false;
    let mut escaping = false;
    let mut phase = "probe";
    let mut silence_action_done = false;

    let send =
        |channel: &mut ControlChannel, payload: &[u8], tag: &str, seq: u8, tx_count: &mut u64| {
            let frame = if payload.len() == 2 && payload[0] == 0x00 && payload[1] == 0x00 {
                MdrFrame::new(0, payload.to_vec())
            } else {
                MdrFrame::new(seq, payload.to_vec())
            };
            match channel.send(&frame.encode_wire()) {
                Ok(n) => {
                    *tx_count += 1;
                    println!(
                        "t+{:06.1}s TX  {tag} seq={seq} {} ({} bytes)",
                        start.elapsed().as_secs_f32(),
                        hex(&frame.encode_wire()),
                        n
                    );
                }
                Err(e) => println!("t+{:06.1}s TXERR {tag}: {e}", start.elapsed().as_secs_f32()),
            }
        };

    send(&mut channel, &[0x00, 0x00], "handshake", 0, &mut tx_count);

    while start.elapsed() < Duration::from_secs(seconds) {
        match channel.try_receive(&mut buf) {
            Ok(0) => {}
            Ok(n) => {
                for &byte in &buf[..n] {
                    if escaping {
                        // Byte right after a 0x3D escape is escaped payload, never a
                        // marker; keep it raw so decode_wire unescapes the pair once.
                        current.push(byte);
                        escaping = false;
                        continue;
                    }
                    if byte == WIRE_START_MARKER {
                        current.clear();
                        in_frame = true;
                        continue;
                    }
                    if !in_frame {
                        continue;
                    }
                    if byte == WIRE_END_MARKER {
                        in_frame = false;
                        let mut packet = Vec::with_capacity(current.len() + 2);
                        packet.push(WIRE_START_MARKER);
                        packet.extend_from_slice(&current);
                        packet.push(WIRE_END_MARKER);
                        current.clear();
                        escaping = false;
                        match MdrFrame::decode_wire(&packet) {
                            Ok(frame) => {
                                rx_count += 1;
                                last_rx = Instant::now();
                                if frame.start_byte == DATA_TYPE_ACK {
                                    seq = frame.seq_no;
                                    println!(
                                        "t+{:06.1}s RX  ACK adopt-seq={} ({})",
                                        start.elapsed().as_secs_f32(),
                                        frame.seq_no,
                                        hex(&packet)
                                    );
                                } else {
                                    let ack = MdrFrame::new_ack(1u8.wrapping_sub(frame.seq_no));
                                    let _ = channel.send(&ack.encode_wire());
                                    println!(
                                        "t+{:06.1}s RX  DATA seq={} {} ({})",
                                        start.elapsed().as_secs_f32(),
                                        frame.seq_no,
                                        hex(&frame.payload),
                                        hex(&packet)
                                    );
                                    if frame.payload.len() >= 3 && frame.payload[0] == 0x11 {
                                        // Same decoder as the app/core, so the monitor
                                        // can never disagree with the dashboard about
                                        // the level (the old local heuristic invented a
                                        // x10 scale for raw <= 10 that no headset uses).
                                        if let Ok(info) =
                                            commands::parse_battery_response(&frame.payload)
                                        {
                                            battery = Some(info.percentage);
                                            println!(
                                                "           battery={:02X} -> {}%{}",
                                                frame.payload[2],
                                                info.percentage,
                                                if info.charging { " charging" } else { "" }
                                            );
                                        }
                                    }
                                }
                            }
                            Err(e) => println!(
                                "t+{:06.1}s RX  MALFORMED {} : {e}",
                                start.elapsed().as_secs_f32(),
                                hex(&packet)
                            ),
                        }
                        continue;
                    }
                    if byte == WIRE_ESCAPE_BYTE {
                        // Keep the escape char so decode_wire unescapes the 0x3D pair.
                        current.push(byte);
                        escaping = true;
                        continue;
                    }
                    current.push(byte);
                }
            }
            Err(e) => {
                println!(
                    "t+{:06.1}s SOCKET CLOSED/ERROR: {e} (rx={rx_count})",
                    start.elapsed().as_secs_f32()
                );
                break;
            }
        }

        if next_query.elapsed() >= QUERY_INTERVAL && channel.is_open() {
            next_query = Instant::now();
            match phase {
                "probe" => send(
                    &mut channel,
                    &commands::build_v1_battery_query(),
                    "battery",
                    seq,
                    &mut tx_count,
                ),
                "anc-a" => send(
                    &mut channel,
                    &commands::build_v1_ncasm_set(&AncMode::AmbientSound {
                        level: 7,
                        focus_on_voice: false,
                    }),
                    "anc-ambient",
                    seq,
                    &mut tx_count,
                ),
                "anc-b" => send(
                    &mut channel,
                    &commands::build_v1_ncasm_set(&AncMode::NoiseCanceling),
                    "anc-canceling",
                    seq,
                    &mut tx_count,
                ),
                _ => {}
            }
        }

        // Periodic ANC flip so the log also shows whether writes keep working.
        if start.elapsed() > Duration::from_secs(40)
            && start.elapsed() < Duration::from_secs(70)
            && phase == "probe"
        {
            phase = "anc-a";
        } else if start.elapsed() > Duration::from_secs(70) && phase == "anc-a" {
            phase = "anc-b";
        } else if start.elapsed() > Duration::from_secs(100) && phase == "anc-b" {
            phase = "probe";
        }

        // Recovery experiments after long silence.
        if last_rx.elapsed() > SILENCE_THRESHOLD && !silence_action_done {
            silence_action_done = true;
            println!(
                "t+{:06.1}s EVENT silence {}s -> re-handshake on same socket",
                start.elapsed().as_secs_f32(),
                last_rx.elapsed().as_secs_f32()
            );
            send(
                &mut channel,
                &[0x00, 0x00],
                "re-handshake",
                0,
                &mut tx_count,
            );
            let until = Instant::now() + Duration::from_secs(4);
            while Instant::now() < until {
                if let Ok(0) = channel.try_receive(&mut buf) {
                    std::thread::sleep(Duration::from_millis(50));
                    continue;
                }
                break;
            }
            send(
                &mut channel,
                &commands::build_v1_battery_query(),
                "battery-after-rehandshake",
                seq,
                &mut tx_count,
            );
        }
        if last_rx.elapsed() > SILENCE_THRESHOLD * 2 {
            println!(
                "t+{:06.1}s EVENT still silent -> reopen fresh socket",
                start.elapsed().as_secs_f32()
            );
            match open_control_channel(device.mac_address, prefer_v2) {
                Ok(c) => {
                    channel = c;
                    seq = 0;
                    send(
                        &mut channel,
                        &[0x00, 0x00],
                        "fresh-handshake",
                        0,
                        &mut tx_count,
                    );
                    send(
                        &mut channel,
                        &commands::build_v1_battery_query(),
                        "battery-fresh",
                        seq,
                        &mut tx_count,
                    );
                    last_rx = Instant::now();
                    silence_action_done = false;
                }
                Err(e) => {
                    println!(
                        "t+{:06.1}s EVENT fresh socket FAILED: {e}",
                        start.elapsed().as_secs_f32()
                    );
                    std::thread::sleep(Duration::from_secs(10));
                    continue;
                }
            }
        }

        std::thread::sleep(Duration::from_millis(25));
    }

    println!(
        "monitor end rx={rx_count} tx={tx_count} battery={:?} silence_for={:.1}s socket_open={}",
        battery,
        last_rx.elapsed().as_secs_f32(),
        channel.is_open()
    );
    Ok(())
}
