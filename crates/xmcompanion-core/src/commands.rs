use crate::models::{
    AncDescriptor, AncMode, AudioSettings, BatteryInfo, EqPreset, EqualizerState, SystemSettings,
};
use thiserror::Error;

#[derive(Error, Debug, PartialEq, Eq)]
pub enum CommandError {
    #[error("Unknown command type: {0:#04x}")]
    UnknownCommand(u8),
    #[error("Payload too short for command {0:#04x} (got {1} bytes)")]
    PayloadTooShort(u8, usize),
    #[error("Invalid parameter value: {0}")]
    InvalidParameter(String),
}

/// Sony MDR command opcodes.
///
/// `CMD_*` are the canonical (model-agnostic) categories kept for headless
/// tests and the mock transport. `V1_*` are the physical MDR v1 opcodes of the
/// WH-1000XM3/XM4 control channel; every byte layout below is the one the
/// headset actually answers on real hardware.
pub mod opcodes {
    pub const CMD_HANDSHAKE: u8 = 0x00;
    pub const CMD_HANDSHAKE_RET: u8 = 0x01;
    pub const CMD_BATTERY: u8 = 0x02;
    pub const CMD_EQUALIZER: u8 = 0x04;
    pub const CMD_NOISE_CANCELING: u8 = 0x08;
    pub const CMD_SYSTEM_SETTINGS: u8 = 0x0A;

    // MDR v1 (WH-1000XM3 / XM4). Each GET answers with the matching RET opcode,
    // and the device pushes the NOTIFY opcode when the setting is changed with
    // the headphones' own buttons.
    pub const V1_HANDSHAKE_GET: u8 = 0x00;
    pub const V1_HANDSHAKE_RET: u8 = 0x01;
    pub const V1_BATTERY_GET: u8 = 0x10;
    pub const V1_BATTERY_RET: u8 = 0x11;
    pub const V1_BATTERY_NOTIFY: u8 = 0x13;
    pub const V1_POWER_OFF: u8 = 0x22;
    pub const V1_EQEBB_GET: u8 = 0x56;
    pub const V1_EQEBB_RET: u8 = 0x57;
    pub const V1_EQEBB_SET: u8 = 0x58;
    pub const V1_EQEBB_NOTIFY: u8 = 0x59;
    pub const V1_NCASM_GET: u8 = 0x66;
    pub const V1_NCASM_RET: u8 = 0x67;
    pub const V1_NCASM_SET: u8 = 0x68;
    pub const V1_NCASM_NOTIFY: u8 = 0x69;
    pub const V1_TOUCH_GET: u8 = 0xD6;
    pub const V1_TOUCH_RET: u8 = 0xD7;
    pub const V1_TOUCH_SET: u8 = 0xD8;
    pub const V1_TOUCH_NOTIFY: u8 = 0xD9;
    // General-settings capability discovery: the earcup touch-panel slot is
    // firmware-specific, so the headset names which GS slot holds it.
    pub const V1_GS_CAP_GET: u8 = 0xD0;
    pub const V1_GS_CAP_RET: u8 = 0xD1;
    pub const V1_SYSTEM_GET: u8 = 0xF6;
    pub const V1_SYSTEM_RET: u8 = 0xF7;
    pub const V1_SYSTEM_SET: u8 = 0xF8;
    pub const V1_SYSTEM_NOTIFY: u8 = 0xF9;
    pub const V1_AUDIO_GET: u8 = 0xE6;
    pub const V1_AUDIO_RET: u8 = 0xE7;
    pub const V1_AUDIO_SET: u8 = 0xE8;
    pub const V1_AUDIO_NOTIFY: u8 = 0xE9;

    /// Sub-opcode (payload byte 1) selectors for the grouped GET/SET families.
    pub const SUB_PAUSE_WHEN_REMOVED: u8 = 0x03;
    pub const SUB_AUTO_POWER_OFF: u8 = 0x04;
    pub const SUB_SPEAK_TO_CHAT: u8 = 0x05;
    pub const SUB_BLUETOOTH_QUALITY: u8 = 0x01;
    pub const SUB_DSEE: u8 = 0x02;
    pub const SUB_TOUCH: u8 = 0xD1;
    /// General-settings slots probed for TOUCH_PANEL_SETTING (firmware-specific).
    pub const GS_SLOT_1: u8 = 0xD1;
    pub const GS_SLOT_2: u8 = 0xD2;
    pub const GS_SLOT_3: u8 = 0xD3;

    // Connect-phase discovery (MDR v1). `CONNECT_GET_SUPPORT_FUNCTION` makes the
    // headset answer with the list of FunctionTypes it implements — the same
    // auto-discovery the Sony app uses. Verified live on WH-1000XM3 fw 4.5.2.
    pub const V1_CONNECT_SUPPORT_GET: u8 = 0x06;
    pub const V1_CONNECT_SUPPORT_RET: u8 = 0x07;
    pub const V1_DEVICE_INFO_GET: u8 = 0x04;
    pub const V1_DEVICE_INFO_RET: u8 = 0x05;
    /// `DeviceInfoInquiredType` — second byte of a device-info query.
    pub const DEVICE_INFO_MODEL_NAME: u8 = 0x01;
    pub const DEVICE_INFO_FW_VERSION: u8 = 0x02;

    // COMMON upscaling-effect indicator (MDR v1): which DSEE family the headset
    // implements and whether it is currently processing. Verified live on XM3.
    pub const V1_UPSCALING_EFFECT_GET: u8 = 0x14;
    pub const V1_UPSCALING_EFFECT_RET: u8 = 0x15;

    // COMMON audio-codec indicator (MDR v1): the codec currently negotiated over
    // A2DP, read straight from the headset (works without the AltA2DP driver).
    pub const V1_AUDIO_CODEC_GET: u8 = 0x18;
    pub const V1_AUDIO_CODEC_RET: u8 = 0x19;

    // OPT family (MDR v1): NC optimizer calibration state and control. Status
    // GET/RET verified live on WH-1000XM3 fw 4.5.2; SET starts/cancels the
    // calibration and NTFY pushes progress while it runs.
    pub const V1_OPT_STATUS_GET: u8 = 0x82;
    pub const V1_OPT_STATUS_RET: u8 = 0x83;
    pub const V1_OPT_SET_STATUS: u8 = 0x84;
    pub const V1_OPT_STATUS_NOTIFY: u8 = 0x85;
    /// `OptimizerInquiredType::NC_OPTIMIZER` — payload byte 1 of the query/SET.
    pub const OPT_INQUIRED_NC_OPTIMIZER: u8 = 0x01;
    /// `CommonStatus::ENABLE` — fixed payload byte 2 of the optimizer SET.
    pub const COMMON_STATUS_ENABLE: u8 = 0x00;
    /// `OptimizerControl` — payload byte 3 of the optimizer SET.
    pub const OPT_CONTROL_CANCEL: u8 = 0x00;
    pub const OPT_CONTROL_START: u8 = 0x01;

    // NOTE: the firmware-update family (UPDT 0x34-0x37) is deliberately NOT
    // implemented. Sending 0x36/0x37 can initiate a firmware transfer and brick
    // the headset. See docs/decisions/0002-no-firmware-update.md. The firmware
    // version is already read-only via the device-info query (0x04/0x05).
}

/// Equalizer preset names and their MDR v1 wire codes, in the order the
/// headset reports them in the `0x57` reply (payload byte 2).
pub const V1_EQ_NAMES: [&str; 12] = [
    "Off",
    "Bright",
    "Excited",
    "Mellow",
    "Relaxed",
    "Vocal",
    "Treble Boost",
    "Bass Boost",
    "Speech",
    "Manual",
    "Custom 1",
    "Custom 2",
];

