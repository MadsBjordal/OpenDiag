import { describe, expect, it } from 'vitest';
import { autoResults, combine, CRITICAL_CAP, itemsFor, score, verdict, type CheckResult } from './buyCheck';
import type { EvBatteryReport, RenaultScan } from './types';

const ev = (over: Partial<EvBatteryReport> = {}): EvBatteryReport => ({
  simulated: false,
  definition: 'renault-zoe-ph1',
  definition_name: 'Zoe',
  status: 'implemented_tested',
  source_url: '',
  supported: true,
  reason: null,
  values: [
    { key: 'soh', name: 'SOH', value: 88, unit: '%' },
    { key: 'car_km', name: 'Car', value: 60000, unit: 'km' },
  ],
  cells: Array(96).fill(3.8),
  lowest: null,
  highest: null,
  average: 3.8,
  spread_mv: 9,
  pack_volts: 350,
  temperatures: [],
  mileage: { car_km: 60000, battery_km: 88000, difference_km: 28000, verdict: 'battery_more', kwh_per_100km: 20 },
  notes: [],
  at_ms: 0,
  ...over,
});

const renault = (dtcs: RenaultScan['units'][number]['dtcs']): RenaultScan => ({
  car: 'zoe-ph1',
  car_name: 'Zoe',
  simulated: false,
  at: '',
  units: [
    {
      ecu: 'EVC',
      name: 'EVC',
      simulated: false,
      answered: true,
      session: '',
      dtcs_read: true,
      dtcs: [],
      not_faults: 0,
      identity: [{ name: 'V.I.N', value: 'VF1AG000X66000001', number: null, request: '2181' }],
      notes: [],
    },
    { ecu: 'UCH', name: 'UCH', simulated: false, answered: true, session: '', dtcs_read: true, dtcs, not_faults: 1, identity: [], notes: [] },
  ],
});

const dtc = (active: boolean) => ({
  code: '9553-44',
  description: 'APC/ line',
  failure: null,
  active,
  confirmed: true,
  pending: false,
  warning_light: false,
  status: active ? 9 : 8,
});

describe('readings tick off checks', () => {
  it('judges the battery and the kilometres', () => {
    const a = autoResults({ ev: ev(), advertKm: 59500 });
    expect(a.ev_soh.answer).toBe('good');
    expect(a.ev_cells.answer).toBe('good');
    expect(a.ev_battery_age.answer).toBe('concern');
    expect(a.odometer.answer).toBe('good');
    expect(autoResults({ ev: ev(), advertKm: 70000 }).odometer.answer).toBe('problem');
    expect(autoResults({ ev: ev({ values: [{ key: 'soh', name: '', value: 70, unit: '%' }] }) }).ev_soh.answer).toBe('problem');
    expect(autoResults({ ev: ev({ spread_mv: 60 }) }).ev_cells.answer).toBe('problem');
    // Without an advert figure there is nothing to compare.
    expect(autoResults({ ev: ev() }).odometer).toBeUndefined();
  });

  it('compares the VIN from a Renault unit with the papers', () => {
    expect(autoResults({ renault: renault([]), paperVin: 'vf1ag000x66000001' }).vin_match.answer).toBe('good');
    expect(autoResults({ renault: renault([]), paperVin: 'VF1AG000X66000009' }).vin_match.answer).toBe('problem');
    expect(autoResults({ renault: renault([]) }).vin_match).toBeUndefined();
  });

  it('grades the units’ fault codes', () => {
    expect(autoResults({ renault: renault([]) }).unit_codes.answer).toBe('good');
    expect(autoResults({ renault: renault([dtc(false)]) }).unit_codes.answer).toBe('concern');
    expect(autoResults({ renault: renault([dtc(true)]) }).unit_codes.answer).toBe('problem');
  });

  it('reads the 12 V battery voltage', () => {
    expect(autoResults({ adapterVoltage: 12.6 }).low_voltage.answer).toBe('good');
    expect(autoResults({ adapterVoltage: 12.1 }).low_voltage.answer).toBe('concern');
    expect(autoResults({ adapterVoltage: 11.5 }).low_voltage.answer).toBe('problem');
    expect(autoResults({ adapterVoltage: 0 }).low_voltage).toBeUndefined();
  });
});

describe('score', () => {
  const items = itemsFor('renault_ev');

  it('is null until something is checked, and 100 when all is good', () => {
    expect(score(items, combine(items, {}, {})).score).toBeNull();
    const allGood = Object.fromEntries(items.map((i) => [i.id, 'good' as const]));
    const s = score(items, combine(items, {}, allGood));
    expect(s.score).toBe(100);
    expect(s.coverage).toBe(100);
    expect(verdict(s)).toBe('Looks good');
  });

  it('lets a manual answer override a reading, and skipped checks do not count', () => {
    const auto: Record<string, CheckResult> = { ev_soh: { answer: 'problem', detail: '' } };
    const answers = combine(items, auto, { ev_soh: 'good', tyres: 'skip' });
    expect(answers.ev_soh).toBe('good');
    const s = score(items, answers);
    expect(s.score).toBe(100);
    expect(s.answered).toBe(1);
  });

  it('weighs concerns as half and caps the score on a critical problem', () => {
    const half = score(items, combine(items, {}, { ev_soh: 'concern' }));
    expect(half.score).toBe(50);
    const allGood = Object.fromEntries(items.map((i) => [i.id, 'good' as const]));
    const s = score(items, combine(items, {}, { ...allGood, vin_match: 'problem' }));
    expect(s.score).toBe(CRITICAL_CAP);
    expect(s.critical).toEqual(['VIN matches the papers']);
    expect(verdict(s)).toBe('Walk away unless explained');
  });

  it('shows Renault and EV checks only for those cars', () => {
    const any = itemsFor('any').map((i) => i.id);
    expect(any).not.toContain('ev_soh');
    expect(any).not.toContain('unit_codes');
    expect(itemsFor('ev').map((i) => i.id)).toContain('ev_soh');
    expect(itemsFor('ev').map((i) => i.id)).not.toContain('unit_codes');
    expect(new Set(items.map((i) => i.id)).size).toBe(items.length);
  });
});
