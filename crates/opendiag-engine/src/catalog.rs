//! What OpenDiag can do, with an honest status per function and platform.
//! Update this list (and docs/compatibility.md) when something is verified.

use opendiag_core::SupportStatus;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FunctionInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub risk_level: u8,
    pub windows: SupportStatus,
    pub android: SupportStatus,
    pub linux: SupportStatus,
    pub note: &'static str,
}

use SupportStatus::*;

pub const FUNCTIONS: &[FunctionInfo] = &[
    FunctionInfo { id: "connect_usb_serial", name: "Connect: USB / USB-C serial adapter", risk_level: 0, windows: ImplementedTested, android: ImplementedNotHardwareVerified, linux: ImplementedNotHardwareVerified, note: "Android uses the USB Host bridge (FTDI, CH34x, CP210x, PL2303, CDC-ACM)." },
    FunctionInfo { id: "connect_bluetooth_classic", name: "Connect: Bluetooth Classic adapter", risk_level: 0, windows: ImplementedNotHardwareVerified, android: ImplementedNotHardwareVerified, linux: PartiallyImplemented, note: "Windows: pair first, then pick its COM port. Linux: bind with rfcomm first." },
    FunctionInfo { id: "connect_ble", name: "Connect: Bluetooth Low Energy adapter", risk_level: 0, windows: Planned, android: Planned, linux: Planned, note: "Needs each adapter family's documented GATT service; planned for Phase 2." },
    FunctionInfo { id: "connect_wifi", name: "Connect: Wi-Fi / Ethernet (TCP) adapter", risk_level: 0, windows: ImplementedNotHardwareVerified, android: ImplementedNotHardwareVerified, linux: ImplementedNotHardwareVerified, note: "Automatic discovery is planned; enter the address (often 192.168.0.10:35000)." },
    FunctionInfo { id: "connect_j2534", name: "Connect: SAE J2534 PassThru", risk_level: 0, windows: Planned, android: Unsupported, linux: Unsupported, note: "J2534 drivers are Windows DLLs." },
    FunctionInfo { id: "connect_kline_raw", name: "Connect: raw K-line cable (KKL / FTDI), generic OBD-II over ISO 9141-2 and ISO 14230-4", risk_level: 0, windows: ImplementedNotHardwareVerified, android: ImplementedNotHardwareVerified, linux: ImplementedNotHardwareVerified, note: "OpenDiag drives the wake-up itself (fast init and 5-baud). USB cables only; Bluetooth cannot drive a K-line." },
    FunctionInfo { id: "honda_kline_wake", name: "Honda motorcycle K-line, experimental: wake-up and raw table reads (read only)", risk_level: 0, windows: PartiallyImplemented, android: PartiallyImplemented, linux: PartiallyImplemented, note: "Expert mode. Based on open-source projects; sources disagree on the wake-up; tables are not decoded; fault codes not implemented." },
    FunctionInfo { id: "j1939_read_codes", name: "Trucks, buses and machines (SAE J1939): active and previous fault codes (DM1/DM2), read only", risk_level: 0, windows: ImplementedNotHardwareVerified, android: ImplementedNotHardwareVerified, linux: ImplementedNotHardwareVerified, note: "ELM327 v1.4b or newer / STN adapter; most trucks need a 9-pin Deutsch to 16-pin cable. Codes are shown as SPN + failure mode; SPN names only for a few parameters." },
    FunctionInfo { id: "j1939_live_data", name: "Trucks, buses and machines (SAE J1939): engine values", risk_level: 0, windows: ImplementedNotHardwareVerified, android: ImplementedNotHardwareVerified, linux: ImplementedNotHardwareVerified, note: "Listens to broadcast values (engine speed, temperatures, oil pressure, fuel, battery) and requests hours, distance and VIN." },
    FunctionInfo { id: "adapter_probe", name: "Identify adapter and its capabilities", risk_level: 0, windows: ImplementedTested, android: ImplementedNotHardwareVerified, linux: ImplementedNotHardwareVerified, note: "ELM327 and STN (OBDLink) families." },
    FunctionInfo { id: "read_vehicle_info", name: "Read VIN, calibration IDs, ECU names", risk_level: 0, windows: ImplementedNotHardwareVerified, android: ImplementedNotHardwareVerified, linux: ImplementedNotHardwareVerified, note: "OBD service 09." },
    FunctionInfo { id: "read_dtcs", name: "Read stored, pending and permanent fault codes", risk_level: 0, windows: ImplementedTested, android: ImplementedNotHardwareVerified, linux: ImplementedNotHardwareVerified, note: "OBD services 03, 07, 0A." },
    FunctionInfo { id: "ev_battery_read", name: "Electric car battery: cell voltages, temperatures, State of Health (Renault Zoe phase 1 and 2)", risk_level: 0, windows: ImplementedTested, android: ImplementedNotHardwareVerified, linux: ImplementedNotHardwareVerified, note: "Manufacturer requests from the public CanZE definitions; needs an adapter that can address one control unit (ELM327 v1.4+, STN, vLinker)." },
    FunctionInfo { id: "renault_scan", name: "Renault whole car: fault codes, identification and live values of every control unit (Zoe phase 1 and 2)", risk_level: 0, windows: ImplementedNotHardwareVerified, android: ImplementedNotHardwareVerified, linux: ImplementedNotHardwareVerified, note: "Unit definitions from the public CanZE project. Only read requests; read-only diagnostic sessions (10 C0, 10 03) are opened after the person agrees, and closed again." },
    FunctionInfo { id: "buying_check", name: "Buying a car: checklist with a 0-100 score", risk_level: 0, windows: ImplementedNotHardwareVerified, android: ImplementedNotHardwareVerified, linux: ImplementedNotHardwareVerified, note: "Uses the standard scan, the EV battery reading and the Renault whole-car scan; everything else is answered by the person. A guide, not a professional inspection." },
    FunctionInfo { id: "read_misfire_counts", name: "Misfire counts per cylinder (OBD service 06)", risk_level: 0, windows: ImplementedNotHardwareVerified, android: ImplementedNotHardwareVerified, linux: ImplementedNotHardwareVerified, note: "CAN vehicles only; the car decides how often the counts update. Many diesels do not report them." },
    FunctionInfo { id: "read_freeze_frame", name: "Read freeze frame", risk_level: 0, windows: ImplementedTested, android: ImplementedNotHardwareVerified, linux: ImplementedNotHardwareVerified, note: "OBD service 02, frame 0." },
    FunctionInfo { id: "read_readiness", name: "Read MIL status and readiness monitors", risk_level: 0, windows: ImplementedTested, android: ImplementedNotHardwareVerified, linux: ImplementedNotHardwareVerified, note: "OBD service 01 PID 01." },
    FunctionInfo { id: "live_data", name: "Live data (standard PIDs)", risk_level: 0, windows: ImplementedTested, android: ImplementedNotHardwareVerified, linux: ImplementedNotHardwareVerified, note: "One PID per request; rate limited." },
    FunctionInfo { id: "clear_emission_dtcs", name: "Clear emissions-related fault codes", risk_level: 1, windows: ImplementedTested, android: ImplementedNotHardwareVerified, linux: ImplementedNotHardwareVerified, note: "OBD service 04, after reading and saving, with explicit confirmation and engine off." },
    FunctionInfo { id: "reports", name: "Save, reopen, compare and export reports (PDF, JSON, CSV, HTML)", risk_level: 0, windows: ImplementedTested, android: ImplementedNotHardwareVerified, linux: ImplementedNotHardwareVerified, note: "Fully local." },
    FunctionInfo { id: "guided_diagnostics", name: "Guided troubleshooting", risk_level: 0, windows: ImplementedNotHardwareVerified, android: ImplementedNotHardwareVerified, linux: ImplementedNotHardwareVerified, note: "Three general procedures so far." },
    FunctionInfo { id: "compat_database", name: "Compatibility database (local, submissions, moderation, snapshots)", risk_level: 0, windows: ImplementedNotHardwareVerified, android: ImplementedNotHardwareVerified, linux: ImplementedNotHardwareVerified, note: "Online sync with a community server is planned." },
    FunctionInfo { id: "uds_read", name: "Manufacturer modules (ABS, airbag, body…) via UDS, read only", risk_level: 0, windows: Planned, android: Planned, linux: Planned, note: "Phase 3." },
    FunctionInfo { id: "configuration", name: "Vehicle configuration / personalization", risk_level: 2, windows: Planned, android: Planned, linux: Planned, note: "Separate subsystem, off by default. No verified operations exist yet, so nothing can run." },
    FunctionInfo { id: "programming", name: "ECU programming, security access, immobiliser", risk_level: 4, windows: Unsupported, android: Unsupported, linux: Unsupported, note: "Not available in OpenDiag." },
];

pub fn status_for(f: &FunctionInfo, platform: &str) -> SupportStatus {
    match platform {
        "windows" => f.windows,
        "android" => f.android,
        _ => f.linux,
    }
}
