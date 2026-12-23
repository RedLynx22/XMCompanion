// Prevents additional console window on Windows in release
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::menu::{MenuBuilder, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, State};
use xmcompanion_core::commands;
use xmcompanion_core::config::{AppConfig, SoundProfile};
use xmcompanion_core::models::{
    AncMode, EqPreset, EqualizerState, HeadphoneModel, ProtocolVersion,
};
use xmcompanion_core::protocol::MdrFrame;
use xmcompanion_core::state::{ConnectionStatus, HeadphoneState, StateMachine};
use xmcompanion_windows::{
    open_control_channel, AudioActivity, AudioEndpointSanitizer, AutostartManager,
    ConnectionDiagnostics, FrameReceiver, MdrLink, WindowsBluetoothManager,
};

/// An open MDR control channel plus the flag that stops its reader thread.
struct Session {
    link: MdrLink,
    frames: Mutex<Option<FrameReceiver>>,
    stop: Arc<AtomicBool>,
}

impl Drop for Session {
    fn drop(&mut self) {
        tracing::info!("session dropped: closing its control channel");
        self.stop.store(true, Ordering::SeqCst);
        self.link.shutdown();
    }
}

type SessionSlot = Arc<Mutex<Option<Arc<Session>>>>;

struct AppState {
    sm: Arc<Mutex<StateMachine>>,
    session: SessionSlot,
    config: Arc<Mutex<AppConfig>>,
    config_path: PathBuf,
}

fn default_config_path() -> PathBuf {
    let base = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    let new_path = base.join("XMCompanion").join("config.json");
    if new_path.exists() {
        return new_path;
    }
    let old_path = base.join("SonyBridge").join("config.json");
    if old_path.exists() {
        return old_path;
    }
    new_path
}

#[derive(Deserialize)]
struct AncPayload {
    mode: String,
    level: u8,
    #[serde(rename = "focusOnVoice")]
    focus_on_voice: bool,
}

#[derive(Deserialize)]
struct EqPayload {
    preset: String,
    bands: [i8; 6],
}

#[derive(Serialize)]
struct CommandResult {
    status: String,
    message: Option<String>,
    wire_hex: Option<String>,
}

fn eq_preset_from_str(name: &str) -> EqPreset {
    match name {
        "Bright" => EqPreset::Bright,
        "Excited" => EqPreset::Excited,
        "Mellow" => EqPreset::Mellow,
        "Relaxed" => EqPreset::Relaxed,
        "Vocal" => EqPreset::Vocal,
        "TrebleBoost" => EqPreset::TrebleBoost,
        "BassBoost" => EqPreset::BassBoost,
        "Speech" => EqPreset::Speech,
        "Manual" => EqPreset::Manual,
        "Custom1" => EqPreset::Custom1,
        "Custom2" => EqPreset::Custom2,
        _ => EqPreset::Off,
    }
}

fn anc_mode_from_str(name: &str, level: u8, focus_on_voice: bool) -> AncMode {
    match name {
        "Off" => AncMode::Off,
        "WindNoiseReduction" => AncMode::WindNoiseReduction,
        "AmbientSound" => AncMode::AmbientSound {
            level: level.clamp(1, 20),
            focus_on_voice,
        },
        _ => AncMode::NoiseCanceling,
    }
}

fn wire_of(payload: &[u8]) -> String {
    let encoded = MdrFrame::new(0, payload.to_vec()).encode_wire();
    encoded
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Queue one command on the live control channel.
fn send_payload(session: &SessionSlot, payload: Vec<u8>) -> Result<Vec<u8>, String> {
    let guard = session.lock().unwrap();
    let live = guard
        .as_ref()
        .ok_or_else(|| "The control channel is not open. Reconnect the headphones.".to_string())?;
    live.link
        .send(&payload)
        .map_err(|_| "The headset did not acknowledge the command.".to_string())?;
    Ok(payload)
}

fn send_many(session: &SessionSlot, payloads: &[Vec<u8>]) -> Result<(), String> {
    let guard = session.lock().unwrap();
    let live = guard
        .as_ref()
        .ok_or_else(|| "The control channel is not open. Reconnect the headphones.".to_string())?;
    for payload in payloads {
        live.link
            .send(payload)
            .map_err(|_| "The headset did not acknowledge the command.".to_string())?;
    }
    Ok(())
}

/// Tray icon, tooltip and menu header mirror the live headset state, so status is
/// glanceable without opening the window. Rewritten only when it really changes:
/// replacing the menu while it is open would close it.
static LAST_TRAY: Mutex<Option<(u8, String)>> = Mutex::new(None);

fn tray_state(mode: &AncMode) -> (u8, String) {
    match mode {
        AncMode::Off => (2, "ANC off".to_string()),
        AncMode::NoiseCanceling => (0, "ANC noise canceling".to_string()),
        AncMode::WindNoiseReduction => (0, "ANC wind reduction".to_string()),
        AncMode::AmbientSound {
            level,
            focus_on_voice,
        } => (
            1,
            format!(
                "Ambient {} level {level}",
                if *focus_on_voice { "voice" } else { "sound" }
            ),
        ),
    }
}

fn update_tray(app: &tauri::AppHandle, state: &HeadphoneState, label: &str) {
    let Some(tray) = app.tray_by_id("main_tray") else {
        return;
    };
    let (key, mode_label) = tray_state(&state.anc);
    let battery = if state.battery.reported {
        let charging = if state.battery.charging {
            " charging"
        } else {
            ""
        };
        format!("{}%{charging}", state.battery.percentage)
    } else {
        "battery: reading".to_string()
    };
    // `label` ya no lleva el porcentaje: antes status_label() traía "Connected • 100%" y
    // aquí se añadía otro "100%", así que Windows mostraba la batería dos veces al pasar
    // el cursor (el tooltip se repite en el flyout de la bandeja).
    let tooltip = format!("XMCompanion · {label} · {battery} · {mode_label}");

    let mut last = LAST_TRAY.lock().unwrap();
    if last
        .as_ref()
        .is_some_and(|(k, t)| *k == key && *t == tooltip)
    {
        return;
    }

    tracing::info!(target: "tray", "tooltip: {tooltip}");
    let icon = match key {
        1 => tauri::include_image!("icons/tray-ambient.png"),
        2 => tauri::include_image!("icons/tray-off.png"),
        _ => tauri::include_image!("icons/tray-nc.png"),
    };
    let _ = tray.set_icon(Some(icon));
    let _ = tray.set_tooltip(Some(tooltip.clone()));
    if let Ok(menu) = build_tray_menu(app, &tooltip) {
        let _ = tray.set_menu(Some(menu));
    }
    *last = Some((key, tooltip));
}

/// Tray context menu. `header` carries the live status line.
fn build_tray_menu(
    app: &tauri::AppHandle,
    header: &str,
) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    let header_item = MenuItemBuilder::with_id("header", header)
        .enabled(false)
        .build(app)?;
    let profile_focus =
        MenuItemBuilder::with_id("prof_focus", "Profile: Focus (ANC + Excited)").build(app)?;
    let profile_office =
        MenuItemBuilder::with_id("prof_office", "Profile: Office (Ambient + Vocal)").build(app)?;
    let a2dp_item =
        MenuItemBuilder::with_id("enforce_a2dp", "Enforce Stereo A2DP Audio").build(app)?;
    let show_item = MenuItemBuilder::with_id("show", "Open Dashboard").build(app)?;
    let quit_item = MenuItemBuilder::with_id("quit", "Quit XMCompanion").build(app)?;

    MenuBuilder::new(app)
        .items(&[
            &header_item,
            &profile_focus,
            &profile_office,
            &a2dp_item,
            &show_item,
            &quit_item,
        ])
        .build()
}

