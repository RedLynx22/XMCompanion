use thiserror::Error;
use windows::core::{GUID, HSTRING, PCWSTR};
use windows::Win32::Media::Audio::{
    eCommunications, eConsole, eMultimedia, eRender, AudioSessionStateActive,
    AudioSessionStateInactive, ERole, IAudioSessionManager2, IMMDeviceEnumerator,
    MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_MULTITHREADED,
};

#[derive(Error, Debug)]
pub enum AudioError {
    #[error("COM initialization error: {0}")]
    Com(#[from] windows::core::Error),
    #[error("Endpoint not found: {0}")]
    NotFound(String),
    #[error("Could not switch the default endpoint for role(s): {0}")]
    SwitchFailed(String),
}

#[derive(Debug, Clone)]
pub struct AudioEndpoint {
    pub id: String,
    pub name: String,
    pub is_hands_free: bool,
    pub is_default: bool,
    /// Registry `DEVPKEY_DevicePath`-style property (`{b3f8fa53-...},2`): carries
    /// the BTHENUM container path, including the headset MAC for Bluetooth devices.
    pub device_path: Option<String>,
}

/// Sessions on the default render endpoint right now: `active_sessions` are audible,
/// `silent_sessions` exist but play nothing (Windows reports Active/Inactive/Expired).
/// `device_path`/`description` come from the endpoint's registry properties so the app can
/// tell whether the default endpoint is actually the Sony headset (`{...},2` carries the
/// BTHENUM path with the MAC, `{...},6` the device description).
#[derive(Debug, Clone, Default)]
pub struct AudioActivity {
    pub endpoint_id: String,
    pub active_sessions: u32,
    pub silent_sessions: u32,
    pub description: Option<String>,
    pub device_path: Option<String>,
}

impl AudioActivity {
    /// True when the render endpoint is the Bluetooth device with this MAC address.
    pub fn is_device(&self, mac_uppercase: &str) -> bool {
        self.device_path
            .as_deref()
            .map(|p| p.to_uppercase().contains(mac_uppercase))
            .unwrap_or(false)
    }

    /// Label for the UI tooltip: description when known, endpoint id otherwise.
    pub fn label(&self) -> String {
        self.description
            .clone()
            .unwrap_or_else(|| self.endpoint_id.clone())
    }
}

/// Read a REG_SZ value from `HKLM\...\MMDevices\Audio\Render\{guid}\Properties`.
fn render_property(endpoint_guid: &str, value_name: &str) -> Option<String> {
    use windows::Win32::System::Registry::{
        RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ, REG_NONE,
    };

    let path = format!(
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Render\{endpoint_guid}\Properties"
    );
    // SAFETY: reads a registry value into a caller-owned buffer; the key handle is closed
    // right after the query and no pointer outlives this function.
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            &HSTRING::from(&path),
            0,
            KEY_READ,
            &mut key,
        )
        .is_err()
        {
            key = HKEY::default();
            if RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                &HSTRING::from(&path),
                0,
                KEY_READ | windows::Win32::System::Registry::KEY_WOW64_64KEY,
                &mut key,
            )
            .is_err()
            {
                return None;
            }
        }
        let mut buffer = vec![0u16; 1024];
        let mut len_bytes = (buffer.len() * 2) as u32;
        let mut kind = REG_NONE;
        let ok = RegQueryValueExW(
            key,
            &HSTRING::from(value_name),
            None,
            Some(&mut kind),
            Some(buffer.as_mut_ptr() as *mut u8),
            Some(&mut len_bytes),
        )
        .is_ok();
        let _ = windows::Win32::System::Registry::RegCloseKey(key);
        if !ok || len_bytes < 2 {
            return None;
        }
        let chars = (len_bytes as usize / 2).min(buffer.len());
        Some(
            String::from_utf16_lossy(&buffer[..chars])
                .trim_end_matches('\0')
                .to_string(),
        )
    }
}

/// Undocumented Windows Core Audio `IPolicyConfig` vtable for programmatic default audio endpoint switching.
#[repr(C)]
struct IPolicyConfigVtbl {
    pub base: windows::core::IUnknown_Vtbl,
    pub get_mix_format: usize,
    pub get_device_format: usize,
    pub reset_device_format: usize,
    pub set_device_format: usize,
    pub get_processing_period: usize,
    pub set_processing_period: usize,
    pub get_share_mode: usize,
    pub set_share_mode: usize,
    pub get_property_value: usize,
    pub set_property_value: usize,
    pub set_default_endpoint:
        unsafe extern "system" fn(*mut core::ffi::c_void, PCWSTR, ERole) -> windows::core::HRESULT,
    pub set_endpoint_visibility: usize,
}

