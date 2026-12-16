import { describe, expect, it } from 'vitest';
import { crashReadings, crashRequests, summarize } from './renaultCrash';
import type { RenaultValue } from './types';

const v = (name: string, request: string, number: number, value = String(number)): RenaultValue => ({ name, request, number, value });

const ph1 = (crash1: number, crash2: number, insul: number, ohm: number, tdbKm: number) => ({
  EVC: [
    v('($3419) Memorized crash level 1 (medium) detection', '223419', crash1),
    v('($341A) Memorized crash level 2 (violent) detection', '22341A', crash2),
    v('($330C) HV Network Insulation level', '22330C', insul),
    v('($33EE) Resistance insulation value', '2233EE', ohm),
    v('($2006) Total vehicle distance', '222006', 60000),
  ],
  TDB: [v('Config Entretien_Odometre general', '220206', tdbKm)],
});

describe('crash and safety check', () => {
  it('asks each unit only once per request', () => {
    const r = crashRequests('zoe-ph1');
    expect(r.EVC).toContain('223419');
    expect(new Set(r.EVC).size).toBe(r.EVC.length);
    expect(r.USM).toEqual(['2121']);
    expect(crashRequests('nope')).toEqual({});
  });

  it('is all good on a car with no crash, no fault and matching kilometres', () => {
    const s = summarize(crashReadings('zoe-ph1', ph1(0, 0, 0, 1_500_000, 60050)));
    expect(s.crash?.answer).toBe('good');
    expect(s.insulation?.answer).toBe('good');
    expect(s.km?.answer).toBe('good');
  });

  it('flags a remembered crash, a violent one harder', () => {
    expect(summarize(crashReadings('zoe-ph1', ph1(1, 0, 0, 1_500_000, 60000))).crash?.answer).toBe('concern');
    expect(summarize(crashReadings('zoe-ph1', ph1(1, 1, 0, 1_500_000, 60000))).crash?.answer).toBe('problem');
  });

  it("trusts the car's own insulation alarm; a low measured value is only a concern", () => {
    expect(summarize(crashReadings('zoe-ph1', ph1(0, 0, 2, 1_500_000, 60000))).insulation?.answer).toBe('problem');
    expect(summarize(crashReadings('zoe-ph1', ph1(0, 0, 0, 30_000, 60000))).insulation?.answer).toBe('concern');
    // "Unavailable" and 0 Ω are not judged.
    expect(summarize(crashReadings('zoe-ph1', { EVC: [v('($330C) HV Network Insulation level', '22330C', 3)] })).insulation).toBeNull();
  });

  it('notices kilometres that disagree between units', () => {
    expect(summarize(crashReadings('zoe-ph1', ph1(0, 0, 0, 1_500_000, 40000))).km?.answer).toBe('concern');
  });

  it('says nothing when nothing was read', () => {
    expect(summarize(crashReadings('zoe-ph1', {}))).toEqual({ crash: null, insulation: null, km: null });
  });
});