fn push_state(app: &tauri::AppHandle, sm: &Arc<Mutex<StateMachine>>) {
    let (snapshot, label) = {
        let guard = sm.lock().unwrap();
        (guard.state.clone(), guard.state.connection_label())
    };
    update_tray(app, &snapshot, &label);
    if let Err(err) = app.emit("state-changed", snapshot.clone()) {
        tracing::warn!("emit state-changed failed: {err}");
    }

    // Only a profile the headset actually reports gets a lit chip; none matches => none lit.
    let profiles = app
        .state::<AppState>()
        .config
        .lock()
        .unwrap()
        .profiles
        .clone();
    if let Err(err) = app.emit("profile-match", active_profile_name(&profiles, &snapshot)) {
        tracing::warn!("emit profile-match failed: {err}");
    }

    // DSEE has no "is processing" opcode on MDR v1 (`0xE7 0x01` keeps reporting 1 even
    // with DSEE off), so "working now" is inferred from audio actually playing on the
    // Windows render endpoint.
    let activity = AudioEndpointSanitizer::audio_activity();
    if let Err(err) = app.emit(
        "audio-activity",
        audio_activity_json(activity.clone(), &snapshot),
    ) {
        tracing::warn!("emit audio-activity failed: {err}");
    }
    tracing::debug!("audio activity: {activity:?}");
    if std::env::var_os("XM_STATE_MIRROR").is_some() {
        let path = std::env::temp_dir().join("xmcompanion_state.json");
        if let Ok(text) = serde_json::to_string_pretty(&snapshot) {
            let _ = std::fs::write(path, text);
        }
    }
}

/// Payload del chip DSEE: el on/off que reporta el auricular y si hay audio sonando
/// **por el auricular** — el endpoint de render por defecto de Windows cuya ruta BTHENUM
/// contiene la MAC del dispositivo. Si la salida por defecto es otro dispositivo, DSEE no
/// está procesando nada, aunque esté activado.
fn audio_activity_json(
    activity: Option<AudioActivity>,
    state: &HeadphoneState,
) -> serde_json::Value {
    let mac = state
        .mac_address
        .clone()
        .unwrap_or_default()
        .replace(':', "")
        .to_uppercase();
    let headset = !mac.is_empty()
        && activity
            .as_ref()
            .map(|a| a.is_device(&mac))
            .unwrap_or(false);
    serde_json::json!({
        "dsee": state.settings.audio.dsee.unwrap_or(false),
        "playing": headset
            && activity
                .as_ref()
                .map(|a| a.active_sessions > 0)
                .unwrap_or(false),
        "sessions": activity.as_ref().map(|a| a.active_sessions).unwrap_or(0),
        "headset": headset,
        "endpoint": activity.as_ref().map(|a| a.label()).unwrap_or_default(),
    })
}

/// Todo lo que el dashboard necesita, calculado al pedirlo: estado del auricular,
/// el perfil que el auricular reporta como activo y la actividad de audio de Windows.
/// La UI lo llama en poll: los eventos de Tauri no llegan de forma fiable a este
/// webview y el panel se quedaba congelado con la batería de la última llamada.
#[tauri::command]
fn get_dashboard_snapshot(state: State<AppState>) -> serde_json::Value {
    let snapshot = state.sm.lock().unwrap().state.clone();
    let profiles = state.config.lock().unwrap().profiles.clone();
    let activity = AudioEndpointSanitizer::audio_activity();
    serde_json::json!({
        "state": snapshot.clone(),
        "active_profile": active_profile_name(&profiles, &snapshot),
        "audio": audio_activity_json(activity, &snapshot),
    })
}