pub const V1_EQ_CODES: [u8; 12] = [
    0x00, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0xA0, 0xA1, 0xA2,
];

pub fn eq_preset_code(preset: EqPreset) -> u8 {
    match preset {
        EqPreset::Off => 0x00,
        EqPreset::Bright => 0x10,
        EqPreset::Excited => 0x11,
        EqPreset::Mellow => 0x12,
        EqPreset::Relaxed => 0x13,
        EqPreset::Vocal => 0x14,
        EqPreset::TrebleBoost => 0x15,
        EqPreset::BassBoost => 0x16,
        EqPreset::Speech => 0x17,
        EqPreset::Manual => 0xA0,
        EqPreset::Custom1 => 0xA1,
        EqPreset::Custom2 => 0xA2,
    }
}

pub fn eq_preset_from_code(code: u8) -> Option<EqPreset> {
    Some(match code {
        0x00 => EqPreset::Off,
        0x10 => EqPreset::Bright,
        0x11 => EqPreset::Excited,
        0x12 => EqPreset::Mellow,
        0x13 => EqPreset::Relaxed,
        0x14 => EqPreset::Vocal,
        0x15 => EqPreset::TrebleBoost,
        0x16 => EqPreset::BassBoost,
        0x17 => EqPreset::Speech,
        0xA0 => EqPreset::Manual,
        0xA1 => EqPreset::Custom1,
        0xA2 => EqPreset::Custom2,
        _ => return None,
    })
}

/// The headset must be switched into the Manual slot before custom band values
/// can be written to it.
pub fn build_v1_eq_select_manual() -> Vec<u8> {
    vec![opcodes::V1_EQEBB_SET, 0x01, 0xA0, 0x00]
}

/// Band values travel offset by +10 (`-10 dB` is `0x00`, `+10 dB` is `0x14`).
pub fn build_v1_eq_write_bands(bands: &[i8; 6]) -> Vec<u8> {
    let mut payload = vec![opcodes::V1_EQEBB_SET, 0x01, 0xFF, 0x06];
    for band in bands.iter() {
        payload.push((*band).clamp(-10, 10).wrapping_add(10) as u8);
    }
    payload
}

/// Handshake payload. The MDR v1 control channel answers **nothing** until this
/// frame has been acknowledged, so it is the first frame of every session.
pub fn build_handshake_query() -> Vec<u8> {
    vec![opcodes::V1_HANDSHAKE_GET, 0x00]
}

/// Build battery status query payload (canonical format).
pub fn build_battery_query() -> Vec<u8> {
    vec![opcodes::CMD_BATTERY, 0x00]
}

/// Build MDR v1 battery inquiry (`0x10, 0x00`).
pub fn build_v1_battery_query() -> Vec<u8> {
    vec![opcodes::V1_BATTERY_GET, 0x00]
}

/// Parse battery status response (canonical `0x02` and MDR v1 `0x11`/`0x13`).
pub fn parse_battery_response(payload: &[u8]) -> Result<BatteryInfo, CommandError> {
    if payload.len() < 3 {
        return Err(CommandError::PayloadTooShort(
            payload.first().copied().unwrap_or(opcodes::CMD_BATTERY),
            payload.len(),
        ));
    }
    match payload[0] {
        opcodes::CMD_BATTERY => Ok(BatteryInfo {
            percentage: payload[2].min(100),
            charging: payload.get(3).map(|&b| b != 0).unwrap_or(false),
            reported: true,
        }),
        opcodes::V1_BATTERY_RET | opcodes::V1_BATTERY_NOTIFY => {
            if payload[1] != 0x00 || payload.len() < 4 {
                return Err(CommandError::PayloadTooShort(payload[0], payload.len()));
            }
            Ok(BatteryInfo {
                percentage: payload[2].min(100),
                charging: payload[3] != 0,
                reported: true,
            })
        }
        other => Err(CommandError::UnknownCommand(other)),
    }
}

/// Build ANC / Ambient Sound control payload (canonical format).
pub fn build_anc_set(mode: &AncMode) -> Vec<u8> {
    match mode {
        AncMode::Off => vec![opcodes::CMD_NOISE_CANCELING, 0x01, 0x00, 0x00, 0x00],
        AncMode::NoiseCanceling => vec![opcodes::CMD_NOISE_CANCELING, 0x01, 0x01, 0x00, 0x00],
        AncMode::WindNoiseReduction => vec![opcodes::CMD_NOISE_CANCELING, 0x01, 0x03, 0x00, 0x00],
        AncMode::AmbientSound {
            level,
            focus_on_voice,
        } => {
            let clamped_level = (*level).clamp(1, 20);
            let focus_byte = if *focus_on_voice { 0x01 } else { 0x00 };
            vec![
                opcodes::CMD_NOISE_CANCELING,
                0x01,
                0x02,
                clamped_level,
                focus_byte,
            ]
        }
    }
}

/// Build MDR v1 `NCASM_SET_PARAM` (`0x68, 0x02, ...`) payload.
///
/// Verified layout:
/// `[0x68, 0x02, effect, 0x02, nc_flag, 0x01, focus_on_voice, ambient_level]`
/// with `effect = 0x11` when a mode is active / `0x00` when off, and
/// `nc_flag = 0x01` for Noise Canceling, `0x00` for Ambient Sound.
pub fn build_v1_ncasm_set(mode: &AncMode) -> Vec<u8> {
    build_v1_ncasm_set_with(mode, None)
}

/// Fallback descriptors, used only before the headset has answered an NC/ASM
/// inquiry. These are the WH-1000XM3 values, i.e. what that device reports itself.
pub const DEFAULT_V1_ANC_DESCRIPTOR: AncDescriptor = AncDescriptor {
    nc_setting_type: 0x02,
    asm_setting_type: 0x01,
};

/// Build an MDR v1 NC/ASM set command echoing the descriptors the headset reported.
///
/// Bytes 3 and 5 of the command must match what the device declares in its own
/// reply, otherwise the device ignores the write entirely.
pub fn build_v1_ncasm_set_with(mode: &AncMode, descriptor: Option<AncDescriptor>) -> Vec<u8> {
    let descriptor = descriptor.unwrap_or(DEFAULT_V1_ANC_DESCRIPTOR);
    let nc_setting = descriptor.nc_setting_type;
    let asm_setting = descriptor.asm_setting_type;
    match mode {
        AncMode::Off => vec![
            opcodes::V1_NCASM_SET,
            0x02,
            0x00,
            nc_setting,
            0x00,
            asm_setting,
            0x00,
            0x00,
        ],
        AncMode::NoiseCanceling | AncMode::WindNoiseReduction => vec![
            opcodes::V1_NCASM_SET,
            0x02,
            0x11,
            nc_setting,
            0x01,
            asm_setting,
            0x00,
            0x00,
        ],
        AncMode::AmbientSound {
            level,
            focus_on_voice,
        } => {
            let clamped_level = (*level).clamp(1, 20);
            let voice_byte = if *focus_on_voice { 0x01 } else { 0x00 };
            vec![
                opcodes::V1_NCASM_SET,
                0x02,
                0x11,
                nc_setting,
                0x00,
                asm_setting,
                voice_byte,
                clamped_level,
            ]
        }
    }
}

/// Extract the NC/ASM descriptors from a headset `0x67`/`0x69` reply.
/// Returns `None` for canonical `0x08` replies, which carry no descriptors.
pub fn parse_anc_descriptor(payload: &[u8]) -> Option<AncDescriptor> {
    if payload.len() >= 8
        && payload[1] == 0x02
        && matches!(payload[0], opcodes::V1_NCASM_RET | opcodes::V1_NCASM_NOTIFY)
    {
        Some(AncDescriptor {
            nc_setting_type: payload[3],
            asm_setting_type: payload[5],
        })
    } else {
        None
    }
}

