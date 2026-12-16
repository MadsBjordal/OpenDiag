//! SIMULATED Renault control units for the whole-car scan: a body control
//! unit that needs its diagnostic session before it answers, stored fault
//! codes and identification texts. Values are made up for testing.

/// Answers to one request addressed to `tx`, or `None` when this simulator
/// has no such unit (the battery simulator may answer it instead).
/// `sessions` holds the units whose diagnostic session is open.
pub fn answer(
    phase: u8,
    sessions: &mut Vec<u32>,
    tx: u32,
    req: &[u8],
) -> Option<Vec<(u32, Vec<u8>)>> {
    let open = sessions.contains(&tx);
    let refuse = |rx: u32, nrc: u8| Some(vec![(rx, vec![0x7F, req[0], nrc])]);
    let ok = |rx: u32, mut m: Vec<u8>, body: &[u8]| {
        m.extend_from_slice(body);
        Some(vec![(rx, m)])
    };
    match (phase, tx) {
        // Phase 1 body control module (UCH): needs Renault's session C0.
        (1, 0x745) => {
            let rx = 0x765;
            match req {
                [0x10, 0xC0] => {
                    sessions.push(tx);
                    ok(rx, vec![0x50, 0xC0], &[])
                }
                [0x10, 0x81] => {
                    sessions.retain(|t| *t != tx);
                    ok(rx, vec![0x50, 0x81], &[])
                }
                _ if !open => refuse(rx, 0x7F),
                // Real units answer with their own status mask (0x7B here), not the one asked for.
                [0x19, 0x02, mask] => ok(
                    rx,
                    vec![0x59, 0x02, *mask & 0x7B],
                    // 9553-44 confirmed and failing now; 95E3-00 only "not complete".
                    &[0x95, 0x53, 0x44, 0x09, 0x95, 0xE3, 0x00, 0x50],
                ),
                [0x21, 0x80] => {
                    let mut b = b"SIMUL".to_vec(); // PartNumber.LowerPart (bits 16-55)
                    b.push(0x42); // DiagnosticIdentificationCode
                    b.extend_from_slice(b"S01"); // SupplierNumber.ITG
                    b.extend_from_slice(b"HW001"); // HardwareNumber.LowerPart
                    b.extend_from_slice(&[0x01, 0x23, 0x00, 0x04, 0x00, 0x05]);
                    b.extend_from_slice(&[0x01, 0x02, 0x03, 0x04]);
                    ok(rx, vec![0x61, 0x80], &b)
                }
                [sid, ..] => Some(vec![(rx, vec![0x7F, *sid, 0x12])]),
                [] => None,
            }
        }
        // Phase 1 vehicle controller (EVC): answers without a session.
        (1, 0x7E4) => {
            let rx = 0x7EC;
            match req {
                [0x19, 0x02, mask] => ok(rx, vec![0x59, 0x02, *mask & 0x7B], &[]),
                [0x21, 0x81] => ok(rx, vec![0x61, 0x81], b"VF1AG000X66000001\x12\x34"),
                // Crash memory: a medium crash remembered, no violent one.
                [0x22, 0x34, 0x19] => ok(rx, vec![0x62, 0x34, 0x19], &[0x01]),
                [0x22, 0x34, 0x1A] => ok(rx, vec![0x62, 0x34, 0x1A], &[0x00]),
                // Insulation: no fault, 1.5 MOhm (x100 ohm).
                [0x22, 0x33, 0x0C] => ok(rx, vec![0x62, 0x33, 0x0C], &[0x00]),
                [0x22, 0x33, 0xEE] => ok(rx, vec![0x62, 0x33, 0xEE], &[0x3A, 0x98]),
                _ => None,
            }
        }
        // Phase 2 vehicle controller: needs the UDS extended session for codes.
        (2, 0x18DADAF1) => {
            let rx = 0x18DAF1DA;
            match req {
                [0x10, 0x03] => {
                    sessions.push(tx);
                    ok(rx, vec![0x50, 0x03], &[0x00, 0x32, 0x01, 0xF4])
                }
                [0x10, 0x01] => {
                    sessions.retain(|t| *t != tx);
                    ok(rx, vec![0x50, 0x01], &[0x00, 0x32, 0x01, 0xF4])
                }
                [0x19, 0x02, mask] if open => {
                    ok(rx, vec![0x59, 0x02, *mask & 0x7B], &[0x05, 0x34, 0x09, 0x08])
                }
                [0x19, ..] => refuse(rx, 0x7F),
                [0x22, 0xF1, 0x90] => ok(rx, vec![0x62, 0xF1, 0x90], b"VF1AG000X66000002"),
                [0x22, 0xF1, _] => refuse(rx, 0x31),
                _ => None,
            }
        }
        _ => None,
    }
}