/// Name of the Quick Sound Profile whose settings the headset currently reports.
/// `None` means the live state matches no profile, so no chip may be lit.
fn active_profile_name(profiles: &[SoundProfile], state: &HeadphoneState) -> Option<String> {
    profiles
        .iter()
        .find(|profile| {
            profile.anc == state.anc
                && profile.equalizer.preset == state.equalizer.preset
                && profile.equalizer.bands.len() == state.equalizer.bands.len()
                && profile
                    .equalizer
                    .bands
                    .iter()
                    .zip(state.equalizer.bands.iter())
                    .all(|(a, b)| (*a as i32 - *b as i32).abs() <= 1)
        })
        .map(|profile| profile.name.clone())
}

/// Send the handshake, then one inquiry per feature, then keep reading replies.
/// MDR v1 headsets answer nothing until the `00 00` handshake lands, so order matters.
fn spawn_bootstrap(session: Arc<Session>, sm: Arc<Mutex<StateMachine>>, app: tauri::AppHandle) {
    std::thread::spawn(move || {
        let payloads: Vec<Vec<u8>> = {
            let mut guard = sm.lock().unwrap();
            guard.state.reset_for_reconnect();
            let handshake = guard.build_handshake_frame();
            let queries = guard.build_query_frames();
            let mut all = vec![handshake];
            all.extend(queries);
            all
        };

        let stop = session.stop.clone();
        session.link.send(&payloads[0]).ok();
        std::thread::sleep(Duration::from_millis(600));
        for payload in &payloads[1..] {
            if stop.load(Ordering::Relaxed) {
                return;
            }
            session.link.send(payload).ok();
            std::thread::sleep(Duration::from_millis(120));
        }

        let frames = session.frames.lock().unwrap().take();
        let Some(frames) = frames else {
            tracing::warn!("bootstrap aborted: this session's frame receiver was already taken");
            return;
        };
        tracing::info!("bootstrap started: handshake + queries sent");
        let mut last_emit = Instant::now();
        while !stop.load(Ordering::Relaxed) && session.link.alive() {
            match frames.recv_timeout(Duration::from_millis(250)) {
                Ok(frame) => {
                    let (changed, outbound) = {
                        let mut guard = sm.lock().unwrap();
                        let changed = guard.handle_incoming_frame(&frame).unwrap_or(false);
                        (changed, guard.drain_outbound())
                    };
                    // Send anything the state machine queued (e.g. the touch GET
                    // that follows touch-panel slot discovery).
                    for payload in outbound {
                        session.link.send(&payload).ok();
                    }
                    if changed && last_emit.elapsed() > Duration::from_millis(150) {
                        last_emit = Instant::now();
                        push_state(&app, &sm);
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    let mut guard = sm.lock().unwrap();
                    guard.expire_pending();
                    if guard.channel_alive()
                        && matches!(guard.state.status, ConnectionStatus::Handshaking)
                    {
                        guard.state.status = ConnectionStatus::Connected;
                    }
                    drop(guard);
                    if last_emit.elapsed() > Duration::from_secs(3) {
                        last_emit = Instant::now();
                        push_state(&app, &sm);
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    });
}

/// Open the MDR control channel over WinSock RFCOMM for the first paired Sony device.
async fn open_live_session(
    app: &tauri::AppHandle,
    sm: &Arc<Mutex<StateMachine>>,
    session_slot: &SessionSlot,
    enforce_a2dp: bool,
) -> Result<CommandResult, String> {
    let devices = WindowsBluetoothManager::discover_paired_sony_devices()
        .await
        .map_err(|e| e.to_string())?;
    // Prefer the connected headset: with several Sony devices paired, the first
    // entry of the enumeration is not necessarily the one being worn.
    let device = devices
        .iter()
        .find(|d| d.is_connected)
        .or_else(|| devices.first())
        .cloned()
        .ok_or_else(|| "No paired Sony headphone found".to_string())?;

    let model = HeadphoneModel::from_device_name(&device.name);
    let prefer_v2 = matches!(model.protocol_version(), ProtocolVersion::V2);
    let mac = device.mac_address;
    let name = device.name.clone();
    let mac_str = format!("{mac:012X}");

    {
        let mut guard = sm.lock().unwrap();
        guard.state.device_name = Some(name.clone());
        guard.state.mac_address = Some(mac_str.clone());
        guard.state.model = Some(model.clone());
        guard.state.protocol = Some(model.protocol_version());
        guard.state.status = ConnectionStatus::Handshaking;
    }
    push_state(app, sm);

    let channel = tokio::task::spawn_blocking(move || open_control_channel(mac, prefer_v2))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("Could not open the Sony control channel: {e}"))?;

    let (link, frames) = MdrLink::open(channel);
    tracing::info!("control channel open for {name} ({mac_str})");
    let stop = Arc::new(AtomicBool::new(false));
    let session = Arc::new(Session {
        link,
        frames: Mutex::new(Some(frames)),
        stop: stop.clone(),
    });

    {
        let mut guard = session_slot.lock().unwrap();
        // A concurrent reconnect (the watcher rebuild racing the UI's trigger_reconnect)
        // can reach this install with a session already in the slot. Stop the previous
        // link first: overwriting the slot alone would not tear it down, because
        // spawn_bootstrap holds an Arc clone that keeps the old session - and its
        // reader/writer threads plus control channel - alive. Stopping it winds those
        // threads down (alive() goes false, so the bootstrap loop exits and drops its
        // clone, running Session::drop), so exactly one live channel feeds the state.
        if let Some(previous) = guard.as_ref() {
            previous.link.stop();
        }
        *guard = Some(session.clone());
    }
    drop(stop);

    if enforce_a2dp {
        let _ = AudioEndpointSanitizer::enforce_stereo_a2dp(Some(&mac_str));
    }

    spawn_bootstrap(session.clone(), sm.clone(), app.clone());

    Ok(CommandResult {
        status: "ok".to_string(),
        message: Some(format!("Connected to {name} ({mac_str})")),
        wire_hex: None,
    })
}

#[tauri::command]
fn get_device_state(state: State<AppState>) -> HeadphoneState {
    state.sm.lock().unwrap().state.clone()
}

#[tauri::command]
fn get_app_config(state: State<AppState>) -> AppConfig {
    state.config.lock().unwrap().clone()
}

/// Expose the compiled version so the UI version badge/footer never drift from Cargo.toml.
#[tauri::command]
fn get_app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Live A2DP codec for the connected headset, read from the Alternative A2DP Driver registry.
/// Returns driver_present=false on a stock Microsoft stack, where the codec is not exposed.
#[tauri::command]
fn get_a2dp_codec(state: State<AppState>) -> serde_json::Value {
    let mac = state.sm.lock().unwrap().state.mac_address.clone();
    let report = xmcompanion_windows::read_alt_a2dp_codec(mac.as_deref());
    serde_json::to_value(report).unwrap_or_else(|_| serde_json::json!({}))
}

/// Persist the user's language preference for the next launch.
///
/// Backend localization is reserved and not yet used: the UI translates
/// entirely through the frontend I18N dictionary (ui/app.js), so this only
/// stores the chosen language. If native-rendered UI (tray menu, native
/// notifications) or CLI output ever needs translation, reintroduce a
/// backend locale bundle here.
#[tauri::command]
fn set_language(state: State<AppState>, lang: String) -> CommandResult {
    let mut cfg = state.config.lock().unwrap();
    cfg.language = lang;
    let _ = cfg.save_to_path(&state.config_path);
    CommandResult {
        status: "ok".to_string(),
        message: None,
        wire_hex: None,
    }
}

#[tauri::command]
fn complete_onboarding(state: State<AppState>) -> CommandResult {
    let mut cfg = state.config.lock().unwrap();
    cfg.onboarding_completed = true;
    let _ = cfg.save_to_path(&state.config_path);
    CommandResult {
        status: "ok".to_string(),
        message: None,
        wire_hex: None,
    }
}

#[tauri::command]
fn set_anc_mode(
    app: tauri::AppHandle,
    state: State<AppState>,
    payload: AncPayload,
) -> Result<CommandResult, String> {
    let mode = anc_mode_from_str(&payload.mode, payload.level, payload.focus_on_voice);
    // Echo the descriptors the headset itself reported, so the write is not ignored.
    let descriptor = state.sm.lock().unwrap().state.anc_descriptor;
    let wire = commands::build_v1_ncasm_set_with(&mode, descriptor);
    send_payload(&state.session, wire.clone())?;
    state.sm.lock().unwrap().state.anc = mode;
    push_state(&app, &state.sm);
    Ok(CommandResult {
        status: "ok".to_string(),
        message: None,
        wire_hex: Some(wire_of(&wire)),
    })
}

#[tauri::command]
fn set_equalizer(
    app: tauri::AppHandle,
    state: State<AppState>,
    payload: EqPayload,
) -> Result<CommandResult, String> {
    let eq = EqualizerState {
        preset: eq_preset_from_str(&payload.preset),
        bands: payload.bands,
    };
    let frames = commands::build_v1_equalizer_set(&eq);
    send_many(&state.session, &frames)?;
    state.sm.lock().unwrap().state.equalizer = eq;
    push_state(&app, &state.sm);
    Ok(CommandResult {
        status: "ok".to_string(),
        message: None,
        wire_hex: Some(
            frames
                .iter()
                .map(|f| wire_of(f))
                .collect::<Vec<_>>()
                .join(" | "),
        ),
    })
}

#[tauri::command]
fn set_dsee(
    app: tauri::AppHandle,
    state: State<AppState>,
    enabled: bool,
) -> Result<CommandResult, String> {
    let wire = commands::build_v1_dsee_set(enabled);
    send_payload(&state.session, wire.clone())?;
    state.sm.lock().unwrap().state.settings.audio.dsee = Some(enabled);
    push_state(&app, &state.sm);
    Ok(CommandResult {
        status: "ok".to_string(),
        message: None,
        wire_hex: Some(wire_of(&wire)),
    })
}

/// Start or cancel the NC optimizer calibration (OPT SET 0x84). `start` = true
/// begins the calibration, false cancels it. Progress is reported asynchronously
/// by the headset through the 0x85 NTFY, which updates `nc_optimizer_status`.
#[tauri::command]
fn set_nc_optimizer(state: State<AppState>, start: bool) -> Result<CommandResult, String> {
    let control = if start {
        commands::opcodes::OPT_CONTROL_START
    } else {
        commands::opcodes::OPT_CONTROL_CANCEL
    };
    let wire = commands::build_v1_nc_optimizer_set(control);
    send_payload(&state.session, wire.clone())?;
    Ok(CommandResult {
        status: "ok".to_string(),
        message: None,
        wire_hex: Some(wire_of(&wire)),
    })
}

#[tauri::command]
fn set_bluetooth_quality(
    app: tauri::AppHandle,
    state: State<AppState>,
    stable: bool,
) -> Result<CommandResult, String> {
    let wire = commands::build_v1_bluetooth_quality_set(stable);
    send_payload(&state.session, wire.clone())?;
    state
        .sm
        .lock()
        .unwrap()
        .state
        .settings
        .audio
        .stable_connection = Some(stable);
    push_state(&app, &state.sm);
    Ok(CommandResult {
        status: "ok".to_string(),
        message: Some(if stable {
            "Bluetooth: stable connection".to_string()
        } else {
            "Bluetooth: sound quality".to_string()
        }),
        wire_hex: Some(wire_of(&wire)),
    })
}

#[tauri::command]
fn set_touch_sensor(
    app: tauri::AppHandle,
    state: State<AppState>,
    enabled: bool,
) -> Result<CommandResult, String> {
    let wire = state.sm.lock().unwrap().set_v1_touch(enabled);
    send_payload(&state.session, wire.clone())?;
    push_state(&app, &state.sm);
    Ok(CommandResult {
        status: "ok".to_string(),
        message: None,
        wire_hex: Some(wire_of(&wire)),
    })
}

#[tauri::command]
fn set_pause_when_removed(
    app: tauri::AppHandle,
    state: State<AppState>,
    enabled: bool,
) -> Result<CommandResult, String> {
    let wire = commands::build_v1_pause_set(enabled);
    send_payload(&state.session, wire.clone())?;
    state.sm.lock().unwrap().state.settings.pause_when_removed = enabled;
    push_state(&app, &state.sm);
    Ok(CommandResult {
        status: "ok".to_string(),
        message: None,
        wire_hex: Some(wire_of(&wire)),
    })
}

#[tauri::command]
fn set_auto_off(
    app: tauri::AppHandle,
    state: State<AppState>,
    enabled: bool,
) -> Result<CommandResult, String> {
    let wire = commands::build_v1_auto_off_set(enabled);
    send_payload(&state.session, wire.clone())?;
    state.sm.lock().unwrap().state.settings.auto_power_off = enabled;
    push_state(&app, &state.sm);
    Ok(CommandResult {
        status: "ok".to_string(),
        message: None,
        wire_hex: Some(wire_of(&wire)),
    })
}

#[tauri::command]
fn set_speak_to_chat(
    app: tauri::AppHandle,
    state: State<AppState>,
    enabled: bool,
) -> Result<CommandResult, String> {
    let wire = commands::build_v1_speak_to_chat_set(enabled);
    send_payload(&state.session, wire.clone())?;
    state.sm.lock().unwrap().state.settings.speak_to_chat = enabled;
    push_state(&app, &state.sm);
    Ok(CommandResult {
        status: "ok".to_string(),
        message: None,
        wire_hex: Some(wire_of(&wire)),
    })
}

#[tauri::command]
fn power_off(state: State<AppState>) -> Result<CommandResult, String> {
    let wire = commands::build_v1_power_off();
    send_payload(&state.session, wire.clone())?;
    Ok(CommandResult {
        status: "ok".to_string(),
        message: Some("Power-off command sent".to_string()),
        wire_hex: Some(wire_of(&wire)),
    })
}

#[tauri::command]
fn refresh_state(app: tauri::AppHandle, state: State<AppState>) -> Result<CommandResult, String> {
    let payloads: Vec<Vec<u8>> = {
        let mut guard = state.sm.lock().unwrap();
        guard.state.reset_for_reconnect();
        let handshake = guard.build_handshake_frame();
        let queries = guard.build_query_frames();
        let mut all = vec![handshake];
        all.extend(queries);
        all
    };
    send_many(&state.session, &payloads)?;
    push_state(&app, &state.sm);
    Ok(CommandResult {
        status: "ok".to_string(),
        message: Some("State re-read from the headset".to_string()),
        wire_hex: None,
    })
}

#[tauri::command]
fn apply_sound_profile(
    app: tauri::AppHandle,
    state: State<AppState>,
    profile_name: String,
) -> Result<CommandResult, String> {
    let profile = {
        let cfg = state.config.lock().unwrap();
        cfg.profiles
            .iter()
            .find(|p| p.name == profile_name)
            .cloned()
            .ok_or_else(|| format!("Profile '{profile_name}' not found"))?
    };

    let eq = EqualizerState {
        preset: profile.equalizer.preset,
        bands: profile.equalizer.bands,
    };
    let descriptor = state.sm.lock().unwrap().state.anc_descriptor;
    let anc_wire = commands::build_v1_ncasm_set_with(&profile.anc, descriptor);
    let mut payloads = vec![anc_wire.clone()];
    payloads.extend(commands::build_v1_equalizer_set(&eq));
    send_many(&state.session, &payloads)?;

    {
        let mut guard = state.sm.lock().unwrap();
        guard.state.anc = profile.anc.clone();
        guard.state.equalizer = eq.clone();
    }
    {
        let mut cfg = state.config.lock().unwrap();
        cfg.active_profile = profile_name.clone();
        let _ = cfg.save_to_path(&state.config_path);
    }
    push_state(&app, &state.sm);

    Ok(CommandResult {
        status: "ok".to_string(),
        message: Some(format!("Applied profile: {profile_name}")),
        wire_hex: Some(
            payloads
                .iter()
                .map(|p| wire_of(p))
                .collect::<Vec<_>>()
                .join(" | "),
        ),
    })
}

#[tauri::command]
fn relaunch_setup_wizard() -> CommandResult {
    let script_path = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("setup-wizard.ps1")))
        .unwrap_or_else(|| PathBuf::from("setup-wizard.ps1"));
    let _ = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            &script_path.to_string_lossy(),
        ])
        .spawn();
    CommandResult {
        status: "ok".to_string(),
        message: Some("Launched Setup Wizard".to_string()),
        wire_hex: None,
    }
}

