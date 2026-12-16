import { useEffect, useMemo, useState } from 'react';
import { call, saveFile, textFile } from '../api';
import { ErrorBox, SimBanner, useAction } from '../components';
import { type Answer, autoResults, type CarKind, combine, CRITICAL_CAP, itemsFor, score, verdict } from '../buyCheck';
import { t } from '../i18n';
import { crashReadings, crashRequests, summarize } from '../renaultCrash';
import { detectRenault, readCrashValues, renaultCars, scanRenault } from '../renaultScan';
import { useApp } from '../state';
import type { EvBatteryReport, RenaultScan, RenaultValue, Report } from '../types';
import { CrashCard, SessionQuestion, UnitResult } from './Renault';

const KEY = 'opendiag.buy-check';

interface Saved {
  kind: CarKind;
  paperVin: string;
  advertKm: string;
  notes: string;
  manual: Record<string, Answer>;
  report: Report | null;
  ev: EvBatteryReport | null;
  renault: RenaultScan | null;
  /** Crash and safety values per unit (Renault). */
  crash: { car: string; values: Record<string, RenaultValue[]> } | null;
}

const EMPTY: Saved = { kind: 'any', paperVin: '', advertKm: '', notes: '', manual: {}, report: null, ev: null, renault: null, crash: null };

function loadSaved(): Saved {
  try {
    const s = localStorage.getItem(KEY);
    return s ? { ...EMPTY, ...(JSON.parse(s) as Partial<Saved>) } : EMPTY;
  } catch {
    return EMPTY;
  }
}

const ANSWERS: [Answer, string, string][] = [
  ['good', 'Good', 'ok'],
  ['concern', 'Concern', 'warn'],
  ['problem', 'Problem', 'bad'],
  ['skip', 'Skip', ''],
];

const KINDS: [CarKind, string][] = [
  ['any', 'Any car'],
  ['ev', 'Electric car'],
  ['renault_ev', 'Renault Zoe (electric)'],
];

