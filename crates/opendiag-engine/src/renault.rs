//! Renault whole-car diagnostics from CanZE's definitions: every control
//! unit's fault codes (with Renault's descriptions), identification and data
//! values. Read only.
//!
//! Most units only answer after a diagnostic session is opened (Renault's
//! "10 C0" on phase 1, the UDS extended session "10 03" on phase 2). Opening
//! one changes nothing by itself, but the safety policy treats it as level 1:
//! it is sent only when the user confirmed (`sessions = true`), with the
//! policy's authorization for that exact request. Every request inside the
//! session is still checked on its own, and only reads pass. Each unit is put
//! back in its default session afterwards.

use crate::{adapter_of, Conn, Engine, EngineError, Result};
use opendiag_core::ObdProtocol;
use opendiag_knowledge::ev::request_bytes;
use opendiag_knowledge::renault::{self, RenaultCar, RnEcu};
use opendiag_obd::response::NegativeResponse;
use opendiag_safety::{PolicyEngine, SessionContext};
use opendiag_store::compat::TestResult;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A bundled car, for the car list.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenaultCarInfo {
    pub id: String,
    pub name: String,
    pub status: String,
    pub source_url: String,
    pub ecus: Vec<RenaultEcuInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenaultEcuInfo {
    pub id: String,
    pub name: String,
    pub values: usize,
    pub has_fault_codes: bool,
}

/// One value of a unit, without reading it (for choosing what to read).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenaultFieldInfo {
    pub name: String,
    pub request: String,
    pub unit: String,
    pub ident: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenaultDtc {
    /// Renault's code: first two bytes and the failure type, e.g. "9553-44".
    pub code: String,
    pub description: Option<String>,
    pub failure: Option<String>,
    /// Failing at this moment (UDS status bit 0).
    pub active: bool,
    /// Confirmed / stored (bit 3).
    pub confirmed: bool,
    /// Pending (bit 2).
    pub pending: bool,
    /// The unit asks for a warning light (bit 7).
    pub warning_light: bool,
    pub status: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenaultValue {
    pub name: String,
    pub value: String,
    pub number: Option<f64>,
    pub request: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenaultEcuResult {
    pub ecu: String,
    pub name: String,
    pub simulated: bool,
    /// The unit answered anything (even a refusal).
    pub answered: bool,
    /// "opened", "refused", "not_needed" or "not_confirmed".
    pub session: String,
    /// Fault codes were read (an empty list then means none stored).
    pub dtcs_read: bool,
    pub dtcs: Vec<RenaultDtc>,
    /// Records the unit sent whose status is not a fault (test not complete yet).
    pub not_faults: usize,
    pub identity: Vec<RenaultValue>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenaultReadResult {
    pub ecu: String,
    pub simulated: bool,
    pub session: String,
    pub values: Vec<RenaultValue>,
    /// Requests the unit refused or did not answer.
    pub unanswered: Vec<String>,
    pub notes: Vec<String>,
}

pub fn renault_cars() -> Vec<RenaultCarInfo> {
    renault::cars()
        .iter()
        .map(|c| RenaultCarInfo {
            id: c.id.clone(),
            name: c.name.clone(),
            status: c.status.clone(),
            source_url: c.provenance.url.clone(),
            ecus: c
                .ecus
                .iter()
                .map(|e| RenaultEcuInfo {
                    id: e.id.clone(),
                    name: e.name.clone(),
                    values: e.fields.len(),
                    has_fault_codes: e.dtc_request.is_some(),
                })
                .collect(),
        })
        .collect()
}

pub fn renault_fields(car: &str, ecu: &str) -> Result<Vec<RenaultFieldInfo>> {
    let (_, e) = find(car, ecu)?;
    Ok(e.fields
        .iter()
        .map(|f| RenaultFieldInfo {
            name: f.name.clone(),
            request: f.request.clone(),
            unit: f.unit.clone(),
            ident: f.ident != 0,
        })
        .collect())
}

fn find(car: &str, ecu: &str) -> Result<(&'static RenaultCar, &'static RnEcu)> {
    let c = renault::car(car).ok_or_else(|| EngineError::Invalid(format!("Unknown car {car}.")))?;
    let e = c
        .ecu(ecu)
        .ok_or_else(|| EngineError::Invalid(format!("Unknown control unit {ecu}.")))?;
    Ok((c, e))
}

enum Answer {
    Data(Vec<u8>),
    Refused(u8),
    Silent,
    Failed(String),
}

fn ask(c: &mut Conn, e: &RnEcu, req: &[u8]) -> Answer {
    let (Ok(tx), Ok(rx)) = (
        u32::from_str_radix(&e.tx, 16),
        u32::from_str_radix(&e.rx, 16),
    ) else {
        return Answer::Failed("bad CAN identifier".into());
    };
    match c.req_to(tx, rx, req) {
        Ok(msgs) => {
            let mine: Vec<_> = msgs
                .iter()
                .filter(|m| m.ecu.eq_ignore_ascii_case(&e.rx))
                .collect();
            // A fault-code answer (59 02) carries the unit's own status mask in
            // its third byte, not the one asked for: compare only service and
            // sub-function there (real Zoe 2026-12-16: most units answered
            // 59 02 with another mask and looked silent).
            let n = if req[0] == 0x19 { req.len().min(2) } else { req.len() };
            if let Some(m) = mine.iter().find(|m| {
                m.data.len() >= n
                    && m.data[0] == req[0].wrapping_add(0x40)
                    && m.data[1..n] == req[1..n]
            }) {
                return Answer::Data(m.data.clone());
            }
            if let Some(n) = mine.iter().find_map(|m| NegativeResponse::parse(&m.data)) {
                return Answer::Refused(n.code);
            }
            Answer::Silent
        }
        Err(opendiag_elm327::ElmError::NoData) => Answer::Silent,
        Err(err) => Answer::Failed(err.to_string()),
    }
}

/// The unit's session state while it is being read.
struct Unit<'a> {
    e: &'a RnEcu,
    confirmed: bool,
    /// None = not tried yet.
    opened: Option<bool>,
    notes: Vec<String>,
}

impl Unit<'_> {
    fn session_text(&self) -> String {
        match (self.e.session.is_some(), self.opened, self.confirmed) {
            (_, Some(true), _) => "Diagnostic session opened, and closed again afterwards.",
            (_, Some(false), _) => "The unit did not open its diagnostic session; some data may be missing.",
            (true, None, false) => "Diagnostic session not opened (not allowed for this scan); some data may be missing.",
            _ => "",
        }
        .into()
    }

    /// Opens the unit's session once, if it has one and the user confirmed.
    fn open(&mut self, c: &mut Conn) -> bool {
        if self.opened.is_some() || !self.confirmed {
            return false;
        }
        let Some(req) = self.e.session.as_deref().and_then(request_bytes) else {
            return false;
        };
        let auth = match PolicyEngine::new().authorize_session(
            &req,
            &SessionContext {
                user_confirmed: true,
            },
        ) {
            Ok(a) => a,
            Err(d) => {
                self.opened = Some(false);
                self.notes.push(d.blockers.join(" "));
                return false;
            }
        };
        let (Ok(tx), Ok(rx)) = (
            u32::from_str_radix(&self.e.tx, 16),
            u32::from_str_radix(&self.e.rx, 16),
        ) else {
            return false;
        };
        let ok = match c.req_to_auth(tx, rx, &req, Some(&auth)) {
            Ok(msgs) => msgs
                .iter()
                .any(|m| m.ecu.eq_ignore_ascii_case(&self.e.rx) && m.data.first() == Some(&0x50)),
            Err(_) => false,
        };
        self.opened = Some(ok);
        ok
    }

    /// One read; when refused or unanswered, opens the session (once) and tries again.
    fn read(&mut self, c: &mut Conn, req: &[u8]) -> Answer {
        let first = ask(c, self.e, req);
        match first {
            Answer::Data(_) | Answer::Failed(_) => first,
            _ if self.open(c) => ask(c, self.e, req),
            _ => first,
        }
    }

    /// Back to the default session (a read-only request), if one was opened.
    fn close(&mut self, c: &mut Conn) {
        if self.opened == Some(true) {
            if let Some(req) = request_bytes(&self.e.default_session) {
                let _ = ask(c, self.e, &req);
            }
        }
    }
}

fn values_of(e: &RnEcu, req: &str, data: &[u8], ident_only: bool) -> Vec<RenaultValue> {
    e.fields
        .iter()
        .filter(|f| f.request == req && (!ident_only || f.ident != 0))
        .filter_map(|f| {
            renault::decode(f, data).map(|r| RenaultValue {
                name: f.name.clone(),
                value: r.text,
                number: r.number,
                request: f.request.clone(),
            })
        })
        .filter(|v| !v.value.is_empty())
        .collect()
}

impl Engine {
    /// Which bundled Renault car answers: the one addressed like the car's OBD first.
    pub fn renault_detect(&mut self) -> Result<Option<String>> {
        let c = adapter_of(&mut self.conn)?;
        let mut cars: Vec<&RenaultCar> = renault::cars().iter().collect();
        let p29 = matches!(
            c.drv.protocol(),
            Some(ObdProtocol::Can29_500 | ObdProtocol::Can29_250)
        );
        cars.sort_by_key(|car| {
            u32::from_str_radix(&car.probe.tx, 16)
                .map(|t| (t > 0x7FF) != p29)
                .unwrap_or(true)
        });
        for car in cars {
            let (Ok(tx), Ok(rx), Some(req)) = (
                u32::from_str_radix(&car.probe.tx, 16),
                u32::from_str_radix(&car.probe.rx, 16),
                request_bytes(&car.probe.request),
            ) else {
                continue;
            };
            if let Ok(msgs) = c.req_to(tx, rx, &req) {
                if msgs.iter().any(|m| {
                    m.ecu.eq_ignore_ascii_case(&car.probe.rx)
                        && m.data.first() == Some(&req[0].wrapping_add(0x40))
                }) {
                    return Ok(Some(car.id.clone()));
                }
            }
        }
        Ok(None)
    }

    /// Fault codes and identification of one unit.
    pub fn renault_scan_ecu(
        &mut self,
        car: &str,
        ecu: &str,
        sessions: bool,
    ) -> Result<RenaultEcuResult> {
        let (_, e) = find(car, ecu)?;
        let c = adapter_of(&mut self.conn)?;
        let simulated = c.simulated();
        let mut u = Unit {
            e,
            confirmed: sessions,
            opened: None,
            notes: vec![],
        };
        let mut r = RenaultEcuResult {
            ecu: e.id.clone(),
            name: e.name.clone(),
            simulated,
            answered: false,
            session: String::new(),
            dtcs_read: false,
            dtcs: vec![],
            not_faults: 0,
            identity: vec![],
            notes: vec![],
        };
        let mut silent = true;
        if let Some(req) = e.dtc_request.as_deref().and_then(request_bytes) {
            match u.read(c, &req) {
                Answer::Data(d) => {
                    silent = false;
                    if let Some(recs) = renault::dtc_records(&d) {
                        r.dtcs_read = true;
                        for rec in recs {
                            if !renault::is_fault(rec.status) {
                                r.not_faults += 1;
                                continue;
                            }
                            r.dtcs.push(RenaultDtc {
                                code: format!("{}-{}", rec.device, rec.failure),
                                description: e.dtcs.get(&rec.device).cloned(),
                                failure: e.tests.get(&rec.failure).cloned(),
                                active: rec.status & 0x01 != 0,
                                pending: rec.status & 0x04 != 0,
                                confirmed: rec.status & 0x08 != 0,
                                warning_light: rec.status & 0x80 != 0,
                                status: rec.status,
                            });
                        }
                    }
                }
                Answer::Refused(code) => {
                    silent = false;
                    u.notes.push(format!(
                        "Fault codes: the unit refused ({}).",
                        opendiag_obd::response::nrc_name(code)
                    ));
                }
                Answer::Silent => {}
                Answer::Failed(m) => u.notes.push(format!("Fault codes: {m}")),
            }
        }
        // Identification; a unit that answered nothing so far is skipped after
        // its first silent read, so missing units cost little time.
        let mut seen: BTreeMap<String, String> = BTreeMap::new();
        let mut quiet = 0;
        for req_hex in e.ident_requests() {
            let Some(req) = request_bytes(&req_hex) else {
                continue;
            };
            match u.read(c, &req) {
                Answer::Data(d) => {
                    silent = false;
                    for v in values_of(e, &req_hex, &d, true) {
                        if seen.get(&v.name) != Some(&v.value) {
                            seen.insert(v.name.clone(), v.value.clone());
                            r.identity.push(v);
                        }
                    }
                }
                Answer::Refused(_) => silent = false,
                // Some units do not know every identification request: give up
                // only after two silent ones in a row.
                Answer::Silent if silent => {
                    quiet += 1;
                    if quiet >= 2 {
                        break;
                    }
                }
                _ => {}
            }
        }
        u.close(c);
        r.answered = !silent || u.opened == Some(true);
        r.session = u.session_text();
        if !r.answered {
            // A unit that is not there: one plain note instead of session details.
            r.session.clear();
            u.notes =
                vec!["No answer: this unit may not be fitted to this car, or it is asleep.".into()];
        }
        r.notes = u.notes;
        self.record_result(
            "renault_scan",
            if r.answered {
                TestResult::Works
            } else {
                TestResult::Partial
            },
            &format!("{car} {ecu}"),
        );
        Ok(r)
    }

    /// Reads the given requests (or every value when empty) of one unit.
    pub fn renault_read(
        &mut self,
        car: &str,
        ecu: &str,
        requests: &[String],
        sessions: bool,
    ) -> Result<RenaultReadResult> {
        let (_, e) = find(car, ecu)?;
        let all = e.requests();
        let wanted: Vec<String> = if requests.is_empty() {
            all
        } else {
            requests
                .iter()
                .filter(|r| all.contains(r))
                .cloned()
                .collect()
        };
        let c = adapter_of(&mut self.conn)?;
        let simulated = c.simulated();
        let mut u = Unit {
            e,
            confirmed: sessions,
            opened: None,
            notes: vec![],
        };
        let mut out = RenaultReadResult {
            ecu: e.id.clone(),
            simulated,
            session: String::new(),
            values: vec![],
            unanswered: vec![],
            notes: vec![],
        };
        let mut silent_run = 0;
        for req_hex in wanted {
            let Some(req) = request_bytes(&req_hex) else {
                continue;
            };
            match u.read(c, &req) {
                Answer::Data(d) => {
                    silent_run = 0;
                    out.values.extend(values_of(e, &req_hex, &d, false));
                }
                Answer::Silent => {
                    silent_run += 1;
                    out.unanswered.push(req_hex);
                    if silent_run >= 5 && out.values.is_empty() {
                        u.notes.push("The unit does not answer; stopped.".into());
                        break;
                    }
                }
                Answer::Refused(_) => out.unanswered.push(req_hex),
                Answer::Failed(m) => {
                    out.unanswered.push(req_hex);
                    u.notes.push(m);
                }
            }
        }
        u.close(c);
        out.session = u.session_text();
        out.notes = u.notes;
        Ok(out)
    }
}
