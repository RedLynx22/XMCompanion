// XMCompanion UI Controller

const invoke = window.__TAURI__ ? window.__TAURI__.core.invoke : async (cmd, args) => {
  console.log(`[Mock Tauri Invoke] ${cmd}`, args);
  return {
    status: "ok",
    wire_hex: "3E 0C 01 00 00 00 08 68 02 01 01 02 01 00 00 8C 3C"
  };
};

// Render the compiled app version (from Cargo.toml) into the header badge and footer, so
// the displayed version always matches the build instead of a hardcoded string.
function renderAppVersion() {
  invoke("get_app_version").then((version) => {
    if (typeof version !== "string" || !version) return;
    const badge = document.getElementById("ver-badge");
    if (badge) badge.textContent = `v${version}`;
    const footer = document.getElementById("ver-footer");
    if (footer) footer.textContent = `v${version}`;
  }).catch(() => {});
}

// Compare dotted versions; true when `latest` is newer than `current`.
function isNewer(latest, current) {
  const a = String(latest).split(".").map((n) => parseInt(n, 10) || 0);
  const b = String(current).split(".").map((n) => parseInt(n, 10) || 0);
  for (let i = 0; i < 3; i++) {
    if ((a[i] || 0) > (b[i] || 0)) return true;
    if ((a[i] || 0) < (b[i] || 0)) return false;
  }
  return false;
}

// Live A2DP codec via the Alternative A2DP Driver registry. Degrades honestly when the
// driver is absent (a stock Microsoft stack exposes no codec) -- never fabricates a codec.
function refreshCodecInfo() {
  invoke("get_a2dp_codec").then((r) => {
    const box = document.getElementById("codec-info");
    if (!box || !r) return;
    box.textContent = "";
    if (!r.driver_present) {
      const note = document.createElement("span");
      note.className = "feature-chip";
      note.textContent = t("codec_no_driver");
      const link = document.createElement("a");
      link.href = "https://www.bluetoothgoodies.com/a2dp/";
      link.target = "_blank";
      link.rel = "noopener noreferrer";
      link.textContent = "bluetoothgoodies.com/a2dp";
      box.appendChild(note);
      box.appendChild(document.createTextNode(" "));
      box.appendChild(link);
      return;
    }
    const chip = document.createElement("span");
    chip.className = "feature-chip" + (r.connected ? " on" : "");
    if (!r.connected) {
      chip.textContent = t("codec_not_connected");
    } else {
      let text = r.codec_name || ("Codec #" + r.codec);
      if (r.bitrate_kbps) text += " \u00b7 " + r.bitrate_kbps + " kbps";
      if (r.in_call) text += " \u00b7 " + t("codec_in_call");
      chip.textContent = text;
    }
    box.appendChild(chip);
  }).catch(() => {});
}

// Check GitHub Releases for a newer version. Runs at startup and from the Updates button.
function checkForUpdates(manual) {
  const status = document.getElementById("update-status");
  const set = (text, cls) => {
    if (!status) return;
    status.textContent = text;
    status.className = "update-status" + (cls ? " " + cls : "");
  };
  if (manual) set(t("update_checking"), "");
  invoke("get_app_version")
    .then((current) =>
      fetch("https://api.github.com/repos/RedLynx22/xmcompanion/releases/latest", {
        headers: { Accept: "application/vnd.github+json" },
      }).then((res) => {
        if (!res.ok) throw new Error("HTTP " + res.status);
        return res.json();
      }).then((rel) => ({
        current: String(current || ""),
        latest: String(rel.tag_name || "").replace(/^v/, ""),
      }))
    )
    .then(({ current, latest }) => {
      if (!latest) throw new Error("no release tag");
      if (isNewer(latest, current)) {
        set(t("update_available") + " v" + latest, "update-available");
      } else {
        set(t("update_up_to_date"), "");
      }
    })
    .catch(() => {
      if (manual) set(t("update_error"), "update-error");
    });
}

