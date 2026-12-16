// "Buying a car" check: what the car itself can tell us is ticked off from
// the readings, the rest is answered by the person. Gives a score of 0-100.
// Pure functions (no engine calls) so the rules are tested in buyCheck.test.ts.

import { t } from './i18n';
import type { CrashSummary } from './renaultCrash';
import type { EvBatteryReport, Report, RenaultScan } from './types';

export type Answer = 'good' | 'concern' | 'problem' | 'skip';

export type CarKind = 'any' | 'ev' | 'renault_ev';

export interface CheckItem {
  id: string;
  group: string;
  title: string;
  /** What to look at or ask. */
  how: string;
  /** How much it counts in the score (0 = information only). */
  weight: number;
  /** A problem here caps the score (a reason to walk away). */
  critical?: boolean;
  /** Filled in from the car's readings when they say enough. */
  auto?: boolean;
  /** Which cars it is shown for. */
  kind: CarKind;
}

export interface CheckResult {
  answer: Answer;
  detail: string;
}

export interface Evidence {
  report?: Report | null;
  ev?: EvBatteryReport | null;
  renault?: RenaultScan | null;
  adapterVoltage?: number | null;
  /** VIN on the registration papers, typed by the person. */
  paperVin?: string;
  /** Kilometres in the advert or on the papers. */
  advertKm?: number | null;
  /** Crash and safety values of a Renault (renaultCrash.ts), summarised. */
  crash?: CrashSummary | null;
}

/** Highest score when a critical check failed. */
export const CRITICAL_CAP = 30;

export const VALUE: Record<Exclude<Answer, 'skip'>, number> = { good: 1, concern: 0.5, problem: 0 };

