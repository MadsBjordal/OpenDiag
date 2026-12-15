//! Electric-car battery: cell voltages, temperatures and State of Health
//! from the manufacturer's battery controller, using the bundled definitions
//! (`opendiag_knowledge::ev`). Read only: every request goes through the
//! driver's safety check like any other.

use crate::{adapter_of, Engine, EngineError, Result};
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

/// An identification text from a control unit (e.g. the battery's number).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvTextValue {
    pub key: String,
    pub name: String,
    pub value: Option<String>,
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
    /// Identification texts (battery number and the like).
    #[serde(default)]
    pub texts: Vec<EvTextValue>,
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
    /// The car's odometer against the battery's own km counter.
    #[serde(default)]
    pub mileage: Option<EvMileage>,
    /// Without a battery km counter: the battery's lifetime energy against the
    /// car's odometer.
    #[serde(default)]
    pub energy_check: Option<EvEnergyCheck>,
    pub notes: Vec<String>,
    pub at_ms: i64,
}

/// The car's odometer next to the battery's km counter. The battery controller
/// counts only the km driven with this battery fitted, so a battery with far
/// fewer km than the car was most likely fitted later (replaced or upgraded);
/// one with more came from a car that had driven further. A hint, not proof:
/// a replaced vehicle controller or a reset counter gives the same picture.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvMileage {
    pub car_km: f64,
    pub battery_km: f64,
    /// Car minus battery.
    pub difference_km: f64,
    /// "match", "battery_fewer" or "battery_more".
    pub verdict: String,
    /// Energy through the battery per 100 km of the battery's own km.
    pub kwh_per_100km: Option<f64>,
}

/// The battery's lifetime discharged energy against the car's odometer, for
/// batteries without a usable km counter (Zoe phase 2). A battery that has
/// given far too little energy for the car's km was most likely fitted later.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvEnergyCheck {
    pub car_km: f64,
    pub battery_kwh: f64,
    /// Battery energy per 100 km of the car's odometer.
    pub kwh_per_100km: f64,
    /// "match", "battery_younger", "unclear" or "high".
    pub verdict: String,
    /// Km the battery's energy covers at 25 and at 13 kWh per 100 km.
    pub battery_km_low: f64,
    pub battery_km_high: f64,
}

/// Electric cars use roughly 13–25 kWh per 100 km at the battery (heating and
/// motorway at the top). Below 10 the battery cannot have done the car's km;
/// 10–12 is unclear; above 30 is unusual (the counter may count differently).
pub fn energy_check(car_km: f64, battery_kwh: f64) -> Option<EvEnergyCheck> {
    if !((1_000.0..KM_LIMIT).contains(&car_km) && battery_kwh > 0.0) {
        return None;
    }
    let per100 = battery_kwh / car_km * 100.0;
    let verdict = if per100 < 10.0 {
        "battery_younger"
    } else if per100 < 12.0 {
        "unclear"
    } else if per100 <= 30.0 {
        "match"
    } else {
        "high"
    };
    Some(EvEnergyCheck {
        car_km,
        battery_kwh,
        kwh_per_100km: (per100 * 10.0).round() / 10.0,
        verdict: verdict.into(),
        battery_km_low: (battery_kwh / 25.0).round() * 100.0,
        battery_km_high: (battery_kwh / 13.0).round() * 100.0,
    })
}

/// Counters above this are read errors, not distances.
const KM_LIMIT: f64 = 2_000_000.0;

