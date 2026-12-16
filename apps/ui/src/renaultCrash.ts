// Crash and high-voltage safety check for Renault cars: a few values the
// control units keep about crashes and the battery's insulation, plus the
// kilometres each unit stores. Names and meanings are CanZE's (read only).
// Pure functions, tested in renaultCrash.test.ts.

import { t } from './i18n';
import type { RenaultValue } from './types';

export type CrashKind = 'crash' | 'crash_violent' | 'insulation' | 'insulation_ohm' | 'km';

export interface CrashItem {
  ecu: string;
  request: string;
  /** The value's exact CanZE name. */
  name: string;
  label: string;
  kind: CrashKind;
  /** Raw list values that mean "yes, this happened / failed". */
  bad?: number[];
  /** Raw list values that mean "not available": not judged. */
  unknown?: number[];
}

export const CRASH_ITEMS: Record<string, CrashItem[]> = {
  'zoe-ph1': [
    {
      ecu: 'EVC',
      request: '223419',
      name: '($3419) Memorized crash level 1 (medium) detection',
      label: 'Medium crash remembered by the vehicle controller',
      kind: 'crash',
      bad: [1],
    },
    {
      ecu: 'EVC',
      request: '22341A',
      name: '($341A) Memorized crash level 2 (violent) detection',
      label: 'Violent crash remembered by the vehicle controller',
      kind: 'crash_violent',
      bad: [1],
    },
    {
      ecu: 'EVC',
      request: '22212E',
      name: '($212E) A crash occured and the diagnostic add-on strategy is frozen',
      label: 'Crash detected (vehicle controller)',
      kind: 'crash',
      bad: [1],
    },
    { ecu: 'USM', request: '2121', name: 'CrashDetected', label: 'Crash detected (fuse and relay box)', kind: 'crash', bad: [1] },
    { ecu: 'EVC', request: '22330C', name: '($330C) HV Network Insulation level', label: 'High-voltage insulation fault', kind: 'insulation', bad: [1, 2], unknown: [3] },
    { ecu: 'EVC', request: '223335', name: '($3335) 1st level insulation Alert MMI request', label: 'Insulation warning, level 1', kind: 'insulation', bad: [2], unknown: [0, 3] },
    { ecu: 'EVC', request: '223336', name: '($3336) 2nd level insulation Alert MMI request', label: 'Insulation warning, level 2', kind: 'insulation', bad: [2], unknown: [0, 3] },
    { ecu: 'EVC', request: '2233EE', name: '($33EE) Resistance insulation value', label: 'Insulation resistance (vehicle controller)', kind: 'insulation_ohm' },
    { ecu: 'LBC', request: '221411', name: '1411_Isolation Impedance', label: 'Insulation resistance (battery controller)', kind: 'insulation_ohm' },
    { ecu: 'EVC', request: '222006', name: '($2006) Total vehicle distance', label: 'Vehicle controller', kind: 'km' },
    { ecu: 'TDB', request: '220206', name: 'Config Entretien_Odometre general', label: 'Instrument panel', kind: 'km' },
  ],
  'zoe-ph2': [
    {
      ecu: 'EVC-HCM-VCM',
      request: '222091',
      name: 'Coherent airbag crash frame memorization',
      label: 'Airbag crash signal remembered by the vehicle controller',
      kind: 'crash',
      bad: [240],
    },
    { ecu: 'EVC-HCM-VCM', request: '222090', name: 'Coherent airbag crash frame detection', label: 'Airbag crash signal now', kind: 'crash', bad: [240] },
    {
      ecu: 'EVC-HCM-VCM',
      request: '22303D',
      name: 'Measured insulation resistance of the HVB (High Voltage Battery)',
      label: 'Insulation resistance (vehicle controller)',
      kind: 'insulation_ohm',
    },
    { ecu: 'EVC-HCM-VCM', request: '222006', name: 'Total vehicle distance', label: 'Vehicle controller', kind: 'km' },
  ],
};

/** Requests to read, per unit. */
export function crashRequests(car: string): Record<string, string[]> {
  const out: Record<string, string[]> = {};
  for (const i of CRASH_ITEMS[car] ?? []) (out[i.ecu] ??= []).includes(i.request) || out[i.ecu].push(i.request);
  return out;
}

export interface CrashReading {
  item: CrashItem;
  value: RenaultValue | null;
  /** true = it happened / failed, false = no, null = not read or not available. */
  bad: boolean | null;
}

