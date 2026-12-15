//! A simulated Renault Zoe (phase 1) battery controller (79B → 7BB) and the
//! State of Health request on the vehicle controller (7E4 → 7EC). The byte
//! layout follows the public CanZE definitions (see
//! `opendiag-knowledge/data/ev-battery.json`).

use crate::profiles::SimEvBattery;

/// Writes `value` into bits `start..=end` (counted from the first byte, most
/// significant bit first), growing the message as needed.
fn put(msg: &mut Vec<u8>, start: u32, end: u32, value: u64) {
    let last = (end / 8) as usize;
    if msg.len() <= last {
        msg.resize(last + 1, 0);
    }
    for (i, bit) in (start..=end).enumerate() {
        let shift = end - start - i as u32;
        let b = ((value >> shift) & 1) as u8;
        let byte = &mut msg[(bit / 8) as usize];
        let mask = 0x80 >> (bit % 8);
        if b == 1 {
            *byte |= mask;
        } else {
            *byte &= !mask;
        }
    }
}

fn cell_mv(b: &SimEvBattery, cell: u16) -> u64 {
    if cell == b.weak_cell {
        3_861
    } else {
        3_948 + (cell as u64 * 37) % 11
    }
}

/// Answers to one request sent to `tx`, as (answering id, message).
pub fn answer(b: &SimEvBattery, tx: u32, req: &[u8], t: f64) -> Vec<(u32, Vec<u8>)> {
    match (tx, req) {
        (0x7E4, [0x22, 0x32, 0x06]) => vec![(0x7EC, vec![0x62, 0x32, 0x06, b.soh])],
        (0x7E4, [0x22, 0x20, 0x06]) => {
            let mut m = vec![0x62, 0x20, 0x06];
            put(&mut m, 24, 47, b.car_km as u64);
            vec![(0x7EC, m)]
        }
        (0x7E4, [sid, ..]) => vec![(0x7EC, vec![0x7F, *sid, 0x31])],
        (0x79B, [0x21, id]) => {
            let mut m = vec![0x61, *id];
            match id {
                0x41 | 0x42 => {
                    let (first, count) = if *id == 0x41 { (1, 62) } else { (63, 34) };
                    for i in 0..count {
                        let s = 16 + i as u32 * 16;
                        put(&mut m, s, s + 15, cell_mv(b, first + i));
                    }
                }
                0x04 => {
                    // Temperatures rise slowly while "driving".
                    let warm = ((t / 30.0) as u64).min(6);
                    for k in 0..12u32 {
                        let s = 32 + k * 24;
                        put(&mut m, s, s + 7, 40 + 18 + warm + (k as u64 % 3));
                    }
                    put(&mut m, 600, 607, 40 + 19 + warm);
                }
                0x03 => put(&mut m, 192, 207, (b.soc * 100.0) as u64),
                0x61 => {
                    put(&mut m, 72, 79, b.soh as u64 * 2);
                    put(&mut m, 96, 119, b.km as u64);
                    put(&mut m, 120, 151, b.km as u64 * 15 / 100);
                }
                0x66 => {
                    put(&mut m, 48, 63, 312);
                    put(&mut m, 64, 79, 1_045);
                }
                _ => return vec![(0x7BB, vec![0x7F, 0x21, 0x12])],
            }
            vec![(0x7BB, m)]
        }
        (0x79B, [sid, ..]) => vec![(0x7BB, vec![0x7F, *sid, 0x11])],
        _ => vec![],
    }
}

/// The phase 2 cell number for a data id (229021 … 229083; ids ending in
/// 20/40/60/80 are support lists).
fn ph2_cell(did: u16) -> Option<u16> {
    if !(0x9021..=0x9083).contains(&did) || did.is_multiple_of(0x20) {
        return None;
    }
    let skipped = (did - 0x9021) / 0x20;
    Some(did - 0x9021 - skipped + 1)
}

