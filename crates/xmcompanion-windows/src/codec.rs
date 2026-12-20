//! Live A2DP codec readout through the third-party **Alternative A2DP Driver** (AltA2DP).
//!
//! AltA2DP replaces the Microsoft inbox A2DP driver and keeps a per-device registry under
//! `HKLM\SYSTEM\CurrentControlSet\Services\AltA2DP\Parameters\Devices\{Current|Next|Capability}\{MAC}`.
//! The `Current\{MAC}` key holds the negotiated state: `Codec` (0 = None, 1 = SBC, 2 = AAC),
//! `Bitrate` (bps), `Opened` (1 while the A2DP link is up) and `ScoActive` (1 during an HFP call).
//!
//! On a stock Microsoft Bluetooth stack none of these keys exist — the kernel negotiates the codec
//! and never exposes it to user mode — so `driver_present` is `false` and the UI must not claim a
//! codec. The caller supplies the connected headset MAC (upper-case 12 hex digits); it is zero
//! padded to the 16-char lowercase form AltA2DP uses as the subkey name.

use serde::Serialize;
use windows::core::HSTRING;
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ,
    KEY_WOW64_64KEY, REG_DWORD, REG_NONE,
};

const ALT_A2DP_SERVICE: &str = r"SYSTEM\CurrentControlSet\Services\AltA2DP";
const ALT_A2DP_CURRENT: &str =
    r"SYSTEM\CurrentControlSet\Services\AltA2DP\Parameters\Devices\Current";

/// Snapshot of the live A2DP codec for one headset.
#[derive(Debug, Clone, Serialize)]
pub struct A2dpCodecReport {
    /// True when the Alternative A2DP Driver is installed (its service key exists).
    pub driver_present: bool,
    /// True when the A2DP link is currently up (`Opened == 1`).
    pub connected: bool,
    /// Raw `Codec` value, when readable.
    pub codec: Option<u32>,
    /// Human-readable codec name (SBC/AAC/...), when readable.
    pub codec_name: Option<String>,
    /// Negotiated bitrate in kbps, when readable.
    pub bitrate_kbps: Option<u32>,
    /// True while an HFP call is active (`ScoActive == 1`).
    pub in_call: bool,
    /// The headset MAC this report refers to (upper-case), when known.
    pub mac: Option<String>,
}

fn codec_name(codec: u32) -> String {
    match codec {
        0 => "None".to_string(),
        1 => "SBC".to_string(),
        2 => "AAC".to_string(),
        // LDAC / aptX / aptX HD use vendor ids the driver has not confirmed yet; surface the
        // raw number instead of guessing.
        n => format!("Codec #{n}"),
    }
}

/// `38184CD313E3` -> `000038184cd313e3` (AltA2DP subkey naming).
fn pad_mac(mac: &str) -> String {
    let clean: String = mac.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    if clean.len() >= 12 {
        format!("0000{}", clean[clean.len() - 12..].to_lowercase())
    } else {
        clean.to_lowercase()
    }
}

// SAFETY contract for the helpers below: they open a registry key, read into caller-owned
// buffers and close the handle before returning; no pointer outlives the call.
unsafe fn open_hklm(path: &str) -> Option<HKEY> {
    let name = &HSTRING::from(path);
    let mut key = HKEY::default();
    if RegOpenKeyExW(HKEY_LOCAL_MACHINE, name, 0, KEY_READ, &mut key).is_ok() {
        return Some(key);
    }
    let mut key = HKEY::default();
    if RegOpenKeyExW(
        HKEY_LOCAL_MACHINE,
        name,
        0,
        KEY_READ | KEY_WOW64_64KEY,
        &mut key,
    )
    .is_ok()
    {
        return Some(key);
    }
    None
}

unsafe fn read_dword(key: HKEY, name: &str) -> Option<u32> {
    let mut data = 0u32;
    let mut size = (std::mem::size_of::<u32>()) as u32;
    let mut kind = REG_NONE;
    let ok = RegQueryValueExW(
        key,
        &HSTRING::from(name),
        None,
        Some(&mut kind),
        Some(&mut data as *mut u32 as *mut u8),
        Some(&mut size),
    )
    .is_ok();
    if ok && kind == REG_DWORD {
        Some(data)
    } else {
        None
    }
}

/// Read the live A2DP codec for `mac` (upper-case 12 hex digits) via the AltA2DP driver.
///
/// Returns `driver_present = false` when the Alternative A2DP Driver is not installed; in that
/// case no codec can be reported on a stock Microsoft stack. When the driver is present but no MAC
/// is known yet (headset not connected to the app), `connected` stays false and the codec fields
/// are `None`.
pub fn read_alt_a2dp_codec(mac: Option<&str>) -> A2dpCodecReport {
    let driver_present = unsafe { open_hklm(ALT_A2DP_SERVICE).is_some() };
    let mac_norm = mac.map(|m| m.to_uppercase());

    if !driver_present || mac.is_none() {
        return A2dpCodecReport {
            driver_present,
            connected: false,
            codec: None,
            codec_name: None,
            bitrate_kbps: None,
            in_call: false,
            mac: mac_norm,
        };
    }

    let m = mac.unwrap();
    let path = format!("{ALT_A2DP_CURRENT}\\{}", pad_mac(m));
    // SAFETY: the key handle is closed before this function returns.
    unsafe {
        if let Some(key) = open_hklm(&path) {
            let codec = read_dword(key, "Codec");
            let bitrate = read_dword(key, "Bitrate");
            let opened = read_dword(key, "Opened");
            let sco = read_dword(key, "ScoActive");
            let _ = RegCloseKey(key);
            return A2dpCodecReport {
                driver_present: true,
                connected: opened.unwrap_or(0) == 1,
                codec,
                codec_name: codec.map(codec_name),
                bitrate_kbps: bitrate.map(|b| b / 1000),
                in_call: sco.unwrap_or(0) == 1,
                mac: mac_norm,
            };
        }
    }

    A2dpCodecReport {
        driver_present: true,
        connected: false,
        codec: None,
        codec_name: None,
        bitrate_kbps: None,
        in_call: false,
        mac: mac_norm,
    }
}