/** `values` are keyed by unit id. */
export function crashReadings(car: string, values: Record<string, RenaultValue[]>): CrashReading[] {
  return (CRASH_ITEMS[car] ?? []).map((item) => {
    const value = (values[item.ecu] ?? []).find((v) => v.name === item.name && v.request === item.request) ?? null;
    let bad: boolean | null = null;
    if (value && item.bad && typeof value.number === 'number' && !item.unknown?.includes(value.number)) bad = item.bad.includes(value.number);
    return { item, value, bad };
  });
}

/**
 * Insulation guide: ISO 6469-3 asks at least 100 ohm per volt (DC), 500 ohm per volt is the usual stricter level:
 * about 40 kΩ / 200 kΩ for a ~400 V battery. Only the car's own insulation alarm counts as a problem; a low
 * measured value is a concern, because the value's scaling is not yet confirmed on a real car.
 */
export const OHM_GOOD = 200_000;

export interface CrashSummary {
  crash: { answer: 'good' | 'concern' | 'problem'; detail: string } | null;
  insulation: { answer: 'good' | 'concern' | 'problem'; detail: string } | null;
  km: { answer: 'good' | 'concern'; detail: string } | null;
}

export function summarize(readings: CrashReading[]): CrashSummary {
  const out: CrashSummary = { crash: null, insulation: null, km: null };

  const crash = readings.filter((r) => r.item.kind === 'crash' || r.item.kind === 'crash_violent');
  const crashRead = crash.filter((r) => r.bad !== null);
  if (crashRead.length > 0) {
    const yes = crashRead.filter((r) => r.bad);
    out.crash =
      yes.length === 0
        ? { answer: 'good', detail: t('No crash remembered by the control units that were read.') }
        : yes.some((r) => r.item.kind === 'crash_violent')
          ? {
              answer: 'problem',
              detail: t('The car remembers a violent crash: {list}. Have the structure and the high-voltage system inspected.', {
                list: yes.map((r) => t(r.item.label)).join(', '),
              }),
            }
          : { answer: 'concern', detail: t('The car remembers a crash: {list}. Ask for the repair and expert reports.', { list: yes.map((r) => t(r.item.label)).join(', ') }) };
  }

  const alarms = readings.filter((r) => r.item.kind === 'insulation' && r.bad !== null);
  const ohms = readings.filter((r) => r.item.kind === 'insulation_ohm' && typeof r.value?.number === 'number' && r.value.number > 0);
  if (alarms.length > 0 || ohms.length > 0) {
    const failed = alarms.filter((r) => r.bad);
    const lowest = ohms.length > 0 ? Math.min(...ohms.map((r) => r.value!.number!)) : null;
    const kohm = (o: number) => `${Math.round(o / 1000)} kΩ`;
    const measured = lowest === null ? '' : ' ' + t('Lowest measured: {v}.', { v: kohm(lowest) });
    out.insulation =
      failed.length > 0
        ? {
            answer: 'problem',
            detail:
              t('The car reports a high-voltage insulation fault: {list}. Do not charge or drive it until a qualified workshop has checked it.', {
                list: failed.map((r) => t(r.item.label)).join(', '),
              }) + measured,
          }
        : lowest !== null && lowest < OHM_GOOD
          ? {
              answer: 'concern',
              detail: t(
                'Measured insulation resistance {v} is lower than usual (the minimum is about 40 kΩ for this battery). The car itself reports no fault, and this reading is not yet confirmed on a real car: have it checked before relying on it.',
                {
                  v: kohm(lowest),
                },
              ),
            }
          : { answer: 'good', detail: t('No high-voltage insulation fault reported.') + measured };
  }

  const km = readings.filter((r) => r.item.kind === 'km' && typeof r.value?.number === 'number' && r.value.number > 0);
  if (km.length >= 2) {
    const nums = km.map((r) => r.value!.number!);
    const spread = Math.max(...nums) - Math.min(...nums);
    const list = km.map((r) => `${t(r.item.label)} ${Math.round(r.value!.number!)} km`).join(', ');
    out.km =
      spread <= Math.max(200, Math.max(...nums) * 0.01)
        ? { answer: 'good', detail: t('The units agree: {list}.', { list }) }
        : { answer: 'concern', detail: t('The units disagree by {d} km: {list}. A unit was replaced or the kilometres were changed.', { d: Math.round(spread), list }) };
  }
  return out;
}
