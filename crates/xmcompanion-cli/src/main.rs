mod framing;
mod monitor;

use clap::{Parser, Subcommand};
use std::time::{Duration, Instant};
use xmcompanion_core::commands;
use xmcompanion_core::models::{
    AncDescriptor, AncMode, EqPreset, EqualizerState, HeadphoneModel, ProtocolVersion,
};
use xmcompanion_core::protocol::MdrFrame;
use xmcompanion_core::state::StateMachine;
use xmcompanion_core::transport::{MockTransport, Transport};
use xmcompanion_windows::{
    open_control_channel, run_diagnostic_probe, AudioEndpointSanitizer, MdrLink,
    WindowsBluetoothManager,
};

#[derive(Parser, Debug)]
#[command(name = "xmcompanion-cli")]
#[command(about = "XMCompanion Diagnostic Probe & Command Utility", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Probe the local Windows environment: control channel, handshake, feature replies
    Probe,
    /// List all paired Bluetooth devices matching Sony signatures
    Devices,
    /// Inspect active Windows audio render endpoints and check for Hands-Free degradation
    Audio,
    /// Enforce Stereo A2DP default audio endpoint routing
    EnforceA2dp,
    /// Run invariant verification against the core MDR protocol parser
    VerifyCore,
    /// Open the live control channel and print the state the headset reports
    Status,
    /// Send one live command and print the headset reply (anc, eq, dsee, quality, touch, pause, autooff, speak, off)
    Set {
        /// Which setting to write
        what: String,
        /// Value: anc mode (off|nc|ambient|wind), EQ preset, or on/off
        value: String,
    },
    /// Send raw command payloads (hex, spaces allowed) and print every reply
    Raw {
        /// One or more payloads, each quoted, e.g. "d8 d1 01 00" "d6 d1"
        payloads: Vec<String>,
    },
    /// Start or cancel the NC optimizer calibration (start|cancel) and watch progress
    Optimizer {
        /// "start" to begin the calibration, "cancel" to abort it
        action: String,
    },
    /// Log every wire frame for N seconds and test recovery after silence
    Monitor {
        /// Seconds to keep the channel open and poll
        seconds: u64,
    },
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();
    let cli = Cli::parse();

    match cli.command {
        Commands::Probe => {
            let result = run_diagnostic_probe().await;
            println!(
                "Device:      {} ({})",
                result.device_name, result.mac_address
            );
            println!(
                "Channel:     {}",
                if result.control_channel_open {
                    "open"
                } else {
                    "unreachable"
                }
            );
            println!(
                "Handshake:   {}",
                if result.handshake_ok {
                    "answered"
                } else {
                    "no reply"
                }
            );
            println!("Answered:    {}", result.answered.join(", "));
            println!("Silent:      {}", result.silent.join(", "));
            if let Some(pct) = result.battery_percent {
                println!("Battery:     {pct}%");
            }
            println!("Message:     {}", result.message);
            for step in &result.troubleshooting_steps {
                println!("  - {step}");
            }
        }
        Commands::Devices => {
            let devices = WindowsBluetoothManager::discover_paired_sony_devices().await?;
            println!("Discovered {} paired Sony device(s):", devices.len());
            for d in devices {
                println!(
                    "Name: {:30} MAC: {:012X} Connected: {} Services: {}",
                    d.name,
                    d.mac_address,
                    d.is_connected,
                    d.rfcomm_services.len()
                );
            }
        }
        Commands::Audio => {
            let endpoints = AudioEndpointSanitizer::enumerate_render_endpoints()?;
            println!("Active Audio Render Endpoints ({}):", endpoints.len());
            for ep in endpoints {
                let status = if ep.is_hands_free {
                    "HANDS-FREE"
                } else {
                    "STEREO"
                };
                let def = if ep.is_default { "*DEFAULT*" } else { "" };
                println!("[{:10}] {:9} {}", status, def, ep.id);
            }
        }
        Commands::EnforceA2dp => match AudioEndpointSanitizer::enforce_stereo_a2dp(None) {
            Ok(id) => println!("Successfully enforced Stereo A2DP default endpoint: {id}"),
            Err(e) => println!("Could not enforce Stereo A2DP endpoint: {e}"),
        },
        Commands::VerifyCore => {
            println!("Verifying core protocol state machine with mock transport...");
            let mut sm = StateMachine::new();
            let mut mock = MockTransport::new();

            let frame = sm.set_anc(xmcompanion_core::models::AncMode::NoiseCanceling);
            mock.send(&frame.encode_wire()).await?;
            println!("Sent ANC set frame: {:02X?}", frame.encode_wire());

            let incoming = MdrFrame::new(1, vec![0x02, 0x01, 88, 0x00]);
            sm.handle_incoming_frame(&incoming)
                .map_err(std::io::Error::other)?;
            assert_eq!(sm.state.battery.percentage, 88);
            println!("Core invariant verification: PASS");
        }
        Commands::Status => {
            let mut session = LiveSession::open().await?;
            session.bootstrap()?;
            session.pump(Duration::from_secs(6))?;
            println!(
                "Identity:    model={:?} firmware={:?}",
                session.sm.state.model_name, session.sm.state.firmware_version
            );
            println!("{}", session.sm.state.battery_line());
            println!(
                "Upscaling:   type={:?} status={:?}  mdr_codec={:?}",
                session.sm.state.upscaling_effect_type,
                session.sm.state.upscaling_effect_status,
                session.sm.state.mdr_codec
            );
            println!(
                "NC optimizer: {}",
                session
                    .sm
                    .state
                    .nc_optimizer_status
                    .map(commands::nc_optimizer_status_name)
                    .unwrap_or("not reported")
            );
            println!(
                "Functions:   {} (0x07 support-function list)",
                session
                    .sm
                    .state
                    .supported_functions
                    .iter()
                    .map(|f| format!("{f:#04x}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            );
            println!("ANC:         {:?}", session.sm.state.anc);
            println!(
                "EQ:          {:?} bands {:?}",
                session.sm.state.equalizer.preset, session.sm.state.equalizer.bands
            );
            println!(
                "Settings:    touch={} pause={} auto_off={} speak_to_chat={}",
                session.sm.state.settings.touch_sensor_enabled,
                session.sm.state.settings.pause_when_removed,
                session.sm.state.settings.auto_power_off,
                session.sm.state.settings.speak_to_chat
            );
            println!(
                "Audio:       dsee={:?} stable_connection={:?}",
                session.sm.state.settings.audio.dsee,
                session.sm.state.settings.audio.stable_connection
            );
            println!(
                "Supported:   {}",
                [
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
                    "wind_reduction"
                ]
                .iter()
                .filter(|f| session.sm.state.capabilities.is_supported(f))
                .copied()
                .collect::<Vec<_>>()
                .join(", ")
            );
        }
        Commands::Monitor { seconds } => {
            monitor::run(seconds).await?;
        }
        Commands::Raw { payloads } => {
            let mut parsed = Vec::new();
            for text in &payloads {
                let mut bytes = Vec::new();
                for part in text.split(|c: char| c.is_whitespace() || c == ',' || c == '-') {
                    if part.is_empty() {
                        continue;
                    }
                    let value = u8::from_str_radix(part.trim(), 16)
                        .map_err(|e| format!("bad hex byte '{part}': {e}"))?;
                    bytes.push(value);
                }
                if bytes.is_empty() {
                    return Err(format!("empty payload {text:?}").into());
                }
                if is_forbidden_firmware_opcode(bytes[0]) {
                    return Err(format!(
                        "refusing firmware-update opcode 0x{:02X} (ADR 0002: never send UPDT 0x36/0x37)",
                        bytes[0]
                    )
                    .into());
                }
                parsed.push(bytes);
            }

            let mut session = LiveSession::open().await?;
            session.bootstrap()?;
            for payload in &parsed {
                println!("TX {}", hex(payload));
                session
                    .link
                    .send(payload)
                    .map_err(|_| std::io::Error::other("control channel closed"))?;
                std::thread::sleep(Duration::from_millis(350));
            }
            session.pump(Duration::from_secs(3))?;
            println!(
                "State now:   ANC {:?} | EQ {:?} | touch={} dsee={:?} pause={} auto_off={}",
                session.sm.state.anc,
                session.sm.state.equalizer.preset,
                session.sm.state.settings.touch_sensor_enabled,
                session.sm.state.settings.audio.dsee,
                session.sm.state.settings.pause_when_removed,
                session.sm.state.settings.auto_power_off,
            );
        }
        Commands::Optimizer { action } => {
            let control = match action.to_lowercase().as_str() {
                "start" => commands::opcodes::OPT_CONTROL_START,
                "cancel" => commands::opcodes::OPT_CONTROL_CANCEL,
                _ => {
                    return Err(format!(
                        "Unknown optimizer action '{action}' (use start or cancel)"
                    )
                    .into())
                }
            };
            let mut session = LiveSession::open().await?;
            session.bootstrap()?;
            let payload = commands::build_v1_nc_optimizer_set(control);
            println!("TX {}", hex(&payload));
            session
                .link
                .send(&payload)
                .map_err(|_| std::io::Error::other("control channel closed"))?;
            // Observe continuously (no early break on silence) so every phase
            // notification during the calibration is captured. OPT status frames
            // (0x83 RET / 0x85 NTFY) are decoded inline for clarity. Stop early
            // once the optimizer reports END (17); otherwise cap at 45 s.
            let deadline = Instant::now() + Duration::from_secs(45);
            let mut completed = false;
            while Instant::now() < deadline && !completed {
                match session.frames.recv_timeout(Duration::from_millis(300)) {
                    Ok(frame) => {
                        let payload = &frame.payload;
                        println!("RX {:02X?}", payload);
                        if payload.len() >= 4
                            && (payload[0] == commands::opcodes::V1_OPT_STATUS_RET
                                || payload[0] == commands::opcodes::V1_OPT_STATUS_NOTIFY)
                        {
                            if let Some((_, st)) = commands::parse_v1_nc_optimizer_status(payload) {
                                println!(
                                    "   -> NC optimizer: {}",
                                    commands::nc_optimizer_status_name(st)
                                );
                                if st == 17 {
                                    completed = true; // OPTIMIZER_END
                                }
                            }
                        }
                        let _ = session.sm.handle_incoming_frame(&frame);
                        for queued in session.sm.drain_outbound() {
                            let _ = session.link.send(&queued);
                        }
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
            println!(
                "NC optimizer (final): {}",
                session
                    .sm
                    .state
                    .nc_optimizer_status
                    .map(commands::nc_optimizer_status_name)
                    .unwrap_or("not reported")
            );
        }
        Commands::Set { what, value } => {
            let mut session = LiveSession::open().await?;
            session.bootstrap()?;

            // Read the headset's own replies first: an ANC write must echo the NC/ASM
            // descriptors the device reports, or it is silently ignored.
            session.pump(Duration::from_millis(1200))?;
            let descriptor = session.sm.state.anc_descriptor;
            println!("NC/ASM descriptors: {:?}", descriptor);
            let payloads = build_set_payloads(&what, &value, descriptor, &mut session.sm)?;
            for payload in payloads {
                println!("TX {}", hex(&payload));
                session
                    .link
                    .send(&payload)
                    .map_err(|_| std::io::Error::other("control channel closed"))?;
            }
            session.pump(Duration::from_secs(4))?;
            println!(
                "State now:   ANC {:?} | EQ {:?}",
                session.sm.state.anc, session.sm.state.equalizer.preset
            );
        }
    }

    Ok(())
}

/// Firmware-update (UPDT) opcodes that ADR 0002 forbids sending: 0x36/0x37 can
/// initiate or transfer a firmware update and brick the headset. The `raw`
/// diagnostic escape hatch must never be able to trigger one.
fn is_forbidden_firmware_opcode(opcode: u8) -> bool {
    matches!(opcode, 0x36 | 0x37)
}

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Live MDR session over the WinSock control channel.
struct LiveSession {
    link: MdrLink,
    frames: std::sync::mpsc::Receiver<MdrFrame>,
    sm: StateMachine,
}

impl LiveSession {
    async fn open() -> Result<Self, Box<dyn std::error::Error>> {
        let devices = WindowsBluetoothManager::discover_paired_sony_devices().await?;
        let device = devices
            .iter()
            .find(|d| d.is_connected)
            .or(devices.first())
            .ok_or("No paired Sony headphone found in Windows Bluetooth devices")?;

        let model = HeadphoneModel::from_device_name(&device.name);
        let prefer_v2 = model.protocol_version() == ProtocolVersion::V2;

        let channel = open_control_channel(device.mac_address, prefer_v2)
            .map_err(|e| format!("Control channel for {} failed: {e}", device.name))?;
        let (link, frames) = MdrLink::open(channel);

        let mut sm = StateMachine::new();
        sm.state.device_name = Some(device.name.clone());
        sm.state.mac_address = Some(format!("{:012X}", device.mac_address));
        sm.state.model = Some(model);
        sm.state.protocol = Some(if prefer_v2 {
            ProtocolVersion::V2
        } else {
            ProtocolVersion::V1
        });

        Ok(Self { link, frames, sm })
    }

    fn bootstrap(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let handshake = self.sm.build_handshake_frame();
        self.link
            .send(&handshake)
            .map_err(|_| std::io::Error::other("control channel closed"))?;

        // The headset ignores every other command until the handshake is answered.
        let deadline = Instant::now() + Duration::from_millis(1500);
        while !self.sm.channel_alive() && Instant::now() < deadline {
            match self.frames.recv_timeout(Duration::from_millis(150)) {
                Ok(frame) => {
                    println!("RX {:02X?}", frame.payload);
                    let _ = self.sm.handle_incoming_frame(&frame);
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }

        for payload in self.sm.build_query_frames() {
            self.link
                .send(&payload)
                .map_err(|_| std::io::Error::other("control channel closed"))?;
            std::thread::sleep(Duration::from_millis(120));
        }
        Ok(())
    }

    /// Read frames until `until` elapses with nothing incoming.
    fn pump(&mut self, until: Duration) -> Result<(), Box<dyn std::error::Error>> {
        let start = Instant::now();
        while start.elapsed() < until {
            match self.frames.recv_timeout(Duration::from_millis(400)) {
                Ok(frame) => {
                    println!("RX {:02X?}", frame.payload);
                    let _ = self.sm.handle_incoming_frame(&frame);
                    // Send anything the state machine queued (e.g. the touch GET
                    // that follows touch-panel slot discovery) so state stays fresh.
                    for payload in self.sm.drain_outbound() {
                        let _ = self.link.send(&payload);
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    self.sm.expire_pending();
                    if !self.sm.has_pending() && start.elapsed() > Duration::from_secs(2) {
                        break;
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        self.sm.expire_pending();
        Ok(())
    }
}

impl Drop for LiveSession {
    fn drop(&mut self) {
        self.link.shutdown();
    }
}

fn build_set_payloads(
    what: &str,
    value: &str,
    descriptor: Option<AncDescriptor>,
    sm: &mut StateMachine,
) -> Result<Vec<Vec<u8>>, Box<dyn std::error::Error>> {
    let onoff = |v: &str| matches!(v.to_lowercase().as_str(), "on" | "1" | "true" | "yes");

    match what.to_lowercase().as_str() {
        "anc" => {
            let mode = match value.to_lowercase().as_str() {
                "off" => AncMode::Off,
                "ambient" => AncMode::AmbientSound { level: 5, focus_on_voice: false },
                "wind" => AncMode::WindNoiseReduction,
                _ => AncMode::NoiseCanceling,
            };
            Ok(vec![commands::build_v1_ncasm_set_with(&mode, descriptor)])
        }
        "eq" => {
            let preset = match value.to_lowercase().as_str() {
                "off" => EqPreset::Off,
                "bright" => EqPreset::Bright,
                "excited" => EqPreset::Excited,
                "mellow" => EqPreset::Mellow,
                "relaxed" => EqPreset::Relaxed,
                "vocal" => EqPreset::Vocal,
                "treble" => EqPreset::TrebleBoost,
                "bass" => EqPreset::BassBoost,
                "speech" => EqPreset::Speech,
                "manual" => EqPreset::Manual,
                "custom1" => EqPreset::Custom1,
                "custom2" => EqPreset::Custom2,
                _ => return Err("Unknown EQ preset".into()),
            };
            Ok(commands::build_v1_equalizer_set(&EqualizerState {
                preset,
                bands: [0; 6],
            }))
        }
        "dsee" => Ok(vec![commands::build_v1_dsee_set(onoff(value))]),
        "quality" => Ok(vec![commands::build_v1_bluetooth_quality_set(onoff(value))]),
        "touch" => Ok(vec![sm.set_v1_touch(onoff(value))]),
        "pause" => Ok(vec![commands::build_v1_pause_set(onoff(value))]),
        "autooff" => Ok(vec![commands::build_v1_auto_off_set(onoff(value))]),
        "speak" => Ok(vec![commands::build_v1_speak_to_chat_set(onoff(value))]),
        "off" => Ok(vec![commands::build_v1_power_off()]),
        other => Err(format!("Unknown setting '{other}' (use anc, eq, dsee, quality, touch, pause, autooff, speak, off)").into()),
    }
}

#[cfg(test)]
mod tests {
    use super::is_forbidden_firmware_opcode;

    #[test]
    fn rejects_firmware_update_opcodes() {
        assert!(is_forbidden_firmware_opcode(0x36));
        assert!(is_forbidden_firmware_opcode(0x37));
    }

    #[test]
    fn allows_non_firmware_opcodes() {
        for opcode in [0x34, 0x35, 0x22, 0x12, 0x68, 0x58, 0x01] {
            assert!(!is_forbidden_firmware_opcode(opcode));
        }
    }
}
