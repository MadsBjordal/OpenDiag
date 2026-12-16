// The whole-car Renault scan, shared by the Renault page and the buying check.
import { call } from './api';
import type { RenaultCarInfo, RenaultEcuResult, RenaultReadResult, RenaultScan, RenaultValue } from './types';

export async function renaultCars(): Promise<RenaultCarInfo[]> {
  return call<RenaultCarInfo[]>('renault_cars');
}

/** Which bundled Renault car answers, or null. */
export async function detectRenault(): Promise<string | null> {
  return call<string | null>('renault_detect');
}

/**
 * Scans every unit of `car`, one at a time. `sessions` is the person's OK to
 * open diagnostic sessions (read only). `stop()` ends it after the current unit.
 */
export async function scanRenault(
  car: RenaultCarInfo,
  sessions: boolean,
  onProgress: (done: number, total: number, unit: string, partial: RenaultEcuResult[]) => void,
  stop: () => boolean = () => false,
): Promise<RenaultScan> {
  const units: RenaultEcuResult[] = [];
  for (const [i, e] of car.ecus.entries()) {
    if (stop()) break;
    onProgress(i, car.ecus.length, e.name, units);
    try {
      units.push(await call<RenaultEcuResult>('renault_scan_ecu', { car: car.id, ecu: e.id, sessions }));
    } catch (err) {
      units.push({
        ecu: e.id,
        name: e.name,
        simulated: false,
        answered: false,
        session: '',
        dtcs_read: false,
        dtcs: [],
        not_faults: 0,
        identity: [],
        notes: [String(err instanceof Error ? err.message : err)],
      });
    }
  }
  onProgress(units.length, car.ecus.length, '', units);
  return { car: car.id, car_name: car.name, simulated: units.some((u) => u.simulated), at: new Date().toISOString(), units };
}

/** Every fault found by a scan, with its unit. */
export function renaultFaults(scan: RenaultScan) {
  return scan.units.flatMap((u) => u.dtcs.map((d) => ({ unit: u.name, ...d })));
}

/** Reads the crash and safety values (renaultCrash.ts) of every unit that has them. */
export async function readCrashValues(car: string, sessions: boolean, requests: Record<string, string[]>): Promise<Record<string, RenaultValue[]>> {
  const out: Record<string, RenaultValue[]> = {};
  for (const [ecu, reqs] of Object.entries(requests)) {
    try {
      out[ecu] = (await call<RenaultReadResult>('renault_read', { car, ecu, requests: reqs, sessions })).values;
    } catch {
      out[ecu] = [];
    }
  }
  return out;
}
