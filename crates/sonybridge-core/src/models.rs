use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum HeadphoneModel {
    Wh1000Xm3,
    Wh1000Xm4,
    Wh1000Xm5,
    Wf1000Xm4,
    Wf1000Xm5,
    Unknown(String),
}

impl HeadphoneModel {
    pub fn from_device_name(name: &str) -> Self {
        let lower = name.to_lowercase();
        if lower.contains("wh-1000xm3") {
            Self::Wh1000Xm3
        } else if lower.contains("wh-1000xm4") {
            Self::Wh1000Xm4
        } else if lower.contains("wh-1000xm5") {
            Self::Wh1000Xm5
        } else if lower.contains("wf-1000xm4") {
            Self::Wf1000Xm4
        } else if lower.contains("wf-1000xm5") {
            Self::Wf1000Xm5
        } else {
            Self::Unknown(name.to_string())
        }
    }

    pub fn display_name(&self) -> &str {
        match self {
            Self::Wh1000Xm3 => "Sony WH-1000XM3",
            Self::Wh1000Xm4 => "Sony WH-1000XM4",
            Self::Wh1000Xm5 => "Sony WH-1000XM5",
            Self::Wf1000Xm4 => "Sony WF-1000XM4",
            Self::Wf1000Xm5 => "Sony WF-1000XM5",
            Self::Unknown(s) => s.as_str(),
        }
    }

    /// MDR protocol generation: v1 covers XM3/XM4, v2 covers XM5/XM6 and the
    /// WF-1000XM4/XM5 earbuds.
    pub fn protocol_version(&self) -> ProtocolVersion {
        match self {
            Self::Wh1000Xm3 | Self::Wh1000Xm4 | Self::Wf1000Xm4 => ProtocolVersion::V1,
            Self::Wh1000Xm5 | Self::Wf1000Xm5 => ProtocolVersion::V2,
            Self::Unknown(_) => ProtocolVersion::V1,
        }
    }
}

/// MDR protocol generation, which decides both the RFCOMM service UUID and the
/// command byte layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProtocolVersion {
    V1,
    V2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatteryInfo {
    /// Battery percentage as reported by the headset.
    pub percentage: u8,
    pub charging: bool,
    /// `false` until the headset has actually answered a battery inquiry, so the
    /// UI can show "--" instead of inventing a level.
    pub reported: bool,
}

impl Default for BatteryInfo {
    fn default() -> Self {
        Self {
            percentage: 0,
            charging: false,
            reported: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AncMode {
    Off,
    #[default]
    NoiseCanceling,
    AmbientSound {
        /// Ambient level from 1 (minimum transparency) to 20 (maximum transparency)
        level: u8,
        /// Emphasize human voice frequencies
        focus_on_voice: bool,
    },
    /// Single-NC wind reduction: MDR v2 only (WH-1000XM5 and later).
    WindNoiseReduction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EqPreset {
    Off,
    Bright,
    Excited,
    Mellow,
    Relaxed,
    Vocal,
    TrebleBoost,
    BassBoost,
    Speech,
    Manual,
    Custom1,
    Custom2,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EqualizerState {
    pub preset: EqPreset,
    /// Six bands: [Bass, 400Hz, 1kHz, 2.5kHz, 6.3kHz, 16kHz].
    /// Value range: -10 to +10 dB.
    pub bands: [i8; 6],
}

impl Default for EqualizerState {
    fn default() -> Self {
        Self {
            preset: EqPreset::Off,
            bands: [0; 6],
        }
    }
}

/// Settings carried by the grouped MDR v1 `0xE6`/`0xE8` (audio) family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct AudioSettings {
    pub dsee: Option<bool>,
    /// `Some(true)` = stable Bluetooth connection, `Some(false)` = sound quality.
    pub stable_connection: Option<bool>,
}

/// Settings carried by the grouped MDR v1 `0xF6`/`0xF8` (system) family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SystemSettings {
    pub pause_when_removed: Option<bool>,
    pub auto_power_off: Option<bool>,
    pub speak_to_chat: Option<bool>,
}

/// Headphone-side settings the app can read and write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceSettings {
    pub touch_sensor_enabled: bool,
    pub pause_when_removed: bool,
    /// Turn the headphones off when they are taken off the head.
    pub auto_power_off: bool,
    pub speak_to_chat: bool,
    pub audio: AudioSettings,
}

impl Default for DeviceSettings {
    fn default() -> Self {
        Self {
            touch_sensor_enabled: true,
            pause_when_removed: true,
            auto_power_off: false,
            speak_to_chat: false,
            audio: AudioSettings::default(),
        }
    }
}

/// NC/ASM feature descriptors as the headset reports them in its own MDR v1
/// `0x67`/`0x69` replies. Writes echo these bytes verbatim instead of hardcoding
/// another model's values: when a firmware or model revision reports different
/// descriptors, a hardcoded write is silently ignored by the device (symptom: the
/// setting does not change and the UI chip snaps back to the previous value).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AncDescriptor {
    /// Reply byte 3: NC setting type (which ANC variant the headset implements).
    pub nc_setting_type: u8,
    /// Reply byte 5: ambient / voice-focus setting type.
    pub asm_setting_type: u8,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_never_invent_state() {
        // battery: nothing reported yet, no level invented
        let b = BatteryInfo::default();
        assert_eq!(b.percentage, 0);
        assert!(!b.charging);
        assert!(!b.reported);
        // equalizer: off with flat bands
        let eq = EqualizerState::default();
        assert_eq!(eq.preset, EqPreset::Off);
        assert_eq!(eq.bands, [0, 0, 0, 0, 0, 0]);
        // device settings: touch on, pause on, auto-off and speak-to-chat off
        let s = DeviceSettings::default();
        assert!(s.touch_sensor_enabled);
        assert!(s.pause_when_removed);
        assert!(!s.auto_power_off);
        assert!(!s.speak_to_chat);
        assert!(s.audio.dsee.is_none());
        assert!(s.audio.stable_connection.is_none());
    }
}
