# 08 — Community Growth, Distribution & Multi-Model Roadmap

This document serves as the **strategic master plan and distribution guide** for **XMCompanion**, distributed through GitHub Releases and the Sony wireless audio ecosystem.

---

## 1. Strategic Roadmap

```mermaid
flowchart TD
    subgraph PHASE1["Phase 1: Frictionless Distribution (GitHub Releases)"]
        P1["Standalone Setup Wizard (XMCompanion-Setup.exe / setup-wizard.ps1)"]
        P2["Zero-Build Portable ZIP (XMCompanion-vX.Y.Z-portable.zip)"]
    end

    subgraph PHASE2["Phase 2: Empirical Hardware Validation (Milestone M9)"]
        Q1["WH-1000XM3 Live RFCOMM & DSP Validation (#10)"]
        Q2["Windows Modern Standby Sleep/Resume & Reconnect (#11)"]
        Q3["Community Crowdsourced Hardware QA Reports (hardware_qa_report.md)"]
    end

    subgraph PHASE3["Phase 3: Multi-Sony-Model Expansion"]
        M1["WH-1000XM4: Speak-to-Chat & Multipoint Device Pairing Management"]
        M2["WH-1000XM5: MDR v2 Auto NC Optimizer & 6-Band EQ Support"]
        M3["WF-1000XM4 / WF-1000XM5: Left/Right/Case Independent Battery Telemetry"]
    end

    PHASE1 --> PHASE2 --> PHASE3
```

---

## 2. Pillar 1: Frictionless Distribution Channels

### 2.1 GitHub Releases: Portable ZIP & Setup Wizard
Every GitHub Release attaches `XMCompanion-v<version>-portable.zip` containing:
- `xmcompanion-app.exe` — Native Windows 10/11 system tray companion
- `xmcompanion-cli.exe` — Headless Bluetooth RFCOMM & Core Audio diagnostic CLI
- `setup.cmd` & `setup-wizard.ps1` — Zero-elevation Windows Forms graphical setup wizard (`-Silent`, `-NoGui`)
- `install.ps1`, `uninstall.ps1` & `installer.iss` — User-space installer, uninstaller, and Inno Setup script
- `locales/en.toml` & `locales/it.toml` — Bilingual English and Italian UI strings
- `README.md`, `user-guide.md`, `CHANGELOG.md`, `LICENSE`

---

## 3. Competitive Value Proposition

| Solution | Price | Idle RAM | Kernel Drivers Required? | Hardware 5-Band EQ & Clear Bass? | Auto A2DP Stereo Enforcement? |
|---|---|---|---|---|---|
| **XMCompanion** | **Free & Open Source (MIT)** | **`~22 MB` (`0%` CPU)** | **No (100% User-Mode)** | **Yes (Direct EEPROM `0x58`)** | **Yes (`IPolicyConfig` COM)** |
| Windows Built-In Bluetooth | Free | N/A | Inbox | No | No (defaults to muffled HFP on mic use) |
| Paid Third-Party Tray Apps | $10–$25 | 40–150 MB | Often Virtual Audio Driver | Partial | Manual |
