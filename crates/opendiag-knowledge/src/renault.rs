//! Renault whole-car definitions: every control unit CanZE knows for a car,
//! its fault code descriptions and its read-only data values.
//!
//! Generated from CanZE (GPL-3.0-or-later, The CanZE Team) by
//! `scripts/gen_renault.py`; stored gzip-compressed. Only read requests
//! (KWP2000 21xx, UDS 22xxxx) are kept: nothing here writes to the car.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Read;
use std::sync::OnceLock;

const PH1: &[u8] = include_bytes!("../data/renault/zoe-ph1.json.gz");
const PH2: &[u8] = include_bytes!("../data/renault/zoe-ph2.json.gz");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RnProvenance {
    pub kind: String,
    pub source: String,
    pub license: String,
    pub url: String,
}

/// A read used to tell which car this is (a value every car of the model answers).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RnProbe {
    pub tx: String,
    pub rx: String,
    pub request: String,
}

/// One data value. Bits count from the first byte of the answer (the
/// response service id included), most significant bit first, both ends
/// included, as in CanZE. A number is (raw − offset) × multiplier.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RnField {
    #[serde(rename = "n")]
    pub name: String,
    #[serde(rename = "r")]
    pub request: String,
    #[serde(rename = "s")]
    pub start: u32,
    #[serde(rename = "e")]
    pub end: u32,
    /// "" (unsigned number), "signed", "text" (ASCII) or "hex".
    #[serde(rename = "k", default)]
    pub kind: String,
    #[serde(rename = "m", default = "one")]
    pub multiplier: f64,
    #[serde(rename = "o", default)]
    pub offset: i64,
    #[serde(rename = "d", default)]
    pub decimals: u8,
    #[serde(rename = "u", default)]
    pub unit: String,
    /// Named raw values ("0: No", "1: Yes").
    #[serde(rename = "l", default)]
    pub list: Vec<(i64, String)>,
    /// Part of the unit's identification (part number, software, VIN…).
    #[serde(rename = "i", default)]
    pub ident: u8,
}

fn one() -> f64 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RnEcu {
    /// CanZE's mnemonic, e.g. "UCH".
    pub id: String,
    pub name: String,
    /// CAN identifier OpenDiag sends to (hex).
    pub tx: String,
    /// CAN identifier the unit answers from (hex).
    pub rx: String,
    /// Diagnostic session the unit may need for most reads ("10C0", "1003"), if any.
    pub session: Option<String>,
    /// Request back to the default session.
    pub default_session: String,
    /// UDS read-DTC request (19 02 + status mask), if the unit has fault codes.
    pub dtc_request: Option<String>,
    /// Fault code descriptions by the first two bytes (hex, e.g. "9553").
    pub dtcs: BTreeMap<String, String>,
    /// Failure type descriptions by the third byte (hex, e.g. "44").
    pub tests: BTreeMap<String, String>,
    pub fields: Vec<RnField>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenaultCar {
    pub schema: u32,
    pub id: String,
    pub name: String,
    pub status: String,
    pub probe: RnProbe,
    pub provenance: RnProvenance,
    pub ecus: Vec<RnEcu>,
}

impl RenaultCar {
    pub fn ecu(&self, id: &str) -> Option<&RnEcu> {
        self.ecus.iter().find(|e| e.id == id)
    }
}

impl RnEcu {
    /// Every distinct request of this unit's values, in file order.
    pub fn requests(&self) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for f in &self.fields {
            if !out.contains(&f.request) {
                out.push(f.request.clone());
            }
        }
        out
    }

    /// The requests that carry identification values.
    pub fn ident_requests(&self) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for f in self.fields.iter().filter(|f| f.ident != 0) {
            if !out.contains(&f.request) {
                out.push(f.request.clone());
            }
        }
        out
    }
}

fn load(gz: &[u8]) -> RenaultCar {
    let mut s = String::new();
    flate2::read::GzDecoder::new(gz)
        .read_to_string(&mut s)
        .expect("bundled Renault definition is valid gzip");
    serde_json::from_str(&s).expect("bundled Renault definition is valid (checked by tests)")
}

