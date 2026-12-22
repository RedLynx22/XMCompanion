use crate::commands::{self, opcodes};
use crate::models::{
    AncDescriptor, AncMode, BatteryInfo, DeviceSettings, EqualizerState, HeadphoneModel,
    ProtocolVersion,
};
use crate::protocol::{MdrFrame, DATA_TYPE_ACK};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConnectionStatus {
    Disconnected,
    Connecting,
    Handshaking,
    Connected,
    Degraded(String),
}

/// Which features the headset actually answers.
///
/// `None` means the inquiry is still pending; `Some(false)` means the headset
/// stayed silent (or is on a protocol generation without that command), which the
/// UI uses to hide the control instead of showing a fake toggle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Capabilities {
    pub handshake: Option<bool>,
    pub battery: Option<bool>,
    pub anc: Option<bool>,
    pub equalizer: Option<bool>,
    /// Reply carried the six band values (custom EQ editable).
    pub eq_bands: Option<bool>,
    pub dsee: Option<bool>,
    pub bluetooth_quality: Option<bool>,
    pub touch: Option<bool>,
    pub pause_when_removed: Option<bool>,
    pub auto_power_off: Option<bool>,
    pub speak_to_chat: Option<bool>,
    /// Single-NC wind reduction exists only on MDR v2 (WH-1000XM5 and later).
    pub wind_reduction: Option<bool>,
}

impl Capabilities {
    pub fn is_supported(&self, feature: &str) -> bool {
        match feature {
            "battery" => self.battery == Some(true),
            "anc" => self.anc == Some(true),
            "equalizer" => self.equalizer == Some(true),
            "eq_bands" => self.eq_bands == Some(true),
            "dsee" => self.dsee == Some(true),
            "bluetooth_quality" => self.bluetooth_quality == Some(true),
            "touch" => self.touch == Some(true),
            "pause_when_removed" => self.pause_when_removed == Some(true),
            "auto_power_off" => self.auto_power_off == Some(true),
            "speak_to_chat" => self.speak_to_chat == Some(true),
            "wind_reduction" => self.wind_reduction == Some(true),
            _ => false,
        }
    }

