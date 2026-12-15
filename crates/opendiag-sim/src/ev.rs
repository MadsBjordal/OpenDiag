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
}
