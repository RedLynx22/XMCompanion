use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocaleBundle {
    pub code: String,
    pub strings: HashMap<String, String>,
}

impl LocaleBundle {
    pub fn english() -> Self {
        let mut strings = HashMap::new();
        strings.insert("app_title".into(), "XMCompanion".into());
        strings.insert(
            "subtitle".into(),
            "WH-1000XM3 / XM4 / XM5 Desktop Companion".into(),
        );
        strings.insert("status_connected".into(), "Connected".into());
        strings.insert("status_disconnected".into(), "Disconnected".into());
        strings.insert("btn_reconnect".into(), "Reconnect".into());
        strings.insert("tab_dashboard".into(), "Dashboard & EQ".into());
        strings.insert("tab_audio".into(), "Windows & Power".into());
        strings.insert("tab_architecture".into(), "Architecture & Wire".into());
        strings.insert("anc_title".into(), "Noise Canceling & Ambient Sound".into());
        strings.insert("mode_nc".into(), "Noise Canceling".into());
        strings.insert("mode_ambient".into(), "Ambient Sound".into());
        strings.insert("mode_off".into(), "Off".into());
        strings.insert(
            "voice_focus".into(),
            "Focus on Voice (attenuate background drone)".into(),
        );
        strings.insert("eq_title".into(), "Hardware Equalizer".into());
        strings.insert("clear_bass".into(), "Clear Bass (DSP Sub-Bass)".into());
        strings.insert("enforce_a2dp".into(), "Enforce A2DP".into());
        strings.insert(
            "autostart_label".into(),
            "Launch XMCompanion on Windows Login".into(),
        );
        Self {
            code: "en".to_string(),
            strings,
        }
    }

    pub fn italian() -> Self {
        let mut strings = HashMap::new();
        strings.insert("app_title".into(), "XMCompanion".into());
        strings.insert(
            "subtitle".into(),
            "Assistente Desktop Sony WH-1000XM & serie WF".into(),
        );
        strings.insert("status_connected".into(), "Connesso".into());
        strings.insert("status_disconnected".into(), "Disconnesso".into());
        strings.insert("btn_reconnect".into(), "Riconnetti".into());
        strings.insert("tab_dashboard".into(), "Pannello & EQ".into());
        strings.insert("tab_audio".into(), "Windows & Energia".into());
        strings.insert("tab_architecture".into(), "Architettura & Pacchetti".into());
        strings.insert(
            "anc_title".into(),
            "Eliminazione Rumore & Suono Ambiente".into(),
        );
        strings.insert("mode_nc".into(), "Eliminazione Rumore".into());
        strings.insert("mode_ambient".into(), "Suono Ambiente".into());
        strings.insert("mode_off".into(), "Disattivato".into());
        strings.insert(
            "voice_focus".into(),
            "Risalta Voce (attenua ronzio di fondo)".into(),
        );
        strings.insert("eq_title".into(), "Equalizzatore Hardware".into());
        strings.insert("clear_bass".into(), "Clear Bass (Sub-Bassi DSP)".into());
        strings.insert("enforce_a2dp".into(), "Forza Stereo A2DP".into());
        strings.insert(
            "autostart_label".into(),
            "Avvia XMCompanion all'accesso di Windows".into(),
        );
        Self {
            code: "it".to_string(),
            strings,
        }
    }

    pub fn spanish() -> Self {
        let mut strings = HashMap::new();
        strings.insert("app_title".into(), "XMCompanion".into());
        strings.insert(
            "subtitle".into(),
            "Companion de escritorio WH-1000XM3 / XM4 / XM5".into(),
        );
        strings.insert("status_connected".into(), "Conectado".into());
        strings.insert("status_disconnected".into(), "Desconectado".into());
        strings.insert("btn_reconnect".into(), "Reconectar".into());
        strings.insert("tab_dashboard".into(), "Panel & EQ".into());
        strings.insert("tab_audio".into(), "Windows & Energía".into());
        strings.insert("tab_architecture".into(), "Arquitectura & Wire".into());
        strings.insert(
            "anc_title".into(),
            "Cancelación de ruido & sonido ambiente".into(),
        );
        strings.insert("mode_nc".into(), "Cancelación de ruido".into());
        strings.insert("mode_ambient".into(), "Sonido ambiente".into());
        strings.insert("mode_off".into(), "Desactivado".into());
        strings.insert(
            "voice_focus".into(),
            "Enfocar la voz (atenua el ruido de fondo)".into(),
        );
        strings.insert("eq_title".into(), "Ecualizador de hardware".into());
        strings.insert("clear_bass".into(), "Clear Bass (subgraves DSP)".into());
        strings.insert("enforce_a2dp".into(), "Forzar A2DP".into());
        strings.insert(
            "autostart_label".into(),
            "Ejecutar XMCompanion al iniciar sesión en Windows".into(),
        );
        Self {
            code: "es".to_string(),
            strings,
        }
    }

    pub fn for_code(code: &str) -> Self {
        match code.to_lowercase().as_str() {
            "it" | "it-it" => Self::italian(),
            "es" | "es-es" => Self::spanish(),
            _ => Self::english(),
        }
    }

    pub fn get<'a>(&'a self, key: &'a str) -> &'a str {
        self.strings.get(key).map(|s| s.as_str()).unwrap_or(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_locale_bundles() {
        let en = LocaleBundle::for_code("en");
        let it = LocaleBundle::for_code("it");
        let es = LocaleBundle::for_code("es");
        assert_eq!(en.get("status_connected"), "Connected");
        assert_eq!(it.get("status_connected"), "Connesso");
        assert_eq!(es.get("status_connected"), "Conectado");
    }
}