const CLSID_POLICY_CONFIG_CLIENT: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
const IID_IPOLICY_CONFIG: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);

pub struct AudioEndpointSanitizer;

impl AudioEndpointSanitizer {
    /// Enumerate all active audio render endpoints on Windows.
    pub fn enumerate_render_endpoints() -> Result<Vec<AudioEndpoint>, AudioError> {
        let mut endpoints = Vec::new();

        // SAFETY: All COM interfaces are scoped inside the inner block so their Drop
        // implementations run before CoUninitialize(). PWSTR allocations are freed with CoTaskMemFree.
        unsafe {
            let com_init = CoInitializeEx(None, COINIT_MULTITHREADED);
            {
                let enumerator: IMMDeviceEnumerator =
                    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;

                let default_id = enumerator
                    .GetDefaultAudioEndpoint(eRender, eConsole)
                    .ok()
                    .and_then(|dev| dev.GetId().ok())
                    .map(|pwstr| {
                        let s = pwstr.to_string().unwrap_or_default();
                        CoTaskMemFree(Some(pwstr.as_ptr() as *const _));
                        s
                    })
                    .unwrap_or_default();

                let collection = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
                let count = collection.GetCount()?;

                for i in 0..count {
                    if let Ok(device) = collection.Item(i) {
                        if let Ok(pwstr) = device.GetId() {
                            let id = pwstr.to_string().unwrap_or_default();
                            CoTaskMemFree(Some(pwstr.as_ptr() as *const _));

                            let lower_id = id.to_lowercase();
                            let is_hands_free = lower_id.contains("hands-free")
                                || lower_id.contains("bthhfenum")
                                || lower_id.contains("0000111e");
                            let is_default = !default_id.is_empty() && id == default_id;
                            let guid = id.split('.').next_back().unwrap_or(&id).to_string();
                            let device_path =
                                render_property(&guid, "{b3f8fa53-0004-438e-9003-51a46e139bfc},2");

                            endpoints.push(AudioEndpoint {
                                id: id.clone(),
                                name: if is_hands_free {
                                    format!("Hands-Free AG Endpoint #{i}")
                                } else {
                                    format!("Stereo Render Endpoint #{i}")
                                },
                                is_hands_free,
                                is_default,
                                device_path,
                            });
                        }
                    }
                }
            }

            if com_init.is_ok() {
                CoUninitialize();
            }
        }

        Ok(endpoints)
    }

    /// Check if Hands-Free audio is currently active for Sony headphones.
    pub fn is_hands_free_active() -> bool {
        match Self::enumerate_render_endpoints() {
            Ok(endpoints) => endpoints
                .iter()
                // Hands-Free counts as active only when it is the system default
                // render endpoint (the one actually in use); the mere presence of
                // extra endpoints does not make it active.
                .any(|e| e.is_hands_free && e.is_default),
            Err(_) => false,
        }
    }

    /// What the default render endpoint is doing right now: how many of its audio
    /// sessions are audible. The MDR control channel has no "DSP is processing" opcode,
    /// so this is how the app decides that DSEE is actually running.
    pub fn audio_activity() -> Option<AudioActivity> {
        // SAFETY: COM is initialised on this thread and released before returning; every
        // interface is dropped inside the closure, and the endpoint id is freed with
        // CoTaskMemFree.
        unsafe {
            let com_init = CoInitializeEx(None, COINIT_MULTITHREADED);
            let activity = Self::audio_activity_inner();
            if com_init.is_ok() {
                CoUninitialize();
            }
            activity
        }
    }

    unsafe fn audio_activity_inner() -> Option<AudioActivity> {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator
            .GetDefaultAudioEndpoint(eRender, eMultimedia)
            .ok()?;

        let endpoint_id = device
            .GetId()
            .ok()
            .map(|pwstr| {
                let s = pwstr.to_string().unwrap_or_default();
                CoTaskMemFree(Some(pwstr.as_ptr() as *const _));
                s
            })
            .unwrap_or_default();

        let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None).ok()?;
        let sessions = manager.GetSessionEnumerator().ok()?;
        let count = sessions.GetCount().ok()?;