const I18N = {
  en: {
    subtitle: "WH-1000XM3 / XM4 / XM5 Desktop Companion",
    tab_dashboard: "Dashboard & EQ",
    tab_audio: "Windows & Power",
    tab_architecture: "Architecture & Wire",
    status_connected: "Connected",
    btn_reconnect: "Reconnect",
    quick_profiles: "Quick Sound Profiles:",
    telemetry_title: "Device Telemetry",
    anc_title: "Noise Canceling & Ambient Sound",
    mode_nc: "Noise Canceling",
    mode_wind: "Wind Reduction",
    mode_ambient: "Ambient Sound",
    mode_off: "Off",
    ambient_level: "Ambient Sound Level",
    voice_focus: "Focus on Voice (attenuate background drone)",
    eq_title: "Hardware Equalizer",
    dsee_status: "DSEE upscaling",
    dsee_on: "DSEE on",
    dsee_off: "DSEE off",
    dsee_running: "working now",
    dsee_idle: "no audio playing",
    dsee_other_output: "audio goes to another device",
    clear_bass: "Clear Bass (DSP Sub-Bass)",
    enforce_a2dp: "Enforce A2DP",
    autostart_label: "Launch XMCompanion on Windows Login",
    codec_title: "Audio Codec",
    btn_updates: "Updates",
    codec_no_driver: "The Windows Bluetooth driver does not expose the audio codec. For codec details and LDAC/aptX support, see the Alternative A2DP Driver:",
    codec_not_connected: "Not connected",
    codec_in_call: "In call",
    device_model_label: "Model",
    device_firmware_label: "Firmware",
    nc_optimizer_label: "NC Optimizer",
    nc_optimizer_idle: "idle",
    nc_optimizer_personal: "personal",
    nc_optimizer_barometric: "barometric",
    nc_optimizer_optimizing: "optimizing",
    nc_optimizer_end: "done",
    nc_optimizer_start: "Run calibration",
    nc_optimizer_cancel: "Cancel",
    nc_optimizer_hint: "Put on your headphones and stay still while the tones play.",
    nc_optimizer_running: "Calibrating - keep your headphones on and still.",
    nc_optimizer_complete: "Optimization complete.",
    nc_optimizer_unavailable: "This device does not report optimizer status.",
    upscaling_type_hx: "DSEE HX",
    upscaling_type_dsee: "DSEE",
    upscaling_type_hx_ai: "DSEE HX AI",
    upscaling_status_active: "processing",
    upscaling_status_idle: "not processing",
    update_checking: "Checking for updates...",
    update_up_to_date: "Up to date",
    update_available: "New version available:",
    update_error: "Could not check for updates",
    arch_title: "Crate Isolation & Multi-Agent Architecture",
    arch_core: "Pure Rust MDR v1/v2 packet framer (0x3E..0x3C byte stuffing), 8-bit checksum, NC/ASM (0x68) & EQ (0x58) codecs. <code>#![forbid(unsafe_code)]</code>, 0 OS deps.",
    arch_windows: "WinRT <code>RfcommDeviceService</code> + <code>StreamSocket</code> transport, Core Audio <code>IMMDeviceEnumerator</code> & <code>IPolicyConfig</code> A2DP routing.",
    arch_app: "Tauri v2 desktop companion, system tray quick menu, profile manager, and live wire inspector.",
    arch_cli: "Headless diagnostic probe (<code>xmcompanion-cli.exe probe</code>) for empirical hardware verification.",
    wire_title: "Live MDR v1 RFCOMM Wire Packet Inspector",
    wire_intro: "Every slider or mode change encodes a byte-stuffed Sony MDR v1 frame (<code>0x3E [TYPE SEQ LEN4 PAYLOAD CHK] 0x3C</code>):",
    budgets_title: "Performance & Safety Budgets",
    budget_cpu_label: "Idle CPU Usage",
    budget_cpu_val: "0.0% (Event-Driven)",
    budget_ram_label: "Idle RAM Working Set",
    budget_ram_val: "~22 MB (Budget ≤ 35 MB)",
    budget_debounce_label: "Command Debounce / Latency",
    budget_debounce_val: "75 ms / < 1 ms Core",
    budget_priv_label: "Privileges Required",
    budget_priv_val: "User-Space (asInvoker)",
    title_ui_language: "UI Language",
    btn_pair_headphones: "Pair Headphones",
    title_open_pairing: "Open Guided Headphone Pairing Assistant",
    btn_wizard: "Wizard",
    title_open_setup_guide: "Open Setup Guide",
    title_refresh_bt: "Refresh Bluetooth link",
    title_check_updates: "Check for a new version",
    profile_focus: "Focus (ANC + Excited)",
    profile_office: "Office / Calls (Ambient + Vocal)",
    profile_cinema: "Cinema / Bass Boost",
    profile_reference: "Reference (Flat + ANC Off)",
    btn_pairing_assistant: "Pairing Assistant",
    btn_open_bt_settings: "Open Windows Bluetooth Settings",
    btn_open_sound_settings: "Open Sound Settings",
    btn_rescan_bt: "Re-Scan Bluetooth",
    tick_min: "Min (1)",
    tick_balanced: "Balanced (10)",
    tick_max: "Max Transparency (20)",
    aria_ambient_slider: "Ambient Sound Level Slider",
    title_ambient_slider: "Ambient Sound Level (1-20)",
    aria_eq_preset: "Equalizer Sound Preset",
    title_eq_preset: "Select Equalizer Sound Preset",
    preset_off: "Flat / Off",
    preset_excited: "Excited",
    preset_bright: "Bright",
    preset_mellow: "Mellow",
    preset_relaxed: "Relaxed",
    preset_vocal: "Vocal",
    preset_treble_boost: "Treble Boost",
    preset_bass_boost: "Bass Boost",
    preset_speech: "Speech",
    preset_manual: "Manual (edited bands)",
    preset_custom1: "Custom 1",
    preset_custom2: "Custom 2",
    band_bass: "Bass",
    aria_eq_bass: "Equalizer Bass Band",
    title_eq_bass: "Bass (-10 to +10 dB)",
    aria_eq_400: "Equalizer 400 Hertz Band",
    title_eq_400: "400 Hz (-10 to +10 dB)",
    aria_eq_1k: "Equalizer 1 Kilohertz Band",
    title_eq_1k: "1 kHz (-10 to +10 dB)",
    aria_eq_2k5: "Equalizer 2.5 Kilohertz Band",
    title_eq_2k5: "2.5 kHz (-10 to +10 dB)",
    aria_eq_6k3: "Equalizer 6.3 Kilohertz Band",
    title_eq_6k3: "6.3 kHz (-10 to +10 dB)",
    aria_eq_16k: "Equalizer 16 Kilohertz Band",
    title_eq_16k: "16 kHz (-10 to +10 dB)",
    sync_badge: "Synced to WH-1000XM3 EEPROM via MDR v1 (0x58)",
    audio_tab_title: "Windows Audio Routing & Device Controls",
    a2dp_enforce_title: "Stereo A2DP Audio Enforcement (Anti-Hands-Free)",
    a2dp_enforce_desc: "Programmatically sets the high-bitrate Stereo A2DP endpoint as default via Windows Core Audio COM (IPolicyConfig).",
    auto_enforce_title: "Auto-Enforce A2DP on (re)connect",
    auto_enforce_desc: "Every time the control link rebuilds, switch the Windows default render endpoint back to Stereo A2DP. Turn this off if you prefer to choose endpoints yourself.",
    aria_auto_enforce: "Auto-Enforce A2DP on reconnect",
    autostart_desc: "Registers XMCompanion in HKCU\\...\\CurrentVersion\\Run (no administrator privileges required).",
    aria_autostart: "Launch XMCompanion on Windows Login",
    touch_title: "Earcup Touch Sensor Panel",
    touch_desc: "Enable or lock right-earcup touch swipe gestures via MDR opcode 0xD8.",
    aria_touch: "Earcup Touch Sensor Panel Toggle",
    pause_title: "Pause When Removed",
    pause_desc: "Wear detection: stop audio when the headphones leave your head (MDR opcode 0xF6).",
    aria_pause: "Pause When Removed Toggle",
    dsee_title: "DSEE / DSEE HX Upscaling",
    dsee_desc: "Restores detail lost in compression when upscaling lossy audio (MDR opcode 0xE6).",
    aria_dsee: "DSEE Toggle",
    bt_priority_title: "Bluetooth Connection Priority",
    bt_priority_desc: "Choose sound quality (LDAC/high bitrate) or a stable connection on congested 2.4 GHz links.",
    aria_bt_priority: "Bluetooth Connection Priority",
    btq_quality: "Sound quality",
    btq_stable: "Stable connection",
    speak_title: "Speak-to-Chat",
    speak_desc: "Automatic ambient ducking when you start talking (XM4 and newer only).",
    aria_speak: "Speak-to-Chat Toggle",
    autopower_title: "Auto-Power Off",
    autopower_desc: "Turns the headset off after it is taken off and nothing is playing (MDR opcode 0x26 sub 0x05). The WH-1000XM3 answers this as on/off only; there is no minutes timer on this model.",
    aria_autopower: "Auto-Power Off Toggle",
    power_title: "Headset Power & Re-read",
    power_desc: "Power off the headset over RFCOMM, or re-read every setting from the device (handshake 00 00 + queries).",
    btn_refresh_state: "Re-read State",
    btn_power_off: "Power Off Headset",
    diag_title: "Windows Bluetooth & Audio Diagnostics",
    diag_desc: "Directly inspect pairing state (Classic vs Bluetooth LE beacon) and open Windows Settings.",
    btn_bt_settings: "Bluetooth Settings",
    btn_sound_settings: "Sound Settings",
    btn_run_diag: "Run Diagnostic",
    maint_title: "Maintenance & Guided Tools",
    maint_desc: "Re-launch the setup onboarding wizard, run terminal diagnostic probe, or cleanly uninstall XMCompanion.",
    btn_reopen_wizard: "Re-run Wizard",
    title_reopen_wizard: "Re-run the first-run onboarding wizard",
    btn_run_probe: "Run Probe",
    title_run_probe: "Run diagnostic hardware probe in console",
    btn_uninstall: "Uninstall",
    title_uninstall: "Cleanly uninstall XMCompanion",
    wizard_title: "Welcome to XMCompanion 🎧",
    wizard_badge: "Guided Setup",
    close_setup_guide: "Close Setup Guide",
    wizard_intro: "XMCompanion brings native Noise Canceling, 6-Band Hardware EQ, and Anti-Hands-Free audio routing to your Sony WH-1000XM headphones on Windows 10/11.",
    wizard_step1_title: "Pair in Windows Bluetooth Settings",
    wizard_step1_desc: "Ensure your WH-1000XM headphone is paired with Windows. XMCompanion automatically discovers its MDR RFCOMM channel (UUID <code>96CC203E-...</code>).",
    wizard_step2_title: "Automatic Stereo A2DP Protection",
    wizard_step2_desc: "Whenever your headphones connect, XMCompanion prevents Windows from degrading audio into muffled Hands-Free telephony mode.",
    wizard_step3_title: "System Tray & 1-Click Profiles",
    wizard_step3_desc: "Closing the window minimizes XMCompanion to the Windows System Tray so you can switch acoustic profiles anytime with one click.",
    btn_finish_onboarding: "Get Started & Scan Headphones",
    pairing_title: "Pair Sony Headphones with Windows",
    close_pairing_assistant: "Close Pairing Assistant",
    pairing_intro: "Follow these 3 steps to pair your headphones for high-resolution Stereo Audio and XMCompanion companion controls.",
    pairing_step1_title: "Put Headphones into Bluetooth Pairing Mode",
    pairing_step1_desc: "Turn the headphones <strong>OFF</strong>. Then press and hold the <strong>Power</strong> button for <strong>7 seconds</strong> until you hear <em>\"Bluetooth pairing\"</em> and the blue indicator LED flashes rapidly in pairs.",
    pairing_step2_title: "Launch Windows Bluetooth Pairing",
    pairing_step2_desc: "Click below to open the native Windows pairing dialog:",
    btn_launch_device_wizard: "Launch Windows Pairing Wizard",
    btn_launch_add_device: "Open Windows Add Device",
    pairing_warning: "⚠️ CRITICAL: In the device list, select <strong>WH-1000XM3</strong> with the <strong>Headphone icon</strong>. Do <em>NOT</em> select <em>LE_WH-1000XM3</em> (the LE prefix is beacon-only with no sound).",
    pairing_step3_title: "Automatic Detection & Link",
    btn_pairing_open_settings: "Open Bluetooth Settings",
    btn_finish_pairing: "Done",
    footer_tray: "System Tray Active",
    status_fine: "MDR v1 Wire Framing Ready • 0% Idle CPU",
    status_disconnected: "Disconnected",
    status_scanning: "Scanning...",
    status_ble_only: "BLE Only (Audio Disconnected)",
    battery_le_beacon: "LE Beacon Paired • Audio Not Connected",
    battery_no_audio: "No Sony Audio Device Active",
    battery_a2dp_active: "Bluetooth Stereo A2DP • Active",
    battery_charging: "Charging",
    battery_label: "Battery",
    battery_no_reply: "No battery reply from this model",
    lbl_level: "Level",
    word_detected: "Detected",
    banner_le_body: "Windows is paired to the Bluetooth Low Energy beacon only. In this mode, no audio is played and Sony MDR headphone controls cannot connect.",
    banner_disconnected_title: "Sony Headphones Disconnected",
    banner_no_audio_body: "No active Sony Bluetooth audio connection found.",
    notice_prefix: "Notice:",
    status_prefix: "Status:",
    diag_checking: "Checking environment...",
    pairing_status_default: "XMCompanion is actively scanning for your headphones...",
    pairing_live_default: "Searching for paired Classic Bluetooth device...",
    connected_colon: "Connected:",
    diag_channel_live: "Control channel live",
    diag_audio_endpoints: "audio endpoints",
    word_active: "active",
    word_idle: "idle",
    btn_routing: "Routing...",
    btn_enforced_a2dp: "Enforced A2DP ✓",
    btn_reading: "Reading...",
    pairing_success: "Success! Connected to",
    pairing_done_status: "Your headphones are paired, connected, and active in Windows!",
    pairing_found_le: "Found 'LE_WH-1000XM3'. Waiting for 'WH-1000XM3' Audio...",
    pairing_scanning: "Scanning for discoverable WH-1000XM3...",
    step_le_1: "Turn headphones off.",
    step_le_2: "Hold Power button for 7 seconds until you hear 'Bluetooth pairing'.",
    step_le_3: "Open Windows Settings and pair 'WH-1000XM3' (headphone icon, NOT LE_).",
    step_disc_1: "Ensure headphones are powered on and within Bluetooth range.",
    step_disc_2: "If not paired yet, put headphones in pairing mode (hold Power for 7s).",
    step_disc_3: "Pair in Windows Settings > Bluetooth & devices.",
    step_rescan: "Click 'Re-Scan Bluetooth'.",
  },
  it: {
    subtitle: "Assistente Desktop Sony WH-1000XM & serie WF",
    tab_dashboard: "Pannello & EQ",
    tab_audio: "Windows & Energia",
    tab_architecture: "Architettura & Pacchetti",
    status_connected: "Connesso",
    btn_reconnect: "Riconnetti",
    quick_profiles: "Profili Audio Rapidi:",
    telemetry_title: "Telemetria Dispositivo",
    anc_title: "Eliminazione Rumore & Suono Ambiente",
    mode_nc: "Eliminazione Rumore",
    mode_wind: "Riduzione Vento",
    mode_ambient: "Suono Ambiente",
    mode_off: "Disattivato",
    ambient_level: "Livello Suono Ambiente",
    voice_focus: "Risalta Voce (attenua ronzio di fondo)",
    eq_title: "Equalizzatore Hardware",
    dsee_status: "Upscaling DSEE",
    dsee_on: "DSEE attivo",
    dsee_off: "DSEE spento",
    dsee_running: "in azione ora",
    dsee_idle: "nessun audio in riproduzione",
    dsee_other_output: "l'audio va a un altro dispositivo",
    clear_bass: "Clear Bass (Sub-Bassi DSP)",
    enforce_a2dp: "Forza Stereo A2DP",
    autostart_label: "Avvia XMCompanion all'accesso di Windows",
    codec_title: "Codec audio",
    btn_updates: "Aggiornamenti",
    codec_no_driver: "Il driver Bluetooth di Windows non espone il codec audio. Per i dettagli del codec e il supporto LDAC/aptX, consulta l'Alternative A2DP Driver:",
    codec_not_connected: "Non connesso",
    codec_in_call: "In chiamata",
    device_model_label: "Modello",
    device_firmware_label: "Firmware",
    nc_optimizer_label: "Ottimizzatore NC",
    nc_optimizer_idle: "inattivo",
    nc_optimizer_personal: "personale",
    nc_optimizer_barometric: "barometrica",
    nc_optimizer_optimizing: "ottimizzando",
    nc_optimizer_end: "completata",
    nc_optimizer_start: "Avvia calibrazione",
    nc_optimizer_cancel: "Annulla",
    nc_optimizer_hint: "Indossa le cuffie e resta fermo mentre suonano i toni.",
    nc_optimizer_running: "Calibrazione in corso - tieni le cuffie indosso e resta fermo.",
    nc_optimizer_complete: "Ottimizzazione completata.",
    nc_optimizer_unavailable: "Questo dispositivo non riporta lo stato dell'ottimizzatore.",
    upscaling_type_hx: "DSEE HX",
    upscaling_type_dsee: "DSEE",
    upscaling_type_hx_ai: "DSEE HX AI",
    upscaling_status_active: "in elaborazione",
    upscaling_status_idle: "non in elaborazione",
    update_checking: "Controllo aggiornamenti...",
    update_up_to_date: "Aggiornato",
    update_available: "Nuova versione disponibile:",
    update_error: "Controllo aggiornamenti non riuscito",
    arch_title: "Isolamento delle Crate & Architettura Multi-Agente",
    arch_core: "Framer di pacchetti MDR v1/v2 in Rust puro (byte stuffing 0x3E..0x3C), checksum a 8 bit, codec NC/ASM (0x68) ed EQ (0x58). <code>#![forbid(unsafe_code)]</code>, 0 dipendenze dal SO.",
    arch_windows: "Trasporto WinRT <code>RfcommDeviceService</code> + <code>StreamSocket</code>, routing A2DP di Core Audio con <code>IMMDeviceEnumerator</code> e <code>IPolicyConfig</code>.",
    arch_app: "Companion desktop Tauri v2, menu rapido nella barra di sistema, gestione profili e inspector dei wire in tempo reale.",
    arch_cli: "Sonda di diagnostica senza interfaccia (<code>xmcompanion-cli.exe probe</code>) per la verifica empirica dell'hardware.",
    wire_title: "Inspector in tempo reale dei pacchetti Wire MDR v1 RFCOMM",
    wire_intro: "Ogni modifica di slider o modalità codifica un frame Sony MDR v1 con byte stuffing (<code>0x3E [TYPE SEQ LEN4 PAYLOAD CHK] 0x3C</code>):",
    budgets_title: "Budget di Prestazioni e Sicurezza",
    budget_cpu_label: "Utilizzo CPU a riposo",
    budget_cpu_val: "0,0% (guidato da eventi)",
    budget_ram_label: "Memoria RAM a riposo",
    budget_ram_val: "~22 MB (budget ≤ 35 MB)",
    budget_debounce_label: "Debounce / latenza dei comandi",
    budget_debounce_val: "75 ms / < 1 ms Core",
    budget_priv_label: "Privilegi richiesti",
    budget_priv_val: "Spazio utente (asInvoker)",
    title_ui_language: "Lingua UI",
    btn_pair_headphones: "Aggiungi cuffie",
    title_open_pairing: "Apri l'assistente per agganciare le cuffie",
    btn_wizard: "Procedura guidata",
    title_open_setup_guide: "Apri la guida di configurazione",
    title_refresh_bt: "Aggiorna il link Bluetooth",
    title_check_updates: "Controlla se è disponibile una nuova versione",
    profile_focus: "Focus (ANC + Eccitato)",
    profile_office: "Ufficio / Chiamate (Ambiente + Vocale)",
    profile_cinema: "Cinema / Rinforzo bassi",
    profile_reference: "Riferimento (Piatto + ANC off)",
    btn_pairing_assistant: "Assistente di abbinamento",
    btn_open_bt_settings: "Apri le impostazioni Bluetooth di Windows",
    btn_open_sound_settings: "Apri le impostazioni audio",
    btn_rescan_bt: "Ri-scan Bluetooth",
    tick_min: "Min (1)",
    tick_balanced: "Bilanciato (10)",
    tick_max: "Massima trasparenza (20)",
    aria_ambient_slider: "Cursor del livello del suono ambiente",
    title_ambient_slider: "Livello suono ambiente (1-20)",
    aria_eq_preset: "Profilo sonoro equalizzatore",
    title_eq_preset: "Seleziona il profilo sonoro equalizzatore",
    preset_off: "Piatto / Disattivato",
    preset_excited: "Eccitato",
    preset_bright: "Luminoso",
    preset_mellow: "Morbido",
    preset_relaxed: "Rilassante",
    preset_vocal: "Vocale",
    preset_treble_boost: "Rinforzo alti",
    preset_bass_boost: "Rinforzo bassi",
    preset_speech: "Voce",
    preset_manual: "Manuale (bande modificate)",
    preset_custom1: "Personalizzato 1",
    preset_custom2: "Personalizzato 2",
    band_bass: "Bassi",
    aria_eq_bass: "Banda bassi equalizzatore",
    title_eq_bass: "Bassi (-10 e +10 dB)",
    aria_eq_400: "Banda 400 hertz equalizzatore",
    title_eq_400: "400 Hz (-10 e +10 dB)",
    aria_eq_1k: "Banda 1 kilohertz equalizzatore",
    title_eq_1k: "1 kHz (-10 e +10 dB)",
    aria_eq_2k5: "Banda 2,5 kilohertz equalizzatore",
    title_eq_2k5: "2,5 kHz (-10 e +10 dB)",
    aria_eq_6k3: "Banda 6,3 kilohertz equalizzatore",
    title_eq_6k3: "6,3 kHz (-10 e +10 dB)",
    aria_eq_16k: "Banda 16 kilohertz equalizzatore",
    title_eq_16k: "16 kHz (-10 e +10 dB)",
    sync_badge: "Sincronizzato con l'EEPROM del WH-1000XM3 via MDR v1 (0x58)",
    audio_tab_title: "Routing audio di Windows e controlli del dispositivo",
    a2dp_enforce_title: "Imposizione audio Stereo A2DP (Anti-Hands-Free)",
    a2dp_enforce_desc: "Imposta programmaticamente l'endpoint Stereo A2DP ad alto bitrate come predefinito via COM Core Audio di Windows (IPolicyConfig).",
    auto_enforce_title: "Imposizione automatica A2DP alla (ri)connessione",
    auto_enforce_desc: "Ogni volta che il link di controllo si ricostruisce, riporta l'endpoint di render predefinito di Windows su Stereo A2DP. Disattivalo se preferisci scegliere tu gli endpoint.",
    aria_auto_enforce: "Imposizione automatica A2DP alla riconnessione",
    autostart_desc: "Registra XMCompanion in HKCU\\...\\CurrentVersion\\Run (non richiede privilegi di amministratore).",
    aria_autostart: "Avvia XMCompanion all'accesso di Windows",
    touch_title: "Pannello sensoriale touch del padiglione",
    touch_desc: "Attiva o blocca i gesti di scorrimento touch del padiglione destro tramite opcode MDR 0xD8.",
    aria_touch: "Attivazione del pannello touch del padiglione",
    pause_title: "Pausa quando le togli",
    pause_desc: "Rilevamento indossazione: interrompi l'audio quando le cuffie lasciano la testa (opcode MDR 0xF6).",
    aria_pause: "Attivazione pausa quando le togli",
    dsee_title: "Reescalado DSEE / DSEE HX",
    dsee_desc: "Recupera i dettagli persi nella compressione durante il reescalado dell'audio con perdita (opcode MDR 0xE6).",
    aria_dsee: "Attivazione DSEE",
    bt_priority_title: "Priorità di connessione Bluetooth",
    bt_priority_desc: "Scegli la qualità audio (LDAC/bitrate elevato) o una connessione stabile su link 2,4 GHz congestionati.",
    aria_bt_priority: "Priorità di connessione Bluetooth",
    btq_quality: "Qualità audio",
    btq_stable: "Connessione stabile",
    speak_title: "Speak-to-Chat",
    speak_desc: "Abbassamento automatico dell'ambiente quando inizi a parlare (solo XM4 e successivi).",
    aria_speak: "Attivazione Speak-to-Chat",
    autopower_title: "Spegnimento automatico",
    autopower_desc: "Spegne le cuffie dopo averle tolte e senza riproduzione (opcode MDR 0x26 sub 0x05). Il WH-1000XM3 risponde solo come on/off; questo modello non ha un timer a minuti.",
    aria_autopower: "Attivazione spegnimento automatico",
    power_title: "Alimentazione delle cuffie e rilettura",
    power_desc: "Spegni le cuffie via RFCOMM o rilegg ogni impostazione dal dispositivo (handshake 00 00 + query).",
    btn_refresh_state: "Rileggi stato",
    btn_power_off: "Spegni cuffie",
    diag_title: "Diagnostiche Bluetooth e audio di Windows",
    diag_desc: "Ispeziona direttamente lo stato di abbinamento (Classic vs beacon Bluetooth LE) e apre le impostazioni di Windows.",
    btn_bt_settings: "Impostazioni Bluetooth",
    btn_sound_settings: "Impostazioni audio",
    btn_run_diag: "Esegui diagnostica",
    maint_title: "Manutenzione e strumenti guidati",
    maint_desc: "Riavvia la procedura di configurazione, esegui la sonda diagnostica da terminale o disinstalla XMCompanion correttamente.",
    btn_reopen_wizard: "Riesegui la procedura",
    title_reopen_wizard: "Riesegui la procedura di primo avvio",
    btn_run_probe: "Esegui sonda",
    title_run_probe: "Esegui la sonda diagnostica hardware in console",
    btn_uninstall: "Disinstalla",
    title_uninstall: "Disinstalla XMCompanion correttamente",
    wizard_title: "Benvenuto in XMCompanion 🎧",
    wizard_badge: "Configurazione guidata",
    close_setup_guide: "Chiudi la guida di configurazione",
    wizard_intro: "XMCompanion porta la cancellazione rumore nativa, l'EQ hardware a 6 bande e il routing audio Anti-Hands-Free alle tue cuffie Sony WH-1000XM su Windows 10/11.",
    wizard_step1_title: "Abbina nelle impostazioni Bluetooth di Windows",
    wizard_step1_desc: "Assicurati che il WH-1000XM sia abbinalato a Windows. XMCompanion scopre automaticamente il suo canale MDR RFCOMM (UUID <code>96CC203E-...</code>).",
    wizard_step2_title: "Protezione automatica Stereo A2DP",
    wizard_step2_desc: "Ogni volta che collegi le cuffie, XMCompanion impedisce a Windows di degradare l'audio in modo telefonia Hands-Free soffocato.",
    wizard_step3_title: "Barra di sistema e profili a 1 clic",
    wizard_step3_desc: "Chiudendo la finestra, XMCompanion si riduce alla barra di sistema di Windows così puoi cambiare i profili acustici in qualsiasi momento con un clic.",
    btn_finish_onboarding: "Inizia e scansiona le cuffie",
    pairing_title: "Abbina le cuffie Sony con Windows",
    close_pairing_assistant: "Chiudi l'assistente di abbinamento",
    pairing_intro: "Segui questi 3 passaggi per abbinalle e ottenere audio stereo ad alta risoluzione e i controlli di XMCompanion.",
    pairing_step1_title: "Porta le cuffie in modalità di abbinamento Bluetooth",
    pairing_step1_desc: "<strong>Spegni</strong> le cuffie. Poi tieni premuto il pulsante <strong>Power</strong> per <strong>7 secondi</strong> finché non senti <em>\"Bluetooth pairing\"</em> e il LED blu lampeggia rapidamente a coppie.",
    pairing_step2_title: "Avvia l'abbinamento Bluetooth di Windows",
    pairing_step2_desc: "Fai clic qui sotto per aprire la finestra di abbinamento nativa di Windows:",
    btn_launch_device_wizard: "Avvia la procedura di abbinamento di Windows",
    btn_launch_add_device: "Apri «Aggiungi dispositivo» de Windows",
    pairing_warning: "⚠️ IMPORTANTE: nell'elenco dei dispositivi, seleziona <strong>WH-1000XM3</strong> con l'icona <strong>Cuffie</strong>. <em>NON</em> selezionate <em>LE_WH-1000XM3</em> (il prefisso LE è solo beacon, senza audio).",
    pairing_step3_title: "Rilevamento e collegamento automatici",
    btn_pairing_open_settings: "Apri le impostazioni Bluetooth",
    btn_finish_pairing: "Fatto",
    footer_tray: "Barra di sistema attiva",
    status_fine: "Framing MDR v1 pronto • 0% CPU a riposo",
    status_disconnected: "Disconnesso",
    status_scanning: "Ricerca...",
    status_ble_only: "Solo BLE (audio disconnesso)",
    battery_le_beacon: "Beacon LE abbinato • audio non connesso",
    battery_no_audio: "Nessun dispositivo audio Sony attivo",
    battery_a2dp_active: "Bluetooth Stereo A2DP • attivo",
    battery_charging: "In carica",
    battery_label: "Batteria",
    battery_no_reply: "Nessuna risposta della batteria da questo modello",
    lbl_level: "Livello",
    word_detected: "Rilevato",
    banner_le_body: "Windows è abbinato solo al beacon Bluetooth Low Energy. In questa modalità non viene riprodotto audio e i controlli MDR delle cuffie Sony non possono connettersi.",
    banner_disconnected_title: "Cuffie Sony disconnesse",
    banner_no_audio_body: "Nessuna connessione audio Bluetooth Sony attiva trovata.",
    notice_prefix: "Avviso:",
    status_prefix: "Stato:",
    diag_checking: "Controllo ambiente...",
    pairing_status_default: "XMCompanion sta cercando attivamente le tue cuffie...",
    pairing_live_default: "Ricerca del dispositivo Bluetooth Classic abbinato...",
    connected_colon: "Connesso:",
    diag_channel_live: "Canale di controllo attivo",
    diag_audio_endpoints: "endpoint audio",
    word_active: "attivo",
    word_idle: "inattivo",
    btn_routing: "Instradamento...",
    btn_enforced_a2dp: "A2DP imposto ✓",
    btn_reading: "Lettura...",
    pairing_success: "Riuscito! Connesso a",
    pairing_done_status: "Le cuffie sono abbinate, connesse e attive in Windows!",
    pairing_found_le: "Trovato 'LE_WH-1000XM3'. In attesa dell'audio 'WH-1000XM3'...",
    pairing_scanning: "Ricerca di un WH-1000XM3 individuabile...",
    step_le_1: "Spegni le cuffie.",
    step_le_2: "Tieni premuto il pulsante Power per 7 secondi finché non senti 'Bluetooth pairing'.",
    step_le_3: "Apri le impostazioni di Windows e abbina 'WH-1000XM3' (icona cuffie, NON LE_).",
    step_disc_1: "Assicurati che le cuffie siano accese e nel raggio Bluetooth.",
    step_disc_2: "Se non sono ancora abbinate, porta le cuffie in modalità di abbinamento (tieni Power per 7s).",
    step_disc_3: "Abbina in Impostazioni di Windows > Bluetooth e dispositivi.",
    step_rescan: "Fai clic su 'Ri-scan Bluetooth'.",
  },
  es: {
    subtitle: "Companion de escritorio WH-1000XM3 / XM4 / XM5",
    tab_dashboard: "Panel & EQ",
    tab_audio: "Windows & Energía",
    tab_architecture: "Arquitectura & Wire",
    status_connected: "Conectado",
    btn_reconnect: "Reconectar",
    quick_profiles: "Perfiles de sonido rápidos:",
    telemetry_title: "Telemetría del dispositivo",
    anc_title: "Cancelación de ruido & sonido ambiente",
    mode_nc: "Cancelación de ruido",
    mode_wind: "Reducción de viento",
    mode_ambient: "Sonido ambiente",
    mode_off: "Desactivado",
    ambient_level: "Nivel de sonido ambiente",
    voice_focus: "Enfocar la voz (atenua el ruido de fondo)",
    eq_title: "Ecualizador de hardware",
    dsee_status: "Reescalado DSEE",
    dsee_on: "DSEE activado",
    dsee_off: "DSEE desactivado",
    dsee_running: "funcionando ahora",
    dsee_idle: "no se reproduce audio",
    dsee_other_output: "el audio va a otro dispositivo",
    clear_bass: "Clear Bass (subgraves DSP)",
    enforce_a2dp: "Forzar A2DP",
    autostart_label: "Ejecutar XMCompanion al iniciar sesión en Windows",
    codec_title: "Códec de audio",
    btn_updates: "Actualizaciones",
    codec_no_driver: "El controlador Bluetooth de Windows no expone el códec de audio. Para más detalles del códec y soporte LDAC/aptX, consulta el Alternative A2DP Driver:",
    codec_not_connected: "No conectado",
    codec_in_call: "En llamada",
    device_model_label: "Modelo",
    device_firmware_label: "Firmware",
    nc_optimizer_label: "Optimizador NC",
    nc_optimizer_idle: "inactivo",
    nc_optimizer_personal: "personal",
    nc_optimizer_barometric: "barométrico",
    nc_optimizer_optimizing: "optimizando",
    nc_optimizer_end: "completado",
    nc_optimizer_start: "Iniciar calibración",
    nc_optimizer_cancel: "Cancelar",
    nc_optimizer_hint: "Ponte los auriculares y no te muevas mientras suenan los tonos.",
    nc_optimizer_running: "Calibrando - mantén los auriculares puestos y no te muevas.",
    nc_optimizer_complete: "Optimización completada.",
    nc_optimizer_unavailable: "Este dispositivo no informa del estado del optimizador.",
    upscaling_type_hx: "DSEE HX",
    upscaling_type_dsee: "DSEE",
    upscaling_type_hx_ai: "DSEE HX AI",
    upscaling_status_active: "procesando",
    upscaling_status_idle: "sin procesar",
    update_checking: "Comprobando actualizaciones...",
    update_up_to_date: "Todo al día",
    update_available: "Nueva versión disponible:",
    update_error: "No se pudieron comprobar las actualizaciones",
    arch_title: "Aislamiento de crates & arquitectura multiagente",
    arch_core: "Framer de paquetes MDR v1/v2 en Rust puro (byte stuffing 0x3E..0x3C), checksum de 8 bits, códecs NC/ASM (0x68) y EQ (0x58). <code>#![forbid(unsafe_code)]</code>, 0 deps de SO.",
    arch_windows: "Transporte WinRT <code>RfcommDeviceService</code> + <code>StreamSocket</code>, enrutado A2DP de Core Audio con <code>IMMDeviceEnumerator</code> e <code>IPolicyConfig</code>.",
    arch_app: "Companion de escritorio Tauri v2, menú rápido en la bandeja del sistema, gestor de perfiles e inspector de paquetes en vivo.",
    arch_cli: "Sonda de diagnóstico sin interfaz (<code>xmcompanion-cli.exe probe</code>) para la verificación empírica del hardware.",
    wire_title: "Inspector en vivo de paquetes wire MDR v1 RFCOMM",
    wire_intro: "Cada cambio de slider o de modo codifica un frame Sony MDR v1 con byte stuffing (<code>0x3E [TYPE SEQ LEN4 PAYLOAD CHK] 0x3C</code>):",
    budgets_title: "Presupuestos de rendimiento & seguridad",
    budget_cpu_label: "Uso de CPU en reposo",
    budget_cpu_val: "0,0% (guiado por eventos)",
    budget_ram_label: "Memoria RAM en reposo",
    budget_ram_val: "~22 MB (presupuesto ≤ 35 MB)",
    budget_debounce_label: "Debounce / latencia de comandos",
    budget_debounce_val: "75 ms / < 1 ms Core",
    budget_priv_label: "Privilegios necesarios",
    budget_priv_val: "Espacio de usuario (asInvoker)",
    title_ui_language: "Idioma de la interfaz",
    btn_pair_headphones: "Emparejar auriculares",
    title_open_pairing: "Abrir el asistente de emparejamiento guiado",
    btn_wizard: "Asistente",
    title_open_setup_guide: "Abrir la guía de configuración",
    title_refresh_bt: "Actualizar enlace Bluetooth",
    title_check_updates: "Buscar una nueva versión",
    profile_focus: "Enfoque (ANC + Animado)",
    profile_office: "Oficina / Llamadas (Ambiente + Vocal)",
    profile_cinema: "Cine / Refuerzo de graves",
    profile_reference: "Referencia (Plano + ANC apagado)",
    btn_pairing_assistant: "Asistente de emparejamiento",
    btn_open_bt_settings: "Abrir la configuración de Bluetooth de Windows",
    btn_open_sound_settings: "Abrir la configuración de sonido",
    btn_rescan_bt: "Volver a buscar Bluetooth",
    tick_min: "Mín (1)",
    tick_balanced: "Equilibrado (10)",
    tick_max: "Máxima transparencia (20)",
    aria_ambient_slider: "Control deslizante del nivel de sonido ambiente",
    title_ambient_slider: "Nivel de sonido ambiente (1-20)",
    aria_eq_preset: "Preajuste de sonido del ecualizador",
    title_eq_preset: "Seleccionar preajuste de sonido del ecualizador",
    preset_off: "Plano / Apagado",
    preset_excited: "Animado",
    preset_bright: "Brillante",
    preset_mellow: "Suave",
    preset_relaxed: "Relajado",
    preset_vocal: "Vocal",
    preset_treble_boost: "Refuerzo de agudos",
    preset_bass_boost: "Refuerzo de graves",
    preset_speech: "Voz",
    preset_manual: "Manual (bandas editadas)",
    preset_custom1: "Personalizado 1",
    preset_custom2: "Personalizado 2",
    band_bass: "Graves",
    aria_eq_bass: "Banda de graves del ecualizador",
    title_eq_bass: "Graves (-10 a +10 dB)",
    aria_eq_400: "Banda de 4 hercios del ecualizador",
    title_eq_400: "400 Hz (-10 a +10 dB)",
    aria_eq_1k: "Banda de 1 kiliozios del ecualizador",
    title_eq_1k: "1 kHz (-10 a +10 dB)",
    aria_eq_2k5: "Banda de 2,5 kiliozios del ecualizador",
    title_eq_2k5: "2,5 kHz (-10 a +10 dB)",
    aria_eq_6k3: "Banda de 6,3 kiliozios del ecualizador",
    title_eq_6k3: "6,3 kHz (-10 a +10 dB)",
    aria_eq_16k: "Banda de 16 kiliozios del ecualizador",
    title_eq_16k: "16 kHz (-10 a +10 dB)",
    sync_badge: "Sincronizado con la EEPROM del WH-1000XM3 vía MDR v1 (0x58)",
    audio_tab_title: "Enrutado de audio de Windows y controles del dispositivo",
    a2dp_enforce_title: "Imposición de audio estéreo A2DP (anti-Hands-Free)",
    a2dp_enforce_desc: "Establece programáticamente el endpoint estéreo A2DP de alto bitrate como predeterminado vía COM de Core Audio de Windows (IPolicyConfig).",
    auto_enforce_title: "Imposición automática de A2DP al (re)conectar",
    auto_enforce_desc: "Cada vez que se reconstruye el enlace de control, devuelve el endpoint de render predeterminado de Windows al estéreo A2DP. Desactívalo si prefieres elegir tú los endpoints.",
    aria_auto_enforce: "Imposición automática de A2DP al reconectar",
    autostart_desc: "Registra XMCompanion en HKCU\\...\\CurrentVersion\\Run (no requiere privilegios de administrador).",
    aria_autostart: "Ejecutar XMCompanion al iniciar sesión en Windows",
    touch_title: "Panel táctil de la copa",
    touch_desc: "Activa o bloquea los gestos táctiles de la copa derecha vía opcode MDR 0xD8.",
    aria_touch: "Alternar panel táctil de la copa",
    pause_title: "Pausa al quitárselos",
    pause_desc: "Detección de uso: detén el audio cuando los auriculares se separan de la cabeza (opcode MDR 0xF6).",
    aria_pause: "Alternar pausa al quitárselos",
    dsee_title: "Reescalado DSEE / DSEE HX",
    dsee_desc: "Recupera el detalle perdido en la compresión al reescalar audio con pérdida (opcode MDR 0xE6).",
    aria_dsee: "Alternar DSEE",
    bt_priority_title: "Prioridad de conexión Bluetooth",
    bt_priority_desc: "Elige calidad de sonido (LDAC/bitrate elevado) o una conexión estable en enlaces 2,4 GHz congestionados.",
    aria_bt_priority: "Prioridad de conexión Bluetooth",
    btq_quality: "Calidad de sonido",
    btq_stable: "Conexión estable",
    speak_title: "Speak-to-Chat",
    speak_desc: "Atenuación automática del ambiente cuando empiezas a hablar (solo XM4 y posteriores).",
    aria_speak: "Alternar Speak-to-Chat",
    autopower_title: "Apagado automático",
    autopower_desc: "Apaga los auriculares cuando te los quitas y no hay nada reproduciéndose (opcode MDR 0x26 sub 0x05). El WH-1000XM3 responde solo como encendido/apagado; este modelo no tiene temporizador en minutos.",
    aria_autopower: "Alternar apagado automático",
    power_title: "Energía de los auriculares y relectura",
    power_desc: "Apaga los auriculares vía RFCOMM o relee cada ajuste del dispositivo (handshake 00 00 + consultas).",
    btn_refresh_state: "Releer estado",
    btn_power_off: "Apagar auriculares",
    diag_title: "Diagnóstico de Bluetooth y audio de Windows",
    diag_desc: "Inspecciona directamente el estado de emparejamiento (Classic vs beacon Bluetooth LE) y abre la configuración de Windows.",
    btn_bt_settings: "Configuración de Bluetooth",
    btn_sound_settings: "Configuración de sonido",
    btn_run_diag: "Ejecutar diagnóstico",
    maint_title: "Mantenimiento y herramientas guiadas",
    maint_desc: "Vuelve a lanzar el asistente de configuración, ejecuta la sonda de diagnóstico desde la terminal o desinstala XMCompanion limpiamente.",
    btn_reopen_wizard: "Repetir asistente",
    title_reopen_wizard: "Repetir el asistente de primer inicio",
    btn_run_probe: "Ejecutar sonda",
    title_run_probe: "Ejecutar la sonda de diagnóstico de hardware en la consola",
    btn_uninstall: "Desinstalar",
    title_uninstall: "Desinstalar XMCompanion limpiamente",
    wizard_title: "Te damos la bienvenida a XMCompanion 🎧",
    wizard_badge: "Configuración guiada",
    close_setup_guide: "Cerrar la guía de configuración",
    wizard_intro: "XMCompanion lleva la cancelación de ruido nativa, el ecualizador de hardware de 6 bandas y el enrutado de audio anti-Hands-Free a tus auriculares Sony WH-1000XM en Windows 10/11.",
    wizard_step1_title: "Empareja en la configuración de Bluetooth de Windows",
    wizard_step1_desc: "Asegúrate de que el WH-1000XM esté emparejado con Windows. XMCompanion descubre automáticamente su canal MDR RFCOMM (UUID <code>96CC203E-...</code>).",
    wizard_step2_title: "Protección automática de estéreo A2DP",
    wizard_step2_desc: "Cada vez que conectes los auriculares, XMCompanion evita que Windows degrade el audio al modo telefonía Hands-Free apagado.",
    wizard_step3_title: "Bandeja del sistema y perfiles de 1 clic",
    wizard_step3_desc: "Al cerrar la ventana, XMCompanion se minimiza a la bandeja del sistema de Windows para que cambies los perfiles acústicos en cualquier momento con un clic.",
    btn_finish_onboarding: "Empezar y buscar auriculares",
    pairing_title: "Empareja los auriculares Sony con Windows",
    close_pairing_assistant: "Cerrar el asistente de emparejamiento",
    pairing_intro: "Sigue estos 3 pasos para emparejarlos y disfrutar del audio estéreo de alta resolución y los controles de XMCompanion.",
    pairing_step1_title: "Pon los auriculares en modo de emparejamiento Bluetooth",
    pairing_step1_desc: "<strong>Apaga</strong> los auriculares. Luego mantén pulsado el botón <strong>Power</strong> durante <strong>7 segundos</strong> hasta que oigas <em>\"Bluetooth pairing\"</em> y el LED azul parpadee rápidamente a pares.",
    pairing_step2_title: "Lanzar el emparejamiento Bluetooth de Windows",
    pairing_step2_desc: "Haz clic debajo para abrir el diálogo de emparejamiento nativo de Windows:",
    btn_launch_device_wizard: "Lanzar el asistente de emparejamiento de Windows",
    btn_launch_add_device: "Abrir «Añadir un dispositivo» de Windows",
    pairing_warning: "⚠️ IMPORTANTE: en la lista de dispositivos, selecciona <strong>WH-1000XM3</strong> con el icono de <strong>Auriculares</strong>. <em>NO</em> selecciones <em>LE_WH-1000XM3</em> (el prefijo LE es solo beacon, sin sonido).",
    pairing_step3_title: "Detección y conexión automáticas",
    btn_pairing_open_settings: "Abrir la configuración de Bluetooth",
    btn_finish_pairing: "Hecho",
    footer_tray: "Bandeja del sistema activa",
    status_fine: "Framing MDR v1 listo • 0 % de CPU en reposo",
    status_disconnected: "Desconectado",
    status_scanning: "Buscando...",
    status_ble_only: "Solo BLE (audio desconectado)",
    battery_le_beacon: "Baliza LE emparejada • audio no conectado",
    battery_no_audio: "Ningún dispositivo de audio Sony activo",
    battery_a2dp_active: "Bluetooth estéreo A2DP • activo",
    battery_charging: "Cargando",
    battery_label: "Batería",
    battery_no_reply: "Este modelo no responde del nivel de batería",
    lbl_level: "Nivel",
    word_detected: "Detectado",
    banner_le_body: "Windows está emparejado solo con la baliza Bluetooth Low Energy. En este modo no se reproduce audio y los controles MDR de los auriculares Sony no pueden conectarse.",
    banner_disconnected_title: "Auriculares Sony desconectados",
    banner_no_audio_body: "No se ha encontrado ninguna conexión de audio Bluetooth Sony activa.",
    notice_prefix: "Aviso:",
    status_prefix: "Estado:",
    diag_checking: "Comprobando entorno...",
    pairing_status_default: "XMCompanion está buscando activamente tus auriculares...",
    pairing_live_default: "Buscando el dispositivo Bluetooth Classic emparejado...",
    connected_colon: "Conectado:",
    diag_channel_live: "Canal de control activo",
    diag_audio_endpoints: "endpoints de audio",
    word_active: "activo",
    word_idle: "inactivo",
    btn_routing: "Enrutando...",
    btn_enforced_a2dp: "A2DP impuesto ✓",
    btn_reading: "Leyendo...",
    pairing_success: "¡Éxito! Conectado a",
    pairing_done_status: "¡Tus auriculares están emparejados, conectados y activos en Windows!",
    pairing_found_le: "Encontrado 'LE_WH-1000XM3'. Esperando el audio de 'WH-1000XM3'...",
    pairing_scanning: "Buscando un WH-1000XM3 detectable...",
    step_le_1: "Apaga los auriculares.",
    step_le_2: "Mantén pulsado el botón Power durante 7 segundos hasta que oigas 'Bluetooth pairing'.",
    step_le_3: "Abre la configuración de Windows y empareja 'WH-1000XM3' (icono de auriculares, NO LE_).",
    step_disc_1: "Asegúrate de que los auriculares estén encendidos y dentro del alcance Bluetooth.",
    step_disc_2: "Si aún no están emparejados, pon los auriculares en modo de emparejamiento (mantén Power 7s).",
    step_disc_3: "Empareja en Configuración de Windows > Bluetooth y dispositivos.",
    step_rescan: "Haz clic en 'Volver a buscar Bluetooth'.",
  }
};

