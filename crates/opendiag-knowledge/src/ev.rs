//! Electric-vehicle battery data (cell voltages, temperatures, State of
//! Health) read from the manufacturer's battery controller. Data only, with
//! its source; the engine sends the requests through the safety policy.
//!
//! Bits are counted as CanZE counts them: from the first byte of the answer
//! (the positive response byte included), most significant bit first, both
//! ends inclusive; value = (raw − offset) × resolution. A field of five bits or
//! more that is all ones means "not available".

use serde::{Deserialize, Serialize};

const BUNDLED: &str = include_str!("../data/ev-battery.json");

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvProvenance {
    pub kind: String,
    pub source: String,
    pub license: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvYears {
    pub from: u16,
    pub to: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvEcu {
    pub id: String,
    pub name: String,
    /// CAN id requests go to (hex; 11 or 29 bit, as `protocol` says).
    pub tx: String,
    /// CAN id answers come from.
    pub rx: String,
}

/// A text the control unit sends as characters (an identification number),
/// read from the first data byte after the response header to the end.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvText {
    pub key: String,
    pub name: String,
    pub ecu: String,
    pub request: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvField {
    pub key: String,
    pub name: String,
    pub ecu: String,
    /// Request bytes (hex), e.g. "2161".
    pub request: String,
    pub start_bit: u32,
    pub end_bit: u32,
    pub resolution: f64,
    pub offset: i64,
    pub unit: String,
    /// Where in the source this field comes from.
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvCellGroup {
    pub request: String,
    pub first_cell: u16,
    pub count: u16,
    pub start_bit: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvCells {
    pub ecu: String,
    pub bits: u32,
    pub resolution: f64,
    pub unit: String,
    pub groups: Vec<EvCellGroup>,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvTemperatures {
    pub ecu: String,
    /// One request holding `count` sensors, `step_bits` apart ...
    pub request: String,
    /// ... or one request per sensor, each at `start_bit` (then `request` is empty).
    #[serde(default)]
    pub requests: Vec<String>,
    pub count: u16,
    pub start_bit: u32,
    pub step_bits: u32,
    pub bits: u32,
    pub resolution: f64,
    pub offset: i64,
    pub unit: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvBatteryDefinition {
    pub id: String,
    pub name: String,
    pub make: String,
    pub models: Vec<String>,
    pub years: EvYears,
    /// "can11_500" or "can29_500": how the battery units are addressed.
    pub protocol: String,
    pub status: String,
    pub provenance: EvProvenance,
    pub ecus: Vec<EvEcu>,
    pub fields: Vec<EvField>,
    pub cells: EvCells,
    pub temperatures: EvTemperatures,
    #[serde(default)]
    pub texts: Vec<EvText>,
}

#[derive(Debug, Clone, Deserialize)]
struct File {
    #[allow(dead_code)]
    schema: u32,
    definitions: Vec<EvBatteryDefinition>,
}

pub fn bundled() -> Vec<EvBatteryDefinition> {
    serde_json::from_str::<File>(BUNDLED)
        .expect("bundled ev-battery.json is valid (checked by tests)")
        .definitions
}

impl EvBatteryDefinition {
    pub fn ecu(&self, id: &str) -> Option<&EvEcu> {
        self.ecus.iter().find(|e| e.id == id)
    }

    /// Every (ECU, request) this definition needs, each once, in a stable order.
    pub fn requests(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = vec![];
        let all = self
            .fields
            .iter()
            .map(|f| (f.ecu.clone(), f.request.clone()))
            .chain(
                self.cells
                    .groups
                    .iter()
                    .map(|g| (self.cells.ecu.clone(), g.request.clone())),
            )
            .chain(
                self.temperature_reads()
                    .into_iter()
                    .map(|(req, _)| (self.temperatures.ecu.clone(), req)),
            )
            .chain(
                self.texts
                    .iter()
                    .map(|t| (t.ecu.clone(), t.request.clone())),
            );
        for r in all {
            if !out.contains(&r) {
                out.push(r);
            }
        }
        out
    }
}

impl EvBatteryDefinition {
    /// (request, first bit) of every temperature sensor, sensor 1 first.
    pub fn temperature_reads(&self) -> Vec<(String, u32)> {
        let t = &self.temperatures;
        if t.requests.is_empty() {
            (0..t.count)
                .map(|k| (t.request.clone(), t.start_bit + k as u32 * t.step_bits))
                .collect()
        } else {
            t.requests
                .iter()
                .map(|r| (r.clone(), t.start_bit))
                .collect()
        }
    }
}

/// The raw bits `start..=end` of an answer, or `None` when the answer is too
/// short or the field (five bits or more) is all ones ("not available").
pub fn raw_bits(data: &[u8], start: u32, end: u32) -> Option<u64> {
    if end < start || end - start >= 64 || (end as usize) / 8 >= data.len() {
        return None;
    }
    let mut v: u64 = 0;
    for bit in start..=end {
        let byte = data[(bit / 8) as usize];
        let b = (byte >> (7 - bit % 8)) & 1;
        v = (v << 1) | b as u64;
    }
    let width = end - start + 1;
    if width >= 5 && v == (u64::MAX >> (64 - width)) {
        return None;
    }
    Some(v)
}

pub fn scaled(data: &[u8], start: u32, end: u32, resolution: f64, offset: i64) -> Option<f64> {
    // Rounded so 0.001 V steps print as 3.949, not 3.9490000000000003.
    raw_bits(data, start, end)
        .map(|raw| ((raw as i64 - offset) as f64 * resolution * 1e6).round() / 1e6)
}

/// The characters of a text answer after its `header` bytes (service + data
/// id). Padding (NUL, 0xFF, spaces) is trimmed; `None` when nothing printable
/// is left or a byte is not plain ASCII, so a binary answer is never shown as
/// text.
pub fn text_of(data: &[u8], header: usize) -> Option<String> {
    let body = data.get(header..)?;
    let s: String = body
        .iter()
        .map(|&b| if b == 0 || b == 0xFF { ' ' } else { b as char })
        .collect();
    let s = s.trim().to_string();
    if s.is_empty() || !s.chars().all(|c| c.is_ascii_graphic() || c == ' ') {
        return None;
    }
    Some(s)
}

/// Hex text to bytes ("2161" → [0x21, 0x61]).
pub fn request_bytes(hex: &str) -> Option<Vec<u8>> {
    if !hex.len().is_multiple_of(2) {
        return None;
    }
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts() {
        assert_eq!(
            text_of(&[0x62, 0x90, 0x1B, b'A', b'B', b'1', 0, 0xFF], 3).as_deref(),
            Some("AB1")
        );
        assert_eq!(text_of(&[0x62, 0x90, 0x1B, 0x01, 0x02], 3), None);
        assert_eq!(text_of(&[0x62, 0x90, 0x1B, 0xFF, 0xFF], 3), None);
        assert_eq!(text_of(&[0x62, 0x90], 3), None);
    }

    #[test]
    fn bundled_definitions_are_consistent() {
        let defs = bundled();
        assert!(!defs.is_empty());
        for d in &defs {
            assert!(matches!(d.protocol.as_str(), "can11_500" | "can29_500"));
            if !d.temperatures.requests.is_empty() {
                assert!(d.temperatures.request.is_empty());
                assert_eq!(d.temperatures.requests.len(), d.temperatures.count as usize);
            }
            assert!(d.provenance.url.starts_with("https://"));
            assert!(!d.provenance.license.is_empty());
            let mut keys = std::collections::HashSet::new();
            for f in &d.fields {
                assert!(keys.insert(&f.key), "duplicate key {}", f.key);
                assert!(d.ecu(&f.ecu).is_some(), "{}: unknown ECU", f.key);
                assert!(f.end_bit >= f.start_bit && f.end_bit - f.start_bit < 64);
                assert!(!f.source.is_empty());
            }
            for t in &d.texts {
                assert!(keys.insert(&t.key), "duplicate key {}", t.key);
                assert!(d.ecu(&t.ecu).is_some(), "{}: unknown ECU", t.key);
            }
            for (ecu, req) in d.requests() {
                assert!(d.ecu(&ecu).is_some());
                let bytes = request_bytes(&req).expect("hex request");
                // Read services only: KWP2000 21 (local id) or UDS 22 (data id).
                assert!(
                    (bytes[0] == 0x21 && bytes.len() == 2)
                        || (bytes[0] == 0x22 && bytes.len() == 3),
                    "{req} is not a read request"
                );
            }
            for e in &d.ecus {
                let tx = u32::from_str_radix(&e.tx, 16).unwrap();
                let rx = u32::from_str_radix(&e.rx, 16).unwrap();
                if d.protocol == "can11_500" {
                    assert!(tx <= 0x7FF && rx <= 0x7FF);
                } else {
                    assert!(tx > 0x7FF && tx <= 0x1FFF_FFFF && rx > 0x7FF && rx <= 0x1FFF_FFFF);
                }
            }
            let cells: u16 = d.cells.groups.iter().map(|g| g.count).sum();
            assert_eq!(
                cells, 96,
                "{}: the Zoe battery has 96 cells in series",
                d.id
            );
            let mut firsts: Vec<u16> = d.cells.groups.iter().map(|g| g.first_cell).collect();
            firsts.sort();
            firsts.dedup();
            assert_eq!(firsts.len(), d.cells.groups.len(), "{}: a cell twice", d.id);
        }
    }

    #[test]
    fn bits_are_read_like_canze() {
        // 61 41, then cell 1 = 0x0F 0xA0 = 4000 → 4.000 V
        let ans = [0x61, 0x41, 0x0F, 0xA0, 0x0F, 0x9F];
        assert_eq!(scaled(&ans, 16, 31, 0.001, 0), Some(4.0));
        assert_eq!(scaled(&ans, 32, 47, 0.001, 0), Some(3.999));
        // Temperature byte 0x3C = 60, offset 40 → 20 °C.
        assert_eq!(
            scaled(&[0x61, 0x04, 0, 0, 0x3C], 32, 39, 1.0, 40),
            Some(20.0)
        );
        // All ones = not available; past the end = nothing.
        assert_eq!(raw_bits(&[0x61, 0x41, 0xFF, 0xFF], 16, 31), None);
        assert_eq!(raw_bits(&[0x61, 0x41], 16, 31), None);
        // Short fields may be all ones (flags).
        assert_eq!(raw_bits(&[0xF0], 0, 3), Some(15));
    }
}
