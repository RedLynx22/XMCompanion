use crate::bluetooth::WindowsBluetoothManager;
use crate::link::MdrLink;
use crate::winsock::open_control_channel;
use std::time::{Duration, Instant};
use xmcompanion_core::commands;
use xmcompanion_core::state::StateMachine;

#[derive(Debug, Clone)]
pub struct ProbeResult {
    pub device_name: String,
    pub mac_address: String,
    pub rfcomm_services_count: usize,
    pub control_channel_open: bool,
    pub handshake_ok: bool,
    pub answered: Vec<String>,
    pub silent: Vec<String>,
    pub battery_percent: Option<u8>,
    pub message: String,
    pub troubleshooting_steps: Vec<String>,
}

/// Open the Sony control channel over WinSock, run the v1 handshake and one
/// inquiry per feature, and report what the headset actually answers.
pub async fn run_diagnostic_probe() -> ProbeResult {
    let devices = match WindowsBluetoothManager::discover_paired_sony_devices().await {
        Ok(list) => list,
        Err(err) => {
            return ProbeResult {
                device_name: "None".to_string(),
                mac_address: "N/A".to_string(),
                rfcomm_services_count: 0,
                control_channel_open: false,
                handshake_ok: false,
                answered: Vec::new(),
                silent: Vec::new(),
                battery_percent: None,
                message: format!("Bluetooth enumeration failed: {err}"),
                troubleshooting_steps: vec![
                    "Open Windows Bluetooth settings and confirm the headset is paired".to_string(),
                    "Turn Bluetooth off and on again in Windows settings".to_string(),
                ],
            };
        }
    };

    let device = match devices.iter().find(|d| d.is_connected).or(devices.first()) {
        Some(device) => device.clone(),
        None => {
            return ProbeResult {
                device_name: "None".to_string(),
                mac_address: "N/A".to_string(),
                rfcomm_services_count: 0,
                control_channel_open: false,
                handshake_ok: false,
                answered: Vec::new(),
                silent: Vec::new(),
                battery_percent: None,
                message: "No paired Sony headphones found in Windows Bluetooth devices".to_string(),
                troubleshooting_steps: vec![
                    "Pair the headset in Windows Settings -> Bluetooth & devices".to_string(),
                    "Make sure the headset is powered on and not connected to another device"
                        .to_string(),
                ],
            };
        }
    };

    let steps = troubleshooting_steps();

    let channel = match open_control_channel(device.mac_address, false) {
        Ok(channel) => channel,
        Err(err) => {
            return ProbeResult {
                device_name: device.name.clone(),
                mac_address: format!("{:012X}", device.mac_address),
                rfcomm_services_count: device.rfcomm_services.len(),
                control_channel_open: false,
                handshake_ok: false,
                answered: Vec::new(),
                silent: Vec::new(),
                battery_percent: None,
                message: format!("Sony control channel unreachable: {err}"),
                troubleshooting_steps: steps,
            };
        }
    };

    let (mut link, frames_rx) = MdrLink::open(channel);

    let mut sm = StateMachine::new();
    let payloads = sm.build_bootstrap_frames();

    // The link serializes commands and waits for each ACK, so the burst is paced
    // by the headset itself.
    for payload in payloads {
        if link.send(&payload).is_err() {
            break;
        }
    }

    let deadline = Instant::now() + Duration::from_secs(8);
    while Instant::now() < deadline {
        match frames_rx.recv_timeout(Duration::from_millis(250)) {
            Ok(frame) => {
                if sm.handle_incoming_frame(&frame).is_err() {
                    tracing::warn!("Malformed frame in diagnostic probe");
                }
                // Discovering the touch-panel slot queues a follow-up touch GET;
                // drain and send it here just like the live I/O loop, otherwise the
                // probe never confirms touch support.
                for queued in sm.drain_outbound() {
                    if link.send(&queued).is_err() {
                        break;
                    }
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                sm.expire_pending();
                if !sm.has_pending() {
                    break;
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }

    sm.expire_pending();
    link.shutdown();

    let features = [
        "battery",
        "anc",
        "equalizer",
        "eq_bands",
        "dsee",
        "bluetooth_quality",
        "touch",
        "pause_when_removed",
        "auto_power_off",
        "speak_to_chat",
    ];
    let answered: Vec<String> = features
        .iter()
        .filter(|f| sm.state.capabilities.is_supported(f))
        .map(|f| f.to_string())
        .collect();
    let silent: Vec<String> = features
        .iter()
        .filter(|f| !sm.state.capabilities.is_supported(f))
        .map(|f| f.to_string())
        .collect();

    let handshake_ok = sm.channel_alive();
    let battery_percent = if sm.state.battery.reported {
        Some(sm.state.battery.percentage)
    } else {
        None
    };

    let message = if handshake_ok {
        format!(
            "Control channel open, {} of {} feature inquiries answered",
            answered.len(),
            answered.len() + silent.len()
        )
    } else {
        "Control channel opened but the headset never answered the handshake".to_string()
    };

    ProbeResult {
        device_name: device.name.clone(),
        mac_address: format!("{:012X}", device.mac_address),
        rfcomm_services_count: device.rfcomm_services.len(),
        control_channel_open: true,
        handshake_ok,
        answered,
        silent,
        battery_percent,
        message,
        troubleshooting_steps: if handshake_ok { Vec::new() } else { steps },
    }
}

fn troubleshooting_steps() -> Vec<String> {
    vec![
        "Make sure the headset is connected to this PC in Windows Bluetooth settings".to_string(),
        "Disconnect the headset from your phone (the control channel answers the device that is connected)".to_string(),
        "Power the headset off and on again, then retry".to_string(),
        "Remove and re-pair the headset if the control channel stays unreachable".to_string(),
    ]
}

/// Keep the command helpers referenced so the probe stays the single source of
/// truth for what the headset answers.
pub fn bootstrap_payloads() -> Vec<Vec<u8>> {
    let mut sm = StateMachine::new();
    sm.build_bootstrap_frames()
        .into_iter()
        .map(|payload| {
            let frame = sm.build_v1_set(payload);
            frame.payload
        })
        .collect()
}

/// Expose the v1 command builder for CLI experiments.
pub fn v1_battery_query() -> Vec<u8> {
    commands::build_v1_battery_query()
}
