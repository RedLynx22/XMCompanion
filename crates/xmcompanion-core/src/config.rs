use crate::models::{AncMode, EqPreset, EqualizerState};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// A saved acoustic & ANC profile for quick 1-click switching.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SoundProfile {
    pub name: String,
    pub anc: AncMode,
    pub equalizer: EqualizerState,
}

/// Persistent user configuration for XMCompanion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppConfig {
    pub language: String,
    pub auto_connect_on_startup: bool,
    pub enforce_a2dp_on_connect: bool,
    pub low_battery_threshold: u8,
    pub onboarding_completed: bool,
    pub active_profile: String,
    pub profiles: Vec<SoundProfile>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            language: "en".to_string(),
            auto_connect_on_startup: true,
            enforce_a2dp_on_connect: true,
            low_battery_threshold: 20,
            onboarding_completed: false,
            active_profile: "Focus (ANC + Excited)".to_string(),
            profiles: vec![
                SoundProfile {
                    name: "Focus (ANC + Excited)".to_string(),
                    anc: AncMode::NoiseCanceling,
                    equalizer: EqualizerState {
                        preset: EqPreset::Excited,
                        bands: [3, -1, 2, 4, 3, 1],
                    },
                },
                SoundProfile {
                    name: "Office / Calls (Ambient + Vocal)".to_string(),
                    anc: AncMode::AmbientSound {
                        level: 12,
                        focus_on_voice: true,
                    },
                    equalizer: EqualizerState {
                        preset: EqPreset::Vocal,
                        bands: [-1, -2, 3, 5, 2, -1],
                    },
                },
                SoundProfile {
                    name: "Cinema / Bass Boost".to_string(),
                    anc: AncMode::NoiseCanceling,
                    equalizer: EqualizerState {
                        preset: EqPreset::BassBoost,
                        bands: [6, 4, 2, 0, 0, 0],
                    },
                },
                SoundProfile {
                    name: "Reference (Flat + ANC Off)".to_string(),
                    anc: AncMode::Off,
                    equalizer: EqualizerState::default(),
                },
            ],
        }
    }
}

impl AppConfig {
    /// Load configuration from a JSON file, or return `AppConfig::default()` if missing/invalid.
    pub fn load_from_path(path: &Path) -> Self {
        if let Ok(contents) = std::fs::read_to_string(path) {
            if let Ok(cfg) = serde_json::from_str::<Self>(&contents) {
                return cfg;
            }
        }
        Self::default()
    }

    /// Save configuration to a JSON file, creating parent directories if needed.
    ///
    /// Writes to a temporary file in the same directory and atomically renames it
    /// over the target, so a crash mid-write cannot leave `config.json` truncated
    /// or corrupt (rename on the same filesystem is atomic).
    pub fn save_to_path(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let serialized = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let mut tmp_os = path.as_os_str().to_os_string();
        tmp_os.push(".tmp");
        let tmp_path = std::path::PathBuf::from(tmp_os);
        std::fs::write(&tmp_path, &serialized).map_err(|e| e.to_string())?;
        match std::fs::rename(&tmp_path, path) {
            Ok(()) => Ok(()),
            Err(e) => {
                let _ = std::fs::remove_file(&tmp_path);
                Err(e.to_string())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config_has_profiles() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.language, "en");
        assert!(cfg.auto_connect_on_startup);
        assert!(cfg.enforce_a2dp_on_connect);
        assert_eq!(cfg.profiles.len(), 4);
    }

    #[test]
    fn test_config_json_roundtrip() {
        let cfg = AppConfig {
            language: "it".to_string(),
            onboarding_completed: true,
            ..Default::default()
        };

        let json = serde_json::to_string(&cfg).unwrap();
        let decoded: AppConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, cfg);
    }

    #[test]
    fn test_save_to_path_writes_loadable_config() {
        let dir = std::env::temp_dir().join(format!("xmcompanion_cfg_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        let cfg = AppConfig {
            language: "es".to_string(),
            ..Default::default()
        };
        cfg.save_to_path(&path).unwrap();
        // The atomic write must leave a complete, loadable file at the target...
        assert_eq!(AppConfig::load_from_path(&path).language, "es");
        // ...and the temporary file must be renamed away, not left behind.
        assert!(
            !dir.join("config.json.tmp").exists(),
            "temp file should be renamed away"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_default_config_pins_every_factory_value() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.language, "en");
        assert!(cfg.auto_connect_on_startup);
        assert!(cfg.enforce_a2dp_on_connect);
        assert_eq!(cfg.low_battery_threshold, 20);
        assert!(!cfg.onboarding_completed);
        assert_eq!(cfg.active_profile, "Focus (ANC + Excited)");
        assert_eq!(cfg.profiles.len(), 4);

        let focus = &cfg.profiles[0];
        assert_eq!(focus.name, "Focus (ANC + Excited)");
        assert_eq!(focus.anc, AncMode::NoiseCanceling);
        assert_eq!(focus.equalizer.preset, EqPreset::Excited);
        assert_eq!(focus.equalizer.bands, [3, -1, 2, 4, 3, 1]);

        let office = &cfg.profiles[1];
        assert_eq!(
            office.anc,
            AncMode::AmbientSound {
                level: 12,
                focus_on_voice: true
            }
        );
        assert_eq!(office.equalizer.preset, EqPreset::Vocal);
        assert_eq!(office.equalizer.bands, [-1, -2, 3, 5, 2, -1]);

        let cinema = &cfg.profiles[2];
        assert_eq!(cinema.equalizer.preset, EqPreset::BassBoost);
        assert_eq!(cinema.equalizer.bands, [6, 4, 2, 0, 0, 0]);

        let reference = &cfg.profiles[3];
        assert_eq!(reference.anc, AncMode::Off);
        assert_eq!(reference.equalizer, EqualizerState::default());
    }
}
