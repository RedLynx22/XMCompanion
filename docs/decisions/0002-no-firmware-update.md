# ADR 0002 — Do not implement the firmware-update (UPDT) command family

- **Status:** Accepted
- **Date:** 2026-12-22
- **Deciders:** user / lead agent

## Context

Reverse-engineering the Sony Sound Connect APK (`com.sony.songpal.mdr` 13.3.1) surfaced the
MDR v1 **UPDT** command family, which drives over-the-air firmware updates on the headset:

| Opcode | Direction | Meaning |
|---|---|---|
| `0x34` | GET | `UPDT_GET_FIRMWARE_INFO` — query current/target firmware state |
| `0x35` | RET | `UPDT_RET_FIRMWARE_INFO` |
| `0x36` | SET | `UPDT_SET_UPDATE` — push/trigger a firmware update |
| `0x37` | RET | `UPDT_RET_UPDATE` |

The WH-1000XM3 declares `FW_UPDATE` in its support-function list (`0x07` reply), so the
device does answer these opcodes. `docs/01-vision.md` already lists "Firmware flashing /
over-the-air firmware update installation (risk of bricking physical hardware)" as a v1
non-goal.

## Options

| Option | Pros | Cons |
|---|---|---|
| A. Implement the full UPDT family | Parity with the Sony app | Risk of bricking the headset; large, hard-to-test binary transfer protocol; no user value for a companion app |
| B. Implement read-only `0x34` (firmware info) only | Shows update state | Still invites a half-built update path; the read is already covered by `0x05`/`0x02` (firmware version) |
| C. Document only, do not implement | Zero bricking risk; keeps scope honest | Feature gap vs. the Sony app (accepted) |

## Decision

**Option C — document only.** XMCompanion will never send `0x36`/`0x37` (or any command that
initiates or transfers firmware). The firmware version is already surfaced read-only through
the device-info query (`0x04`/`0x05`, inquired type `0x02`), which is all the dashboard needs.

## Consequences

- The UPDT opcodes stay **unimplemented** in `commands.rs`; no builder/parser exists for them,
  so there is no code path that can trigger an update.
- If a future release ever revisits this, it must be a separate, explicitly user-consented
  decision with a tested, reversible transfer protocol — not a silent addition.
- Read-only discovery (support function, device info, upscaling effect, audio codec) is
  implemented and safe; see `ANALISIS_APKM_funciones_xm3.md` for the verified command table.