// Preset frequency maps: [Bass, 400Hz, 1kHz, 2.5kHz, 6.3kHz, 16kHz]
const PRESETS = {
  Off: [0, 0, 0, 0, 0, 0],
  Excited: [3, -1, 2, 4, 3, 1],
  Bright: [0, -2, 0, 2, 4, 5],
  Mellow: [1, 2, 1, -1, -2, -3],
  Relaxed: [2, 1, 2, 0, -1, 0],
  Vocal: [-1, -2, 3, 5, 2, -1],
  TrebleBoost: [0, -3, -1, 1, 4, 6],
  BassBoost: [6, 4, 2, 0, 0, 0],
  Speech: [-4, -4, 4, 6, 1, -2],
  Custom1: [0, 0, 0, 0, 0, 0],
  Custom2: [0, 0, 0, 0, 0, 0]
};

let currentAncMode = "NoiseCanceling";
// Latest NC optimizer calibration status (0x83 RET / 0x85 NTFY), or null when the
// device has not reported it. Drives the start/cancel control in the ANC card.
let ncOptimizerStatus = null;

function debounce(func, delay = 75) {
  // Each debounced function gets its own timer so independent controls (e.g. the
  // ANC and EQ sliders) do not cancel each other's pending update.
  let timer = null;
  return (...args) => {
    clearTimeout(timer);
    timer = setTimeout(() => func(...args), delay);
  };
}