/// Compares the car's and the battery's km. Within 1,000 km or 2 % of the
/// car's odometer counts as the same.
pub fn compare_mileage(
    car_km: f64,
    battery_km: f64,
    battery_kwh: Option<f64>,
) -> Option<EvMileage> {
    if !(car_km > 0.0 && car_km < KM_LIMIT && (0.0..KM_LIMIT).contains(&battery_km)) {
        return None;
    }
    let difference_km = car_km - battery_km;
    let margin = (car_km * 0.02).max(1_000.0);
    let verdict = if difference_km.abs() <= margin {
        "match"
    } else if difference_km > 0.0 {
        "battery_fewer"
    } else {
        "battery_more"
    };
    let kwh_per_100km = battery_kwh
        .filter(|k| *k > 0.0 && battery_km >= 100.0)
        .map(|k| (k / battery_km * 1000.0).round() / 10.0);
    Some(EvMileage {
        car_km,
        battery_km,
        difference_km,
        verdict: verdict.into(),
        kwh_per_100km,
    })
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
    /// Reads the battery with one definition, or with `"auto"` the first bundled
    /// definition whose battery controller answers (those addressed the way the
    /// car's OBD answers first).
    pub fn ev_battery_read(&mut self, definition: &str) -> Result<EvBatteryReport> {
        if definition != "auto" {
            return self.ev_battery_read_one(definition);
        }
        let proto = adapter_of(&mut self.conn)?.drv.protocol();
        let mut defs = ev::bundled();
        let native = |d: &EvBatteryDefinition| match proto {
            Some(ObdProtocol::Can29_500) => d.protocol == "can29_500",
            _ => d.protocol == "can11_500",
        };
        defs.sort_by_key(|d| !native(d));
        let mut first: Option<EvBatteryReport> = None;
        let mut tried = vec![];
        for d in &defs {
            let r = self.ev_battery_read_one(&d.id)?;
            if r.supported {
                let mut r = r;
                if !tried.is_empty() {
                    r.notes.push(format!(
                        "Found automatically; tried first: {}.",
                        tried.join(", ")
                    ));
                }
                return Ok(r);
            }
            // The adapter cannot do it at all: another definition will not help.
            let stop = r
                .reason
                .as_deref()
                .is_some_and(|x| x.starts_with("The adapter cannot"));
            tried.push(d.name.clone());
            if first.is_none() {
                first = Some(r);
            }
            if stop {
                break;
            }
        }
        let mut r = first.ok_or_else(|| EngineError::Invalid("No battery definitions.".into()))?;
        if tried.len() > 1 {
            r.reason = Some(format!(
                "No battery controller answered. Tried: {}. Is the car switched on (ready, not just unlocked)?",
                tried.join("; ")
            ));
        }
        Ok(r)
    }

    fn ev_battery_read_one(&mut self, definition: &str) -> Result<EvBatteryReport> {
        let def: EvBatteryDefinition = ev::bundled()
            .into_iter()
            .find(|d| d.id == definition)
            .ok_or_else(|| {
                EngineError::Invalid(format!("Unknown battery definition {definition}."))
            })?;
        let c = adapter_of(&mut self.conn)?;
        let mut r = EvBatteryReport {
            simulated: c.simulated(),
            definition: def.id.clone(),
            definition_name: def.name.clone(),
            status: def.status.clone(),
            source_url: def.provenance.url.clone(),
            supported: false,
            reason: None,
            values: vec![],
            texts: vec![],
            cells: vec![],
            lowest: None,
            highest: None,
            average: None,
            spread_mv: None,
            pack_volts: None,
            temperatures: vec![],
            mileage: None,
            energy_check: None,
            notes: vec![],
            at_ms: chrono::Utc::now().timestamp_millis(),
        };
        // The battery units talk CAN at 500 kbaud; whether 11 or 29 bit, the
        // adapter switches for these requests if the car's OBD uses the other
        // identifier length, and switches back afterwards.
        // No protocol = the car never answered OBD-II (common on electric
        // cars): the battery units are tried directly at 500 kbaud.
        if !matches!(
            c.drv.protocol(),
            None | Some(ObdProtocol::Can11_500 | ObdProtocol::Can29_500)
        ) {
            r.reason = Some(format!(
                "The car is connected over {}. {} answers on CAN at 500 kbaud only, so this is probably another car.",
                c.drv.protocol().map(|p| p.label().to_string()).unwrap_or_else(|| "an unknown protocol".into()),
                def.name
            ));
            return Ok(r);
        }

        if c.drv.protocol().is_none() {
            r.notes.push(
                "The car did not answer standard OBD-II (many electric cars do not), so the battery units were addressed directly at 500 kbaud.".into(),
            );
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
        for t in &def.texts {
            // Response header: 0x62 + 2-byte data id (UDS) or 0x61 + 1 byte (KWP).
            let header = if t.request.starts_with("22") { 3 } else { 2 };
            r.texts.push(EvTextValue {
                key: t.key.clone(),
                name: t.name.clone(),
                value: get(&t.ecu, &t.request).and_then(|d| ev::text_of(d, header)),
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
        let temps: Vec<Option<f64>> = def
            .temperature_reads()
            .into_iter()
            .map(|(req, s)| {
                get(&t.ecu, &req)
                    .and_then(|d| ev::scaled(d, s, s + t.bits - 1, t.resolution, t.offset))
            })
            .collect();
        if temps.iter().any(|v| v.is_some()) {
            r.temperatures = temps;
        }
        // A km counter beyond any car's life is a read error, not a distance.
        for v in r.values.iter_mut().filter(|v| v.unit == "km") {
            if v.value.is_some_and(|k| k >= KM_LIMIT) {
                r.notes.push(format!(
                    "{}: the control unit gave {} km, which cannot be a real distance, so it is not shown.",
                    v.name,
                    v.value.unwrap_or_default()
                ));
                v.value = None;
            }
        }
        let val = |k: &str| r.values.iter().find(|v| v.key == k).and_then(|v| v.value);
        if let (Some(car), None, Some(kwh)) = (val("car_km"), val("battery_km"), val("battery_kwh"))
        {
            r.energy_check = energy_check(car, kwh);
        }
        if let (Some(car), Some(bat)) = (val("car_km"), val("battery_km")) {
            r.mileage = compare_mileage(car, bat, val("battery_kwh"));
            if r.mileage.is_none() {
                r.notes.push(format!(
                    "The odometer ({car} km) and the battery's km ({bat} km) cannot be compared: one of them is not a believable distance."
                ));
            }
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

#[cfg(test)]
mod tests {
    use super::{compare_mileage, energy_check};

    #[test]
    fn energy_verdicts() {
        // 11,584 kWh over 73,000 km = 15.9 kWh/100 km: plausible for one battery.
        let e = energy_check(73_000.0, 11_584.0).unwrap();
        assert_eq!(e.verdict, "match");
        assert_eq!(e.kwh_per_100km, 15.9);
        assert_eq!(e.battery_km_low, 46_300.0);
        assert_eq!(e.battery_km_high, 89_100.0);
        assert_eq!(
            energy_check(150_000.0, 11_584.0).unwrap().verdict,
            "battery_younger"
        );
        assert_eq!(
            energy_check(105_000.0, 11_584.0).unwrap().verdict,
            "unclear"
        );
        assert_eq!(energy_check(30_000.0, 11_584.0).unwrap().verdict, "high");
        assert!(energy_check(500.0, 100.0).is_none());
    }

    #[test]
    fn mileage_verdicts() {
        assert_eq!(
            compare_mileage(98_530.0, 98_100.0, None).unwrap().verdict,
            "match"
        );
        let m = compare_mileage(98_530.0, 61_240.0, Some(9_186.0)).unwrap();
        assert_eq!(m.verdict, "battery_fewer");
        assert_eq!(m.difference_km, 37_290.0);
        assert_eq!(m.kwh_per_100km, Some(15.0));
        assert_eq!(
            compare_mileage(40_000.0, 75_000.0, None).unwrap().verdict,
            "battery_more"
        );
        // Read errors such as 16,757,605 km are not compared.
        assert!(compare_mileage(98_530.0, 16_757_605.0, None).is_none());
        assert!(compare_mileage(0.0, 1_000.0, None).is_none());
    }
}