/// The bundled cars (decompressed once).
pub fn cars() -> &'static [RenaultCar] {
    static CARS: OnceLock<Vec<RenaultCar>> = OnceLock::new();
    CARS.get_or_init(|| vec![load(PH1), load(PH2)])
}

pub fn car(id: &str) -> Option<&'static RenaultCar> {
    cars().iter().find(|c| c.id == id)
}

fn bits(data: &[u8], start: u32, end: u32) -> Option<u64> {
    if end < start || end - start >= 64 || (end as usize) / 8 >= data.len() {
        return None;
    }
    let mut v: u64 = 0;
    for bit in start..=end {
        let byte = data[(bit / 8) as usize];
        v = (v << 1) | ((byte >> (7 - bit % 8)) & 1) as u64;
    }
    Some(v)
}

/// A value read from an answer, ready to show.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RnReading {
    pub text: String,
    /// The number, for numeric values.
    pub number: Option<f64>,
}

/// Decodes one field from an answer; `None` when the answer is too short.
pub fn decode(f: &RnField, data: &[u8]) -> Option<RnReading> {
    match f.kind.as_str() {
        "text" | "hex" => {
            if (f.end as usize) / 8 >= data.len() {
                return None;
            }
            let mut bytes = vec![];
            let mut b = f.start;
            while b + 7 <= f.end {
                bytes.push(bits(data, b, b + 7)? as u8);
                b += 8;
            }
            let text = if f.kind == "hex" {
                bytes.iter().map(|x| format!("{x:02X}")).collect()
            } else {
                let s: String = bytes
                    .iter()
                    .map(|&x| {
                        if x.is_ascii_graphic() || x == b' ' {
                            x as char
                        } else {
                            ' '
                        }
                    })
                    .collect();
                s.trim().to_string()
            };
            Some(RnReading { text, number: None })
        }
        _ => {
            let raw = bits(data, f.start, f.end)?;
            let width = f.end - f.start + 1;
            let raw: i64 = if f.kind == "signed" && width < 64 && raw >> (width - 1) & 1 == 1 {
                raw as i64 - (1i64 << width)
            } else {
                raw as i64
            };
            if let Some((_, label)) = f.list.iter().find(|(k, _)| *k == raw) {
                return Some(RnReading {
                    text: label.clone(),
                    number: Some(raw as f64),
                });
            }
            let v = (raw - f.offset) as f64 * f.multiplier;
            let v = (v * 1e6).round() / 1e6;
            let mut text = format!("{v:.prec$}", prec = f.decimals as usize);
            if !f.unit.is_empty() {
                text.push(' ');
                text.push_str(&f.unit);
            }
            Some(RnReading {
                text,
                number: Some(v),
            })
        }
    }
}

/// One fault code record from a UDS 59 02 answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RnDtc {
    /// First two bytes, hex ("9553").
    pub device: String,
    /// Third byte, hex ("44").
    pub failure: String,
    pub status: u8,
}

/// Fault code records of a `59 02 <mask> (dtc_hi dtc_mid failure status)*` answer.
pub fn dtc_records(data: &[u8]) -> Option<Vec<RnDtc>> {
    if data.len() < 3 || data[0] != 0x59 || data[1] != 0x02 {
        return None;
    }
    Some(
        data[3..]
            .chunks_exact(4)
            .map(|r| RnDtc {
                device: format!("{:02X}{:02X}", r[0], r[1]),
                failure: format!("{:02X}", r[2]),
                status: r[3],
            })
            .collect(),
    )
}