    pub fn is_pending(&self, feature: &str) -> bool {
        let value = match feature {
            "battery" => self.battery,
            "anc" => self.anc,
            "equalizer" => self.equalizer,
            "eq_bands" => self.eq_bands,
            "dsee" => self.dsee,
            "bluetooth_quality" => self.bluetooth_quality,
            "touch" => self.touch,
            "pause_when_removed" => self.pause_when_removed,
            "auto_power_off" => self.auto_power_off,
            "speak_to_chat" => self.speak_to_chat,
            "wind_reduction" => self.wind_reduction,
            _ => Some(false),
        };
        value.is_none()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeadphoneState {
    pub status: ConnectionStatus,
    pub model: Option<HeadphoneModel>,
    pub protocol: Option<ProtocolVersion>,
    pub device_name: Option<String>,
    pub mac_address: Option<String>,
    pub battery: BatteryInfo,
    pub anc: AncMode,
    /// NC/ASM descriptors as last reported by the headset; writes echo them.
    pub anc_descriptor: Option<AncDescriptor>,
    /// General-settings slot that holds the earcup touch panel, discovered via the
    /// `0xD0` capability queries (firmware-specific). None until discovery runs.
    pub touch_slot: Option<u8>,
    /// Setting type of the touch panel (BOOLEAN/LIST), discovered alongside the slot;
    /// set frames echo it.
    pub touch_descriptor: Option<u8>,
    /// `FunctionType` bytecodes the headset reports it implements (from the
    /// `0x07` support-function reply). Empty until that query lands; this is the
    /// one-shot auto-discovery of every feature the device exposes.
    pub supported_functions: Vec<u8>,
    /// Model name reported by the headset (`0x05`/`0x01`), e.g. "WH-1000XM3".
    pub model_name: Option<String>,
    /// Firmware version reported by the headset (`0x05`/`0x02`), e.g. "4.5.2".
    pub firmware_version: Option<String>,
    /// Upscaling-effect type (`0x15` byte 2): 0=DSEE_HX, 1=DSEE, 2=DSEE_HX_AI.
    pub upscaling_effect_type: Option<u8>,
    /// Upscaling-effect status (`0x15` byte 3): 0=OFF, 1=VALID, 2=INVALID.
    pub upscaling_effect_status: Option<u8>,
    /// Codec negotiated over A2DP as reported by the headset itself (`0x19`
    /// byte 2): 0=unsettled, 1=SBC, 2=AAC, 16=LDAC, 32=aptX, 33=aptX HD. The
    /// MDR source; the AltA2DP registry stays the richer one when that driver
    /// is installed.
    pub mdr_codec: Option<u8>,
    /// NC optimizer calibration state (`0x83` byte 3): 0=IDLE,
    /// 1=IN_PROGRESS_OF_PERSONAL, 2=IN_PROGRESS_OF_BAROMETRIC_PRESSURE,
    /// 16=OPTIMIZING, 17=OPTIMIZER_END. None until the `0x82/0x83` query lands.
    pub nc_optimizer_status: Option<u8>,
    pub equalizer: EqualizerState,
    pub settings: DeviceSettings,
    pub capabilities: Capabilities,
}

impl Default for HeadphoneState {
    fn default() -> Self {
        Self {
            status: ConnectionStatus::Disconnected,
            model: None,
            protocol: None,
            device_name: None,
            mac_address: None,
            battery: BatteryInfo::default(),
            anc: AncMode::default(),
            anc_descriptor: None,
            touch_slot: None,
            touch_descriptor: None,
            supported_functions: Vec::new(),
            model_name: None,
            firmware_version: None,
            upscaling_effect_type: None,
            upscaling_effect_status: None,
            mdr_codec: None,
            nc_optimizer_status: None,
            equalizer: EqualizerState::default(),
            settings: DeviceSettings::default(),
            capabilities: Capabilities::default(),
        }
    }
}

impl HeadphoneState {
    /// Reset everything except the device identity, so a reconnect starts from
    /// what the headset reports instead of the previous session's values.
    pub fn reset_for_reconnect(&mut self) {
        self.status = ConnectionStatus::Connecting;
        self.battery = BatteryInfo::default();
        self.anc_descriptor = None;
        self.touch_slot = None;
        self.touch_descriptor = None;
        self.supported_functions.clear();
        self.model_name = None;
        self.firmware_version = None;
        self.upscaling_effect_type = None;
        self.upscaling_effect_status = None;
        self.mdr_codec = None;
        self.nc_optimizer_status = None;
        self.capabilities = Capabilities::default();
    }

    /// Human-readable battery line; never invents a level before the headset answers.
    pub fn battery_line(&self) -> String {
        if self.battery.reported {
            let charging = if self.battery.charging {
                " charging"
            } else {
                ""
            };
            format!("Battery:     {}%{}", self.battery.percentage, charging)
        } else {
            "Battery:     no reply from the headset".to_string()
        }
    }

    /// Connection status without the battery: the tray tooltip and the menu header add
    /// the battery themselves, and Windows repeats the tooltip in the hover flyout.
    pub fn connection_label(&self) -> String {
        match &self.status {
            ConnectionStatus::Disconnected => "Disconnected".to_string(),
            ConnectionStatus::Connecting => "Connecting…".to_string(),
            ConnectionStatus::Handshaking => "Handshaking…".to_string(),
            ConnectionStatus::Connected => "Connected".to_string(),
            ConnectionStatus::Degraded(reason) => format!("Degraded: {reason}"),
        }
    }

    pub fn status_label(&self) -> String {
        match &self.status {
            ConnectionStatus::Disconnected => "Disconnected".to_string(),
            ConnectionStatus::Connecting => "Connecting…".to_string(),
            ConnectionStatus::Handshaking => "Handshaking…".to_string(),
            ConnectionStatus::Connected => {
                if self.battery.reported {
                    format!("Connected • {}%", self.battery.percentage)
                } else {
                    "Connected".to_string()
                }
            }
            ConnectionStatus::Degraded(reason) => format!("Degraded: {reason}"),
        }
    }
}

pub struct StateMachine {
    pub state: HeadphoneState,
    seq: u8,
    /// Inquiries waiting for an answer, with the instant they stop counting as
    /// "pending" and become unsupported.
    pending: Vec<(&'static str, Instant)>,
    /// Frames the state machine needs sent next (e.g. the touch GET queued once
    /// the touch-panel slot is discovered). The I/O loop drains and sends these.
    pending_outbound: Vec<Vec<u8>>,
}

const INQUIRY_TIMEOUT: Duration = Duration::from_secs(4);

impl StateMachine {
    pub fn new() -> Self {
        Self {
            state: HeadphoneState::default(),
            seq: 0,
            pending: Vec::new(),
            pending_outbound: Vec::new(),
        }
    }

    /// Take the frames queued for sending (e.g. the touch GET that follows
    /// touch-panel slot discovery). The I/O loop calls this after each frame.
    pub fn drain_outbound(&mut self) -> Vec<Vec<u8>> {
        std::mem::take(&mut self.pending_outbound)
    }

    pub fn next_seq(&mut self) -> u8 {
        let seq = self.seq;
        self.seq = self.seq.wrapping_add(1);
        seq
    }

    pub fn current_seq(&self) -> u8 {
        self.seq
    }

    /// The headset dictates the sequence number used by the next frame: every ACK
    /// carries the value the following command must use.
    pub fn adopt_seq(&mut self, seq: u8) {
        self.seq = seq;
    }

    /// Register an inquiry so its capability flips to unsupported if the headset
    /// never answers.
    pub fn expect(&mut self, feature: &'static str) {
        if self.state.capabilities.is_supported(feature) {
            return;
        }
        self.pending.retain(|(f, _)| *f != feature);
        self.pending
            .push((feature, Instant::now() + INQUIRY_TIMEOUT));
    }

    pub fn mark_supported(&mut self, feature: &'static str) {
        self.pending.retain(|(f, _)| *f != feature);
        let caps = &mut self.state.capabilities;
        match feature {
            "handshake" => caps.handshake = Some(true),
            "battery" => caps.battery = Some(true),
            "anc" => caps.anc = Some(true),
            "equalizer" => caps.equalizer = Some(true),
            "eq_bands" => caps.eq_bands = Some(true),
            "dsee" => caps.dsee = Some(true),
            "bluetooth_quality" => caps.bluetooth_quality = Some(true),
            "touch" => caps.touch = Some(true),
            "pause_when_removed" => caps.pause_when_removed = Some(true),
            "auto_power_off" => caps.auto_power_off = Some(true),
            "speak_to_chat" => caps.speak_to_chat = Some(true),
            "wind_reduction" => caps.wind_reduction = Some(true),
            _ => {}
        }
    }

    /// Flip inquiries that timed out to unsupported and drop them.
    pub fn expire_pending(&mut self) {
        let now = Instant::now();
        let expired: Vec<&'static str> = self
            .pending
            .iter()
            .filter(|(_, deadline)| *deadline <= now)
            .map(|(feature, _)| *feature)
            .collect();
        self.pending.retain(|(_, deadline)| *deadline > now);
        for feature in expired {
            let caps = &mut self.state.capabilities;
            match feature {
                "handshake" => caps.handshake = Some(false),
                "battery" => caps.battery = Some(false),
                "anc" => caps.anc = Some(false),
                "equalizer" => caps.equalizer = Some(false),
                "eq_bands" => caps.eq_bands = Some(false),
                "dsee" => caps.dsee = Some(false),
                "bluetooth_quality" => caps.bluetooth_quality = Some(false),
                "touch" => caps.touch = Some(false),
                "pause_when_removed" => caps.pause_when_removed = Some(false),
                "auto_power_off" => caps.auto_power_off = Some(false),
                "speak_to_chat" => caps.speak_to_chat = Some(false),
                "wind_reduction" => caps.wind_reduction = Some(false),
                _ => {}
            }
        }
    }

    pub fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }

    /// True when the headset acknowledged the handshake, i.e. the control channel
    /// is usable.
    pub fn channel_alive(&self) -> bool {
        self.state.capabilities.handshake == Some(true)
    }

    /// The v1 handshake (`00 00`). Nothing else is answered before it, so it is
    /// always sent first and on its own.
    pub fn build_handshake_frame(&mut self) -> Vec<u8> {
        self.expect("handshake");
        commands::build_handshake_query()
    }

    /// One inquiry per feature, so the UI learns what this headset supports.
    pub fn build_query_frames(&mut self) -> Vec<Vec<u8>> {
        let inquiries: [(&'static str, Vec<u8>); 7] = [
            ("battery", commands::build_v1_battery_query()),
            ("anc", commands::build_v1_nc_query()),
            ("equalizer", commands::build_v1_eq_query()),
            ("dsee", commands::build_v1_dsee_query()),
            (
                "bluetooth_quality",
                commands::build_v1_bluetooth_quality_query(),
            ),
            ("pause_when_removed", commands::build_v1_pause_query()),
            ("auto_power_off", commands::build_v1_auto_off_query()),
        ];

        let mut frames = Vec::with_capacity(inquiries.len() + 1);
        for (feature, payload) in inquiries {
            self.expect(feature);
            frames.push(payload);
        }

        self.expect("speak_to_chat");
        frames.push(commands::build_v1_speak_to_chat_query());

        // The touch-panel slot is firmware-specific, so ask the headset which GS
        // slot holds TOUCH_PANEL_SETTING; the touch GET is sent once that reply
        // arrives (see handle_incoming_frame), not here.
        frames.extend(commands::build_v1_gs_capability_queries());

        // Connect-phase discovery (read-only, not capability-tracked): the
        // support-function list, the model / firmware identity, and the two
        // COMMON indicators (upscaling effect + the codec the headset itself
        // negotiated). These never answer with a rejection, so no expect().
        frames.push(commands::build_v1_support_function_query());
        frames.push(commands::build_v1_device_info_query(
            commands::opcodes::DEVICE_INFO_MODEL_NAME,
        ));
        frames.push(commands::build_v1_device_info_query(
            commands::opcodes::DEVICE_INFO_FW_VERSION,
        ));
        frames.push(commands::build_v1_upscaling_effect_query());
        frames.push(commands::build_v1_audio_codec_query());
        // NC optimizer calibration state (read-only; the XM3 answers 0x82/0x83).
        frames.push(commands::build_v1_nc_optimizer_query());

        // Wind reduction is a v2-only command: on MDR v1 hardware it never answers.
        if self.state.protocol == Some(ProtocolVersion::V2) {
            self.state.capabilities.wind_reduction = None;
        } else {
            self.state.capabilities.wind_reduction = Some(false);
        }

        frames
    }

    /// MDR v1 command sequence sent right after the control channel opens:
    /// handshake first (nothing else is answered before it), then one inquiry per
    /// feature so the UI knows what this headset supports.
    pub fn build_bootstrap_frames(&mut self) -> Vec<Vec<u8>> {
        let mut frames: Vec<Vec<u8>> = vec![self.build_handshake_frame()];
        frames.extend(self.build_query_frames());
        frames
    }

    /// Process an incoming parsed MDR frame and update state accordingly.
    /// Returns `true` when the frame carried live state worth pushing to the UI.
    pub fn handle_incoming_frame(&mut self, frame: &MdrFrame) -> Result<bool, String> {
        if frame.start_byte == DATA_TYPE_ACK {
            self.adopt_seq(frame.seq_no);
            return Ok(false);
        }

        if frame.payload.is_empty() {
            return Err("Empty payload in MDR frame".to_string());
        }

        let cmd = frame.payload[0];
        match cmd {
            opcodes::CMD_HANDSHAKE_RET => {
                self.mark_supported("handshake");
                if self.state.protocol.is_none() {
                    self.state.protocol = Some(ProtocolVersion::V1);
                }
                if self.state.status != ConnectionStatus::Connected {
                    self.state.status = ConnectionStatus::Connected;
                }
            }
            opcodes::CMD_BATTERY | opcodes::V1_BATTERY_RET | opcodes::V1_BATTERY_NOTIFY => {
                if let Ok(battery) = commands::parse_battery_response(&frame.payload) {
                    self.state.battery = BatteryInfo {
                        reported: true,
                        ..battery
                    };
                    self.mark_supported("battery");
                }
            }
            opcodes::CMD_NOISE_CANCELING | opcodes::V1_NCASM_RET | opcodes::V1_NCASM_NOTIFY => {
                if let Some(descriptor) = commands::parse_anc_descriptor(&frame.payload) {
                    self.state.anc_descriptor = Some(descriptor);
                }
                if let Ok(anc) = commands::parse_anc_response(&frame.payload) {
                    self.state.anc = anc;
                    self.mark_supported("anc");
                }
            }
            opcodes::CMD_EQUALIZER | opcodes::V1_EQEBB_RET | opcodes::V1_EQEBB_NOTIFY => {
                if let Ok((preset, bands)) = commands::parse_equalizer_response(&frame.payload) {
                    match bands {
                        Some(bands) => {
                            self.state.equalizer = EqualizerState { preset, bands };
                            self.mark_supported("eq_bands");
                        }
                        None => self.state.equalizer.preset = preset,
                    }
                    self.mark_supported("equalizer");
                }
            }
            opcodes::V1_AUDIO_RET | opcodes::V1_AUDIO_NOTIFY => {
                if let Ok(audio) = commands::parse_audio_response(&frame.payload) {
                    if let Some(dsee) = audio.dsee {
                        self.state.settings.audio.dsee = Some(dsee);
                        self.mark_supported("dsee");
                    }
                    if let Some(stable) = audio.stable_connection {
                        self.state.settings.audio.stable_connection = Some(stable);
                        self.mark_supported("bluetooth_quality");
                    }
                }
            }
            opcodes::V1_GS_CAP_RET => {
                if let Some((slot, name, setting_type)) =
                    commands::parse_v1_gs_capability(&frame.payload)
                {
                    if name == commands::TOUCH_PANEL_SETTING {
                        // The touch panel lives in this GS slot; remember it and
                        // queue the GET that reads the current state (the I/O loop
                        // drains pending_outbound and sends it).
                        self.state.touch_slot = Some(slot);
                        self.state.touch_descriptor = Some(setting_type);
                        self.expect("touch");
                        self.pending_outbound
                            .push(commands::build_v1_touch_query_with(slot));
                    }
                }
            }
            opcodes::V1_TOUCH_RET | opcodes::V1_TOUCH_NOTIFY => {
                if let Ok((slot, enabled)) = commands::parse_touch_response(&frame.payload) {
                    // Only the discovered touch-panel slot carries the panel state;
                    // other GS slots answer the same opcode with their own value.
                    if self.state.touch_slot == Some(slot) {
                        self.state.settings.touch_sensor_enabled = enabled;
                        self.mark_supported("touch");
                    }
                }
            }
            // Connect-phase discovery replies (read-only indicators).
            opcodes::V1_CONNECT_SUPPORT_RET => {
                if let Some(functions) = commands::parse_support_function_response(&frame.payload) {
                    self.state.supported_functions = functions;
                }
            }
            opcodes::V1_DEVICE_INFO_RET => {
                if let Some((inquired, value)) =
                    commands::parse_device_info_response(&frame.payload)
                {
                    match inquired {
                        opcodes::DEVICE_INFO_MODEL_NAME => self.state.model_name = Some(value),
                        opcodes::DEVICE_INFO_FW_VERSION => {
                            self.state.firmware_version = Some(value)
                        }
                        _ => {}
                    }
                }
            }
            opcodes::V1_UPSCALING_EFFECT_RET => {
                if let Some((effect_type, status)) =
                    commands::parse_upscaling_effect_response(&frame.payload)
                {
                    self.state.upscaling_effect_type = Some(effect_type);
                    self.state.upscaling_effect_status = Some(status);
                }
            }
            opcodes::V1_AUDIO_CODEC_RET => {
                if let Some(codec) = commands::parse_audio_codec_response(&frame.payload) {
                    self.state.mdr_codec = Some(codec);
                }
            }
            opcodes::V1_OPT_STATUS_RET | opcodes::V1_OPT_STATUS_NOTIFY => {
                if let Some((_, status)) = commands::parse_v1_nc_optimizer_status(&frame.payload) {
                    self.state.nc_optimizer_status = Some(status);
                }
            }
            opcodes::V1_SYSTEM_RET | opcodes::V1_SYSTEM_NOTIFY => {
                if let Ok(system) = commands::parse_system_response(&frame.payload) {
                    if let Some(pause) = system.pause_when_removed {
                        self.state.settings.pause_when_removed = pause;
                        self.mark_supported("pause_when_removed");
                    }
                    if let Some(auto_off) = system.auto_power_off {
                        self.state.settings.auto_power_off = auto_off;
                        self.mark_supported("auto_power_off");
                    }
                    if let Some(stc) = system.speak_to_chat {
                        self.state.settings.speak_to_chat = stc;
                        self.mark_supported("speak_to_chat");
                    }
                }
            }
            _ => {
                // Unknown opcodes are ignored: the headset answers more commands
                // than this app drives.
            }
        }
        Ok(true)
    }

    /// Create an outgoing MDR frame for setting ANC mode (canonical).
    pub fn set_anc(&mut self, mode: AncMode) -> MdrFrame {
        self.state.anc = mode.clone();
        let payload = commands::build_anc_set(&mode);
        let seq = self.next_seq();
        MdrFrame::new(seq, payload)
    }

    /// Create an outgoing MDR v1 frame for setting ANC/ASM mode.
    pub fn set_v1_anc(&mut self, mode: AncMode) -> MdrFrame {
        self.state.anc = mode.clone();
        let payload = commands::build_v1_ncasm_set_with(&mode, self.state.anc_descriptor);
        let seq = self.next_seq();
        MdrFrame::new(seq, payload)
    }

    /// Payload for setting the earcup touch panel, using the discovered slot and
    /// setting type (falls back to GS slot 1 / BOOLEAN before discovery runs).
    pub fn set_v1_touch(&mut self, enabled: bool) -> Vec<u8> {
        let slot = self.state.touch_slot.unwrap_or(opcodes::GS_SLOT_1);
        let setting_type = self.state.touch_descriptor.unwrap_or(0x01);
        let payload = commands::build_v1_touch_set(enabled, slot, setting_type);
        self.state.settings.touch_sensor_enabled = enabled;
        payload
    }

    /// Create an outgoing MDR frame for setting Equalizer state (canonical).
    pub fn set_equalizer(&mut self, eq: EqualizerState) -> MdrFrame {
        self.state.equalizer = eq.clone();
        let payload = commands::build_equalizer_set(&eq);
        let seq = self.next_seq();
        MdrFrame::new(seq, payload)
    }

    /// Create the MDR v1 frames that apply an equalizer state. Custom band values
    /// need two frames (select the Manual slot, then write the bands).
    pub fn set_v1_equalizer(&mut self, eq: EqualizerState) -> Vec<MdrFrame> {
        self.state.equalizer = eq.clone();
        commands::build_v1_equalizer_set(&eq)
            .into_iter()
            .map(|payload| {
                let seq = self.next_seq();
                MdrFrame::new(seq, payload)
            })
            .collect()
    }

    /// Build an outgoing v1 SET frame for one of the grouped command families.
    pub fn build_v1_set(&mut self, payload: Vec<u8>) -> MdrFrame {
        let seq = self.next_seq();
        MdrFrame::new(seq, payload)
    }
}

impl Default for StateMachine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::EqPreset;

    #[test]
    fn tray_connection_label_has_no_battery() {
        let mut sm = StateMachine::new();
        sm.state.status = ConnectionStatus::Connected;
        sm.state.battery.reported = true;
        sm.state.battery.percentage = 83;
        assert_eq!(sm.state.connection_label(), "Connected");
        assert!(sm.state.status_label().contains("83%"));
        assert!(!sm.state.connection_label().contains('%'));
    }

    #[test]
    fn canonical_anc_transition() {
        let mut sm = StateMachine::new();
        assert_eq!(sm.state.anc, AncMode::NoiseCanceling);

        let frame = sm.set_anc(AncMode::Off);
        assert_eq!(sm.state.anc, AncMode::Off);
        assert_eq!(frame.payload, vec![0x08, 0x01, 0x00, 0x00, 0x00]);
    }

    #[test]
    fn canonical_battery_notification() {
        let mut sm = StateMachine::new();
        let frame = MdrFrame::new(1, vec![0x02, 0x01, 72, 0x01]);
        sm.handle_incoming_frame(&frame).unwrap();

        assert_eq!(sm.state.battery.percentage, 72);
        assert!(sm.state.battery.charging);
        assert!(sm.state.battery.reported);
        assert!(sm.state.capabilities.battery == Some(true));
    }

    #[test]
    fn handshake_opens_the_session() {
        let mut sm = StateMachine::new();
        sm.expect("handshake");
        assert!(!sm.channel_alive());

        sm.handle_incoming_frame(&MdrFrame::new(1, vec![0x01, 0x00, 0x40, 0x10]))
            .unwrap();
        assert!(sm.channel_alive());
        assert_eq!(sm.state.status, ConnectionStatus::Connected);
        assert_eq!(sm.state.protocol, Some(ProtocolVersion::V1));
    }

    #[test]
    fn ack_rewrites_the_next_sequence() {
        let mut sm = StateMachine::new();
        assert_eq!(sm.next_seq(), 0);
        sm.handle_incoming_frame(&MdrFrame::new_ack(7)).unwrap();
        assert_eq!(sm.current_seq(), 7);
    }

    #[test]
    fn v1_frames_update_state_and_capabilities() {
        let mut sm = StateMachine::new();

        sm.handle_incoming_frame(&MdrFrame::new(1, vec![0x11, 0x00, 100, 0x00]))
            .unwrap();
        assert_eq!(sm.state.battery.percentage, 100);
        assert!(sm.state.capabilities.battery == Some(true));

        sm.handle_incoming_frame(&MdrFrame::new(
            1,
            vec![0x67, 0x02, 0x01, 0x02, 0x02, 0x01, 0x00, 0x00],
        ))
        .unwrap();
        assert_eq!(sm.state.anc, AncMode::NoiseCanceling);
        assert!(sm.state.capabilities.anc == Some(true));

        sm.handle_incoming_frame(&MdrFrame::new(
            1,
            vec![0x57, 0x01, 0xA2, 0x06, 15, 10, 10, 11, 12, 19],
        ))
        .unwrap();
        assert_eq!(sm.state.equalizer.preset, EqPreset::Custom2);
        assert_eq!(sm.state.equalizer.bands, [5, 0, 0, 1, 2, 9]);
        assert!(sm.state.capabilities.eq_bands == Some(true));

        sm.handle_incoming_frame(&MdrFrame::new(1, vec![0xE7, 0x02, 0x00, 0x00]))
            .unwrap();
        assert_eq!(sm.state.settings.audio.dsee, Some(false));
        assert!(sm.state.capabilities.dsee == Some(true));

        // Touch panel: GS capability discovery places TOUCH_PANEL_SETTING in slot
        // 0xD2, then the touch reply for that slot enables the panel.
        sm.handle_incoming_frame(&MdrFrame::new(
            1,
            vec![
                0xD1, 0xD2, 0x02, 0x13, b'T', b'O', b'U', b'C', b'H', b'_', b'P', b'A', b'N', b'E',
                b'L', b'_', b'S', b'E', b'T', b'T', b'I', b'N', b'G', 0x00, 0x01,
            ],
        ))
        .unwrap();
        sm.handle_incoming_frame(&MdrFrame::new(1, vec![0xD7, 0xD2, 0x01, 0x01]))
            .unwrap();
        assert!(sm.state.settings.touch_sensor_enabled);
        assert!(sm.state.capabilities.touch == Some(true));

        sm.handle_incoming_frame(&MdrFrame::new(1, vec![0xF7, 0x05, 0x01, 0x00]))
            .unwrap();
        assert!(!sm.state.settings.speak_to_chat);
    }

    #[test]
    fn silence_flips_a_capability_unsupported() {
        let mut sm = StateMachine::new();
        sm.expect("wind_reduction");
        assert!(sm.state.capabilities.is_pending("wind_reduction"));

        // Force the deadline to elapse by rewinding the pending entry.
        sm.pending[0].1 = Instant::now() - Duration::from_millis(1);
        sm.expire_pending();
        assert!(!sm.state.capabilities.is_supported("wind_reduction"));
        assert!(!sm.state.capabilities.is_pending("wind_reduction"));
    }

    #[test]
    fn bootstrap_starts_with_the_handshake() {
        let mut sm = StateMachine::new();
        sm.state.model = Some(HeadphoneModel::Wh1000Xm3);
        sm.state.protocol = Some(ProtocolVersion::V1);
        let frames = sm.build_bootstrap_frames();
        assert_eq!(frames[0], vec![0x00, 0x00]);
        assert_eq!(frames[1], vec![0x10, 0x00]);
        // handshake + 7 feature queries + speak_to_chat + 3 GS capability probes
        // + 6 connect-phase discovery queries (support function, model name,
        // firmware version, upscaling effect, audio codec, NC optimizer).
        assert_eq!(frames.len(), 18);
        assert_eq!(sm.state.capabilities.wind_reduction, Some(false));
        assert!(sm.has_pending());
    }

    #[test]
    fn discovery_frames_populate_identity_and_indicators() {
        let mut sm = StateMachine::new();
        sm.state.model = Some(HeadphoneModel::Wh1000Xm3);
        sm.state.protocol = Some(ProtocolVersion::V1);

        // Support-function list (0x07).
        sm.handle_incoming_frame(&MdrFrame::new(1, vec![0x07, 0x00, 0x02, 0x11, 0xC1]))
            .unwrap();
        assert_eq!(sm.state.supported_functions, vec![0x11, 0xC1]);

        // Model name (0x05 / 0x01).
        sm.handle_incoming_frame(&MdrFrame::new(2, vec![0x05, 0x01, 0x03, b'X', b'M', b'3']))
            .unwrap();
        assert_eq!(sm.state.model_name, Some("XM3".to_string()));

        // Firmware version (0x05 / 0x02).
        sm.handle_incoming_frame(&MdrFrame::new(3, vec![0x05, 0x02, 0x02, b'4', b'5']))
            .unwrap();
        assert_eq!(sm.state.firmware_version, Some("45".to_string()));

        // Upscaling effect (0x15): type + status.
        sm.handle_incoming_frame(&MdrFrame::new(4, vec![0x15, 0x00, 0x00, 0x02]))
            .unwrap();
        assert_eq!(sm.state.upscaling_effect_type, Some(0x00));
        assert_eq!(sm.state.upscaling_effect_status, Some(0x02));

        // Audio codec (0x19): AAC.
        sm.handle_incoming_frame(&MdrFrame::new(5, vec![0x19, 0x00, 0x02]))
            .unwrap();
        assert_eq!(sm.state.mdr_codec, Some(0x02));

        // NC optimizer status (0x83): enabled + IDLE.
        sm.handle_incoming_frame(&MdrFrame::new(6, vec![0x83, 0x01, 0x00, 0x00]))
            .unwrap();
        assert_eq!(sm.state.nc_optimizer_status, Some(0x00));

        // A reconnect clears the discovery state.
        sm.state.reset_for_reconnect();
        assert!(sm.state.supported_functions.is_empty());
        assert_eq!(sm.state.model_name, None);
        assert_eq!(sm.state.firmware_version, None);
        assert_eq!(sm.state.upscaling_effect_type, None);
        assert_eq!(sm.state.mdr_codec, None);
        assert_eq!(sm.state.nc_optimizer_status, None);
    }

    #[test]
    fn v1_anc_write_reuses_the_descriptors_the_headset_reported() {
        let mut sm = StateMachine::new();
        sm.handle_incoming_frame(&MdrFrame::new(
            1,
            vec![0x67, 0x02, 0x01, 0x03, 0x02, 0x02, 0x00, 0x00],
        ))
        .unwrap();
        assert_eq!(
            sm.state.anc_descriptor,
            Some(AncDescriptor {
                nc_setting_type: 0x03,
                asm_setting_type: 0x02
            })
        );

        let frame = sm.set_v1_anc(AncMode::Off);
        assert_eq!(
            frame.payload,
            vec![0x68, 0x02, 0x00, 0x03, 0x00, 0x02, 0x00, 0x00]
        );

        // A reconnect must not keep descriptors from the previous session.
        sm.state.reset_for_reconnect();
        assert_eq!(sm.state.anc_descriptor, None);
        assert_eq!(
            sm.set_v1_anc(AncMode::NoiseCanceling).payload,
            vec![0x68, 0x02, 0x11, 0x02, 0x01, 0x01, 0x00, 0x00]
        );
    }

    #[test]
    fn touch_set_uses_the_discovered_slot_and_type() {
        let mut sm = StateMachine::new();
        // GS capability reply: TOUCH_PANEL_SETTING in slot 0xD2, BOOLEAN type.
        sm.handle_incoming_frame(&MdrFrame::new(
            1,
            vec![
                0xD1, 0xD2, 0x02, 0x13, b'T', b'O', b'U', b'C', b'H', b'_', b'P', b'A', b'N', b'E',
                b'L', b'_', b'S', b'E', b'T', b'T', b'I', b'N', b'G', 0x00, 0x01,
            ],
        ))
        .unwrap();
        assert_eq!(sm.state.touch_slot, Some(0xD2));
        assert_eq!(sm.state.touch_descriptor, Some(0x01));
        // Discovery queues the touch GET for the discovered slot.
        assert_eq!(sm.drain_outbound(), vec![vec![0xD6, 0xD2]]);
        assert_eq!(sm.set_v1_touch(false), vec![0xD8, 0xD2, 0x01, 0x00]);

        // A touch reply for a foreign slot must not change the panel state.
        sm.handle_incoming_frame(&MdrFrame::new(2, vec![0xD7, 0xD1, 0x02, 0x01]))
            .unwrap();
        assert!(!sm.state.settings.touch_sensor_enabled);

        sm.state.reset_for_reconnect();
        assert_eq!(sm.state.touch_slot, None);
        assert_eq!(sm.state.touch_descriptor, None);
        // Before discovery, the set frame falls back to GS slot 1 / BOOLEAN.
        assert_eq!(sm.set_v1_touch(true), vec![0xD8, 0xD1, 0x01, 0x01]);
    }

    #[test]
    fn every_capability_arm_round_trips() {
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
            "wind_reduction",
        ];
        let mut caps = Capabilities::default();
        for f in features {
            assert!(!caps.is_supported(f), "{f} starts unsupported");
            assert!(caps.is_pending(f), "{f} starts pending");
        }
        caps.handshake = Some(true);
        caps.battery = Some(true);
        caps.anc = Some(true);
        caps.equalizer = Some(true);
        caps.eq_bands = Some(true);
        caps.dsee = Some(true);
        caps.bluetooth_quality = Some(true);
        caps.touch = Some(true);
        caps.pause_when_removed = Some(true);
        caps.auto_power_off = Some(true);
        caps.speak_to_chat = Some(true);
        caps.wind_reduction = Some(true);
        for f in features {
            assert!(caps.is_supported(f), "{f} supported once true");
            assert!(!caps.is_pending(f), "{f} no longer pending");
        }
        caps.handshake = Some(false);
        caps.battery = Some(false);
        caps.anc = Some(false);
        caps.equalizer = Some(false);
        caps.eq_bands = Some(false);
        caps.dsee = Some(false);
        caps.bluetooth_quality = Some(false);
        caps.touch = Some(false);
        caps.pause_when_removed = Some(false);
        caps.auto_power_off = Some(false);
        caps.speak_to_chat = Some(false);
        caps.wind_reduction = Some(false);
        for f in features {
            assert!(!caps.is_supported(f), "{f} unsupported once false");
        }
        // an unknown feature is never supported
        assert!(!caps.is_supported("no_such_feature"));
    }

    #[test]
    fn mark_supported_pins_features_and_keeps_other_inquiries() {
        let features = [
            "handshake",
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
            "wind_reduction",
        ];
        let mut sm = StateMachine::new();
        for f in features {
            sm.expect(f);
        }
        sm.mark_supported("battery");
        assert_eq!(sm.state.capabilities.battery, Some(true));
        // marking one feature must not drop the other pending inquiries
        assert!(sm.has_pending());
        assert!(sm.state.capabilities.is_pending("anc"));
        for f in features {
            sm.mark_supported(f);
        }
        assert_eq!(sm.state.capabilities.handshake, Some(true));
        assert_eq!(sm.state.capabilities.anc, Some(true));
        assert_eq!(sm.state.capabilities.equalizer, Some(true));
        assert_eq!(sm.state.capabilities.eq_bands, Some(true));
        assert_eq!(sm.state.capabilities.dsee, Some(true));
        assert_eq!(sm.state.capabilities.bluetooth_quality, Some(true));
        assert_eq!(sm.state.capabilities.touch, Some(true));
        assert_eq!(sm.state.capabilities.pause_when_removed, Some(true));
        assert_eq!(sm.state.capabilities.auto_power_off, Some(true));
        assert_eq!(sm.state.capabilities.speak_to_chat, Some(true));
        assert_eq!(sm.state.capabilities.wind_reduction, Some(true));
        assert!(!sm.has_pending());
    }

    #[test]
    fn expect_deduplicates_and_honors_the_deadline() {
        let mut sm = StateMachine::new();
        sm.expect("battery");
        sm.expect("battery");
        // one inquiry per feature, no duplicates
        assert_eq!(sm.pending.len(), 1);
        // an inquiry inside its deadline stays pending
        sm.expire_pending();
        assert!(sm.state.capabilities.is_pending("battery"));
        // a deadline that has passed flips the feature to unsupported
        for entry in sm.pending.iter_mut() {
            entry.1 = Instant::now() - Duration::from_millis(1);
        }
        sm.expire_pending();
        assert_eq!(sm.state.capabilities.battery, Some(false));
        assert!(!sm.has_pending());
    }

    #[test]
    fn every_pending_feature_expires_to_unsupported() {
        let features = [
            "handshake",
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
            "wind_reduction",
        ];
        for f in features {
            let mut sm = StateMachine::new();
            sm.expect(f);
            for entry in sm.pending.iter_mut() {
                entry.1 = Instant::now() - Duration::from_millis(1);
            }
            sm.expire_pending();
            let field = match f {
                "handshake" => sm.state.capabilities.handshake,
                "battery" => sm.state.capabilities.battery,
                "anc" => sm.state.capabilities.anc,
                "equalizer" => sm.state.capabilities.equalizer,
                "eq_bands" => sm.state.capabilities.eq_bands,
                "dsee" => sm.state.capabilities.dsee,
                "bluetooth_quality" => sm.state.capabilities.bluetooth_quality,
                "touch" => sm.state.capabilities.touch,
                "pause_when_removed" => sm.state.capabilities.pause_when_removed,
                "auto_power_off" => sm.state.capabilities.auto_power_off,
                "speak_to_chat" => sm.state.capabilities.speak_to_chat,
                "wind_reduction" => sm.state.capabilities.wind_reduction,
                other => panic!("unknown feature {other}"),
            };
            assert_eq!(field, Some(false), "{f} expires to unsupported");
            assert!(!sm.has_pending(), "{f} inquiry dropped");
        }
    }

    #[test]
    fn ack_frames_carry_no_state_and_unknown_opcodes_are_tolerated() {
        let mut sm = StateMachine::new();
        // an ACK only rewrites the sequence: no live state to publish
        assert!(!sm.handle_incoming_frame(&MdrFrame::new_ack(7)).unwrap());
        assert_eq!(sm.current_seq(), 7);
        // an unknown opcode is ignored but still counts as a processed frame
        assert!(sm
            .handle_incoming_frame(&MdrFrame::new(1, vec![0xAA, 0x00]))
            .unwrap());
        // an empty payload is an error
        assert!(sm
            .handle_incoming_frame(&MdrFrame::new(1, Vec::new()))
            .is_err());
    }

    #[test]
    fn marking_one_feature_keeps_other_inquiries_expireable() {
        let mut sm = StateMachine::new();
        sm.expect("battery");
        sm.expect("anc");
        sm.mark_supported("battery");
        // the "anc" inquiry must still exist: marking a different feature must
        // not drop it, otherwise expiry never flips it to unsupported
        for entry in sm.pending.iter_mut() {
            if entry.0 == "anc" {
                entry.1 = Instant::now() - Duration::from_millis(1);
            }
        }
        sm.expire_pending();
        assert_eq!(sm.state.capabilities.anc, Some(false));
        assert_eq!(sm.state.capabilities.battery, Some(true));
    }

    #[test]
    fn sequence_numbers_advance_by_one() {
        let mut sm = StateMachine::new();
        assert_eq!(sm.next_seq(), 0);
        assert_eq!(sm.next_seq(), 1);
        assert_eq!(sm.current_seq(), 2);
    }
}