export const ITEMS: CheckItem[] = [
  // Read from the car
  {
    id: 'vin_match',
    group: 'From the car',
    title: 'VIN matches the papers',
    how: 'Type the VIN from the registration papers; it is compared with the VIN the car reports.',
    weight: 10,
    critical: true,
    auto: true,
    kind: 'any',
  },
  {
    id: 'warning_light',
    group: 'From the car',
    title: 'No engine/fault warning light',
    how: 'Read from the car (OBD). Otherwise look at the dashboard with the car switched on.',
    weight: 8,
    auto: true,
    kind: 'any',
  },
  { id: 'obd_codes', group: 'From the car', title: 'No standard fault codes', how: 'Read with a full scan (OBD-II).', weight: 8, auto: true, kind: 'any' },
  {
    id: 'readiness',
    group: 'From the car',
    title: 'Self-tests complete (codes not just cleared)',
    how: 'Many unfinished self-tests can mean the fault codes were cleared shortly before the sale.',
    weight: 5,
    auto: true,
    kind: 'any',
  },
  {
    id: 'unit_codes',
    group: 'From the car',
    title: 'No fault codes in any control unit',
    how: 'Whole-car Renault scan: every unit, not only the engine.',
    weight: 10,
    auto: true,
    kind: 'renault_ev',
  },
  {
    id: 'low_voltage',
    group: 'From the car',
    title: '12 V battery voltage',
    how: 'The adapter measures it. With the car off: 12.4 V or more is fine.',
    weight: 4,
    auto: true,
    kind: 'any',
  },
  {
    id: 'odometer',
    group: 'From the car',
    title: 'Kilometres match the advert',
    how: 'Type the kilometres from the advert; they are compared with what the car reports.',
    weight: 8,
    critical: true,
    auto: true,
    kind: 'any',
  },
  {
    id: 'ev_soh',
    group: 'From the car',
    title: 'Battery health (SOH)',
    how: 'Read from the battery controller. 85 % or more is good for its age.',
    weight: 15,
    auto: true,
    kind: 'ev',
  },
  {
    id: 'ev_cells',
    group: 'From the car',
    title: 'Battery cells even',
    how: 'Difference between the highest and lowest cell. Under 20 mV is good.',
    weight: 6,
    auto: true,
    kind: 'ev',
  },
  {
    id: 'ev_battery_age',
    group: 'From the car',
    title: 'Battery and car kilometres agree',
    how: 'The battery keeps its own kilometres and energy. Much more than the car means it was probably replaced or swapped: ask for its history.',
    weight: 5,
    auto: true,
    kind: 'ev',
  },
  {
    id: 'crash_memory',
    group: 'From the car',
    title: 'Crash memory',
    how: 'Some control units remember a crash (medium or violent). Read automatically by Read the car.',
    weight: 6,
    auto: true,
    kind: 'renault_ev',
  },
  {
    id: 'hv_insulation',
    group: 'From the car',
    title: 'High-voltage insulation',
    how: "The car checks that the high-voltage system is insulated from the body. After a crash this matters for safety: a fault means don't charge or drive until checked.",
    weight: 8,
    critical: true,
    auto: true,
    kind: 'renault_ev',
  },
  {
    id: 'km_units',
    group: 'From the car',
    title: 'Kilometres agree between units',
    how: 'Several units store the kilometres. A large difference means a unit was replaced or the kilometres were changed.',
    weight: 5,
    auto: true,
    kind: 'renault_ev',
  },
  // Battery and charging
  {
    id: 'battery_history',
    group: 'Battery and charging',
    title: 'Battery history known',
    how: 'Ask a dealer to check the VIN for battery replacement or repairs, and why.',
    weight: 5,
    kind: 'ev',
  },
  {
    id: 'battery_owned',
    group: 'Battery and charging',
    title: 'Battery bought, or lease understood',
    how: 'Leased batteries have a monthly fee. Check the papers and that the lease can be transferred.',
    weight: 5,
    kind: 'ev',
  },
  {
    id: 'charge_slow',
    group: 'Battery and charging',
    title: 'Charges on a home/wall charger',
    how: 'Plug in on 7 kW or less: starts without errors and keeps charging.',
    weight: 6,
    kind: 'ev',
  },
  {
    id: 'charge_fast',
    group: 'Battery and charging',
    title: 'Charges on a fast public charger',
    how: 'Try a 22 kW (AC) or rapid post: starts and charges at a sensible rate.',
    weight: 6,
    kind: 'ev',
  },
  { id: 'cables', group: 'Battery and charging', title: 'Charge cables present and undamaged', how: 'Plugs clean, no cuts or crushed sections.', weight: 2, kind: 'ev' },
  {
    id: 'low_battery_age',
    group: 'Battery and charging',
    title: '12 V battery not old',
    how: 'Ask when it was last replaced. A weak 12 V battery causes false warnings and charging faults.',
    weight: 2,
    kind: 'ev',
  },
  // Car
  { id: 'test_drive', group: 'The car', title: 'Test drive', how: 'Drives straight, brakes pull straight, no knocks over bumps, no unusual noises.', weight: 8, kind: 'any' },
  {
    id: 'brakes',
    group: 'The car',
    title: 'Brakes and brake hoses',
    how: 'No leaks. On a Zoe ask whether the front brake hose rubbing fix was done. Brake fluid within 4 years.',
    weight: 5,
    kind: 'any',
  },
  { id: 'tyres', group: 'The car', title: 'Tyres', how: 'Enough tread, no wear on the inner edges, matching tyres per axle.', weight: 3, kind: 'any' },
  {
    id: 'body',
    group: 'The car',
    title: 'Body, rust and accident signs',
    how: 'Even panel gaps, same paint colour, no rust or repaired damage underneath.',
    weight: 6,
    kind: 'any',
  },
  { id: 'heating', group: 'The car', title: 'Heating and air conditioning', how: 'Gets warm and cold, no unusual noise.', weight: 4, kind: 'any' },
  { id: 'electrics', group: 'The car', title: 'Lights, windows, locks, screen', how: 'Everything works, including both keys or cards.', weight: 3, kind: 'any' },
  // Paperwork
  { id: 'service', group: 'Paperwork', title: 'Service history', how: 'Service book and invoices.', weight: 4, kind: 'any' },
  { id: 'recalls', group: 'Paperwork', title: 'Recalls done', how: 'A dealer checks the VIN for open recalls.', weight: 3, kind: 'any' },
  {
    id: 'history_report',
    group: 'Paperwork',
    title: 'History report clean',
    how: 'A history report (for example carVertical) shows no damage, theft or odometer rollback.',
    weight: 5,
    kind: 'any',
  },
];

export function itemsFor(kind: CarKind): CheckItem[] {
  return ITEMS.filter((i) => i.kind === 'any' || i.kind === kind || (i.kind === 'ev' && kind === 'renault_ev'));
}

const normVin = (v: string) => v.toUpperCase().replace(/[^A-Z0-9]/g, '');

/** The VIN the car reported: standard OBD first, then a Renault unit. */
export function carVin(e: Evidence): string | null {
  const obd = e.report?.vehicle.vin?.vin;
  if (obd) return normVin(obd);
  for (const u of e.renault?.units ?? []) {
    const v = u.identity.find((x) => /\bvin\b|v\.i\.n|vin in ascii/i.test(x.name) && normVin(x.value).length === 17);
    if (v) return normVin(v.value);
  }
  return null;
}

function evValue(ev: EvBatteryReport | null | undefined, key: string): number | null {
  return ev?.supported ? (ev.values.find((v) => v.key === key)?.value ?? null) : null;
}