/// Phase 2 (29 bit): vehicle controller 18DADAF1 → 18DAF1DA, battery
/// controller 18DADBF1 → 18DAF1DB, UDS 22 with one value per data id.
pub fn answer_ph2(b: &SimEvBattery, tx: u32, req: &[u8], t: f64) -> Vec<(u32, Vec<u8>)> {
    const EVC: u32 = 0x18DAF1DA;
    const LBC: u32 = 0x18DAF1DB;
    let reply = |rx: u32, did: u16, bits: u32, value: u64| {
        let mut m = vec![0x62, (did >> 8) as u8, did as u8];
        put(&mut m, 24, 24 + bits - 1, value);
        vec![(rx, m)]
    };
    match (tx, req) {
        (0x18DADAF1, [0x22, 0x20, 0x06]) => reply(EVC, 0x2006, 24, b.car_km as u64),
        (0x18DADAF1, [sid, ..]) => vec![(EVC, vec![0x7F, *sid, 0x31])],
        (0x18DADBF1, [0x22, hi, lo]) => {
            let did = u16::from_be_bytes([*hi, *lo]);
            if let Some(cell) = ph2_cell(did) {
                // millivolts → 1/1024 V steps
                return reply(LBC, did, 16, cell_mv(b, cell) * 1024 / 1000);
            }
            let warm = ((t / 30.0) as u64).min(6);
            match did {
                0x9003 => reply(LBC, did, 16, 8305),
                0x9002 => reply(LBC, did, 16, (b.soc * 100.0) as u64),
                0x9012 => reply(LBC, did, 16, 640 + (14 + warm) * 16),
                0x9131..=0x913C => reply(LBC, did, 16, 640 + (13 + warm + (did as u64 % 3)) * 16),
                0x91CF => reply(LBC, did, 32, b.km as u64 * 32),
                0x9245 => reply(LBC, did, 32, b.km as u64 * 156),
                0x9243 => reply(LBC, did, 32, b.km as u64 * 171),
                0x9210 => reply(LBC, did, 16, 287),
                0x9215 => reply(LBC, did, 16, 912),
                0x9211 => reply(LBC, did, 16, 64),
                // Simulated extras (plausible values, not from a real car).
                0x91C8 => reply(LBC, did, 24, (b.soc * 0.01 * 52_000.0 * b.soh as f64 / 100.0) as u64),
                0x91C1 => reply(LBC, did, 24, 2_400_000),
                0x91BC => reply(LBC, did, 16, 975),
                0x91BD => reply(LBC, did, 16, 968),
                0x91C6 => reply(LBC, did, 16, 340),
                0x91C7 => reply(LBC, did, 16, 352),
                0x900F => reply(LBC, did, 16, 9_800),
                0x900E => reply(LBC, did, 16, 4_200),
                0x9018 => reply(LBC, did, 16, 4_600),
                0x9005 => reply(LBC, did, 16, 3_890),
                0x900D => reply(LBC, did, 32, 48_000 + 40),
                0x9001 => reply(LBC, did, 16, 300 + (b.soc * 100.0) as u64 + 150),
                0x91B9 => reply(LBC, did, 16, 300 + (b.soc * 100.0) as u64 + 50),
                0x91BA => reply(LBC, did, 16, 300 + (b.soc * 100.0) as u64 + 250),
                0x9013 => reply(LBC, did, 16, 640 + (13 + warm) * 16),
                0x9014 => reply(LBC, did, 16, 640 + (15 + warm) * 16),
                0x91CD => reply(LBC, did, 16, 640 + 12 * 16),
                0x91B7 => reply(LBC, did, 16, 640 + 24 * 16),
                0x9011 => reply(LBC, did, 16, 14_080),
                0x9244 => reply(LBC, did, 32, 0),
                0x9247 => reply(LBC, did, 32, b.km as u64 * 22),
                0x9246 => reply(LBC, did, 32, 0),
                0x9212 => reply(LBC, did, 16, 1_150),
                0x924F => reply(LBC, did, 32, 310 * 1024),
                0x9250 => reply(LBC, did, 32, 1_920 * 1024),
                0x901B..=0x901D => {
                    let text: &[u8] = match did {
                        0x901B => b"SIMBATTERY000000000000001",
                        0x901C => b"SIMTRACE00000000001",
                        _ => b"SIMFIN01",
                    };
                    let mut m = vec![0x62, hi.to_owned(), lo.to_owned()];
                    m.extend_from_slice(text);
                    vec![(LBC, m)]
                }
                _ => vec![(LBC, vec![0x7F, 0x22, 0x31])],
            }
        }
        (0x18DADBF1, [sid, ..]) => vec![(LBC, vec![0x7F, *sid, 0x11])],
        _ => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn put_matches_the_reading_convention() {
        let mut m = vec![0x61, 0x41];
        put(&mut m, 16, 31, 4000);
        assert_eq!(m, vec![0x61, 0x41, 0x0F, 0xA0]);
        put(&mut m, 36, 39, 0xF);
        assert_eq!(m[4], 0x0F);
    }

    #[test]
    fn phase_two_cells() {
        assert_eq!(ph2_cell(0x9021), Some(1));
        assert_eq!(ph2_cell(0x903F), Some(31));
        assert_eq!(ph2_cell(0x9040), None);
        assert_eq!(ph2_cell(0x9041), Some(32));
        assert_eq!(ph2_cell(0x9061), Some(63));
        assert_eq!(ph2_cell(0x9081), Some(94));
        assert_eq!(ph2_cell(0x9083), Some(96));
    }
}