#[tauri::command]
fn trigger_uninstall() -> CommandResult {
    let script_path = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("uninstall.ps1")))
        .unwrap_or_else(|| PathBuf::from("uninstall.ps1"));
    let _ = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            &script_path.to_string_lossy(),
        ])
        .spawn();
    CommandResult {
        status: "ok".to_string(),
        message: Some("Launched Uninstallation Wizard".to_string()),
        wire_hex: None,
    }
}

#[tauri::command]
fn run_diagnostic_probe_in_terminal() -> CommandResult {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new("powershell")
            .args([
                "-NoExit",
                "-Command",
                &format!("& '{}' probe", exe.display()),
            ])
            .spawn();
    }
    CommandResult {
        status: "ok".to_string(),
        message: Some("Opened diagnostic probe in terminal".to_string()),
        wire_hex: None,
    }
}

#[tauri::command]
async fn get_connection_diagnostics(
    state: State<'_, AppState>,
) -> Result<ConnectionDiagnostics, String> {
    let mut diag = WindowsBluetoothManager::run_connection_diagnostics().await;
    let guard = state.sm.lock().unwrap();
    if diag.is_connected && guard.state.battery.reported {
        diag.battery_percent = Some(guard.state.battery.percentage);
    }
    Ok(diag)
}

#[tauri::command]
fn open_windows_settings(page: String) -> CommandResult {
    let uri = match page.as_str() {
        "bluetooth" => "ms-settings:bluetooth",
        "sound" => "ms-settings:sound",
        _ => "ms-settings:devices",
    };
    let _ = std::process::Command::new("explorer").arg(uri).spawn();
    CommandResult {
        status: "ok".to_string(),
        message: Some(format!("Opened {uri}")),
        wire_hex: None,
    }
}

