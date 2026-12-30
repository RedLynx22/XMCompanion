# 05 — Roadmap & Milestone Tracker

> **Single Source of Truth**: Every milestone below maps 1:1 to a [GitHub Milestone](https://github.com/RedLynx22/XMCompanion/milestones) and tracked [GitHub Issues](https://github.com/RedLynx22/XMCompanion/issues).
>
> **Note on issue numbers**: references `#1`–`#19` in the closed milestones M0–M12 point to the upstream repository (`DooperDrew/xmcompanion`). Fork-native governance starts with M9 (fork issues #1–#2) and milestones M13–M17.

---

## Milestone M0: Protocol & Windows Audio Spike (`v0.1.0` — Closed)
- [x] **M0.1**: Document Sony MDR v1/v2 RFCOMM framing (`0x3E`..`0x3C`, `0x3D` byte stuffing, checksums) and Windows Core Audio `IMMDeviceEnumerator` / `IPolicyConfig` routing (`2026-10-25`, `#1`)
- [x] **M0.2**: Build `xmcompanion-cli probe` diagnostic tool to enumerate Bluetooth RFCOMM services and Windows audio endpoints (`2026-10-25`, `#1`)

## Milestone M1: Pure Core Protocol & State Machine (`v0.1.0` — Closed)
- [x] **M1.1**: Implement `crates/xmcompanion-core` with `#![forbid(unsafe_code)]`, canonical + byte-stuffed wire codec, and unit tests (`2026-10-25`, `#2`)
- [x] **M1.2**: Implement deterministic `HeadphoneStateMachine` for Battery, ANC/Ambient, 5-Band EQ, and Clear Bass (`2026-10-25`, `#2`)

## Milestone M2: WinRT Bluetooth RFCOMM Transport (`v0.1.0` / `v0.2.0` — Closed)
- [x] **M2.1**: Implement `WinRtRfcommTransport` in `crates/xmcompanion-windows/src/bluetooth.rs` using `RfcommDeviceService` and `StreamSocket` (`2026-10-25`, `#3`)

## Milestone M3: Windows Core Audio Endpoint Sanitizer (`v0.1.0` / `v0.2.0` — Closed)
- [x] **M3.1**: Enumerate active Windows render endpoints (`IMMDeviceEnumerator`) and classify Sony Stereo (`A2DP`) vs Hands-Free (`HFP`) (`2026-10-25`, `#4`)
- [x] **M3.2**: Implement `IPolicyConfig::SetDefaultEndpoint` in `AudioEndpointSanitizer::enforce_stereo_a2dp()` (`2026-10-25`, `#4`)

## Milestone M4: Tauri v2 System Tray & IPC Bridge (`v0.1.0` — Closed)
- [x] **M4.1**: Implement Tauri v2 system tray icon, context menu (`Open`, `Connect`, `Disconnect`, `Quit`), and single-instance mutex (`2026-10-25`, `#5`)

## Milestone M5: ANC, Ambient Sound & 5-Band Equalizer UI (`v0.1.0` / `v0.2.0` — Closed)
- [x] **M5.1**: Build glassmorphic dark UI for ANC/Wind/Ambient (1–20), Voice Passthrough, Clear Bass (`-10..+10`), and 5-band Equalizer (`2026-10-25`, `#6`, `#12`)
- [x] **M5.2**: Add 1-click Sound Profiles (*Focus*, *Office / Calls*, *Cinema / Bass Boost*, *Studio Reference*) and persistent `AppConfig` (`2026-10-25`, `#13`)

## Milestone M6: Bilingual Localization (`EN` / `IT`) & First-Run Onboarding (`v0.2.0` — Closed)
- [x] **M6.1**: Implement `crates/xmcompanion-core/src/i18n.rs` and `locales/en.toml` + `locales/it.toml` with live UI language switching (`2026-10-25`, `#7`, `#14`)
- [x] **M6.2**: Build First-Run Onboarding Wizard modal and interactive `setup.cmd` / `setup-wizard.ps1` (`2026-10-25`, `#14`)

## Milestone M7: Registry Autostart & Power Controls (`v0.2.0` — Closed)
- [x] **M7.1**: Implement `AutostartManager` (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run\SonyBridge`), Auto-Power Off, and Touch Sensor lock (`2026-10-25`, `#8`)

## Milestone M8: Release Packaging, Portable ZIP & Package Manifests (`v0.1.0` / `v0.2.0` — Closed)
- [x] **M8.1**: Build `scripts/package-release.ps1` and `scripts/generate-manifests.ps1` to produce `SonyBridge-v0.1.0-windows-x64.zip` and `SonyBridge-v0.2.0-windows-x64.zip` plus Scoop/WinGet manifests (`2026-10-25`, `#9`)

## Milestone M9: Empirical Physical Hardware QA on Sony WH-1000XM3 (`Open` — fork issues #1 / #2)
- [ ] **M9.1**: Empirical hardware validation on physical Sony WH-1000XM3 headphones (`xmcompanion-cli.exe probe`, live battery, ANC/Ambient transitions, 5-band EQ & Clear Bass, A2DP enforcement) (`Pending`, fork `#1`, upstream `#10`)
  - Partial evidence logged 2026-12-22: live bidirectional MDR session on a real WH-1000XM3 + NC Optimizer calibration verified end-to-end (row QA-15, see `docs/06-qa-and-validation.md` Evidence Log).
- [ ] **M9.2**: Power states, Windows sleep/resume, and Bluetooth out-of-range reconnection verification (`Pending`, fork `#2`, upstream `#11`)

## Milestone M10: Autonomous UI/UX & Accessibility Hardening (`v0.2.0` — Closed)
- [x] **M10.1**: Eliminate layout clipping on Architecture tab and viewport (`VIS-CLIP-005`) (`2026-10-27`, `#16`)
- [x] **M10.2**: Add explicit accessible names and ARIA labels to sliders, presets, and checkboxes (`A11Y-NAME-000`) (`2026-10-27`, `#17`)
- [x] **M10.3**: Fix First-Run Wizard button responsiveness, modal dismiss triggers, and MDR wire frame emission (`UX-DEAD-BTN-013`) (`2026-10-27`, `#18`)
- [x] **M10.4**: Elevate color contrast across inactive tabs, secondary buttons, and chips for WCAG AA conformance (`VIS-CONTRAST-007`) (`2026-10-27`, `#19`)

## Milestone M11: Multi-Model Expansion & Community Ecosystem (`v0.2.0` — Closed)
- [x] **M11.1**: Document multi-agent engineering methodology, UX evolution, and community packaging strategy (`2026-10-25`, `#15`)

## Milestone M12: Single Unified Executable, Dynamic Tray Telemetry & Setup Ergonomics (`v0.3.0` — Closed)
- [x] **M12.1**: Unified Single-Binary CLI Dispatch: embed diagnostic probe (`probe`), A2DP enforcement (`--enforce-a2dp`), and setup/uninstall flags into `xmcompanion-app.exe` with console attachment (`2026-10-31`)
- [x] **M12.2**: Dynamic System Tray Telemetry: real-time `main_tray` tooltip updates on ANC/ambient mode transitions, sound profile switches, and battery telemetry (`2026-10-31`)
- [x] **M12.3**: In-App Maintenance & Guided Tools: added Re-run Wizard, Run Probe, and Clean Uninstall triggers inside the Windows & Power settings panel (`2026-10-31`)
- [x] **M12.4**: Single-Binary Distribution & Packaging Overhaul: updated `scripts/package-release.ps1` to produce standalone installer (`XMCompanion-Setup.exe`) and single-binary clean portable archive (`XMCompanion-v0.3.0-portable.zip`) (`2026-10-31`)
- [x] **M12.5**: GitHub Governance & Spec Synchronization: added `.github/ISSUE_TEMPLATE/qa_verification.yml`, aligned release workflows, and authored `docs/retrospective.md` (`2026-10-31`)
- [x] **M12.6**: Repository Rebranding & GitHub Discoverability: adapted narrative, UI, desktop window, tray, AppData paths, setup wizard, and packaging to `XMCompanion`; vendored scripts via `.gitattributes` to restore Rust as #1 language (63.2%) (`2026-11-02`)

## Milestone M13: XMCompanion Rebrand & Live MDR Session (`v0.4.0` — Closed)
- [x] **M13.1**: Rebrand SonyBridge → XMCompanion with safe migration (legacy AppData/registry fallback) and MIT dual copyright attribution (`2026-12-20`, `9bbe0ef`, `c45a68e`)
- [x] **M13.2**: WinSock RFCOMM transport with MDR session + ACK watchdog; A2DP audio routing, minimized autostart and diagnostic probe (`2026-12-20`, `991c37f`, `37c1cd8`)
- [x] **M13.3**: Guided Headphone Pairing Assistant (in-app + setup-wizard completion screen) with native Windows pairing triggers and live BLE vs Classic discovery (`2026-12-20`, `065b1f2`, `73a0121`)
- [x] **M13.4**: Dashboard over the live MDR session, dynamic tray telemetry and real sound profiles; unified CLI tooling (probe/status/set/raw/monitor) (`2026-12-20`, `599ff0e`, `f1f9a40`)
- [x] **M13.5**: Real Inno Setup installer (`XMCompanion-Setup.exe`) + portable zip; MDR v1 protocol fixes verified against a real WH-1000XM3 (`2026-12-20`, `8043e4a`)

## Milestone M14: Live Codec Telemetry & Update Checker (`v0.5.0` — Closed)
- [x] **M14.1**: Live A2DP codec indicator (Alternative A2DP Driver) + GitHub Releases update checker (`2026-12-20`, `96d16e6`)
- [x] **M14.2**: Displayed app version derived from the build instead of hardcoded (`2026-12-20`, `866b940`)
- [x] **M14.3**: Distribution consolidated to GitHub Releases only (WinGet/Scoop manifests removed) (`2026-12-20`, `08de451`)

## Milestone M15: NC Optimizer & Discovery Queries (`v0.5.1` — Closed)
- [x] **M15.1**: Noise-Canceling Optimization: calibration start/cancel from the PC with live progress (opcodes `0x80`–`0x85`); verified end-to-end on a physical WH-1000XM3 (`2026-12-22`, `2389ff8`)
- [x] **M15.2**: Read-only MDR discovery queries (codec, DSEE, firmware); FW_UPDATE documented as deliberately not implemented (ADR 0002) (`2026-12-22`, `47241d0`)
- [x] **M15.3**: Firmware version badge in the device header; mutant-guard tests for MDR protocol parsing (`2026-12-22`, `9a2ccbd`, `038e2a5`)

## Milestone M16: Reliability, Full i18n & Hardening (`v0.5.2` — Closed)
- [x] **M16.1**: Full i18n coverage for static + dynamic strings with Spanish (es) locale; unused backend locale bundles removed (`2026-12-23`, `834d878`, `906174a`, `57deafe`)
- [x] **M16.2**: Wire reliability: single-unescape frame decoding, connection race fixes, touch-probe drain, bounded assembly buffer, exponential reconnect backoff, deterministic thread shutdown, atomic config writes (`2026-12-23`, `f2998b2`, `08b3fd2`, `40db4d5`, `7196779`, `04cf84e`, `4b631da`, `b1ef6b1`)
- [x] **M16.3**: CLI safety: refuse firmware-update opcodes `0x36`/`0x37` in the `raw` escape hatch (ADR 0002) (`2026-12-23`, `e01efee`)

## Milestone M17: Post-0.5.2 Hardening & Refactor (`Closed` — ships with the next release)
- [x] **M17.1**: Hands-Free treated as active only when it is the default audio endpoint (`2026-12-23`, `7fa9c59`)
- [x] **M17.2**: Per-control debounce timers — each debounced control owns its own timer (`2026-12-23`, `7568cb1`)
- [x] **M17.3**: FrameAssembler lifted into `xmcompanion-core` and reused by the CLI monitor and the Windows link reader loop (`2026-12-23`, `ff1b29c`, `bbea7a9`)