let txCounter = 0;

// Render the most recent MDR frame returned by the backend. Only genuine device
// commands reach this path; UI-only events no longer fabricate wire frames.
function updateWireConsole(res) {
  if (res && res.wire_hex) {
    txCounter = (txCounter + 1) & 0xFF;
    const el = document.getElementById("wire-console");
    if (el) el.textContent = res.wire_hex;
    const fine = document.getElementById("status-fine");
    if (fine) fine.textContent = `[TX #${txCounter}] ${res.wire_hex.slice(0, 32)}...`;
  }
}

/// Texto del diccionario en el idioma elegido en el selector de idioma.
function t(key) {
  const select = document.getElementById("lang-select");
  const lang = select ? select.value : "en";
  const dict = I18N[lang] || I18N.en;
  return dict[key] || I18N.en[key] || key;
}

function applyLanguage(lang) {
  const dict = I18N[lang] || I18N.en;
  document.querySelectorAll("[data-i18n]").forEach(el => {
    const key = el.getAttribute("data-i18n");
    if (dict[key]) {
      el.textContent = dict[key];
    }
  });
  // Some translations contain inline markup (e.g. <code>) and are applied as HTML.
  // Safe here: the I18N dictionary is developer-controlled static content, never user input.
  document.querySelectorAll("[data-i18n-html]").forEach((el) => {
    const key = el.getAttribute("data-i18n-html");
    if (dict[key]) {
      el.innerHTML = dict[key];
    }
  });
  // Tooltips and accessibility labels (title / aria-label attributes).
  document.querySelectorAll("[data-i18n-title]").forEach((el) => {
    const key = el.getAttribute("data-i18n-title");
    if (dict[key]) el.title = dict[key];
  });
  document.querySelectorAll("[data-i18n-aria-label]").forEach((el) => {
    const key = el.getAttribute("data-i18n-aria-label");
    if (dict[key]) el.setAttribute("aria-label", dict[key]);
  });
}