        let mut active_sessions = 0u32;
        let mut silent_sessions = 0u32;
        for index in 0..count {
            let Ok(session) = sessions.GetSession(index) else {
                continue;
            };
            let Ok(state) = session.GetState() else {
                continue;
            };
            if state == AudioSessionStateActive {
                active_sessions += 1;
            } else if state == AudioSessionStateInactive {
                silent_sessions += 1;
            }
        }

        let guid = endpoint_id
            .split('.')
            .next_back()
            .unwrap_or(&endpoint_id)
            .to_string();

        Some(AudioActivity {
            endpoint_id,
            active_sessions,
            silent_sessions,
            description: render_property(&guid, "{b3f8fa53-0004-438e-9003-51a46e139bfc},6"),
            device_path: render_property(&guid, "{b3f8fa53-0004-438e-9003-51a46e139bfc},2"),
        })
    }

    /// Set the Windows default render endpoint for Console, Multimedia, and
    /// Communications roles via `IPolicyConfig`.
    ///
    /// Target selection: prefer the Bluetooth (BTHENUM) endpoint whose device path
    /// contains `preferred_mac`; on a desktop the "first non-Hands-Free" endpoint
    /// is often the onboard analog output, so a plain first-match silently moved
    /// the default to the wrong device.
    ///
    /// The three `SetDefaultEndpoint` HRESULTs are checked: a silent false success
    /// (the UI claiming "Enforced A2DP" while the default never moved) is worse
    /// than an honest error.
    pub fn enforce_stereo_a2dp(preferred_mac: Option<&str>) -> Result<String, AudioError> {
        let endpoints = Self::enumerate_render_endpoints()?;
        let mac_upper = preferred_mac.map(|m| m.to_uppercase());

        let mut best: Option<&AudioEndpoint> = None;
        let mut best_score = 0u8;
        for endpoint in endpoints.iter().filter(|e| !e.is_hands_free) {
            let path = endpoint
                .device_path
                .as_deref()
                .map(|p| p.to_uppercase())
                .unwrap_or_default();
            let mut score = 0u8;
            if path.contains("BTHENUM") {
                score += 1;
            }
            if mac_upper.as_deref().is_some_and(|mac| path.contains(mac)) {
                score += 2;
            }
            if score > best_score {
                best_score = score;
                best = Some(endpoint);
            }
        }
        let target = best
            .ok_or_else(|| AudioError::NotFound("No Stereo A2DP render endpoint found".into()))?;

        // SAFETY: Uses CoCreateInstance with CLSID_PolicyConfigClient and IID_IPolicyConfig,
        // invokes SetDefaultEndpoint for all three audio roles, and releases the COM interface
        // prior to CoUninitialize().
        let failed_roles = unsafe {
            let com_init = CoInitializeEx(None, COINIT_MULTITHREADED);
            let mut failed = Vec::new();
            {
                let mut raw_ptr: *mut core::ffi::c_void = core::ptr::null_mut();
                let hr = windows::Win32::System::Com::CoCreateInstance(
                    &CLSID_POLICY_CONFIG_CLIENT,
                    None,
                    CLSCTX_ALL,
                )
                .and_then(|unk: windows::core::IUnknown| {
                    windows::core::Interface::query(&unk, &IID_IPOLICY_CONFIG, &mut raw_ptr).ok()
                });

                if hr.is_ok() && !raw_ptr.is_null() {
                    let vtbl = *(raw_ptr as *const *const IPolicyConfigVtbl);
                    let hstr = HSTRING::from(&target.id);
                    let pcwstr = PCWSTR(hstr.as_ptr());

                    let roles = [
                        (eConsole, "console"),
                        (eMultimedia, "multimedia"),
                        (eCommunications, "communications"),
                    ];
                    for (role, name) in roles {
                        let res = ((*vtbl).set_default_endpoint)(raw_ptr, pcwstr, role);
                        if !res.is_ok() {
                            failed.push(name.to_string());
                        }
                    }
                    let _ = ((*vtbl).base.Release)(raw_ptr);
                } else {
                    failed.push("IPolicyConfig unavailable".to_string());
                }
            }
            if com_init.is_ok() {
                CoUninitialize();
            }
            failed
        };

        if !failed_roles.is_empty() {
            return Err(AudioError::SwitchFailed(failed_roles.join(", ")));
        }

        Ok(target.id.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_enumerate_render_endpoints_runs_safely() {
        let result = AudioEndpointSanitizer::enumerate_render_endpoints();
        assert!(result.is_ok());
    }
}