export default function BuyCheck() {
  const { summary, go, refreshSummary } = useApp();
  const [s, setS] = useState<Saved>(loadSaved);
  const [step, setStep] = useState<string | null>(null);
  const [ask, setAsk] = useState(false);
  const [saved, setSaved] = useState<string | null>(null);
  const [readNotes, setReadNotes] = useState<string[]>([]);

  useEffect(() => {
    try {
      localStorage.setItem(KEY, JSON.stringify(s));
    } catch {
      /* private mode or full: the check still works for this visit */
    }
  }, [s]);
  const set = (p: Partial<Saved>) => setS((o) => ({ ...o, ...p }));

  const km = Number(s.advertKm.replace(/[^\d]/g, ''));
  const items = itemsFor(s.kind);
  const crash = useMemo(() => (s.crash ? crashReadings(s.crash.car, s.crash.values) : null), [s.crash]);
  const auto = useMemo(
    () =>
      autoResults({
        report: s.report,
        ev: s.ev,
        renault: s.renault,
        adapterVoltage: summary?.adapter_voltage ?? null,
        paperVin: s.paperVin,
        advertKm: km > 0 ? km : null,
        crash: crash ? summarize(crash) : null,
      }),
    [s.report, s.ev, s.renault, summary?.adapter_voltage, s.paperVin, km, crash],
  );
  const answers = combine(items, auto, s.manual);
  const sc = score(items, answers);
  const simulated = !!(s.report?.simulated || s.ev?.simulated || s.renault?.simulated);

  // Reads everything the car can tell: standard scan, battery, then every Renault unit.
  const read = useAction(async (sessions: boolean | null) => {
    const notes: string[] = [];
    let report: Report | null = null;
    let ev: EvBatteryReport | null = null;
    let renault: RenaultScan | null = null;
    let crashValues: Saved['crash'] = null;
    let kind = s.kind;
    if (summary?.vehicle_connected) {
      setStep(t('Standard scan (fault codes, self-tests, VIN)…'));
      try {
        report = await call<Report>('scan');
      } catch (e) {
        notes.push(t('Standard scan failed: {e}', { e: String(e instanceof Error ? e.message : e) }));
      }
    } else {
      notes.push(t('The car did not answer standard OBD-II; that part was skipped (normal for some electric cars).'));
    }
    setStep(t('Electric car battery…'));
    try {
      const r = await call<EvBatteryReport>('ev_battery', { definition: 'auto' });
      if (r.supported) {
        ev = r;
        if (kind === 'any') kind = 'ev';
      }
    } catch {
      /* not an electric car this app knows */
    }
    if (sessions !== null) {
      setStep(t('Looking for Renault control units…'));
      const id = await detectRenault().catch(() => null);
      const car = id ? (await renaultCars()).find((c) => c.id === id) : undefined;
      if (car) {
        kind = 'renault_ev';
        renault = await scanRenault(car, sessions, (done, total, unit) =>
          setStep(unit ? t('Renault unit {unit} ({n} of {total})…', { unit, n: done + 1, total }) : t('Finishing…')),
        );
        setStep(t('Crash and safety check…'));
        crashValues = { car: car.id, values: await readCrashValues(car.id, sessions, crashRequests(car.id)) };
      }
    }
    setReadNotes(notes);
    setS((o) => ({ ...o, kind, report: report ?? o.report, ev: ev ?? o.ev, renault: renault ?? o.renault, crash: crashValues ?? o.crash }));
    setStep(null);
    await refreshSummary();
  });

  const save = useAction(async () => {
    const stamp = new Date().toISOString().slice(0, 19).replace(/[:T]/g, '-');
    const out = {
      what: 'OpenDiag buying check',
      at: new Date().toISOString(),
      simulated,
      score: sc,
      verdict: verdict(sc),
      car_kind: s.kind,
      paper_vin: s.paperVin,
      advert_km: km || null,
      notes: s.notes,
      checks: items.map((i) => ({ id: i.id, group: i.group, title: i.title, answer: answers[i.id], from_car: auto[i.id]?.detail ?? null, manual: s.manual[i.id] ?? null })),
      readings: { report: s.report, ev_battery: s.ev, renault: s.renault, crash_and_safety: s.crash },
    };
    setSaved(await saveFile(textFile(`opendiag-buying-check-${stamp}${simulated ? '-SIMULATED' : ''}.json`, JSON.stringify(out, null, 2))));
  });

  const answer = (id: string, a: Answer) =>
    setS((o) => {
      const manual = { ...o.manual };
      if (manual[id] === a) delete manual[id];
      else manual[id] = a;
      return { ...o, manual };
    });

  const groups = [...new Set(items.map((i) => i.group))];
  const colour = sc.score === null ? '' : sc.critical.length > 0 || sc.score < 50 ? 'bad' : sc.score < 70 ? 'warn' : 'ok';

  return (
    <>
      <h1>{t('Buying a car')}</h1>
      <SimBanner show={simulated} />
      <p>
        {t(
          'A checklist for a car you are thinking of buying. Connect to the car and press Read the car: whatever the car itself can tell (fault codes, VIN, battery health, kilometres) is ticked off automatically. Answer the rest yourself while you look at the car. The score goes from 0 to 100.',
        )}
      </p>

      <div className="card">
        <div className="row between">
          <div>
            <div className="small muted">{t('Score')}</div>
            <div style={{ fontSize: 44, fontWeight: 800, lineHeight: 1.1 }}>
              {sc.score === null ? '–' : sc.score}
              <span className="muted" style={{ fontSize: 20 }}>
                {' '}
                / 100
              </span>
            </div>
            <span className={`chip ${colour}`}>{t(verdict(sc))}</span>
          </div>
          <div className="small" style={{ textAlign: 'right' }}>
            <div>{t('{a} of {n} checks answered', { a: sc.answered, n: sc.total })}</div>
            <div>{t('{p} problem(s), {c} concern(s)', { p: sc.problems, c: sc.concerns })}</div>
            <div className="muted">{t('{c} % of the score is based on answered checks', { c: sc.coverage })}</div>
          </div>
        </div>
        <div className="progress" style={{ marginTop: 10 }}>
          <div style={{ width: `${sc.coverage}%` }} />
        </div>
        {sc.critical.length > 0 && (
          <div className="banner bad">
            {t('Serious: {list}. The score is capped at {cap} until this is explained.', { list: sc.critical.map((c) => t(c)).join(', '), cap: CRITICAL_CAP })}
          </div>
        )}
        {sc.score !== null && sc.coverage < 50 && <p className="small muted">{t('Less than half has been checked: the score will still change.')}</p>}
        <p className="small muted">{t('Good counts in full, Concern as half, Problem as nothing. Skipped checks do not count. This is a guide, not a professional inspection.')}</p>
      </div>

      <div className="card">
        <div className="grid two">
          <label className="field">
            {t('Type of car')}
            <select value={s.kind} onChange={(e) => set({ kind: e.target.value as CarKind })}>
              {KINDS.map(([k, l]) => (
                <option key={k} value={k}>
                  {t(l)}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            {t('VIN on the registration papers')}
            <input type="text" value={s.paperVin} onChange={(e) => set({ paperVin: e.target.value })} placeholder="VF1…" autoComplete="off" />
          </label>
          <label className="field">
            {t('Kilometres in the advert')}
            <input type="text" inputMode="numeric" value={s.advertKm} onChange={(e) => set({ advertKm: e.target.value })} />
          </label>
        </div>
        <div className="row" style={{ marginTop: 12 }}>
          {summary ? (
            <button className="btn primary" disabled={read.busy} onClick={() => setAsk(true)}>
              {read.busy ? t('Reading…') : t('Read the car')}
            </button>
          ) : (
            <button className="btn primary" onClick={() => go('connect')}>
              {t('Connect to the car')}
            </button>
          )}
          <button className="btn ghost" onClick={() => save.run()}>
            {t('Save as JSON')}
          </button>
          <button
            className="btn ghost"
            onClick={() => {
              if (confirm(t('Start a new check? All answers and readings on this page are cleared.'))) {
                setS(EMPTY);
                setSaved(null);
              }
            }}
          >
            {t('New check')}
          </button>
        </div>
        {step && (
          <p className="small" aria-live="polite">
            {step}
          </p>
        )}
        {readNotes.map((n) => (
          <p key={n} className="small muted">
            {n}
          </p>
        ))}
        {saved && <div className="banner ok">{t('Saved: {f}', { f: saved })}</div>}
        <ErrorBox error={read.error ?? save.error} />
      </div>
      {ask && (
        <SessionQuestion
          onAnswer={(a) => {
            setAsk(false);
            if (a !== null) void read.run(a);
          }}
        />
      )}

      {groups.map((g) => (
        <div className="card" key={g}>
          <h2 style={{ marginTop: 0 }}>{t(g)}</h2>
          {items
            .filter((i) => i.group === g)
            .map((i) => {
              const a = answers[i.id];
              const fromCar = auto[i.id];
              return (
                <div key={i.id} style={{ padding: '10px 0', borderBottom: '1px solid var(--border)' }}>
                  <div className="row between">
                    <b>{t(i.title)}</b>
                    <div className="row" style={{ gap: 6 }}>
                      {ANSWERS.map(([v, label, c]) => (
                        <button key={v} className={`btn small ${a === v ? 'primary' : ''}`} aria-pressed={a === v} onClick={() => answer(i.id, v)} title={t(label)}>
                          {a === v && c ? <span className={`chip ${c}`}>{t(label)}</span> : t(label)}
                        </button>
                      ))}
                    </div>
                  </div>
                  <div className="small muted">{t(i.how)}</div>
                  {fromCar && (
                    <div className="small" style={{ marginTop: 4 }}>
                      <span className={`chip ${ANSWERS.find(([v]) => v === fromCar.answer)?.[2] ?? ''}`}>{t('From the car')}</span> {fromCar.detail}
                      {s.manual[i.id] && <span className="muted"> · {t('your answer is used instead')}</span>}
                    </div>
                  )}
                  {!fromCar && i.auto && (
                    <div className="small muted" style={{ marginTop: 4 }}>
                      {t('Ticked off automatically after Read the car, when the car reports it.')}
                    </div>
                  )}
                </div>
              );
            })}
        </div>
      ))}

      <div className="card">
        <label className="field">
          {t('Notes')}
          <textarea value={s.notes} onChange={(e) => set({ notes: e.target.value })} />
        </label>
      </div>

      {crash && <CrashCard readings={crash} />}

      {s.renault && (
        <details className="card">
          <summary>{t('Renault units read ({n})', { n: s.renault.units.length })}</summary>
          <div className="stack" style={{ marginTop: 10 }}>
            {s.renault.units
              .filter((u) => u.answered)
              .map((u) => (
                <UnitResult key={u.ecu} u={u} />
              ))}
          </div>
        </details>
      )}
    </>
  );
}
