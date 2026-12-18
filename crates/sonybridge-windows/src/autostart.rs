use std::process::Command;

const RUN_REG_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const APP_VALUE_NAME: &str = "XMCompanion";
const LEGACY_APP_VALUE_NAME: &str = "SonyBridge";

pub struct AutostartManager;

impl AutostartManager {
    /// Enable or disable per-user Windows login autostart for XMCompanion.
    pub fn set_autostart(enabled: bool) -> Result<(), String> {
        if enabled {
            // Remove legacy key if it existed
            let _ = Command::new("reg")
                .args(["delete", RUN_REG_KEY, "/v", LEGACY_APP_VALUE_NAME, "/f"])
                .status();

            let exe_path = std::env::current_exe().map_err(|e| e.to_string())?;
            // `--minimized` keeps a login launch inside the system tray.
            let quoted = format!("\"{}\" --minimized", exe_path.display());
            let status = Command::new("reg")
                .args([
                    "add",
                    RUN_REG_KEY,
                    "/v",
                    APP_VALUE_NAME,
                    "/t",
                    "REG_SZ",
                    "/d",
                    &quoted,
                    "/f",
                ])
                .status()
                .map_err(|e| e.to_string())?;
            if status.success() {
                Ok(())
            } else {
                Err("reg add exited with non-zero status".to_string())
            }
        } else {
            let _ = Command::new("reg")
                .args(["delete", RUN_REG_KEY, "/v", APP_VALUE_NAME, "/f"])
                .status();
            let _ = Command::new("reg")
                .args(["delete", RUN_REG_KEY, "/v", LEGACY_APP_VALUE_NAME, "/f"])
                .status();
            Ok(())
        }
    }

    /// True when the HKCU Run entry already carries `flag` (e.g. `--minimized`).
    pub fn has_flag(flag: &str) -> bool {
        Command::new("reg")
            .args(["query", RUN_REG_KEY, "/v", APP_VALUE_NAME])
            .output()
            .map(|o| Self::decode_output(&o.stdout).contains(flag))
            .unwrap_or(false)
    }

    /// `reg.exe` answers in UTF-16 when attached to a console and in the ANSI code page
    /// otherwise, so probe the byte pattern instead of assuming one of them.
    fn decode_output(bytes: &[u8]) -> String {
        if bytes.starts_with(&[0xFF, 0xFE]) || bytes.get(1) == Some(&0) {
            let units: Vec<u16> = bytes
                .chunks(2)
                .map(|c| u16::from_le_bytes([c[0], c.get(1).copied().unwrap_or(0)]))
                .collect();
            String::from_utf16_lossy(&units)
        } else {
            String::from_utf8_lossy(bytes).into_owned()
        }
    }

    /// Check whether XMCompanion is currently registered in HKCU Run.
    pub fn is_enabled() -> bool {
        let current_ok = Command::new("reg")
            .args(["query", RUN_REG_KEY, "/v", APP_VALUE_NAME])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if current_ok {
            return true;
        }
        Command::new("reg")
            .args(["query", RUN_REG_KEY, "/v", LEGACY_APP_VALUE_NAME])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }
}