/// Build MDR v1 NC/ASM state inquiry (`0x66, 0x02`).
pub fn build_v1_nc_query() -> Vec<u8> {
    vec![opcodes::V1_NCASM_GET, 0x02]
}

/// Parse ANC / Ambient Sound response (canonical `0x08` and MDR v1 `0x67`/`0x69`).
pub fn parse_anc_response(payload: &[u8]) -> Result<AncMode, CommandError> {
    if payload.len() < 3 {
        return Err(CommandError::PayloadTooShort(
            payload
                .first()
                .copied()
                .unwrap_or(opcodes::CMD_NOISE_CANCELING),
            payload.len(),
        ));
    }

    match payload[0] {
        opcodes::CMD_NOISE_CANCELING => {
            let mode_byte = payload[2];
            match mode_byte {
                0x00 => Ok(AncMode::Off),
                0x01 => Ok(AncMode::NoiseCanceling),
                0x03 => Ok(AncMode::WindNoiseReduction),
                0x02 => {
                    let level = payload.get(3).copied().unwrap_or(10).clamp(1, 20);
                    let focus = payload.get(4).map(|&b| b != 0).unwrap_or(false);
                    Ok(AncMode::AmbientSound {
                        level,
                        focus_on_voice: focus,
                    })
                }
                other => Err(CommandError::InvalidParameter(format!(
                    "unknown ANC mode byte {other:#04x}"
                ))),
            }
        }
        opcodes::V1_NCASM_RET | opcodes::V1_NCASM_NOTIFY => {
            if payload[1] != 0x02 || payload.len() < 8 {
                return Err(CommandError::PayloadTooShort(payload[0], payload.len()));
            }
            let effect = payload[2];
            let nc_flag = payload[4];
            let voice_focus = payload[6] != 0;
            let asm_level = payload[7].clamp(1, 20);

            if effect == 0x00 {
                Ok(AncMode::Off)
            } else if nc_flag != 0 {
                Ok(AncMode::NoiseCanceling)
            } else {
                Ok(AncMode::AmbientSound {
                    level: asm_level,
                    focus_on_voice: voice_focus,
                })
            }
        }
        other => Err(CommandError::UnknownCommand(other)),
    }
}

/// Build Equalizer command payload (canonical format).
pub fn build_equalizer_set(state: &EqualizerState) -> Vec<u8> {
    let preset_id = match state.preset {
        EqPreset::Off => 0x00,
        EqPreset::Bright => 0x01,
        EqPreset::Excited => 0x02,
        EqPreset::Mellow => 0x03,
        EqPreset::Relaxed => 0x04,
        EqPreset::Vocal => 0x05,
        EqPreset::TrebleBoost => 0x06,
        EqPreset::BassBoost => 0x07,
        EqPreset::Speech => 0x08,
        EqPreset::Manual => 0x09,
        EqPreset::Custom1 => 0x0A,
        EqPreset::Custom2 => 0x0B,
    };

    let mut payload = vec![opcodes::CMD_EQUALIZER, 0x01, preset_id];
    for band in state.bands.iter() {
        payload.push((*band).clamp(-10, 10).wrapping_add(10) as u8);
    }

    payload
}

/// Build MDR v1 Equalizer state inquiry (`0x56, 0x01`).
pub fn build_v1_eq_query() -> Vec<u8> {
    vec![opcodes::V1_EQEBB_GET, 0x01]
}

/// Build MDR v1 `EQEBB_SET_PARAM` (`0x58, 0x01, ...`) frames.
///
/// A named preset is a single 4-byte frame. Custom band values need the Manual
/// slot selected first, so two frames are returned: select-slot, then
/// `[0x58, 0x01, 0xFF, 0x06, bass, 400Hz, 1kHz, 2.5kHz, 6.3kHz, 16kHz]`.
pub fn build_v1_equalizer_set(state: &EqualizerState) -> Vec<Vec<u8>> {
    let code = eq_preset_code(state.preset);
    // XM-Panel sends `58 01 <code> 00` for every factory preset *and* for the
    // Custom 1 / Custom 2 slots (0xA1 / 0xA2): those bands live in the headphone
    // EEPROM, so selecting the slot is enough. Only Manual carries inline bands.
    if state.preset != EqPreset::Manual {
        return vec![vec![opcodes::V1_EQEBB_SET, 0x01, code, 0x00]];
    }
    vec![
        build_v1_eq_select_manual(),
        build_v1_eq_write_bands(&state.bands),
    ]
}

/// Parse MDR v1 / canonical equalizer response (`0x57`/`0x59`).
/// Band values are present only when the reply carries the `0x06` band block.
pub fn parse_equalizer_response(
    payload: &[u8],
) -> Result<(EqPreset, Option<[i8; 6]>), CommandError> {
    if payload.len() < 3 {
        return Err(CommandError::PayloadTooShort(
            payload.first().copied().unwrap_or(opcodes::CMD_EQUALIZER),
            payload.len(),
        ));
    }

    match payload[0] {
        opcodes::CMD_EQUALIZER => {
            let preset = eq_preset_from_code(payload[2]).ok_or(CommandError::InvalidParameter(
                format!("unknown canonical EQ code {:#04x}", payload[2]),
            ))?;
            Ok((preset, None))
        }
        opcodes::V1_EQEBB_RET | opcodes::V1_EQEBB_NOTIFY => {
            let preset = eq_preset_from_code(payload[2]).ok_or(CommandError::InvalidParameter(
                format!("unknown v1 EQ code {:#04x}", payload[2]),
            ))?;
            let bands = if payload.len() >= 10 && payload[3] == 0x06 {
                let mut b = [0i8; 6];
                for (i, slot) in b.iter_mut().enumerate() {
                    *slot = (payload[4 + i] as i8 - 10).clamp(-10, 10);
                }
                Some(b)
            } else {
                None
            };
            Ok((preset, bands))
        }
        other => Err(CommandError::UnknownCommand(other)),
    }
}

/// Build MDR v1 DSEE and Bluetooth-quality frames (`0xE6`/`0xE8` family).
pub fn build_v1_dsee_query() -> Vec<u8> {
    vec![opcodes::V1_AUDIO_GET, opcodes::SUB_DSEE]
}

pub fn build_v1_dsee_set(enabled: bool) -> Vec<u8> {
    vec![
        opcodes::V1_AUDIO_SET,
        opcodes::SUB_DSEE,
        0x00,
        if enabled { 0x01 } else { 0x00 },
    ]
}

pub fn build_v1_bluetooth_quality_query() -> Vec<u8> {
    vec![opcodes::V1_AUDIO_GET, opcodes::SUB_BLUETOOTH_QUALITY]
}

/// `stable = true` is "Stable connection", `false` is "Sound quality".
pub fn build_v1_bluetooth_quality_set(stable: bool) -> Vec<u8> {
    vec![
        opcodes::V1_AUDIO_SET,
        opcodes::SUB_BLUETOOTH_QUALITY,
        0x00,
        if stable { 0x01 } else { 0x00 },
    ]
}

/// Parse the grouped MDR v1 `0xE7`/`0xE9` audio responses (DSEE + quality).
pub fn parse_audio_response(payload: &[u8]) -> Result<AudioSettings, CommandError> {
    if payload.len() < 4 {
        return Err(CommandError::PayloadTooShort(
            payload.first().copied().unwrap_or(opcodes::V1_AUDIO_RET),
            payload.len(),
        ));
    }
    match payload[0] {
        opcodes::V1_AUDIO_RET | opcodes::V1_AUDIO_NOTIFY => {
            let value = payload[3] != 0;
            match payload[1] {
                opcodes::SUB_DSEE => Ok(AudioSettings {
                    dsee: Some(value),
                    stable_connection: None,
                }),
                opcodes::SUB_BLUETOOTH_QUALITY => Ok(AudioSettings {
                    dsee: None,
                    stable_connection: Some(value),
                }),
                other => Err(CommandError::UnknownCommand(other)),
            }
        }
        other => Err(CommandError::UnknownCommand(other)),
    }
}