#[tauri::command]
fn launch_pairing_wizard() -> CommandResult {
    if std::process::Command::new("DevicePairingWizard.exe")
        .spawn()
        .is_err()
    {
        let _ = std::process::Command::new("explorer")
            .arg("ms-settings-connectabledevices:devicediscovery")
            .spawn();
    }
    CommandResult {
        status: "ok".to_string(),
        message: Some("Launched Windows Device Pairing Wizard".to_string()),
        wire_hex: None,
    }
}

#[tauri::command]
fn open_add_device_flyout() -> CommandResult {
    let _ = std::process::Command::new("explorer")
        .arg("ms-settings-connectabledevices:devicediscovery")
        .spawn();
    CommandResult {
        status: "ok".to_string(),
        message: Some("Opened Windows Add Device flyout".to_string()),
        wire_hex: None,
    }
}

#[tauri::command]
fn should_open_pairing_assistant() -> bool {
    std::env::args().any(|a| a == "--pair" || a == "-p" || a == "--pairing")
}

#[tauri::command]
async fn trigger_reconnect(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<CommandResult, String> {
    // A live RFCOMM control channel is the strongest proof of connectivity: WinRT
    // cannot see the Sony service on this machine, so diagnostics alone would call
    // the headset disconnected even while it answers commands.
    let alive = {
        let guard = state.session.lock().unwrap();
        guard.as_ref().map(|s| s.link.alive()).unwrap_or(false)
    };
    tracing::info!("trigger_reconnect requested");
    if alive {
        let _ = send_payload(&state.session, commands::build_v1_battery_query());
        push_state(&app, &state.sm);
        return Ok(CommandResult {
            status: "ok".to_string(),
            message: Some("Control channel already open".to_string()),
            wire_hex: None,
        });
    }

    let enforce = state.config.lock().unwrap().enforce_a2dp_on_connect;
    match open_live_session(&app, &state.sm, &state.session, enforce).await {
        Ok(res) => Ok(res),
        Err(open_err) => {
            let diag = WindowsBluetoothManager::run_connection_diagnostics().await;
            let already_live = {
                let guard = state.session.lock().unwrap();
                guard.as_ref().map(|s| s.link.alive()).unwrap_or(false)
            };
            if already_live {
                tracing::warn!(
                    "reconnect failed but another path holds a live channel; keeping it"
                );
                push_state(&app, &state.sm);
                return Ok(CommandResult {
                    status: "ok".to_string(),
                    message: Some(
                        "Another connection already owns the control channel".to_string(),
                    ),
                    wire_hex: None,
                });
            }
            // Clear the slot under one lock hold: a concurrent watcher rebuild can
            // install a live session between the check above and this clear, and
            // wiping it would destroy the only working control channel.
            let kept_live = {
                let mut guard = state.session.lock().unwrap();
                let another_live = guard.as_ref().map(|s| s.link.alive()).unwrap_or(false);
                if !another_live {
                    *guard = None;
                }
                another_live
            };
            if kept_live {
                tracing::warn!("reconnect failed but a live session was installed during the attempt; keeping it");
                push_state(&app, &state.sm);
                return Ok(CommandResult {
                    status: "ok".to_string(),
                    message: Some(
                        "Another connection already owns the control channel".to_string(),
                    ),
                    wire_hex: None,
                });
            }
            {
                let mut sm = state.sm.lock().unwrap();
                sm.state.reset_for_reconnect();
                sm.state.status = ConnectionStatus::Disconnected;
            }
            push_state(&app, &state.sm);
            Ok(CommandResult {
                status: diag.status,
                message: Some(format!("{open_err} — {}", diag.message)),
                wire_hex: None,
            })
        }
    }
}

#[tauri::command]
fn enforce_a2dp(state: State<AppState>) -> CommandResult {
    let is_hands_free = AudioEndpointSanitizer::is_hands_free_active();
    let mac = state.sm.lock().unwrap().state.mac_address.clone();
    let switched = AudioEndpointSanitizer::enforce_stereo_a2dp(mac.as_deref());
    tracing::info!(is_hands_free, ?switched, "Audio endpoint audit performed");
    CommandResult {
        status: "ok".to_string(),
        message: Some(match switched {
            Ok(id) => format!("Enforced Stereo A2DP default endpoint ({id})"),
            Err(_) if is_hands_free => "Hands-Free profile detected and isolated".to_string(),
            Err(_) => "Stereo A2DP audio endpoint is active".to_string(),
        }),
        wire_hex: None,
    }
}

#[tauri::command]
fn set_enforce_a2dp_auto(state: State<AppState>, enabled: bool) -> CommandResult {
    let mut cfg = state.config.lock().unwrap();
    cfg.enforce_a2dp_on_connect = enabled;
    let res = cfg.save_to_path(&state.config_path);
    CommandResult {
        status: if res.is_ok() { "ok" } else { "error" }.to_string(),
        message: Some(format!("Auto-enforce A2DP on reconnect: {enabled}")),
        wire_hex: None,
    }
}

#[tauri::command]
fn set_autostart(state: State<AppState>, enabled: bool) -> CommandResult {
    let res = AutostartManager::set_autostart(enabled);
    if let Ok(mut cfg) = state.config.lock() {
        cfg.auto_connect_on_startup = enabled;
        let _ = cfg.save_to_path(&state.config_path);
    }
    CommandResult {
        status: if res.is_ok() { "ok" } else { "error" }.to_string(),
        message: res.err(),
        wire_hex: None,
    }
}

/// Follow the headset turning off and on so the window and the tray stay honest
/// without pressing Reconnect, like the phone app does.
/// Rebuild the session once the headset has answered nothing for this long.
const SILENT_LINK_TIMEOUT: Duration = Duration::from_secs(20);

fn spawn_link_watcher(
    app: tauri::AppHandle,
    sm: Arc<Mutex<StateMachine>>,
    session_slot: SessionSlot,
    config: Arc<Mutex<AppConfig>>,
) {
    std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().expect("watcher runtime");
        rt.block_on(async move {
            let mut was_connected = false;
            let mut rebuild_failures: u32 = 0;
            loop {
                let alive = {
                    let guard = session_slot.lock().unwrap();
                    guard
                        .as_ref()
                        .map(|s| s.link.alive() && !s.stop.load(Ordering::Relaxed))
                        .unwrap_or(false)
                };

                // A socket can stay open while the headset stops talking: Windows keeps
                // accepting writes into the stack, so `alive()` alone cannot detect the
                // "battery never updates / the ANC chip jumps back" failure. Rebuild the
                // session (fresh socket + handshake) whenever replies stop coming.
                let quiet = {
                    let guard = session_slot.lock().unwrap();
                    guard
                        .as_ref()
                        .map(|s| s.link.quiet_for())
                        .unwrap_or(Duration::ZERO)
                };
                if alive && quiet > SILENT_LINK_TIMEOUT {
                    tracing::warn!(
                        "control channel silent for {:.0}s with {} unanswered commands, rebuilding session",
                        quiet.as_secs_f32(),
                        session_slot
                            .lock()
                            .unwrap()
                            .as_ref()
                            .map(|s| s.link.silent_commands())
                            .unwrap_or(0)
                    );
                    let dead = session_slot.lock().unwrap().take();
                    if let Some(dead) = dead {
                        dead.link.stop();
                    }
                } else if alive {
                    // Publish what the replies produced since the last tick before asking
                    // again; the bootstrap thread may have finished before the UI attached
                    // its listener, so this is what keeps the dashboard honest.
                    push_state(&app, &sm);
                    let guard = session_slot.lock().unwrap();
                    if let Some(live) = guard.as_ref() {
                        live.link.send(&commands::build_v1_battery_query()).ok();
                    }
                    was_connected = true;
                }
                if !alive || quiet > SILENT_LINK_TIMEOUT {
                    let enforce = config.lock().unwrap().enforce_a2dp_on_connect;
                    match open_live_session(&app, &sm, &session_slot, enforce).await {
                        Ok(res) => {
                            tracing::info!("{:?}", res.message);
                            was_connected = true;
                            rebuild_failures = 0;
                        }
                        Err(_) => {
                            rebuild_failures = rebuild_failures.saturating_add(1);
                            if was_connected {
                                // A concurrent reconnect (trigger_reconnect) can install a
                                // live session while this attempt fails; check and clear
                                // under one lock hold so a working channel is never wiped.
                                let mut guard = session_slot.lock().unwrap();
                                let another_live = guard
                                    .as_ref()
                                    .map(|s| s.link.alive())
                                    .unwrap_or(false);
                                if !another_live {
                                    *guard = None;
                                }
                                drop(guard);
                                if !another_live {
                                    {
                                        let mut sm_guard = sm.lock().unwrap();
                                        sm_guard.state.reset_for_reconnect();
                                        sm_guard.state.status = ConnectionStatus::Disconnected;
                                    }
                                    push_state(&app, &sm);
                                    was_connected = false;
                                }
                            }
                        }
                    }
                }

                // Back off while rebuilds keep failing so a powered-off or out-of-range
                // headset is not probed every 5 s indefinitely; reset to the base poll on
                // success and cap the delay so recovery stays prompt once the link returns.
                let delay_secs = if rebuild_failures == 0 {
                    5
                } else {
                    (5u64 * 2u64.pow(rebuild_failures.min(4))).min(60)
                };
                tokio::time::sleep(Duration::from_secs(delay_secs)).await;
            }
        });
    });
}

