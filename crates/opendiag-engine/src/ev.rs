//! Electric-car battery: cell voltages, temperatures and State of Health
//! from the manufacturer's battery controller, using the bundled definitions
//! (`opendiag_knowledge::ev`). Read only: every request goes through the
//! driver's safety check like any other.

use crate::{vehicle_of, Engine, EngineError, Result};
use opendiag_core::ObdProtocol;
use opendiag_driver::DriverError;
use opendiag_knowledge::ev::{self, EvBatteryDefinition};
use opendiag_obd::response::NegativeResponse;
use opendiag_obd::EcuMessage;
use opendiag_store::compat::TestResult;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvValue {
    pub key: String,
    pub name: String,
    pub value: Option<f64>,
    pub unit: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvCellStat {
    pub cell: u16,
    pub volts: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvBatteryReport {
    pub simulated: bool,
    pub definition: String,
    pub definition_name: String,
    /// The definition's verification status, e.g. "not_hardware_verified".
    pub status: String,
    pub source_url: String,
    /// The battery controller answered.
    pub supported: bool,
    pub reason: Option<String>,
    pub values: Vec<EvValue>,
    /// Cell voltages, cell 1 first; `None` = not read.
    pub cells: Vec<Option<f64>>,
    pub lowest: Option<EvCellStat>,
    pub highest: Option<EvCellStat>,
    pub average: Option<f64>,
    /// Highest minus lowest cell, in millivolts.
    pub spread_mv: Option<f64>,
    /// Sum of the cell voltages.
    pub pack_volts: Option<f64>,
    pub temperatures: Vec<Option<f64>>,
    pub notes: Vec<String>,
    pub at_ms: i64,
}

/// The bundled battery definitions (id, name) for the UI.
pub fn ev_definitions() -> Vec<(String, String)> {
    ev::bundled().into_iter().map(|d| (d.id, d.name)).collect()
}

fn hex_id(s: &str) -> Option<u32> {
    u32::from_str_radix(s, 16).ok()
}

fn answer_to<'a>(msgs: &'a [EcuMessage], rx: &str, req: &[u8]) -> Option<&'a EcuMessage> {
    msgs.iter().find(|m| {
        m.ecu.eq_ignore_ascii_case(rx)
            && m.data.len() >= req.len()
            && m.data[0] == req[0].wrapping_add(0x40)
            && m.data[1..req.len()] == req[1..]
    })
}