document.addEventListener("DOMContentLoaded", () => {
  // Show the compiled version (Cargo.toml) in the header badge and footer.
  renderAppVersion();

  // Live A2DP codec (Alternative A2DP Driver) + GitHub update check.
  refreshCodecInfo();
  setInterval(refreshCodecInfo, 10000);
  checkForUpdates(false);
  const btnCheckUpdates = document.getElementById("btn-check-updates");
  if (btnCheckUpdates) btnCheckUpdates.addEventListener("click", () => checkForUpdates(true));

  // Navigation Tabs
  const navTabs = document.querySelectorAll(".nav-tab");
  const tabPanels = document.querySelectorAll(".tab-panel");
  navTabs.forEach(tab => {
    tab.addEventListener("click", () => {
      navTabs.forEach(t => t.classList.remove("active"));
      tabPanels.forEach(p => p.classList.remove("active"));
      tab.classList.add("active");
      const target = document.getElementById(tab.dataset.tab);
      if (target) {
        target.classList.add("active");
        target.scrollTop = 0;
      }
      tab.style.opacity = "0.75";
      setTimeout(() => { tab.style.opacity = "1"; }, 80);
    });
  });

  // Language Selector
  const langSelect = document.getElementById("lang-select");
  langSelect.addEventListener("change", (e) => {
    const lang = e.target.value;
    applyLanguage(lang);
    invoke("set_language", { lang }).catch(console.error);
    // Re-render JS-managed dynamic text immediately in the new language (read-only refreshes).
    if (typeof refreshCodecInfo === "function") { try { refreshCodecInfo(); } catch (e) {} }
    if (typeof refreshDeviceState === "function") { try { refreshDeviceState(); } catch (e) {} }
    if (typeof refreshDiagnostics === "function") { try { refreshDiagnostics(); } catch (e) {} }
    if (typeof refreshDashboard === "function") { try { refreshDashboard(); } catch (e) {} }
    try { if (ambientSlider && ambientVal) ambientVal.textContent = `${t("lbl_level")} ${ambientSlider.value}`; } catch (e) {}
  });

  // Onboarding Modal
  const onboardingModal = document.getElementById("onboarding-modal");
  const openWizardBtn = document.getElementById("btn-open-wizard");
  const closeWizardBtn = document.getElementById("btn-close-wizard");
  const finishWizardBtn = document.getElementById("btn-finish-onboarding");

  if (openWizardBtn && onboardingModal) {
    openWizardBtn.addEventListener("click", () => {
      onboardingModal.style.display = "flex";
    });
  }

  if (closeWizardBtn && onboardingModal) {
    closeWizardBtn.addEventListener("click", () => {
      onboardingModal.style.display = "none";
    });
  }

  if (finishWizardBtn && onboardingModal) {
    finishWizardBtn.addEventListener("click", () => {
      onboardingModal.style.display = "none";
      invoke("complete_onboarding").catch(console.error);
      const reconnectBtn = document.getElementById("btn-reconnect");
      if (reconnectBtn) reconnectBtn.click();
    });
  }

  // Dismiss modal on backdrop click or Escape key
  if (onboardingModal) {
    onboardingModal.addEventListener("click", (e) => {
      if (e.target === onboardingModal) {
        onboardingModal.style.display = "none";
      }
    });
    window.addEventListener("keydown", (e) => {
      if (e.key === "Escape" && onboardingModal.style.display === "flex") {
        onboardingModal.style.display = "none";
      }
    });
  }

  // Load saved AppConfig on startup
  invoke("get_app_config").then(cfg => {
    if (cfg && cfg.language) {
      langSelect.value = cfg.language;
      applyLanguage(cfg.language);
    }
    if (cfg && cfg.onboarding_completed === false) {
      onboardingModal.style.display = "flex";
    }
    // Windows & Power switches must mirror the registry/config, not the HTML default.
    const autostartToggle = document.getElementById("autostart-toggle");
    if (autostartToggle && typeof cfg.auto_connect_on_startup === "boolean") {
      autostartToggle.checked = cfg.auto_connect_on_startup;
    }
    const enforceToggle = document.getElementById("enforce-a2dp-toggle");
    if (enforceToggle && typeof cfg.enforce_a2dp_on_connect === "boolean") {
      enforceToggle.checked = cfg.enforce_a2dp_on_connect;
    }
  }).catch(() => {});

  // ANC Mode Buttons
  const modeButtons = document.querySelectorAll(".seg-btn");
  const ambientGroup = document.getElementById("ambient-slider-group");
  const ambientSlider = document.getElementById("ambient-slider");
  const ambientVal = document.getElementById("ambient-level-val");
  const voiceFocusCheck = document.getElementById("voice-focus-check");

  function setUiAncMode(mode, level, voiceFocus) {
    currentAncMode = mode;
    modeButtons.forEach(b => {
      b.classList.toggle("active", b.dataset.mode === mode);
    });
    if (mode === "AmbientSound") {
      ambientGroup.style.opacity = "1";
      ambientGroup.style.pointerEvents = "auto";
      if (level) {
        ambientSlider.value = level;
        ambientVal.textContent = `${t("lbl_level")} ${level}`;
      }
      if (typeof voiceFocus === "boolean") {
        voiceFocusCheck.checked = voiceFocus;
      }
    } else {
      ambientGroup.style.opacity = "0.4";
      ambientGroup.style.pointerEvents = "none";
    }
  }

  modeButtons.forEach(btn => {
    btn.addEventListener("click", () => {
      setUiAncMode(btn.dataset.mode);
      sendAncUpdate();
    });
  });

  // Wind Reduction is a separate MDR v1 opcode only some models answer for;
  // applyDeviceState hides the chip when the headset never replies.


  ambientSlider.addEventListener("input", (e) => {
    const val = e.target.value;
    ambientVal.textContent = `${t("lbl_level")} ${val}`;
    debounceSendAncUpdate();
  });

  voiceFocusCheck.addEventListener("change", () => {
    debounceSendAncUpdate();
  });

  const debounceSendAncUpdate = debounce(sendAncUpdate, 75);

  function sendAncUpdate() {
    const payload = {
      mode: currentAncMode,
      level: parseInt(ambientSlider.value, 10),
      focusOnVoice: voiceFocusCheck.checked
    };
    invoke("set_anc_mode", { payload }).then(updateWireConsole).catch(console.error);
  }

  // Equalizer Controls
  const presetSelect = document.getElementById("eq-preset-select");
  const eqBands = [
    { slider: document.getElementById("eq-bass"), label: document.getElementById("val-bass") },
    { slider: document.getElementById("eq-400"), label: document.getElementById("val-400") },
    { slider: document.getElementById("eq-1k"), label: document.getElementById("val-1k") },
    { slider: document.getElementById("eq-2k5"), label: document.getElementById("val-2k5") },
    { slider: document.getElementById("eq-6k3"), label: document.getElementById("val-6k3") },
    { slider: document.getElementById("eq-16k"), label: document.getElementById("val-16k") }
  ].filter(b => b.slider);

  function updateEqLabels() {
    eqBands.forEach(b => {
      const v = parseInt(b.slider.value, 10);
      b.label.textContent = v > 0 ? `+${v}` : `${v}`;
    });
  }

  function applyUiPreset(presetName) {
    presetSelect.value = presetName;
    const preset = PRESETS[presetName];
    // Manual only selects the headphone's 0xFF slot; the current slider values stay.
    if (preset && presetName !== "Manual") {
      preset.forEach((val, idx) => {
        eqBands[idx].slider.value = val;
      });
      updateEqLabels();
    }
  }

  presetSelect.addEventListener("change", (e) => {
    applyUiPreset(e.target.value);
    sendEqUpdate();
  });

  eqBands.forEach(b => {
    b.slider.addEventListener("input", () => {
      updateEqLabels();
      // Edited bands are only accepted by the headphone's Manual slot (XM-Panel does the same),
      // so leave the factory preset as soon as a slider moves.
      if (presetSelect.value !== "Manual") presetSelect.value = "Manual";
      debounceSendEqUpdate();
    });
  });

  const debounceSendEqUpdate = debounce(sendEqUpdate, 75);

  function sendEqUpdate() {
    const payload = {
      preset: presetSelect.value,
      bands: eqBands.map(b => parseInt(b.slider.value, 10))
    };
    invoke("set_equalizer", { payload }).then(updateWireConsole).catch(console.error);
  }

  // Quick Sound Profile Chips
  const profileChips = document.querySelectorAll(".profile-chip");
  profileChips.forEach(chip => {
    chip.addEventListener("click", () => {
      profileChips.forEach(c => c.classList.remove("active"));
      chip.classList.add("active");
      const profileName = chip.dataset.profile;

      if (profileName.startsWith("Focus")) {
        setUiAncMode("NoiseCanceling");
        applyUiPreset("Excited");
      } else if (profileName.startsWith("Office")) {
        setUiAncMode("AmbientSound", 12, true);
        applyUiPreset("Vocal");
      } else if (profileName.startsWith("Cinema")) {
        setUiAncMode("NoiseCanceling");
        applyUiPreset("BassBoost");
      } else {
        setUiAncMode("Off");
        applyUiPreset("Off");
      }

      invoke("apply_sound_profile", { profileName }).then(updateWireConsole).catch(console.error);
    });
  });

  // Diagnostics & Live Connection Management
  const connectionPill = document.getElementById("connection-pill");
  const statusDot = document.getElementById("status-dot");
  const connectionText = document.getElementById("connection-text");
  const batteryPct = document.getElementById("battery-pct");
  const batteryFill = document.getElementById("battery-fill");
  const batteryStatus = document.getElementById("battery-status");
  const connectionBanner = document.getElementById("connection-banner");
  const bannerTitle = document.getElementById("banner-title");
  const bannerBody = document.getElementById("banner-body");
  const bannerSteps = document.getElementById("banner-steps");
  const diagSummary = document.getElementById("diag-summary");

  let lastStateStatus = "unknown";

  function applyDiagnostics(diag) {
    if (!diag) return;

    // The RFCOMM control channel answering commands outranks the WinRT view, which
    // cannot see the Sony service at all on this machine.
    if (lastStateStatus === "Connected") {
      if (connectionBanner) connectionBanner.style.display = "none";
      statusDot.className = "status-dot connected";
      connectionText.textContent = t("status_connected");
      if (diagSummary) {
        diagSummary.textContent = `${t("diag_channel_live")} (${diag.audio_endpoints_count || 0} ${t("diag_audio_endpoints")}, Hands-Free ${diag.hands_free_active ? t("word_active") : t("word_idle")})`;
        diagSummary.style.color = "var(--green)";
      }
      return;
    }
    if (diag.status === "connected") {
      statusDot.classList.add("connected");
      connectionText.textContent = t("status_connected");
      if (batteryStatus) {
        batteryStatus.textContent = diag.message || t("battery_a2dp_active");
      }
      if (diag.battery_percent) {
        if (batteryPct) batteryPct.textContent = `${diag.battery_percent}%`;
        if (batteryFill) batteryFill.style.width = `${diag.battery_percent}%`;
      }
      if (connectionBanner) connectionBanner.style.display = "none";
      if (diagSummary) {
        diagSummary.textContent = `${t("connected_colon")} ${diag.device_name || "Sony Headphones"} (${diag.mac_address || "A2DP/RFCOMM"})`;
        diagSummary.style.color = "var(--green)";
      }
    } else if (diag.status === "ble_only") {
      statusDot.classList.add("ble-only");
      connectionText.textContent = t("status_ble_only");
      if (batteryPct) batteryPct.textContent = "--";
      if (batteryFill) batteryFill.style.width = "0%";
      if (batteryStatus) batteryStatus.textContent = t("battery_le_beacon");

      if (connectionBanner) {
        connectionBanner.className = "connection-banner";
        connectionBanner.style.display = "flex";
        if (bannerTitle) bannerTitle.textContent = `Bluetooth Low Energy (${diag.ble_device_name || "LE_WH-1000XM3"}) ${t("word_detected")}`;
        if (bannerBody) {
          bannerBody.textContent = t("banner_le_body");
        }
        if (bannerSteps) {
          bannerSteps.innerHTML = "";
          (diag.troubleshooting_steps || [
            t("step_le_1"),
            t("step_le_2"),
            t("step_le_3"),
            t("step_rescan")
          ]).forEach(step => {
            const li = document.createElement("li");
            li.textContent = step;
            bannerSteps.appendChild(li);
          });
        }
      }
      if (diagSummary) {
        diagSummary.textContent = `${t("notice_prefix")} ${diag.message}`;
        diagSummary.style.color = "#fbbf24";
      }
    } else {
      statusDot.classList.add("disconnected");
      connectionText.textContent = t("status_disconnected");
      if (batteryPct) batteryPct.textContent = "--";
      if (batteryFill) batteryFill.style.width = "0%";
      if (batteryStatus) batteryStatus.textContent = t("battery_no_audio");

      if (connectionBanner) {
        connectionBanner.className = "connection-banner error";
        connectionBanner.style.display = "flex";
        if (bannerTitle) bannerTitle.textContent = t("banner_disconnected_title");
        if (bannerBody) {
          bannerBody.textContent = diag.message || t("banner_no_audio_body");
        }
        if (bannerSteps) {
          bannerSteps.innerHTML = "";
          (diag.troubleshooting_steps || [
            t("step_disc_1"),
            t("step_disc_2"),
            t("step_disc_3"),
            t("step_rescan")
          ]).forEach(step => {
            const li = document.createElement("li");
            li.textContent = step;
            bannerSteps.appendChild(li);
          });
        }
      }
      if (diagSummary) {
        diagSummary.textContent = `${t("status_prefix")} ${diag.message}`;
        diagSummary.style.color = "#f87171";
      }
    }
  }

  function refreshDiagnostics() {
    invoke("get_connection_diagnostics").then(applyDiagnostics).catch(console.error);
  }

  // Device state binding: the headset is the source of truth.
  // serde writes snake_case, and Rust unit/data enums are externally tagged
  // ("NoiseCanceling" or { AmbientSound: { level, focus_on_voice } }).
  function tagged(value) {
    if (typeof value === "string") return { name: value, data: null };
    if (value && typeof value === "object") {
      const key = Object.keys(value)[0];
      return { name: key, data: value[key] };
    }
    return { name: null, data: null };
  }

  function applyDeviceState(state) {
    if (!state) return;

    const caps = state.capabilities || {};
    document.querySelectorAll("[data-cap]").forEach((el) => {
      const known = caps[el.dataset.cap];
      // undefined = not asked yet, true = answered, false = silent -> no such control on this model
      if (known === false) {
        el.classList.add("cap-hidden");
        el.title = "Not supported by this headphone model";
      } else {
        el.classList.remove("cap-hidden");
      }
    });

    const battery = state.battery || {};
    if (battery.reported) {
      const pct = Math.max(0, Math.min(100, battery.percentage || 0));
      if (batteryPct) batteryPct.textContent = `${pct}%`;
      if (batteryFill) batteryFill.style.width = `${pct}%`;
      if (batteryStatus) {
        batteryStatus.textContent = battery.charging ? `${t("battery_charging")} • ${pct}%` : `${t("battery_label")} ${pct}% • MDR v1 RFCOMM`;
      }
    } else {
      if (batteryPct) batteryPct.textContent = "--";
      if (batteryFill) batteryFill.style.width = "0%";
      if (batteryStatus) batteryStatus.textContent = t("battery_no_reply");
    }

    const status = tagged(state.status).name || "Disconnected";
    lastStateStatus = status;
    if (status === "Connected") {
      statusDot.className = "status-dot connected";
      connectionText.textContent = t("status_connected");
      if (connectionBanner) connectionBanner.style.display = "none";
    } else if (status === "Disconnected") {
      statusDot.className = "status-dot disconnected";
      connectionText.textContent = t("status_disconnected");
    } else {
      statusDot.className = "status-dot standby";
      connectionText.textContent = status;
    }
    if (deviceNameEl && state.device_name) deviceNameEl.textContent = state.device_name;

    // Inline firmware badge next to the device name in the header.
    const fwInline = document.getElementById("device-firmware-inline");
    if (fwInline) {
      if (state.firmware_version) {
        fwInline.textContent = `FW ${state.firmware_version}`;
        fwInline.style.display = "inline";
      } else {
        fwInline.style.display = "none";
      }
    }

    // NC optimizer calibration state (0x83 RET / 0x85 NTFY): idle / personal /
    // barometric / optimizing / end. Also drives the start/cancel control.
    const rawOpt = state.nc_optimizer_status;
    ncOptimizerStatus = rawOpt === undefined || rawOpt === null ? null : rawOpt;
    const inProgress =
      ncOptimizerStatus === 1 || ncOptimizerStatus === 2 || ncOptimizerStatus === 16;
    const optChip = document.getElementById("nc-optimizer-chip");
    if (optChip) {
      if (ncOptimizerStatus === null) {
        optChip.textContent = "\u2014";
      } else {
        const statusNames = {
          0: t("nc_optimizer_idle"),
          1: t("nc_optimizer_personal"),
          2: t("nc_optimizer_barometric"),
          16: t("nc_optimizer_optimizing"),
          17: t("nc_optimizer_end")
        };
        optChip.textContent = statusNames[ncOptimizerStatus] || ("NC #" + ncOptimizerStatus);
      }
    }
    const optBtn = document.getElementById("nc-optimizer-btn");
    if (optBtn) {
      optBtn.disabled = ncOptimizerStatus === null;
      optBtn.textContent = inProgress ? t("nc_optimizer_cancel") : t("nc_optimizer_start");
    }
    const optMsg = document.getElementById("nc-optimizer-msg");
    if (optMsg) {
      let msgKey = "nc_optimizer_hint";
      if (ncOptimizerStatus === null) msgKey = "nc_optimizer_unavailable";
      else if (inProgress) msgKey = "nc_optimizer_running";
      else if (ncOptimizerStatus === 17) msgKey = "nc_optimizer_complete";
      optMsg.textContent = t(msgKey);
    }

    const anc = tagged(state.anc);
    setUiAncMode(anc.name || "NoiseCanceling", anc.data ? anc.data.level : undefined, anc.data ? anc.data.focus_on_voice : undefined);

    const eq = state.equalizer || {};
    if (Array.isArray(eq.bands) && eq.bands.length === eqBands.length) {
      eq.bands.forEach((v, idx) => {
        eqBands[idx].slider.value = v;
      });
      updateEqLabels();
    }
    if (eq.preset && (PRESETS[eq.preset] !== undefined || eq.preset === "Manual")) {
      presetSelect.value = eq.preset;
    }

    const settings = state.settings || {};
    const audio = settings.audio || {};
    const toggle = (id, value) => {
      const el = document.getElementById(id);
      if (el) el.checked = !!value;
    };
    toggle("touch-sensor-toggle", settings.touch_sensor_enabled);
    toggle("pause-toggle", settings.pause_when_removed);
    toggle("speak-toggle", settings.speak_to_chat);
    toggle("dsee-toggle", audio.dsee);
    const dseeChip = document.getElementById("dsee-state-chip");
    if (dseeChip) {
      const on = audio.dsee === true;
      dseeChip.textContent = on ? t("dsee_on") : t("dsee_off");
      dseeChip.classList.toggle("on", on);
    }
    // Upscaling-effect indicator (0x15): the DSEE family the headset implements and
    // whether it is currently processing. Surfaced as a tooltip on the DSEE chip.
    if (dseeChip && state.upscaling_effect_type !== undefined && state.upscaling_effect_type !== null) {
      const typeNames = {
        0: t("upscaling_type_hx"),
        1: t("upscaling_type_dsee"),
        2: t("upscaling_type_hx_ai")
      };
      const typeName = typeNames[state.upscaling_effect_type] || ("DSEE #" + state.upscaling_effect_type);
      const statusName = state.upscaling_effect_status === 1
        ? t("upscaling_status_active")
        : t("upscaling_status_idle");
      dseeChip.title = `${typeName} \u00b7 ${statusName}`;
    }
    const btSelect = document.getElementById("bt-quality-select");
    if (btSelect) btSelect.value = audio.stable_connection ? "stable" : "quality";
    toggle("auto-off-toggle", settings.auto_power_off);
  }

  function refreshDeviceState() {
    invoke("get_device_state").then(applyDeviceState).catch(() => {});
  }

  function applyProfileMatch(name) {
  profileChips.forEach(chip => chip.classList.toggle('active', !!name && chip.dataset.profile === name));
}

// DSEE: el on/off viene del auricular; "working now" se deduce de que haya audio sonando
// en Windows, porque el canal MDR no informa de que el DSP esté procesando.
function applyAudioActivity(info) {
  const stateChip = document.getElementById('dsee-state-chip');
  const liveChip = document.getElementById('dsee-live-chip');
  if (!stateChip || !liveChip) return;
  const on = !!info.dsee;
  stateChip.textContent = on ? t('dsee_on') : t('dsee_off');
  stateChip.classList.toggle('on', on);
  const live = on && !!info.playing;
  liveChip.textContent = on
    ? (live ? t('dsee_running') : (info.headset === false ? t('dsee_other_output') : t('dsee_idle')))
    : '\u2014';
  liveChip.classList.toggle('on', live);
  liveChip.title = info.endpoint ? `${info.sessions || 0} sesiones \u00b7 ${info.endpoint}` : '';
}

function applyDashboardSnapshot(snap) {
  if (!snap) return;
  if (snap.state) applyDeviceState(snap.state);
  applyProfileMatch(snap.active_profile || null);
  if (snap.audio) applyAudioActivity(snap.audio);
}

function refreshDashboard() {
  if (!window.__TAURI__ || !window.__TAURI__.core) return Promise.resolve();
  return invoke('get_dashboard_snapshot').then(applyDashboardSnapshot).catch(() => {});
}

if (window.__TAURI__ && window.__TAURI__.event) {
    window.__TAURI__.event.listen("state-changed", (evt) => applyDeviceState(evt.payload)).catch(() => {});
    // El auricular decide qué perfil está activo: si ninguno coincide, ningún chip se ilumina.
    window.__TAURI__.event.listen("profile-match", (evt) => applyProfileMatch(evt.payload)).catch(() => {});
    window.__TAURI__.event.listen("audio-activity", (evt) => applyAudioActivity(evt.payload || {})).catch(() => {});
  } else {
    console.warn("Tauri bridge unavailable: enable app.withGlobalTauri");
  }

  const deviceNameEl = document.getElementById("device-name");

  // Initialize JS-managed dynamic text in the active language (before first async refresh).
  if (ambientSlider && ambientVal) ambientVal.textContent = `${t("lbl_level")} ${ambientSlider.value}`;
  if (diagSummary) diagSummary.textContent = `${t("status_prefix")} ${t("diag_checking")}`;

  refreshDeviceState();
  // The bootstrap handshake + inquiries take ~1.5 s, so poll again once they land.
  setTimeout(refreshDeviceState, 1500);
  setTimeout(refreshDeviceState, 4000);
  refreshDashboard();
  setInterval(refreshDashboard, 4000);
  refreshDiagnostics();
  // Open the control channel on launch so the dashboard shows real values without pressing Reconnect
  invoke("trigger_reconnect").then(() => refreshDeviceState()).catch(() => {});
  setInterval(refreshDiagnostics, 5000);
  setInterval(refreshDeviceState, 10000);

  // Settings & Banner Navigation Buttons
  const openBtSettings = () => invoke("open_windows_settings", { page: "bluetooth" }).catch(console.error);
  const openSoundSettings = () => invoke("open_windows_settings", { page: "sound" }).catch(console.error);

  const btnBannerBt = document.getElementById("btn-banner-bluetooth");
  if (btnBannerBt) btnBannerBt.addEventListener("click", openBtSettings);

  const btnOpenBtSettings = document.getElementById("btn-open-bt-settings");
  if (btnOpenBtSettings) btnOpenBtSettings.addEventListener("click", openBtSettings);

  const btnBannerSound = document.getElementById("btn-banner-sound");
  if (btnBannerSound) btnBannerSound.addEventListener("click", openSoundSettings);

  const btnOpenSoundSettings = document.getElementById("btn-open-sound-settings");
  if (btnOpenSoundSettings) btnOpenSoundSettings.addEventListener("click", openSoundSettings);

  const btnRunDiag = document.getElementById("btn-run-diag");
  if (btnRunDiag) btnRunDiag.addEventListener("click", refreshDiagnostics);

  // NC optimizer: start or cancel the calibration (OPT SET 0x84). The button
  // toggles based on the reported status; progress arrives via the 0x85 NTFY.
  const btnNcOptimizer = document.getElementById("nc-optimizer-btn");
  if (btnNcOptimizer) {
    btnNcOptimizer.addEventListener("click", () => {
      const inProgress =
        ncOptimizerStatus === 1 || ncOptimizerStatus === 2 || ncOptimizerStatus === 16;
      invoke("set_nc_optimizer", { start: !inProgress })
        .then(() => refreshDeviceState())
        .catch((e) => console.error(e));
    });
  }

  const btnBannerReconnect = document.getElementById("btn-banner-reconnect");
  if (btnBannerReconnect) {
    btnBannerReconnect.addEventListener("click", () => {
      btnBannerReconnect.textContent = t("status_scanning");
      invoke("trigger_reconnect").then((res) => {
        refreshDiagnostics();
        btnBannerReconnect.textContent = t("btn_rescan_bt");
      }).catch(() => {
        refreshDiagnostics();
        btnBannerReconnect.textContent = t("btn_rescan_bt");
      });
    });
  }

  // Reconnect & Audio Enforce Buttons
  document.getElementById("btn-reconnect").addEventListener("click", () => {
    connectionText.textContent = t("status_scanning");
    invoke("trigger_reconnect").then((res) => {
      updateWireConsole(res);
      refreshDiagnostics();
    }).catch(err => {
      console.error(err);
      refreshDiagnostics();
    });
  });

  document.getElementById("btn-fix-audio").addEventListener("click", () => {
    const btn = document.getElementById("btn-fix-audio");
    btn.textContent = t("btn_routing");
    invoke("enforce_a2dp").then((res) => {
      btn.textContent = t("btn_enforced_a2dp");
      if (res && res.message) {
        document.getElementById("status-fine").textContent = res.message;
      }
      setTimeout(() => { btn.textContent = t("enforce_a2dp"); }, 2000);
    }).catch(console.error);
  });

  // Settings Toggles
  document.getElementById("autostart-toggle").addEventListener("change", (e) => {
    invoke("set_autostart", { enabled: e.target.checked }).catch(console.error);
  });

  document.getElementById("touch-sensor-toggle").addEventListener("change", (e) => {
    invoke("set_touch_sensor", { enabled: e.target.checked }).then(updateWireConsole).catch(console.error);
  });

  const pauseToggle = document.getElementById("pause-toggle");
  if (pauseToggle) {
    pauseToggle.addEventListener("change", (e) => {
      invoke("set_pause_when_removed", { enabled: e.target.checked }).then(updateWireConsole).catch(console.error);
    });
  }

  const dseeToggle = document.getElementById("dsee-toggle");
  if (dseeToggle) {
    dseeToggle.addEventListener("change", (e) => {
      invoke("set_dsee", { enabled: e.target.checked }).then(updateWireConsole).catch(console.error);
    });
  }

  const speakToggle = document.getElementById("speak-toggle");
  if (speakToggle) {
    speakToggle.addEventListener("change", (e) => {
      invoke("set_speak_to_chat", { enabled: e.target.checked }).then(updateWireConsole).catch(console.error);
    });
  }

  const btQualitySelect = document.getElementById("bt-quality-select");
  if (btQualitySelect) {
    btQualitySelect.addEventListener("change", (e) => {
      invoke("set_bluetooth_quality", { stable: e.target.value === "stable" }).then(updateWireConsole).catch(console.error);
    });
  }

  const btnRefreshState = document.getElementById("btn-refresh-state");
  if (btnRefreshState) {
    btnRefreshState.addEventListener("click", () => {
      btnRefreshState.textContent = t("btn_reading");
      invoke("refresh_state").then(() => {
        refreshDeviceState();
        btnRefreshState.textContent = t("btn_refresh_state");
      }).catch(() => {
        btnRefreshState.textContent = t("btn_refresh_state");
      });
    });
  }

  const btnPowerOff = document.getElementById("btn-power-off");
  if (btnPowerOff) {
    btnPowerOff.addEventListener("click", () => {
      if (confirm("Power off the headphones? XMCompanion will close the Bluetooth link.")) {
        invoke("power_off").then(updateWireConsole).catch(console.error);
      }
    });
  }

  const autoOffToggle = document.getElementById("auto-off-toggle");
  if (autoOffToggle) {
    autoOffToggle.addEventListener("change", (e) => {
      invoke("set_auto_off", { enabled: e.target.checked }).then(updateWireConsole).catch(console.error);
    });
  }

  const enforceA2dpToggle = document.getElementById("enforce-a2dp-toggle");
  if (enforceA2dpToggle) {
    enforceA2dpToggle.addEventListener("change", (e) => {
      invoke("set_enforce_a2dp_auto", { enabled: e.target.checked }).catch(console.error);
    });
  }

  // Guided Tools & Maintenance
  const btnReopenWizard = document.getElementById("btn-reopen-wizard");
  if (btnReopenWizard) {
    btnReopenWizard.addEventListener("click", () => {
      onboardingModal.style.display = "flex";
      invoke("relaunch_setup_wizard").catch(console.error);
    });
  }

  const btnRunProbe = document.getElementById("btn-run-probe");
  if (btnRunProbe) {
    btnRunProbe.addEventListener("click", () => {
      invoke("run_diagnostic_probe_in_terminal").catch(console.error);
    });
  }

  const btnUninstallApp = document.getElementById("btn-uninstall-app");
  if (btnUninstallApp) {
    btnUninstallApp.addEventListener("click", () => {
      if (confirm("Are you sure you want to uninstall XMCompanion? This will launch the uninstallation wizard.")) {
        invoke("trigger_uninstall").catch(console.error);
      }
    });
  }

  // Guided Headphone Pairing Assistant
  const pairingModal = document.getElementById("modal-pairing-assistant");
  const btnOpenPairing = document.getElementById("btn-open-pairing");
  const btnBannerPair = document.getElementById("btn-banner-pair");
  const btnTabPair = document.getElementById("btn-tab-pair");
  const btnClosePairing = document.getElementById("btn-close-pairing");
  const btnFinishPairing = document.getElementById("btn-finish-pairing");
  const btnLaunchDeviceWizard = document.getElementById("btn-launch-device-wizard");
  const btnLaunchAddDevice = document.getElementById("btn-launch-add-device");
  const btnPairingOpenSettings = document.getElementById("btn-pairing-open-settings");
  const pairingLiveDot = document.getElementById("pairing-live-dot");
  const pairingLiveDesc = document.getElementById("pairing-live-desc");
  const pairingStatusText = document.getElementById("pairing-status-text");

  let pairingInterval = null;

  function showPairingModal() {
    if (pairingModal) {
      pairingModal.style.display = "flex";
      startPairingLiveWatch();
    }
  }

  function hidePairingModal() {
    if (pairingModal) {
      pairingModal.style.display = "none";
      if (pairingInterval) {
        clearInterval(pairingInterval);
        pairingInterval = null;
      }
    }
  }

  function startPairingLiveWatch() {
    if (pairingInterval) clearInterval(pairingInterval);
    const check = () => {
      invoke("get_connection_diagnostics").then((diag) => {
        applyDiagnostics(diag);
        if (diag && diag.status === "connected") {
          if (pairingLiveDot) {
            pairingLiveDot.className = "status-dot connected";
          }
          if (pairingLiveDesc) {
            pairingLiveDesc.textContent = `${t("pairing_success")} ${diag.device_name || "WH-1000XM3"}`;
            pairingLiveDesc.style.color = "var(--green)";
          }
          if (pairingStatusText) {
            pairingStatusText.textContent = t("pairing_done_status");
          }
        } else if (diag && diag.status === "ble_only") {
          if (pairingLiveDot) {
            pairingLiveDot.className = "status-dot ble-only";
          }
          if (pairingLiveDesc) {
            pairingLiveDesc.textContent = t("pairing_found_le");
            pairingLiveDesc.style.color = "#fbbf24";
          }
        } else {
          if (pairingLiveDot) {
            pairingLiveDot.className = "status-dot standby";
          }
          if (pairingLiveDesc) {
            pairingLiveDesc.textContent = t("pairing_scanning");
            pairingLiveDesc.style.color = "var(--accent-gold)";
          }
        }
      }).catch(console.error);
    };
    check();
    pairingInterval = setInterval(check, 2000);
  }

  if (btnOpenPairing) btnOpenPairing.addEventListener("click", showPairingModal);
  if (btnBannerPair) btnBannerPair.addEventListener("click", showPairingModal);
  if (btnTabPair) btnTabPair.addEventListener("click", showPairingModal);
  if (btnClosePairing) btnClosePairing.addEventListener("click", hidePairingModal);
  if (btnFinishPairing) btnFinishPairing.addEventListener("click", hidePairingModal);

  if (btnLaunchDeviceWizard) {
    btnLaunchDeviceWizard.addEventListener("click", () => {
      invoke("launch_pairing_wizard").catch(console.error);
    });
  }

  if (btnLaunchAddDevice) {
    btnLaunchAddDevice.addEventListener("click", () => {
      invoke("open_add_device_flyout").catch(console.error);
    });
  }

  if (btnPairingOpenSettings) {
    btnPairingOpenSettings.addEventListener("click", openBtSettings);
  }

  // Auto-launch pairing modal if requested by installer (--pair)
  invoke("should_open_pairing_assistant").then((shouldOpen) => {
    if (shouldOpen) {
      showPairingModal();
    }
  }).catch(console.error);

  updateEqLabels();
});