fn main() {
    if let Some(path) = std::env::var_os("XM_LOG") {
        match std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
        {
            Ok(file) => tracing_subscriber::fmt()
                .with_writer(std::sync::Mutex::new(file))
                .with_ansi(false)
                .init(),
            Err(_) => tracing_subscriber::fmt::init(),
        }
    } else {
        tracing_subscriber::fmt::init();
    }

    let args: Vec<String> = std::env::args().collect();

    // 1. Diagnostic Probe CLI command
    if args.iter().any(|a| a == "probe" || a == "--probe") {
        let cli_path = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("xmcompanion-cli.exe")))
            .unwrap_or_else(|| PathBuf::from("xmcompanion-cli.exe"));
        if cli_path.exists() {
            let _ = std::process::Command::new(cli_path).arg("probe").status();
        } else {
            xmcompanion_windows::attach_parent_console();
            let rt = tokio::runtime::Runtime::new().expect("failed to create Tokio runtime");
            rt.block_on(async {
                xmcompanion_windows::run_diagnostic_probe().await;
            });
        }
        return;
    }

    // 2. Audio Sanitizer quick enforcement
    if args
        .iter()
        .any(|a| a == "--enforce-a2dp" || a == "enforce-a2dp")
    {
        let cli_path = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("xmcompanion-cli.exe")))
            .unwrap_or_else(|| PathBuf::from("xmcompanion-cli.exe"));
        if cli_path.exists() {
            let _ = std::process::Command::new(cli_path)
                .arg("enforce-a2dp")
                .status();
        } else {
            xmcompanion_windows::attach_parent_console();
            println!("Enforcing Windows Stereo (A2DP) default audio endpoint routing...");
            match AudioEndpointSanitizer::enforce_stereo_a2dp(None) {
                Ok(msg) => println!("Success! Default audio routed: {}", msg),
                Err(e) => eprintln!("Failed to enforce A2DP: {e}"),
            }
        }
        return;
    }

    // 3. Setup / Installer mode
    let is_explicit_gui = args.iter().any(|a| a == "--gui" || a == "--settings");
    let is_explicit_setup = args.iter().any(|a| a == "--setup" || a == "--install");
    let exe_name = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().to_lowercase()))
        .unwrap_or_default();
    let is_setup_exe = exe_name.contains("setup") || exe_name.contains("installer");

    if is_explicit_setup || (is_setup_exe && !is_explicit_gui) {
        let script = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("setup-wizard.ps1")))
            .unwrap_or_else(|| PathBuf::from("setup-wizard.ps1"));
        if script.exists() {
            let _ = std::process::Command::new("powershell")
                .args([
                    "-NoProfile",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-File",
                    &script.to_string_lossy(),
                ])
                .spawn();
            return;
        }
    }

    // 4. Uninstall mode
    if args.iter().any(|a| a == "--uninstall") {
        let script = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("uninstall.ps1")))
            .unwrap_or_else(|| PathBuf::from("uninstall.ps1"));
        let _ = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
                &script.to_string_lossy(),
            ])
            .spawn();
        return;
    }

    // 5. Help / CLI information
    if args.iter().any(|a| a == "--help" || a == "-h") {
        xmcompanion_windows::attach_parent_console();
        println!("XMCompanion — Sony Bluetooth Headphones System Tray Companion");
        println!("\nUsage: xmcompanion.exe [OPTIONS] [COMMAND]");
        println!("\nCommands:");
        println!("  probe              Probe local Bluetooth environment for paired Sony headphones and audio endpoints");
        println!("\nOptions:");
        println!("  --gui, --settings  Open the XMCompanion desktop control window (default)");
        println!("  --enforce-a2dp     Enforce high-resolution Stereo A2DP audio routing");
        println!("  --setup, --install Launch the guided Windows Setup Wizard");
        println!("  --uninstall        Launch the clean uninstallation wizard");
        println!("  -h, --help         Print help information");
        return;
    }

    let cfg_path = default_config_path();
    let loaded_cfg = AppConfig::load_from_path(&cfg_path);

    let app_state = AppState {
        sm: Arc::new(Mutex::new(StateMachine::new())),
        session: Arc::new(Mutex::new(None)),
        config: Arc::new(Mutex::new(loaded_cfg)),
        config_path: cfg_path,
    };

    tauri::Builder::default()
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            get_device_state,
            get_dashboard_snapshot,
            get_app_config,
            get_app_version,
            get_a2dp_codec,
            set_language,
            complete_onboarding,
            set_anc_mode,
            set_equalizer,
            set_dsee,
            set_nc_optimizer,
            set_bluetooth_quality,
            set_touch_sensor,
            set_pause_when_removed,
            set_auto_off,
            set_speak_to_chat,
            power_off,
            refresh_state,
            apply_sound_profile,
            trigger_reconnect,
            get_connection_diagnostics,
            open_windows_settings,
            launch_pairing_wizard,
            open_add_device_flyout,
            should_open_pairing_assistant,
            enforce_a2dp,
            set_enforce_a2dp_auto,
            set_autostart,
            relaunch_setup_wizard,
            trigger_uninstall,
            run_diagnostic_probe_in_terminal
        ])
        .setup(|app| {
            // Launched from the HKCU Run entry at Windows login: stay in the tray.
            let start_minimized = std::env::args().any(|arg| arg == "--minimized")
                || std::env::var_os("XM_START_MINIMIZED").is_some();
            if AutostartManager::is_enabled() && !AutostartManager::has_flag("--minimized") {
                // An older build registered the login entry without the flag; rewrite it.
                let _ = AutostartManager::set_autostart(true);
            }

            let tray_menu = build_tray_menu(app.handle(), "XMCompanion — Ready")?;

            let _tray = TrayIconBuilder::with_id("main_tray")
                .icon(tauri::include_image!("icons/tray-nc.png"))
                .tooltip("XMCompanion — Desktop Companion")
                .menu(&tray_menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                    "enforce_a2dp" => {
                        let _ = AudioEndpointSanitizer::enforce_stereo_a2dp(None);
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(window) = app.get_webview_window("main") {
                            let is_visible = window.is_visible().unwrap_or(false);
                            if is_visible {
                                let _ = window.hide();
                            } else {
                                let _ = window.show();
                                let _ = window.set_focus();
                            }
                        }
                    }
                })
                .build(app)?;

            if let Some(window) = app.get_webview_window("main") {
                if start_minimized {
                    let _ = window.hide();
                } else {
                    let _ = window.show();
                    let _ = window.unminimize();
                    let _ = window.center();
                    let _ = window.set_focus();
                }

                let win_clone = window.clone();
                window.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = win_clone.hide();
                    }
                });
            }

            let handle = app.handle().clone();
            let managed = app.state::<AppState>();
            spawn_link_watcher(
                handle,
                managed.sm.clone(),
                managed.session.clone(),
                managed.config.clone(),
            );

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running XMCompanion application");
}