/** What the readings say, per check id. Checks the readings cannot judge are left out. */
export function autoResults(e: Evidence): Record<string, CheckResult> {
  const out: Record<string, CheckResult> = {};
  const r = e.report;

  const vin = carVin(e);
  if (vin && e.paperVin && normVin(e.paperVin).length > 0) {
    out.vin_match =
      normVin(e.paperVin) === vin
        ? { answer: 'good', detail: t('The car reports {vin}, the same as the papers.', { vin }) }
        : { answer: 'problem', detail: t('The car reports {vin}, but the papers say {paper}.', { vin, paper: normVin(e.paperVin) }) };
  }

  if (r && r.readiness.length > 0) {
    const mil = r.readiness.some(([, m]) => m.mil_on);
    out.warning_light = mil
      ? { answer: 'problem', detail: t('The car reports its fault warning light (MIL) is on.') }
      : { answer: 'good', detail: t('The car reports the fault warning light is off.') };
    const avail = r.readiness.flatMap(([, m]) => m.monitors.filter((x) => x.available));
    const open = avail.filter((x) => !x.complete);
    if (avail.length > 0) {
      out.readiness =
        open.length === 0
          ? { answer: 'good', detail: t('All {total} self-tests have finished.', { total: avail.length }) }
          : open.length <= 1
            ? { answer: 'good', detail: t('{open} of {total} self-tests not finished yet (normal after a short drive).', { open: open.length, total: avail.length }) }
            : {
                answer: 'concern',
                detail: t('{open} of {total} self-tests not finished: the codes may have been cleared recently, or the battery was disconnected.', {
                  open: open.length,
                  total: avail.length,
                }),
              };
    }
  }

  if (r && r.health.verdict !== 'incomplete') {
    const stored = r.dtcs.filter((d) => d.kind !== 'pending');
    const serious = r.dtcs.filter((d) => d.explanation.severity === 'high' || d.explanation.severity === 'critical');
    out.obd_codes =
      r.dtcs.length === 0
        ? { answer: 'good', detail: t('No fault codes in the scanned modules.') }
        : serious.length > 0
          ? { answer: 'problem', detail: t('{n} fault code(s), serious: {codes}.', { n: r.dtcs.length, codes: serious.map((d) => d.code).join(', ') }) }
          : {
              answer: 'concern',
              detail: t('{stored} stored and {pending} pending fault code(s): {codes}.', {
                stored: stored.length,
                pending: r.dtcs.length - stored.length,
                codes: r.dtcs.map((d) => d.code).join(', '),
              }),
            };
  }

  const s = e.renault;
  if (s && s.units.some((u) => u.answered)) {
    const faults = s.units.flatMap((u) => u.dtcs.map((d) => ({ unit: u.name, ...d })));
    const bad = faults.filter((f) => f.active || f.warning_light);
    const answered = s.units.filter((u) => u.answered).length;
    out.unit_codes =
      faults.length === 0
        ? { answer: 'good', detail: t('{units} units answered, no fault codes.', { units: answered }) }
        : bad.length > 0
          ? {
              answer: 'problem',
              detail: t('{n} fault code(s), {now} failing now or with a warning light: {codes}.', {
                n: faults.length,
                now: bad.length,
                codes: bad.map((f) => `${f.unit} ${f.code}`).join(', '),
              }),
            }
          : {
              answer: 'concern',
              detail: t('{n} stored fault code(s), none failing now: {codes}.', { n: faults.length, codes: faults.map((f) => `${f.unit} ${f.code}`).join(', ') }),
            };
  }

  const v = e.adapterVoltage;
  if (typeof v === 'number' && v > 5) {
    out.low_voltage =
      v >= 13.2
        ? { answer: 'good', detail: t("{v} V: the car is on or charging its 12 V battery, so this does not show the battery's own condition.", { v: v.toFixed(1) }) }
        : v >= 12.4
          ? { answer: 'good', detail: t('{v} V.', { v: v.toFixed(1) }) }
          : v >= 12.0
            ? { answer: 'concern', detail: t('{v} V: a little low. The 12 V battery may be weak or discharged.', { v: v.toFixed(1) }) }
            : { answer: 'problem', detail: t('{v} V: low. The 12 V battery is weak or flat.', { v: v.toFixed(1) }) };
  }

  const carKm = e.ev?.mileage?.car_km ?? e.ev?.energy_check?.car_km ?? evValue(e.ev, 'car_km');
  if (typeof carKm === 'number' && typeof e.advertKm === 'number' && e.advertKm > 0) {
    const diff = carKm - e.advertKm;
    // The car may be driven to the viewing: a little more is normal, less is not.
    out.odometer =
      diff >= -50 && diff <= 1500
        ? { answer: 'good', detail: t('The car reports {km} km; the advert says {advert} km.', { km: Math.round(carKm), advert: e.advertKm }) }
        : diff < -50
          ? { answer: 'problem', detail: t("The car reports {km} km, fewer than the advert's {advert} km.", { km: Math.round(carKm), advert: e.advertKm }) }
          : {
              answer: 'concern',
              detail: t("The car reports {km} km, {diff} km more than the advert's {advert} km.", { km: Math.round(carKm), diff: Math.round(diff), advert: e.advertKm }),
            };
  }

  const soh = evValue(e.ev, 'soh');
  if (typeof soh === 'number') {
    out.ev_soh =
      soh >= 85
        ? { answer: 'good', detail: t('{soh} %.', { soh }) }
        : soh >= 75
          ? { answer: 'concern', detail: t('{soh} %: normal wear for an older battery, less range than new.', { soh }) }
          : { answer: 'problem', detail: t('{soh} %: much less range than new.', { soh }) };
  }

  if (e.ev?.supported && e.ev.cells.length > 0) {
    const missing = e.ev.cells.filter((c) => c === null).length;
    const sp = e.ev.spread_mv;
    if (missing > 0) out.ev_cells = { answer: 'concern', detail: t('{n} cell(s) could not be read; read the battery again.', { n: missing }) };
    else if (typeof sp === 'number')
      out.ev_cells =
        sp < 20
          ? { answer: 'good', detail: t('All {cells} cells read, {mv} mV apart.', { cells: e.ev.cells.length, mv: Math.round(sp) }) }
          : sp < 50
            ? { answer: 'concern', detail: t('{mv} mV apart: some cells are weaker. Read again at a different charge level.', { mv: Math.round(sp) }) }
            : { answer: 'problem', detail: t('{mv} mV apart: at least one weak cell or module.', { mv: Math.round(sp) }) };
  }

  const m = e.ev?.mileage;
  const ec = e.ev?.energy_check;
  if (m) {
    out.ev_battery_age =
      m.verdict === 'match'
        ? { answer: 'good', detail: t('Battery {battery} km, car {car} km.', { battery: Math.round(m.battery_km), car: Math.round(m.car_km) }) }
        : m.verdict === 'battery_more'
          ? {
              answer: 'concern',
              detail: t('The battery has {diff} km more than the car: probably a replaced or used battery. Ask for its history.', { diff: Math.round(m.difference_km) }),
            }
          : {
              answer: 'concern',
              detail: t('The battery has {diff} km fewer than the car: it was probably replaced. Ask for the paperwork.', { diff: Math.round(Math.abs(m.difference_km)) }),
            };
  } else if (ec && ec.verdict !== 'unclear') {
    out.ev_battery_age =
      ec.verdict === 'match'
        ? { answer: 'good', detail: t('The energy the battery has delivered fits the car’s kilometres.') }
        : { answer: 'concern', detail: t('The energy the battery has delivered does not fit the car’s kilometres: ask for the battery’s history.') };
  }

  if (e.crash?.crash) out.crash_memory = e.crash.crash;
  if (e.crash?.insulation) out.hv_insulation = e.crash.insulation;
  if (e.crash?.km) out.km_units = e.crash.km;

  return out;
}