/// UDS status bits that mean a fault (test failed now, pending, confirmed,
/// warning light). Records with only "test not completed" bits are not faults.
pub fn is_fault(status: u8) -> bool {
    status & 0x8D != 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ev::request_bytes;

    #[test]
    fn bundled_cars_are_consistent() {
        let cs = cars();
        assert_eq!(cs.len(), 2);
        for c in cs {
            assert!(c.provenance.url.starts_with("https://"));
            assert!(!c.ecus.is_empty());
            for e in &c.ecus {
                let tx = u32::from_str_radix(&e.tx, 16).unwrap();
                let rx = u32::from_str_radix(&e.rx, 16).unwrap();
                assert!(tx > 0 && rx > 0 && tx != rx, "{} {}", c.id, e.id);
                if let Some(s) = &e.session {
                    assert!(s == "10C0" || s == "1003", "{}", s);
                }
                assert!(e.default_session == "1001" || e.default_session == "1081");
                if let Some(d) = &e.dtc_request {
                    assert!(d.starts_with("1902") && d.len() == 6);
                }
                for f in &e.fields {
                    let b = request_bytes(&f.request).expect("hex request");
                    // Read services only.
                    assert!(
                        (b[0] == 0x21 && b.len() == 2) || (b[0] == 0x22 && b.len() == 3),
                        "{} {}: {} is not a read request",
                        c.id,
                        e.id,
                        f.request
                    );
                    assert!(f.end >= f.start && f.start >= 8);
                    if f.kind.is_empty() || f.kind == "signed" {
                        assert!(f.end - f.start < 64);
                    }
                }
            }
        }
        let ph2 = car("zoe-ph2").unwrap();
        let lbc = ph2.ecu("LBC").unwrap();
        // The battery number is one 25-character text.
        let bin = lbc
            .fields
            .iter()
            .find(|f| f.request == "22901B" && f.kind == "text")
            .unwrap();
        assert_eq!(bin.end - bin.start + 1, 25 * 8);
        assert_eq!(bin.ident, 1);
        assert!(lbc
            .fields
            .iter()
            .any(|f| f.request == "22F190" || f.ident != 0));
    }

    #[test]
    fn decoding() {
        let num = RnField {
            name: "T".into(),
            request: "229012".into(),
            start: 24,
            end: 39,
            kind: String::new(),
            multiplier: 0.0625,
            offset: 640,
            decimals: 1,
            unit: "°C".into(),
            list: vec![],
            ident: 0,
        };
        // (0x0320 − 640) × 0.0625 = 10.0
        let r = decode(&num, &[0x62, 0x90, 0x12, 0x03, 0x20]).unwrap();
        assert_eq!(r.text, "10.0 °C");
        assert_eq!(decode(&num, &[0x62, 0x90, 0x12, 0x03]), None);
        let signed = RnField {
            kind: "signed".into(),
            multiplier: 1.0,
            offset: 0,
            decimals: 0,
            unit: String::new(),
            start: 24,
            end: 31,
            ..num.clone()
        };
        assert_eq!(
            decode(&signed, &[0x62, 0, 0, 0xFF]).unwrap().number,
            Some(-1.0)
        );
        let list = RnField {
            list: vec![(0, "No".into()), (1, "Yes".into())],
            ..signed.clone()
        };
        assert_eq!(decode(&list, &[0x62, 0, 0, 1]).unwrap().text, "Yes");
        let text = RnField {
            kind: "text".into(),
            start: 24,
            end: 47,
            ..num.clone()
        };
        assert_eq!(
            decode(&text, &[0x62, 0, 0, b'A', b'B', 0]).unwrap().text,
            "AB"
        );
        let hex = RnField {
            kind: "hex".into(),
            ..text
        };
        assert_eq!(
            decode(&hex, &[0x62, 0, 0, 0xAB, 0x01, 0x2F]).unwrap().text,
            "AB012F"
        );
    }

    #[test]
    fn dtcs() {
        let r = dtc_records(&[
            0x59, 0x02, 0xFF, 0x95, 0x53, 0x44, 0x09, 0xC1, 0x00, 0x00, 0x50,
        ])
        .unwrap();
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].device, "9553");
        assert_eq!(r[0].failure, "44");
        assert!(is_fault(r[0].status));
        assert!(!is_fault(r[1].status));
        assert_eq!(dtc_records(&[0x7F, 0x19, 0x31]), None);
    }
}
