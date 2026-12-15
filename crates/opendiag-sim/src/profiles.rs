//! The demonstration vehicles. All are invented and labelled SIMULATED.

use opendiag_core::ObdProtocol;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VehicleKind {
    Car,
    Motorcycle,
    Van,
    Truck,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Engine {
    Petrol,
    Diesel,
    MotorcyclePetrol,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimEcu {
    /// CAN id the ECU answers from (e.g. 0x7E8), or the legacy source address (e.g. 0x10).
    pub address: u32,
    pub name: String,
    pub pids: Vec<u8>,
    pub stored: Vec<String>,
    pub pending: Vec<String>,
    pub permanent: Vec<String>,
    /// Code that caused the freeze frame.
    pub freeze_dtc: Option<String>,
    pub vin: Option<String>,
    pub calid: Option<String>,
    pub ecu_name: Option<String>,
    /// Readiness: monitors available (byte C of PID 01) and incomplete (byte D).
    pub monitors_available: u8,
    pub monitors_incomplete: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VehicleProfile {
    pub id: String,
    pub name: String,
    pub description: String,
    pub kind: VehicleKind,
    pub engine: Engine,
    pub protocol: ObdProtocol,
    pub year: u16,
    pub ecus: Vec<SimEcu>,
    /// Control units on a J1939 network (trucks, buses).
    #[serde(default)]
    pub j1939: Vec<SimJ1939Ecu>,
    /// An electric car's battery controller (manufacturer requests, see `ev.rs`).
    #[serde(default)]
    pub ev: Option<SimEvBattery>,
}

/// A simulated Renault Zoe (phase 1) battery: 96 cells, 12 temperature sensors.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimEvBattery {
    pub soh: u8,
    /// This cell sits lower than the others (cells counted from 1).
    pub weak_cell: u16,
    pub soc: f64,
    /// The battery's own km counter.
    pub km: u32,
    /// The car's odometer; more than `km` means the battery was fitted later.
    #[serde(default)]
    pub car_km: u32,
    /// 1 = Zoe phase 1 battery controller (11 bit, KWP 21), 2 = phase 2
    /// (29 bit, UDS 22 per value).
    #[serde(default = "phase_one")]
    pub phase: u8,
}

fn phase_one() -> u8 {
    1
}

/// A control unit on a simulated J1939 network.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimJ1939Ecu {
    pub address: u8,
    pub name: String,
    /// DM1/DM2 lamp byte (MIL, red stop, amber warning, protect: 2 bits each).
    pub lamps: u8,
    /// Active codes (DM1) and previously active codes (DM2): SPN, FMI, occurrences.
    pub active: Vec<(u32, u8, u8)>,
    pub previous: Vec<(u32, u8, u8)>,
    /// Parameter groups it broadcasts or answers (see `opendiag_j1939::PARAMS`).
    pub pgns: Vec<u32>,
    pub vin: Option<String>,
}

const PETROL_PIDS: &[u8] = &[
    0x01, 0x03, 0x04, 0x05, 0x06, 0x07, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x13, 0x14, 0x15,
    0x1C, 0x1F, 0x21, 0x2F, 0x31, 0x33, 0x42, 0x46, 0x49, 0x51, 0x5C,
];

pub fn all() -> Vec<VehicleProfile> {
    vec![
        car(),
        motorcycle(),
        multi_ecu(),
        legacy_car(),
        truck(),
        zoe(),
        zoe2(),
        zoe_no_obd(),
    ]
}

pub fn by_id(id: &str) -> Option<VehicleProfile> {
    all().into_iter().find(|p| p.id == id)
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

pub fn car() -> VehicleProfile {
    VehicleProfile {
        id: "sim-car".into(),
        name: "SIMULATED generic OBD-II petrol car".into(),
        description: "Modern passenger car on CAN (11 bit, 500 kbaud). Lean mixture and a cylinder 1 misfire stored, MIL on.".into(),
        kind: VehicleKind::Car,
        engine: Engine::Petrol,
        protocol: ObdProtocol::Can11_500,
        year: 2016,
        j1939: vec![],
        ev: None,
        ecus: vec![SimEcu {
            address: 0x7E8,
            name: "Engine".into(),
            pids: PETROL_PIDS.to_vec(),
            stored: s(&["P0171", "P0301"]),
            pending: s(&["P0300"]),
            permanent: s(&["P0301"]),
            freeze_dtc: Some("P0301".into()),
            vin: Some("SMLTD0CAR00000001".into()),
            calid: Some("SIMCAL-CAR-0001".into()),
            ecu_name: Some("ECM-EngineControl".into()),
            monitors_available: 0xE5,
            monitors_incomplete: 0x04,
        }],
    }
}

pub fn motorcycle() -> VehicleProfile {
    VehicleProfile {
        id: "sim-motorcycle".into(),
        name: "SIMULATED generic CAN motorcycle".into(),
        description: "Fuel-injected motorcycle on CAN (11 bit, 500 kbaud) through an adapter cable. Low system voltage stored.".into(),
        kind: VehicleKind::Motorcycle,
        engine: Engine::MotorcyclePetrol,
        protocol: ObdProtocol::Can11_500,
        year: 2021,
        j1939: vec![],
        ev: None,
        ecus: vec![SimEcu {
            address: 0x7E8,
            name: "Engine".into(),
            pids: vec![0x01, 0x04, 0x05, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x11, 0x1C, 0x42, 0x51],
            stored: s(&["P0562"]),
            pending: vec![],
            permanent: vec![],
            freeze_dtc: Some("P0562".into()),
            vin: Some("SMLTDMC0000000002".into()),
            calid: Some("SIMCAL-MC-0002".into()),
            ecu_name: Some("ECM-Motorcycle".into()),
            monitors_available: 0x21,
            monitors_incomplete: 0x00,
        }],
    }
}

pub fn multi_ecu() -> VehicleProfile {
    VehicleProfile {
        id: "sim-multi-ecu".into(),
        name: "SIMULATED diesel van with several ECUs".into(),
        description: "Diesel van on CAN (11 bit, 500 kbaud) with engine, transmission and a third emissions-related ECU.".into(),
        kind: VehicleKind::Van,
        engine: Engine::Diesel,
        protocol: ObdProtocol::Can11_500,
        year: 2019,
        j1939: vec![],
        ev: None,
        ecus: vec![
            SimEcu {
                address: 0x7E8,
                name: "Engine (diesel)".into(),
                pids: vec![0x01, 0x04, 0x05, 0x0B, 0x0C, 0x0D, 0x0F, 0x10, 0x11, 0x1C, 0x1F, 0x23, 0x2F, 0x31, 0x33, 0x42, 0x46, 0x51, 0x5E],
                stored: s(&["P2002", "P0401"]),
                pending: vec![],
                permanent: s(&["P2002"]),
                freeze_dtc: Some("P2002".into()),
                vin: Some("SMLTDVAN000000003".into()),
                calid: Some("SIMCAL-VAN-ENG".into()),
                ecu_name: Some("ECM-DieselEngine".into()),
                monitors_available: 0xC9,
                monitors_incomplete: 0x40,
            },
            SimEcu {
                address: 0x7E9,
                name: "Transmission".into(),
                pids: vec![0x01, 0x0D, 0x1C],
                stored: vec![],
                pending: s(&["P0730"]),
                permanent: vec![],
                freeze_dtc: None,
                vin: None,
                calid: Some("SIMCAL-VAN-TCM".into()),
                ecu_name: Some("TCM-Transmission".into()),
                monitors_available: 0x00,
                monitors_incomplete: 0x00,
            },
            SimEcu {
                address: 0x7EA,
                name: "Aftertreatment".into(),
                pids: vec![0x01, 0x1C, 0x46],
                stored: vec![],
                pending: vec![],
                permanent: vec![],
                freeze_dtc: None,
                vin: None,
                calid: Some("SIMCAL-VAN-ATC".into()),
                ecu_name: Some("ACM-Aftertreatment".into()),
                monitors_available: 0x00,
                monitors_incomplete: 0x00,
            },
        ],
    }
}

pub fn legacy_car() -> VehicleProfile {
    VehicleProfile {
        id: "sim-legacy".into(),
        name: "SIMULATED older petrol car (ISO 9141-2)".into(),
        description: "Early-2000s car on the K-line (ISO 9141-2). Catalyst efficiency code stored."
            .into(),
        kind: VehicleKind::Car,
        engine: Engine::Petrol,
        protocol: ObdProtocol::Iso9141_2,
        year: 2003,
        j1939: vec![],
        ev: None,
        ecus: vec![SimEcu {
            address: 0x10,
            name: "Engine".into(),
            pids: vec![
                0x01, 0x03, 0x04, 0x05, 0x06, 0x07, 0x0C, 0x0D, 0x0E, 0x0F, 0x11, 0x13, 0x14, 0x15,
                0x1C,
            ],
            stored: s(&["P0420"]),
            pending: vec![],
            permanent: vec![],
            freeze_dtc: Some("P0420".into()),
            vin: Some("SMLTDK91410000044".into()),
            calid: None,
            ecu_name: None,
            monitors_available: 0x65,
            monitors_incomplete: 0x00,
        }],
    }
}

/// A heavy truck that only talks J1939 (no OBD-II answers on the 16-pin socket
/// through generic requests): the J1939 page reads it.
pub fn truck() -> VehicleProfile {
    VehicleProfile {
        id: "sim-truck".into(),
        name: "SIMULATED heavy truck (J1939)".into(),
        description: "Diesel truck on J1939 (CAN 29 bit, 250 kbaud): engine, transmission and instrument cluster. Engine reports a coolant temperature code with the amber lamp on.".into(),
        kind: VehicleKind::Truck,
        engine: Engine::Diesel,
        protocol: ObdProtocol::Can29_250,
        year: 2018,
        ecus: vec![],
        j1939: vec![
            SimJ1939Ecu {
                address: 0x00,
                name: "Engine #1".into(),
                lamps: 0b0000_0100,
                active: vec![(110, 16, 3)],
                previous: vec![(168, 4, 1)],
                pgns: vec![0xF004, 0xFEEE, 0xFEEF, 0xFEF2, 0xFEF5, 0xFEF7, 0xFEE5],
                vin: Some("SMLTDTRK000000005".into()),
            },
            SimJ1939Ecu {
                address: 0x03,
                name: "Transmission #1".into(),
                lamps: 0,
                active: vec![],
                previous: vec![],
                pgns: vec![],
                vin: None,
            },
            SimJ1939Ecu {
                address: 0x17,
                name: "Instrument cluster #1".into(),
                lamps: 0,
                active: vec![],
                previous: vec![],
                pgns: vec![0xFEF1, 0xFEFC, 0xFEE0],
                vin: None,
            },
        ],
        ev: None,
    }
}

pub fn zoe() -> VehicleProfile {
    VehicleProfile {
        id: "sim-zoe".into(),
        name: "SIMULATED Renault Zoe (phase 1, 41 kWh)".into(),
        description: "Electric car whose OBD answers on CAN 29 bit, 500 kbaud, with a phase 1 Renault battery controller on 11-bit identifiers (the adapter has to switch): 96 cells, one of them (cell 37) lower than the rest, SOH 88 %. Answers almost no standard OBD-II requests, like a real electric car.".into(),
        kind: VehicleKind::Car,
        engine: Engine::Petrol,
        protocol: ObdProtocol::Can29_500,
        year: 2018,
        j1939: vec![],
        ev: Some(SimEvBattery {
            soh: 88,
            weak_cell: 37,
            soc: 72.5,
            km: 61_240,
            car_km: 98_530,
            phase: 1,
        }),
        ecus: vec![SimEcu {
            address: 0x7EC,
            name: "Electric Vehicle Controller".into(),
            pids: vec![0x0D, 0x46],
            stored: vec![],
            pending: vec![],
            permanent: vec![],
            freeze_dtc: None,
            vin: None,
            calid: None,
            ecu_name: None,
            monitors_available: 0,
            monitors_incomplete: 0,
        }],
    }
}

/// A first-generation Zoe that does not answer OBD-II at all (like the real
/// car): only the battery and vehicle controllers answer, on 11-bit CAN.
pub fn zoe_no_obd() -> VehicleProfile {
    let mut p = zoe();
    p.id = "sim-zoe-no-obd".into();
    p.name = "SIMULATED Renault Zoe (phase 1, no OBD-II)".into();
    p.description = "First-generation Zoe that does not answer standard OBD-II (connecting says UNABLE TO CONNECT), but its phase 1 battery controller answers on 11-bit CAN at 500 kbaud.".into();
    p.protocol = ObdProtocol::Can11_500;
    p.ecus = vec![];
    p
}

pub fn zoe2() -> VehicleProfile {
    VehicleProfile {
        id: "sim-zoe2".into(),
        name: "SIMULATED Renault Zoe (phase 2, 52 kWh)".into(),
        description: "Zoe phase 2 (2019 on): OBD, the vehicle controller (18DAF1DA) and the battery controller (18DAF1DB) all on CAN 29 bit, 500 kbaud, one request per cell. The battery came with the car (its km match the odometer); cell 12 sits low, SOH 83.05 %.".into(),
        kind: VehicleKind::Car,
        engine: Engine::Petrol,
        protocol: ObdProtocol::Can29_500,
        year: 2020,
        j1939: vec![],
        ev: Some(SimEvBattery {
            soh: 83,
            weak_cell: 12,
            soc: 41.0,
            km: 73_110,
            car_km: 73_260,
            phase: 2,
        }),
        ecus: vec![
            SimEcu {
                address: 0xDA,
                name: "Vehicle Control Module".into(),
                pids: vec![0x0D, 0x46],
                stored: vec![],
                pending: vec![],
                permanent: vec![],
                freeze_dtc: None,
                vin: None,
                calid: None,
                ecu_name: None,
                monitors_available: 0,
                monitors_incomplete: 0,
            },
            SimEcu {
                address: 0xDB,
                name: "Lithium Battery Controller".into(),
                pids: vec![],
                stored: vec![],
                pending: vec![],
                permanent: vec![],
                freeze_dtc: None,
                vin: None,
                calid: None,
                ecu_name: None,
                monitors_available: 0,
                monitors_incomplete: 0,
            },
        ],
    }
}
