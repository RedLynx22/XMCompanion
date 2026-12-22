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
    update_error: "Could not check for updates"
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
    update_error: "Controllo aggiornamenti non riuscito"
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
let debounceTimer = null;
// Latest NC optimizer calibration status (0x83 RET / 0x85 NTFY), or null when the
// device has not reported it. Drives the start/cancel control in the ANC card.
let ncOptimizerStatus = null;

function debounce(func, delay = 75) {
  return (...args) => {
    clearTimeout(debounceTimer);
    debounceTimer = setTimeout(() => func(...args), delay);
  };
}

let txCounter = 0;
function logMdrWireFrame(opcodeHex = "08", typeHex = "68") {
  txCounter = (txCounter + 1) & 0xFF;
  const seqHex = txCounter.toString(16).padStart(2, "0").toUpperCase();
  const hex = `3E 0C ${seqHex} 00 00 00 ${opcodeHex} ${typeHex} 02 01 01 02 01 00 00 8B 3C`;
  updateWireConsole({ wire_hex: hex });
}

function updateWireConsole(res) {
  if (res && res.wire_hex) {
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
      const wasActive = tab.classList.contains("active");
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
      logMdrWireFrame("03", wasActive ? "AA" : "01");
    });
  });

  // Language Selector
  const langSelect = document.getElementById("lang-select");
  langSelect.addEventListener("change", (e) => {
    const lang = e.target.value;
    applyLanguage(lang);
    invoke("set_language", { lang }).catch(console.error);
    logMdrWireFrame("01", "20");
  });

  // Onboarding Modal
  const onboardingModal = document.getElementById("onboarding-modal");
  const openWizardBtn = document.getElementById("btn-open-wizard");
  const closeWizardBtn = document.getElementById("btn-close-wizard");
  const finishWizardBtn = document.getElementById("btn-finish-onboarding");

  if (openWizardBtn && onboardingModal) {
    openWizardBtn.addEventListener("click", () => {
      onboardingModal.style.display = "flex";
      logMdrWireFrame("02", "4A");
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
        ambientVal.textContent = `Level ${level}`;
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
    ambientVal.textContent = `Level ${val}`;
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
      connectionText.textContent = "Connected";
      if (diagSummary) {
        diagSummary.textContent = `Control channel live (${diag.audio_endpoints_count || 0} audio endpoints, Hands-Free ${diag.hands_free_active ? "active" : "idle"})`;
        diagSummary.style.color = "var(--green)";
      }
      return;
    }
    if (diag.status === "connected") {
      statusDot.classList.add("connected");
      connectionText.textContent = "Connected";
      if (batteryStatus) {
        batteryStatus.textContent = diag.message || "Bluetooth Stereo A2DP • Active";
      }
      if (diag.battery_percent) {
        if (batteryPct) batteryPct.textContent = `${diag.battery_percent}%`;
        if (batteryFill) batteryFill.style.width = `${diag.battery_percent}%`;
      }
      if (connectionBanner) connectionBanner.style.display = "none";
      if (diagSummary) {
        diagSummary.textContent = `Connected: ${diag.device_name || "Sony Headphones"} (${diag.mac_address || "A2DP/RFCOMM"})`;
        diagSummary.style.color = "var(--green)";
      }
    } else if (diag.status === "ble_only") {
      statusDot.classList.add("ble-only");
      connectionText.textContent = "BLE Only (Audio Disconnected)";
      if (batteryPct) batteryPct.textContent = "--";
      if (batteryFill) batteryFill.style.width = "0%";
      if (batteryStatus) batteryStatus.textContent = "LE Beacon Paired • Audio Not Connected";

      if (connectionBanner) {
        connectionBanner.className = "connection-banner";
        connectionBanner.style.display = "flex";
        if (bannerTitle) bannerTitle.textContent = `Bluetooth Low Energy (${diag.ble_device_name || "LE_WH-1000XM3"}) Detected`;
        if (bannerBody) {
          bannerBody.textContent = "Windows is paired to the Bluetooth Low Energy beacon only. In this mode, no audio is played and Sony MDR headphone controls cannot connect.";
        }
        if (bannerSteps) {
          bannerSteps.innerHTML = "";
          (diag.troubleshooting_steps || [
            "Turn headphones off.",
            "Hold Power button for 7 seconds until you hear 'Bluetooth pairing'.",
            "Open Windows Settings and pair 'WH-1000XM3' (headphone icon, NOT LE_).",
            "Click 'Re-Scan Bluetooth'."
          ]).forEach(step => {
            const li = document.createElement("li");
            li.textContent = step;
            bannerSteps.appendChild(li);
          });
        }
      }
      if (diagSummary) {
        diagSummary.textContent = `Notice: ${diag.message}`;
        diagSummary.style.color = "#fbbf24";
      }
    } else {
      statusDot.classList.add("disconnected");
      connectionText.textContent = "Disconnected";
      if (batteryPct) batteryPct.textContent = "--";
      if (batteryFill) batteryFill.style.width = "0%";
      if (batteryStatus) batteryStatus.textContent = "No Sony Audio Device Active";

      if (connectionBanner) {
        connectionBanner.className = "connection-banner error";
        connectionBanner.style.display = "flex";
        if (bannerTitle) bannerTitle.textContent = "Sony Headphones Disconnected";
        if (bannerBody) {
          bannerBody.textContent = diag.message || "No active Sony Bluetooth audio connection found.";
        }
        if (bannerSteps) {
          bannerSteps.innerHTML = "";
          (diag.troubleshooting_steps || [
            "Ensure headphones are powered on and within Bluetooth range.",
            "If not paired yet, put headphones in pairing mode (hold Power for 7s).",
            "Pair in Windows Settings > Bluetooth & devices.",
            "Click 'Re-Scan Bluetooth'."
          ]).forEach(step => {
            const li = document.createElement("li");
            li.textContent = step;
            bannerSteps.appendChild(li);
          });
        }
      }
      if (diagSummary) {
        diagSummary.textContent = `Status: ${diag.message}`;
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
        batteryStatus.textContent = battery.charging ? `Charging • ${pct}%` : `Battery ${pct}% • MDR v1 RFCOMM`;
      }
    } else {
      if (batteryPct) batteryPct.textContent = "--";
      if (batteryFill) batteryFill.style.width = "0%";
      if (batteryStatus) batteryStatus.textContent = "No battery reply from this model";
    }

    const status = tagged(state.status).name || "Disconnected";
    lastStateStatus = status;
    if (status === "Connected") {
      statusDot.className = "status-dot connected";
      connectionText.textContent = "Connected";
      if (connectionBanner) connectionBanner.style.display = "none";
    } else if (status === "Disconnected") {
      statusDot.className = "status-dot disconnected";
      connectionText.textContent = "Disconnected";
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
      btnBannerReconnect.textContent = "Scanning...";
      invoke("trigger_reconnect").then((res) => {
        refreshDiagnostics();
        btnBannerReconnect.textContent = "Re-Scan Bluetooth";
      }).catch(() => {
        refreshDiagnostics();
        btnBannerReconnect.textContent = "Re-Scan Bluetooth";
      });
    });
  }

  // Reconnect & Audio Enforce Buttons
  document.getElementById("btn-reconnect").addEventListener("click", () => {
    connectionText.textContent = "Scanning...";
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
    btn.textContent = "Routing...";
    invoke("enforce_a2dp").then((res) => {
      btn.textContent = "Enforced A2DP ✓";
      if (res && res.message) {
        document.getElementById("status-fine").textContent = res.message;
      }
      setTimeout(() => { btn.textContent = "Enforce A2DP"; }, 2000);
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
      btnRefreshState.textContent = "Reading...";
      invoke("refresh_state").then(() => {
        refreshDeviceState();
        btnRefreshState.textContent = "Re-read State";
      }).catch(() => {
        btnRefreshState.textContent = "Re-read State";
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
            pairingLiveDesc.textContent = `Success! Connected to ${diag.device_name || "WH-1000XM3"}`;
            pairingLiveDesc.style.color = "var(--green)";
          }
          if (pairingStatusText) {
            pairingStatusText.textContent = "Your headphones are paired, connected, and active in Windows!";
          }
        } else if (diag && diag.status === "ble_only") {
          if (pairingLiveDot) {
            pairingLiveDot.className = "status-dot ble-only";
          }
          if (pairingLiveDesc) {
            pairingLiveDesc.textContent = "Found 'LE_WH-1000XM3'. Waiting for 'WH-1000XM3' Audio...";
            pairingLiveDesc.style.color = "#fbbf24";
          }
        } else {
          if (pairingLiveDot) {
            pairingLiveDot.className = "status-dot standby";
          }
          if (pairingLiveDesc) {
            pairingLiveDesc.textContent = "Scanning for discoverable WH-1000XM3...";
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