impl Engine {
    pub fn ev_battery_read(&mut self, definition: &str) -> Result<EvBatteryReport> {
        let def: EvBatteryDefinition = ev::bundled()
            .into_iter()
            .find(|d| d.id == definition)
            .ok_or_else(|| {
                EngineError::Invalid(format!("Unknown battery definition {definition}."))
            })?;
        let c = vehicle_of(&mut self.conn)?;
        let mut r = EvBatteryReport {
            simulated: c.simulated(),
            definition: def.id.clone(),
            definition_name: def.name.clone(),
            status: def.status.clone(),
            source_url: def.provenance.url.clone(),
            supported: false,
            reason: None,
            values: vec![],
            cells: vec![],
            lowest: None,
            highest: None,
            average: None,
            spread_mv: None,
            pack_volts: None,
            temperatures: vec![],
            notes: vec![],
            at_ms: chrono::Utc::now().timestamp_millis(),
        };
        // The battery units use 11-bit identifiers at 500 kbaud; a car whose OBD
        // answers on 29 bit at the same speed (the Zoe does) is fine: the adapter
        // switches for these requests and back afterwards.
        if !matches!(
            c.drv.protocol(),
            Some(ObdProtocol::Can11_500 | ObdProtocol::Can29_500)
        ) {
            r.reason = Some(format!(
                "The car is connected over {}. {} answers on CAN at 500 kbaud only, so this is probably another car.",
                c.drv.protocol().map(|p| p.label().to_string()).unwrap_or_else(|| "an unknown protocol".into()),
                def.name
            ));
            return Ok(r);
        }

        // One request each; the answers are decoded below.
        let mut answers: BTreeMap<(String, String), Vec<u8>> = BTreeMap::new();
        let mut adapter_refused: Option<String> = None;
        let mut any_answer = false;
        for (ecu_id, req_hex) in def.requests() {
            let (Some(ecu), Some(req)) = (def.ecu(&ecu_id), ev::request_bytes(&req_hex)) else {
                continue;
            };
            let (Some(tx), Some(rx)) = (hex_id(&ecu.tx), hex_id(&ecu.rx)) else {
                continue;
            };
            match c.req_to(tx, rx, &req) {
                Ok(msgs) => {
                    any_answer = true;
                    if let Some(m) = answer_to(&msgs, &ecu.rx, &req) {
                        answers.insert((ecu_id.clone(), req_hex.clone()), m.data.clone());
                    } else if let Some(n) =
                        msgs.iter().find_map(|m| NegativeResponse::parse(&m.data))
                    {
                        r.notes
                            .push(format!("{} refused {req_hex}: {}.", ecu.name, n.meaning()));
                    } else {
                        r.notes
                            .push(format!("{}: unexpected answer to {req_hex}.", ecu.name));
                    }
                }
                Err(DriverError::Unsupported(what)) => {
                    adapter_refused = Some(what);
                    break;
                }
                Err(DriverError::NoData) => r
                    .notes
                    .push(format!("{}: no answer to {req_hex}.", ecu.name)),
                Err(e) => r.notes.push(format!("{}: {e}", ecu.name)),
            }
        }
        if let Some(what) = adapter_refused {
            r.reason = Some(format!(
                "The adapter cannot address a single control unit (it refused \"{what}\"). An ELM327 v1.4 or newer, STN/OBDLink or vLinker adapter is needed."
            ));
            self.record_result(
                "ev_battery_read",
                TestResult::Fails,
                "adapter cannot address a control unit",
            );
            return Ok(r);
        }
        let lbc_answered = answers.keys().any(|(e, _)| *e == def.cells.ecu);
        if !lbc_answered {
            r.reason = Some(if any_answer {
                "The battery controller answered but sent none of the expected data. This may be a different model or battery.".into()
            } else {
                format!(
                    "No answer from the battery controller. Is this a {}, and is the car switched on (not just unlocked)?",
                    def.name
                )
            });
            self.record_result(
                "ev_battery_read",
                TestResult::NotSupported,
                "no answer from the battery controller",
            );
            return Ok(r);
        }
        r.supported = true;

        let get = |ecu: &str, req: &str| answers.get(&(ecu.to_string(), req.to_string()));
        for f in &def.fields {
            let value = get(&f.ecu, &f.request)
                .and_then(|d| ev::scaled(d, f.start_bit, f.end_bit, f.resolution, f.offset));
            r.values.push(EvValue {
                key: f.key.clone(),
                name: f.name.clone(),
                value,
                unit: f.unit.clone(),
            });
        }
        let total: u16 = def.cells.groups.iter().map(|g| g.count).sum();
        r.cells = vec![None; total as usize];
        for g in &def.cells.groups {
            let Some(d) = get(&def.cells.ecu, &g.request) else {
                continue;
            };
            for i in 0..g.count {
                let s = g.start_bit + i as u32 * def.cells.bits;
                let idx = (g.first_cell + i - 1) as usize;
                if idx < r.cells.len() {
                    r.cells[idx] =
                        ev::scaled(d, s, s + def.cells.bits - 1, def.cells.resolution, 0);
                }
            }
        }
        let read: Vec<(u16, f64)> = r
            .cells
            .iter()
            .enumerate()
            .filter_map(|(i, v)| v.map(|v| (i as u16 + 1, v)))
            .collect();
        if !read.is_empty() {
            let lo = read
                .iter()
                .copied()
                .fold(read[0], |a, b| if b.1 < a.1 { b } else { a });
            let hi = read
                .iter()
                .copied()
                .fold(read[0], |a, b| if b.1 > a.1 { b } else { a });
            let sum: f64 = read.iter().map(|x| x.1).sum();
            r.lowest = Some(EvCellStat {
                cell: lo.0,
                volts: lo.1,
            });
            r.highest = Some(EvCellStat {
                cell: hi.0,
                volts: hi.1,
            });
            r.average = Some(sum / read.len() as f64);
            r.spread_mv = Some(((hi.1 - lo.1) * 1000.0).round());
            if read.len() == r.cells.len() {
                r.pack_volts = Some((sum * 100.0).round() / 100.0);
            } else {
                r.notes.push(format!(
                    "{} of {} cells were read.",
                    read.len(),
                    r.cells.len()
                ));
            }
        }
        let t = &def.temperatures;
        if let Some(d) = get(&t.ecu, &t.request) {
            r.temperatures = (0..t.count)
                .map(|k| {
                    let s = t.start_bit + k as u32 * t.step_bits;
                    ev::scaled(d, s, s + t.bits - 1, t.resolution, t.offset)
                })
                .collect();
        }
        self.record_result(
            "ev_battery_read",
            if read.len() == r.cells.len() {
                TestResult::Works
            } else {
                TestResult::Partial
            },
            "",
        );
        Ok(r)
    }
}