/// ASCII name the headset uses in a general-settings capability reply to mark
/// the slot that holds the earcup touch-panel on/off setting.
pub const TOUCH_PANEL_SETTING: &str = "TOUCH_PANEL_SETTING";

/// General-settings capability queries, one per GS slot. The touch-panel slot is
/// firmware-specific, so the headset names which slot holds TOUCH_PANEL_SETTING;
/// the state machine sends the touch GET once it sees that reply.
pub fn build_v1_gs_capability_queries() -> Vec<Vec<u8>> {
    [opcodes::GS_SLOT_1, opcodes::GS_SLOT_2, opcodes::GS_SLOT_3]
        .iter()
        .map(|slot| vec![opcodes::V1_GS_CAP_GET, *slot, 0x00])
        .collect()
}

/// Build MDR v1 touch-sensor inquiry for a specific general-settings slot.
pub fn build_v1_touch_query_with(slot: u8) -> Vec<u8> {
    vec![opcodes::V1_TOUCH_GET, slot]
}

/// Touch-panel set frame: `[0xD8][slot][settingType][01/00]`. Slot and setting
/// type come from general-settings capability discovery (they are firmware-
/// specific); callers fall back to GS_SLOT_1 / BOOLEAN before discovery runs.
/// Verified live on WH-1000XM3 firmware 4.06 (2026-12-20): the panel lives in a
/// GS slot other than the hardcoded 0xD1 (on this unit it is 0xD2, BOOLEAN), and
/// a set frame drawing a `0x99` rejection or no reply means wrong slot/type.
pub fn build_v1_touch_set(enabled: bool, slot: u8, setting_type: u8) -> Vec<u8> {
    vec![
        opcodes::V1_TOUCH_SET,
        slot,
        setting_type,
        if enabled { 0x01 } else { 0x00 },
    ]
}

/// `0xD7 D1 <setting_type> <value>`: byte 2 is the descriptor a set frame must echo.
pub fn parse_touch_descriptor(payload: &[u8]) -> Option<u8> {
    if payload.len() >= 3
        && matches!(payload[0], opcodes::V1_TOUCH_RET | opcodes::V1_TOUCH_NOTIFY)
        && payload[1] == opcodes::SUB_TOUCH
    {
        Some(payload[2])
    } else {
        None
    }
}

/// Parse MDR v1 `0xD7`/`0xD9` touch reply: `[opcode][slot][type][value]`.
/// Returns `(slot, enabled)`; the caller matches `slot` against the discovered
/// touch-panel slot, because other GS slots answer the same opcode with their
/// own value.
pub fn parse_touch_response(payload: &[u8]) -> Result<(u8, bool), CommandError> {
    if payload.len() < 4 {
        return Err(CommandError::PayloadTooShort(
            payload.first().copied().unwrap_or(opcodes::V1_TOUCH_RET),
            payload.len(),
        ));
    }
    match payload[0] {
        opcodes::V1_TOUCH_RET | opcodes::V1_TOUCH_NOTIFY => Ok((payload[1], payload[3] != 0)),
        other => Err(CommandError::UnknownCommand(other)),
    }
}

/// Parse a `0xD1` general-settings capability reply. Layout:
/// `[0xD1][slot][nameFormat][nameLen][name…][descLen][desc…][settingType]`.
/// Returns `(slot, ascii_name, setting_type)` when well-formed; the caller looks
/// for `name == TOUCH_PANEL_SETTING` to learn the touch-panel slot and type.
pub fn parse_v1_gs_capability(payload: &[u8]) -> Option<(u8, String, u8)> {
    if payload.len() < 5 || payload[0] != opcodes::V1_GS_CAP_RET {
        return None;
    }
    let slot = payload[1];
    let name_len = payload[3] as usize;
    if payload.len() < 4 + name_len + 2 {
        return None;
    }
    let name = String::from_utf8_lossy(&payload[4..4 + name_len]).into_owned();
    let desc_len = payload[4 + name_len] as usize;
    let setting_type_idx = 4 + name_len + 1 + desc_len;
    if payload.len() <= setting_type_idx {
        return None;
    }
    Some((slot, name, payload[setting_type_idx]))
}

/// Build MDR v1 system-settings frames (`0xF6`/`0xF8` + sub-opcode).
pub fn build_v1_pause_query() -> Vec<u8> {
    vec![opcodes::V1_SYSTEM_GET, opcodes::SUB_PAUSE_WHEN_REMOVED]
}

pub fn build_v1_pause_set(enabled: bool) -> Vec<u8> {
    vec![
        opcodes::V1_SYSTEM_SET,
        opcodes::SUB_PAUSE_WHEN_REMOVED,
        0x00,
        if enabled { 0x01 } else { 0x00 },
    ]
}

pub fn build_v1_auto_off_query() -> Vec<u8> {
    vec![opcodes::V1_SYSTEM_GET, opcodes::SUB_AUTO_POWER_OFF]
}

/// `enabled = true` turns the headphones off when they are removed (`0x10`),
/// `false` keeps them on (`0x11`). MDR v1 has no minute-based timer.
pub fn build_v1_auto_off_set(enabled: bool) -> Vec<u8> {
    vec![
        opcodes::V1_SYSTEM_SET,
        opcodes::SUB_AUTO_POWER_OFF,
        0x01,
        if enabled { 0x10 } else { 0x11 },
        0x00,
    ]
}

pub fn build_v1_speak_to_chat_query() -> Vec<u8> {
    vec![opcodes::V1_SYSTEM_GET, opcodes::SUB_SPEAK_TO_CHAT]
}

pub fn build_v1_speak_to_chat_set(enabled: bool) -> Vec<u8> {
    vec![
        opcodes::V1_SYSTEM_SET,
        opcodes::SUB_SPEAK_TO_CHAT,
        0x01,
        if enabled { 0x01 } else { 0x00 },
    ]
}

/// Parse the grouped MDR v1 `0xF7`/`0xF9` system responses.
pub fn parse_system_response(payload: &[u8]) -> Result<SystemSettings, CommandError> {
    if payload.len() < 4 {
        return Err(CommandError::PayloadTooShort(
            payload.first().copied().unwrap_or(opcodes::V1_SYSTEM_RET),
            payload.len(),
        ));
    }
    match payload[0] {
        opcodes::V1_SYSTEM_RET | opcodes::V1_SYSTEM_NOTIFY => match payload[1] {
            opcodes::SUB_PAUSE_WHEN_REMOVED => Ok(SystemSettings {
                pause_when_removed: Some(payload[3] != 0),
                ..Default::default()
            }),
            opcodes::SUB_AUTO_POWER_OFF => Ok(SystemSettings {
                auto_power_off: Some(payload[3] == 0x10),
                ..Default::default()
            }),
            opcodes::SUB_SPEAK_TO_CHAT => Ok(SystemSettings {
                speak_to_chat: Some(payload[3] != 0),
                ..Default::default()
            }),
            other => Err(CommandError::UnknownCommand(other)),
        },
        other => Err(CommandError::UnknownCommand(other)),
    }
}

/// Build MDR v1 "turn the headphones off" command.
pub fn build_v1_power_off() -> Vec<u8> {
    vec![opcodes::V1_POWER_OFF, 0x00, 0x01]
}

/// Build the MDR v1 support-function query (`0x06, 0x00`). The headset answers
/// with the list of `FunctionType` bytecodes it implements — one-shot
/// auto-discovery of every feature the device exposes.
pub fn build_v1_support_function_query() -> Vec<u8> {
    vec![opcodes::V1_CONNECT_SUPPORT_GET, 0x00]
}