export interface Score {
  /** 0-100, or null when nothing has been checked. */
  score: number | null;
  /** Share (0-100) of the score's weight that has been checked. */
  coverage: number;
  answered: number;
  total: number;
  problems: number;
  concerns: number;
  /** Critical checks that failed (the score is capped). */
  critical: string[];
}

/** Manual answers win over the readings; skipped checks do not count. */
export function combine(items: CheckItem[], auto: Record<string, CheckResult>, manual: Record<string, Answer>): Record<string, Answer | null> {
  const out: Record<string, Answer | null> = {};
  for (const i of items) out[i.id] = manual[i.id] ?? auto[i.id]?.answer ?? null;
  return out;
}

export function score(items: CheckItem[], answers: Record<string, Answer | null>): Score {
  let got = 0;
  let counted = 0;
  let all = 0;
  let answered = 0;
  let problems = 0;
  let concerns = 0;
  const critical: string[] = [];
  for (const i of items) {
    all += i.weight;
    const a = answers[i.id];
    if (!a || a === 'skip') continue;
    answered++;
    if (a === 'problem') problems++;
    if (a === 'concern') concerns++;
    if (a === 'problem' && i.critical) critical.push(i.title);
    counted += i.weight;
    got += i.weight * VALUE[a];
  }
  let s = counted > 0 ? Math.round((100 * got) / counted) : null;
  if (s !== null && critical.length > 0) s = Math.min(s, CRITICAL_CAP);
  return { score: s, coverage: all > 0 ? Math.round((100 * counted) / all) : 0, answered, total: items.length, problems, concerns, critical };
}

export function verdict(s: Score): string {
  if (s.score === null) return 'Not checked yet';
  if (s.critical.length > 0) return 'Walk away unless explained';
  if (s.score >= 85) return 'Looks good';
  if (s.score >= 70) return 'Some points to discuss';
  if (s.score >= 50) return 'Several concerns';
  return 'Many problems';
}