/// Build an MDR v1 device-info query (`0x04, inquired`). `inquired` is a
/// `DeviceInfoInquiredType`: `0x01` model name, `0x02` firmware version.
pub fn build_v1_device_info_query(inquired: u8) -> Vec<u8> {
    vec![opcodes::V1_DEVICE_INFO_GET, inquired]
}

/// Build the MDR v1 upscaling-effect query (`0x14, 0x00`).
pub fn build_v1_upscaling_effect_query() -> Vec<u8> {
    vec![opcodes::V1_UPSCALING_EFFECT_GET, 0x00]
}

/// Build the MDR v1 audio-codec query (`0x18, 0x00`).
pub fn build_v1_audio_codec_query() -> Vec<u8> {
    vec![opcodes::V1_AUDIO_CODEC_GET, 0x00]
}

/// OPT family status query (MDR v1): asks the headset for the NC optimizer
/// calibration state. Read-only; verified live on WH-1000XM3 fw 4.5.2.
pub fn build_v1_nc_optimizer_query() -> Vec<u8> {
    vec![
        opcodes::V1_OPT_STATUS_GET,
        opcodes::OPT_INQUIRED_NC_OPTIMIZER,
    ]
}

/// OPT family SET (MDR v1): start or cancel the NC optimizer calibration.
///
/// Layout: `[SET, inquired=NC_OPTIMIZER, CommonStatus::ENABLE, control]`. Pass
/// `opcodes::OPT_CONTROL_START` (0x01) to begin, `opcodes::OPT_CONTROL_CANCEL`
/// (0x00) to abort. The headset reports progress through the `0x85` NTFY.
pub fn build_v1_nc_optimizer_set(control: u8) -> Vec<u8> {
    vec![
        opcodes::V1_OPT_SET_STATUS,
        opcodes::OPT_INQUIRED_NC_OPTIMIZER,
        opcodes::COMMON_STATUS_ENABLE,
        control,
    ]
}

/// Parse an MDR v1 `0x07` support-function reply:
/// `[0x07][inquired][len][FunctionType…]`. Returns the list of FunctionType
/// bytecodes the headset implements.
pub fn parse_support_function_response(payload: &[u8]) -> Option<Vec<u8>> {
    if payload.len() < 3 || payload[0] != opcodes::V1_CONNECT_SUPPORT_RET {
        return None;
    }
    let len = payload[2] as usize;
    if payload.len() < 3 + len {
        return None;
    }
    Some(payload[3..3 + len].to_vec())
}

/// Parse an MDR v1 `0x05` device-info reply: `[0x05][inquired][len][ascii…]`.
/// Returns `(inquired_type, value)`; the caller maps `0x01` to the model name
/// and `0x02` to the firmware version.
pub fn parse_device_info_response(payload: &[u8]) -> Option<(u8, String)> {
    if payload.len() < 3 || payload[0] != opcodes::V1_DEVICE_INFO_RET {
        return None;
    }
    let inquired = payload[1];
    let len = payload[2] as usize;
    if payload.len() < 3 + len {
        return None;
    }
    Some((
        inquired,
        String::from_utf8_lossy(&payload[3..3 + len]).into_owned(),
    ))
}

/// Parse an MDR v1 `0x15` upscaling-effect reply:
/// `[0x15][inquired][UpscalingEffectType][UpscalingEffectStatus]`. Returns
/// `(effect_type, status)`; type 0=DSEE_HX, 1=DSEE, 2=DSEE_HX_AI; status
/// 0=OFF, 1=VALID (processing), 2=INVALID.
pub fn parse_upscaling_effect_response(payload: &[u8]) -> Option<(u8, u8)> {
    if payload.len() < 4 || payload[0] != opcodes::V1_UPSCALING_EFFECT_RET {
        return None;
    }
    Some((payload[2], payload[3]))
}

/// Parse an MDR v1 `0x19` audio-codec reply: `[0x19][inquired][AudioCodec]`.
/// Returns the codec bytecode (0=unsettled, 1=SBC, 2=AAC, 16=LDAC, 32=aptX,
/// 33=aptX HD).
pub fn parse_audio_codec_response(payload: &[u8]) -> Option<u8> {
    if payload.len() < 3 || payload[0] != opcodes::V1_AUDIO_CODEC_RET {
        return None;
    }
    Some(payload[2])
}

/// Parse the MDR v1 OPT-family status reply (`0x83`) or progress notification
/// (`0x85`); both carry the same four-byte layout.
///
/// Layout: `[opcode, inquired, protocol_status, optimizer_status]` — exactly
/// four bytes, inquired byte `NC_OPTIMIZER`. Returns `(enabled,
/// optimizer_status)`: `enabled` is true when the protocol-status byte is
/// ENABLE (0); `optimizer_status` is the `ProtocolOptimizerStatus` byte
/// (IDLE=0, IN_PROGRESS_OF_PERSONAL=1, IN_PROGRESS_OF_BAROMETRIC_PRESSURE=2,
/// OPTIMIZING=16, OPTIMIZER_END=17). Verified live on WH-1000XM3 fw 4.5.2.
pub fn parse_v1_nc_optimizer_status(payload: &[u8]) -> Option<(bool, u8)> {
    if payload.len() != 4 {
        return None;
    }
    if payload[0] != opcodes::V1_OPT_STATUS_RET && payload[0] != opcodes::V1_OPT_STATUS_NOTIFY {
        return None;
    }
    if payload[1] != opcodes::OPT_INQUIRED_NC_OPTIMIZER {
        return None;
    }
    // ProtocolStatus: ENABLE = 0, DISABLE = 1.
    Some((payload[2] == 0, payload[3]))
}

/// Human-readable name for a `ProtocolOptimizerStatus` byte (the `0x83` reply
/// payload byte 3), used by the CLI/UI to label the NC optimizer state.
pub fn nc_optimizer_status_name(status: u8) -> &'static str {
    match status {
        0x00 => "idle",
        0x01 => "in_progress_personal",
        0x02 => "in_progress_barometric",
        0x10 => "optimizing",
        0x11 => "optimizer_end",
        _ => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_battery_parse() {
        let b = parse_battery_response(&[0x02, 0x01, 72, 0x01]).unwrap();
        assert_eq!(b.percentage, 72);
        assert!(b.charging);
    }

    #[test]
    fn v1_battery_parse() {
        let b = parse_battery_response(&[0x11, 0x00, 100, 0x00]).unwrap();
        assert_eq!(b.percentage, 100);
        assert!(!b.charging);
        let b = parse_battery_response(&[0x13, 0x00, 45, 0x01]).unwrap();
        assert_eq!(b.percentage, 45);
        assert!(b.charging);
    }

    #[test]
    fn canonical_anc_roundtrip() {
        let bytes = build_anc_set(&AncMode::NoiseCanceling);
        assert_eq!(bytes, vec![0x08, 0x01, 0x01, 0x00, 0x00]);
        assert_eq!(parse_anc_response(&bytes).unwrap(), AncMode::NoiseCanceling);

        let ambient = AncMode::AmbientSound {
            level: 14,
            focus_on_voice: true,
        };
        assert_eq!(build_anc_set(&ambient), vec![0x08, 0x01, 0x02, 14, 0x01]);
        assert_eq!(
            parse_anc_response(&build_anc_set(&ambient)).unwrap(),
            ambient
        );
    }

    #[test]
    fn v1_anc_frames_and_parse() {
        assert_eq!(
            build_v1_ncasm_set(&AncMode::Off),
            vec![0x68, 0x02, 0x00, 0x02, 0x00, 0x01, 0x00, 0x00]
        );
        assert_eq!(
            build_v1_ncasm_set(&AncMode::NoiseCanceling),
            vec![0x68, 0x02, 0x11, 0x02, 0x01, 0x01, 0x00, 0x00]
        );
        assert_eq!(
            build_v1_ncasm_set(&AncMode::AmbientSound {
                level: 12,
                focus_on_voice: true,
            }),
            vec![0x68, 0x02, 0x11, 0x02, 0x00, 0x01, 0x01, 0x0c]
        );

        // Frames captured from a WH-1000XM3 `0x66 0x02` inquiry.
        assert_eq!(
            parse_anc_response(&[0x67, 0x02, 0x01, 0x02, 0x02, 0x01, 0x00, 0x00]).unwrap(),
            AncMode::NoiseCanceling
        );
        assert_eq!(
            parse_anc_response(&[0x67, 0x02, 0x00, 0x02, 0x02, 0x01, 0x00, 0x00]).unwrap(),
            AncMode::Off
        );
        assert_eq!(
            parse_anc_response(&[0x67, 0x02, 0x01, 0x02, 0x00, 0x01, 0x01, 12]).unwrap(),
            AncMode::AmbientSound {
                level: 12,
                focus_on_voice: true
            }
        );
    }

    #[test]
    fn v1_equalizer_frames() {
        let preset = build_v1_equalizer_set(&EqualizerState {
            preset: EqPreset::Vocal,
            bands: [0; 6],
        });
        assert_eq!(preset, vec![vec![0x58, 0x01, 0x14, 0x00]]);

        let custom = build_v1_equalizer_set(&EqualizerState {
            preset: EqPreset::Manual,
            bands: [5, 0, 0, 1, 2, 9],
        });
        assert_eq!(custom.len(), 2);
        assert_eq!(custom[0], vec![0x58, 0x01, 0xA0, 0x00]);
        assert_eq!(
            custom[1],
            vec![0x58, 0x01, 0xFF, 0x06, 15, 10, 10, 11, 12, 19]
        );
    }

    #[test]
    fn v1_equalizer_parse() {
        // Frame captured from a WH-1000XM3 `0x56 0x01` inquiry.
        let (preset, bands) =
            parse_equalizer_response(&[0x57, 0x01, 0xA2, 0x06, 15, 10, 10, 11, 12, 19]).unwrap();
        assert_eq!(preset, EqPreset::Custom2);
        assert_eq!(bands, Some([5, 0, 0, 1, 2, 9]));
    }

    #[test]
    fn canonical_equalizer_encoding() {
        let eq = EqualizerState {
            preset: EqPreset::Excited,
            bands: [-2, 0, 3, 5, 2, 4],
        };
        let bytes = build_equalizer_set(&eq);
        assert_eq!(&bytes[..3], &[0x04, 0x01, 0x02]);
        assert_eq!(&bytes[3..9], &[8, 10, 13, 15, 12, 14]);
    }

    #[test]
    fn v1_system_and_audio_parse() {
        // Frames captured from a WH-1000XM3 `0xF6` / `0xE6` / `0xD6` inquiries.
        assert_eq!(
            parse_system_response(&[0xF7, 0x03, 0x00, 0x01])
                .unwrap()
                .pause_when_removed,
            Some(true)
        );
        assert_eq!(
            parse_system_response(&[0xF7, 0x04, 0x01, 0x00, 0x00])
                .unwrap()
                .auto_power_off,
            Some(false)
        );
        assert_eq!(
            parse_system_response(&[0xF7, 0x05, 0x01, 0x00])
                .unwrap()
                .speak_to_chat,
            Some(false)
        );
        assert_eq!(
            parse_audio_response(&[0xE7, 0x02, 0x00, 0x00])
                .unwrap()
                .dsee,
            Some(false)
        );
        assert_eq!(
            parse_audio_response(&[0xE7, 0x01, 0x00, 0x00])
                .unwrap()
                .stable_connection,
            Some(false)
        );
        // Touch reply returns (slot, enabled); the state machine matches the slot
        // against the discovered touch-panel slot.
        assert_eq!(
            parse_touch_response(&[0xD7, 0xD2, 0x01, 0x01]).unwrap(),
            (0xD2, true)
        );
        assert_eq!(
            parse_touch_response(&[0xD9, 0xD2, 0x01, 0x00]).unwrap(),
            (0xD2, false)
        );
        // Set frame echoes the discovered slot + setting type.
        assert_eq!(
            build_v1_touch_set(false, 0xD2, 0x01),
            vec![0xD8, 0xD2, 0x01, 0x00]
        );
        assert_eq!(
            build_v1_touch_set(true, 0xD2, 0x01),
            vec![0xD8, 0xD2, 0x01, 0x01]
        );
        // parse_touch_descriptor still reads the echoed type byte off a touch reply.
        assert_eq!(
            parse_touch_descriptor(&[0xD7, 0xD1, 0x02, 0x01]),
            Some(0x02)
        );
        assert_eq!(parse_touch_descriptor(&[0x08, 0x01, 0x02]), None);
        // GS capability reply identifies the touch-panel slot + type.
        assert_eq!(
            parse_v1_gs_capability(&[
                0xD1, 0xD2, 0x02, 0x13, b'T', b'O', b'U', b'C', b'H', b'_', b'P', b'A', b'N', b'E',
                b'L', b'_', b'S', b'E', b'T', b'T', b'I', b'N', b'G', 0x00, 0x01,
            ]),
            Some((0xD2, "TOUCH_PANEL_SETTING".to_string(), 0x01))
        );
    }

    #[test]
    fn v1_anc_write_echoes_the_reported_descriptors() {
        // Frames captured from a WH-1000XM3: descriptors are reply bytes 3 and 5.
        let xm3_ambient = [0x69u8, 0x02, 0x01, 0x02, 0x00, 0x01, 0x00, 0x05];
        assert_eq!(
            parse_anc_descriptor(&xm3_ambient),
            Some(AncDescriptor {
                nc_setting_type: 0x02,
                asm_setting_type: 0x01
            })
        );
        assert_eq!(
            build_v1_ncasm_set_with(
                &AncMode::AmbientSound {
                    level: 5,
                    focus_on_voice: false
                },
                parse_anc_descriptor(&xm3_ambient)
            ),
            vec![0x68, 0x02, 0x11, 0x02, 0x00, 0x01, 0x00, 0x05]
        );

        // A headset declaring other descriptors must get exactly those bytes back.
        let other = [0x67u8, 0x02, 0x01, 0x03, 0x02, 0x02, 0x00, 0x00];
        assert_eq!(
            build_v1_ncasm_set_with(&AncMode::NoiseCanceling, parse_anc_descriptor(&other)),
            vec![0x68, 0x02, 0x11, 0x03, 0x01, 0x02, 0x00, 0x00]
        );

        // With no reply yet the command is byte-identical to the XM3 defaults.
        assert_eq!(
            build_v1_ncasm_set(&AncMode::Off),
            vec![0x68, 0x02, 0x00, 0x02, 0x00, 0x01, 0x00, 0x00]
        );
        // Canonical replies carry no descriptors.
        assert_eq!(parse_anc_descriptor(&[0x08, 0x01, 0x01]), None);
    }

    #[test]
    fn anc_descriptor_requires_opcode_subopcode_and_length() {
        // canonical 0x08 reply: long enough but not a v1 NC/ASM reply
        assert_eq!(
            parse_anc_descriptor(&[0x08, 0x02, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00]),
            None
        );
        // v1 reply with a foreign sub-opcode byte: not a descriptor reply
        assert_eq!(
            parse_anc_descriptor(&[0x67, 0x03, 0x00, 0x01, 0x00, 0x02, 0x00, 0x00]),
            None
        );
        // too short to carry the descriptor bytes
        assert_eq!(parse_anc_descriptor(&[0x67, 0x02]), None);
    }

    #[test]
    fn anc_response_boundaries_and_defaults() {
        // a 3-byte canonical reply is valid: len < 3 rejects, len == 3 accepts
        assert_eq!(
            parse_anc_response(&[0x08, 0x01, 0x01]).unwrap(),
            AncMode::NoiseCanceling
        );
        // ambient without level/focus bytes falls back to level 10, focus off
        assert_eq!(
            parse_anc_response(&[0x08, 0x01, 0x02]).unwrap(),
            AncMode::AmbientSound {
                level: 10,
                focus_on_voice: false
            }
        );
        // a v1 reply whose sub-opcode byte is not 0x02 is rejected
        assert!(parse_anc_response(&[0x67, 0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]).is_err());
        // v1 ambient with asm level byte 0 clamps up to 1, voice focus off
        assert_eq!(
            parse_anc_response(&[0x67, 0x02, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00]).unwrap(),
            AncMode::AmbientSound {
                level: 1,
                focus_on_voice: false
            }
        );
    }

    #[test]
    fn battery_charging_defaults_and_strict_v1_shape() {
        // canonical reply without the charging byte defaults to not charging
        let b = parse_battery_response(&[0x02, 0x01, 50]).unwrap();
        assert_eq!(b.percentage, 50);
        assert!(!b.charging);
        // a v1 reply with a foreign sub-opcode byte is rejected
        assert!(parse_battery_response(&[0x11, 0x01, 50, 0x00]).is_err());
        // v1 charging byte: non-zero charges, zero does not
        assert!(
            parse_battery_response(&[0x11, 0x00, 50, 0x01])
                .unwrap()
                .charging
        );
        assert!(
            !parse_battery_response(&[0x11, 0x00, 50, 0x00])
                .unwrap()
                .charging
        );
    }

    #[test]
    fn equalizer_bands_only_with_the_band_block() {
        // a 3-byte v1 reply (preset only) is valid: Excited, no bands
        assert_eq!(
            parse_equalizer_response(&[0x57, 0x01, 0x11]).unwrap(),
            (EqPreset::Excited, None)
        );
        // a long reply whose block marker is not 0x06 carries no bands
        let long_no_block = [0x57u8, 0x01, 0x11, 0x07, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A];
        assert_eq!(
            parse_equalizer_response(&long_no_block).unwrap(),
            (EqPreset::Excited, None)
        );
    }

    #[test]
    fn touch_descriptor_needs_opcode_subopcode_and_length() {
        // the exact 3-byte shape the headset replies with
        assert_eq!(parse_touch_descriptor(&[0xD7, 0xD1, 0x02]), Some(0x02));
        // a foreign opcode carrying the touch sub-opcode is not a touch reply
        assert_eq!(parse_touch_descriptor(&[0x99, 0xD1, 0x02]), None);
        // too short to carry the descriptor byte
        assert_eq!(parse_touch_descriptor(&[0xD7, 0xD1]), None);
    }

    // ------------------------------------------------------------------
    // Mutant-guard tests: each one kills a surviving mutant found by the
    // mutator (.metrics/mutate/). They pin the exact behavior the mutant
    // would break, so a regression in the clamp bounds, the error opcodes
    // or the GS-capability length checks fails the suite.
    // ------------------------------------------------------------------

    #[test]
    fn build_anc_set_clamps_ambient_level_lower_bound() {
        // Mutant guard (commands.rs:202, clamp(1,20) '1'->'0'): level 0 must
        // clamp up to 1, not stay 0 on the wire.
        assert_eq!(
            build_anc_set(&AncMode::AmbientSound {
                level: 0,
                focus_on_voice: false
            }),
            vec![0x08, 0x01, 0x02, 0x01, 0x00]
        );
    }

    #[test]
    fn build_v1_ncasm_set_clamps_ambient_level_lower_bound() {
        // Mutant guard (commands.rs:265, same clamp on the v1 path): the level
        // byte is the last one; default descriptor is nc=0x02, asm=0x01.
        assert_eq!(
            build_v1_ncasm_set_with(
                &AncMode::AmbientSound {
                    level: 0,
                    focus_on_voice: false
                },
                None
            ),
            vec![0x68, 0x02, 0x11, 0x02, 0x00, 0x01, 0x00, 0x01]
        );
    }

    #[test]
    fn parse_anc_response_clamps_canonical_ambient_level_lower_bound() {
        // Mutant guard (commands.rs:322, clamp(1,20) '1'->'0'): a canonical
        // ambient reply with level byte 0x00 must report level 1, not 0.
        assert_eq!(
            parse_anc_response(&[0x08, 0x01, 0x02, 0x00, 0x00]).unwrap(),
            AncMode::AmbientSound {
                level: 1,
                focus_on_voice: false
            }
        );
    }

    #[test]
    fn parse_anc_response_v1_payload_too_short_reports_opcode() {
        // Mutant guard (commands.rs:336, payload[0]->payload[1]): the error must
        // carry the opcode (payload[0]), not the sub-opcode byte (payload[1]).
        let err = parse_anc_response(&[0x67, 0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00])
            .expect_err("v1 reply with a foreign sub-opcode must be rejected");
        match err {
            CommandError::PayloadTooShort(op, len) => {
                assert_eq!(op, 0x67, "error opcode must be payload[0] (V1_NCASM_RET)");
                assert_eq!(len, 8);
            }
            other => panic!("expected PayloadTooShort, got {other:?}"),
        }
    }

    #[test]
    fn parse_battery_response_v1_payload_too_short_reports_opcode() {
        // Mutant guard (commands.rs:180, payload[0]->payload[1]): the error must
        // carry the opcode (payload[0]), not the sub-opcode byte (payload[1]).
        let err = parse_battery_response(&[0x11, 0x01, 50, 0x00])
            .expect_err("v1 battery reply with a foreign sub-opcode must be rejected");
        match err {
            CommandError::PayloadTooShort(op, len) => {
                assert_eq!(op, 0x11, "error opcode must be payload[0] (V1_BATTERY_RET)");
                assert_eq!(len, 4);
            }
            other => panic!("expected PayloadTooShort, got {other:?}"),
        }
    }

    #[test]
    fn battery_responses_are_marked_reported() {
        // Mutant guard (commands.rs:185 v1 path and the canonical path): every
        // battery response must set reported = true; the 'true'->'false' mutant
        // would silently drop the flag.
        assert!(
            parse_battery_response(&[0x02, 0x01, 72, 0x01])
                .unwrap()
                .reported
        );
        assert!(
            parse_battery_response(&[0x11, 0x00, 100, 0x00])
                .unwrap()
                .reported
        );
        assert!(
            parse_battery_response(&[0x13, 0x00, 45, 0x01])
                .unwrap()
                .reported
        );
    }

    #[test]
    fn parse_v1_gs_capability_rejects_short_payload_with_valid_opcode() {
        // Mutant guard (commands.rs:568, '||'->'&&'): a payload shorter than 5 bytes
        // but carrying the correct opcode must return None; the '&&' mutant would
        // proceed and panic reading payload[3].
        assert_eq!(parse_v1_gs_capability(&[0xD1, 0x01, 0x02]), None);
    }

    #[test]
    fn parse_v1_gs_capability_rejects_truncated_name() {
        // Mutant guard (commands.rs:573, '+'->'-'): name_len=2 but only 6 bytes must
        // return None; the '-' mutant lowers the length threshold and proceeds to
        // panic reading the descriptor-length byte.
        assert_eq!(
            parse_v1_gs_capability(&[0xD1, 0xD2, 0x02, 0x02, b'A', b'B']),
            None
        );
    }

    #[test]
    fn parse_v1_gs_capability_reads_setting_type_after_description() {
        // Mutant guard (commands.rs:578, '+'->'-'): with desc_len=1 the setting-type
        // index must be 4 + name_len + 1 + desc_len; a '-' mutant would read a
        // description byte instead of the setting type.
        assert_eq!(
            parse_v1_gs_capability(&[0xD1, 0xD2, 0x02, 0x02, b'A', b'B', 0x01, b'X', 0x05]),
            Some((0xD2, "AB".to_string(), 0x05))
        );
    }

    #[test]
    fn parse_v1_gs_capability_rejects_payload_ending_at_setting_type_index() {
        // Mutant guard (commands.rs:579, '<='->'<'): a payload whose length equals
        // setting_type_idx must return None; the '<' mutant would proceed and panic
        // reading payload[setting_type_idx].
        assert_eq!(
            parse_v1_gs_capability(&[0xD1, 0xD2, 0x02, 0x02, b'A', b'B', 0x01, b'X']),
            None
        );
    }

    #[test]
    fn support_function_query_uses_connect_opcode() {
        // 0x06 + FIXED_VALUE inquired type, exactly as the Sony app sends it.
        assert_eq!(build_v1_support_function_query(), vec![0x06, 0x00]);
    }

    #[test]
    fn parse_support_function_returns_listed_function_types() {
        // Real WH-1000XM3 reply shape: [0x07][inquired][len][FunctionTypes…].
        let payload = [0x07, 0x00, 0x03, 0x11, 0xC1, 0x12];
        assert_eq!(
            parse_support_function_response(&payload),
            Some(vec![0x11, 0xC1, 0x12])
        );
    }

    #[test]
    fn parse_support_function_accepts_empty_list_at_min_length() {
        // Boundary guard: a 3-byte reply with len=0 is a valid empty function
        // list (Some(vec![])), not a truncation. Pins the `payload.len() < 3`
        // guard; a `<= 3` mutation would wrongly reject this frame.
        assert_eq!(
            parse_support_function_response(&[0x07, 0x00, 0x00]),
            Some(vec![])
        );
    }

    #[test]
    fn parse_support_function_rejects_wrong_opcode_and_truncation() {
        // Wrong opcode → None.
        assert_eq!(
            parse_support_function_response(&[0x06, 0x00, 0x01, 0x11]),
            None
        );
        // len says 3 but only 1 FunctionType follows → None (no panic).
        assert_eq!(
            parse_support_function_response(&[0x07, 0x00, 0x03, 0x11]),
            None
        );
        // Header-only payload → None.
        assert_eq!(parse_support_function_response(&[0x07, 0x00]), None);
    }

    #[test]
    fn device_info_query_carries_inquired_type() {
        assert_eq!(
            build_v1_device_info_query(opcodes::DEVICE_INFO_MODEL_NAME),
            vec![0x04, 0x01]
        );
        assert_eq!(
            build_v1_device_info_query(opcodes::DEVICE_INFO_FW_VERSION),
            vec![0x04, 0x02]
        );
    }

    #[test]
    fn parse_device_info_reads_model_and_firmware() {
        // Real WH-1000XM3 replies: model "WH-1000XM3" (len 0x0A), fw "4.5.2" (len 0x05).
        let model = [
            0x05, 0x01, 0x0A, b'W', b'H', b'-', b'1', b'0', b'0', b'0', b'X', b'M', b'3',
        ];
        assert_eq!(
            parse_device_info_response(&model),
            Some((0x01, "WH-1000XM3".to_string()))
        );
        let fw = [0x05, 0x02, 0x05, b'4', b'.', b'5', b'.', b'2'];
        assert_eq!(
            parse_device_info_response(&fw),
            Some((0x02, "4.5.2".to_string()))
        );
    }

    #[test]
    fn parse_device_info_accepts_empty_value_at_min_length() {
        // Boundary guard: a 3-byte reply with len=0 yields an empty value
        // string (Some((inquired, ""))), not a truncation. Pins the
        // `payload.len() < 3` guard against a `<= 3` mutation.
        assert_eq!(
            parse_device_info_response(&[0x05, 0x01, 0x00]),
            Some((0x01, String::new()))
        );
    }

    #[test]
    fn parse_device_info_rejects_wrong_opcode_and_truncation() {
        assert_eq!(parse_device_info_response(&[0x04, 0x01, 0x00]), None);
        // len says 5 but fewer bytes follow → None (no panic).
        assert_eq!(parse_device_info_response(&[0x05, 0x02, 0x05, b'4']), None);
    }

    #[test]
    fn upscaling_effect_query_and_parse() {
        assert_eq!(build_v1_upscaling_effect_query(), vec![0x14, 0x00]);
        // Real WH-1000XM3 reply: type=DSEE_HX(0), status=INVALID(2).
        assert_eq!(
            parse_upscaling_effect_response(&[0x15, 0x00, 0x00, 0x02]),
            Some((0x00, 0x02))
        );
        // Too short / wrong opcode → None.
        assert_eq!(parse_upscaling_effect_response(&[0x15, 0x00, 0x00]), None);
        assert_eq!(
            parse_upscaling_effect_response(&[0x14, 0x00, 0x00, 0x02]),
            None
        );
    }

    #[test]
    fn audio_codec_query_and_parse() {
        assert_eq!(build_v1_audio_codec_query(), vec![0x18, 0x00]);
        // Real WH-1000XM3 reply over A2DP: codec=AAC(2).
        assert_eq!(parse_audio_codec_response(&[0x19, 0x00, 0x02]), Some(0x02));
        // Too short / wrong opcode → None.
        assert_eq!(parse_audio_codec_response(&[0x19, 0x00]), None);
        assert_eq!(parse_audio_codec_response(&[0x18, 0x00, 0x02]), None);
    }

    #[test]
    fn nc_optimizer_query_and_parse() {
        assert_eq!(build_v1_nc_optimizer_query(), vec![0x82, 0x01]);
        // Real WH-1000XM3 reply: enabled + IDLE.
        assert_eq!(
            parse_v1_nc_optimizer_status(&[0x83, 0x01, 0x00, 0x00]),
            Some((true, 0x00))
        );
        // Optimizing (16) while enabled.
        assert_eq!(
            parse_v1_nc_optimizer_status(&[0x83, 0x01, 0x00, 0x10]),
            Some((true, 0x10))
        );
        // Disabled (protocol status byte = 1).
        assert_eq!(
            parse_v1_nc_optimizer_status(&[0x83, 0x01, 0x01, 0x00]),
            Some((false, 0x00))
        );
        // Wrong length / wrong opcode / wrong inquired → None.
        assert_eq!(parse_v1_nc_optimizer_status(&[0x83, 0x01, 0x00]), None);
        assert_eq!(
            parse_v1_nc_optimizer_status(&[0x82, 0x01, 0x00, 0x00]),
            None
        );
        assert_eq!(
            parse_v1_nc_optimizer_status(&[0x83, 0x02, 0x00, 0x00]),
            None
        );
        // NTFY (0x85) carries the same layout as the RET and must parse too.
        assert_eq!(
            parse_v1_nc_optimizer_status(&[0x85, 0x01, 0x00, 0x01]),
            Some((true, 0x01))
        );
        assert_eq!(
            parse_v1_nc_optimizer_status(&[0x85, 0x01, 0x00, 0x11]),
            Some((true, 0x11))
        );
        // SET builder: START and CANCEL.
        assert_eq!(
            build_v1_nc_optimizer_set(opcodes::OPT_CONTROL_START),
            vec![0x84, 0x01, 0x00, 0x01]
        );
        assert_eq!(
            build_v1_nc_optimizer_set(opcodes::OPT_CONTROL_CANCEL),
            vec![0x84, 0x01, 0x00, 0x00]
        );
    }
}
