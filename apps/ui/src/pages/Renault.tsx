import { useEffect, useMemo, useRef, useState } from 'react';
import { call, saveFile, textFile } from '../api';
import { ErrorBox, Modal, SimBanner, useAction } from '../components';
import { t } from '../i18n';
import { type CrashReading, crashReadings, crashRequests, summarize } from '../renaultCrash';
import { detectRenault, readCrashValues, renaultCars, scanRenault } from '../renaultScan';
import { englishHint, matches } from '../renaultSearch';
import { useApp } from '../state';
import type { RenaultCarInfo, RenaultEcuResult, RenaultFieldInfo, RenaultReadResult, RenaultScan, RenaultValue } from '../types';

/** Requests per call when reading many values (keeps the screen responsive and Stop quick). */
const CHUNK = 40;

const stamp = () => new Date().toISOString().slice(0, 19).replace(/[:T]/g, '-');

/** Asks once before a scan whether diagnostic sessions may be opened. */
export function SessionQuestion({ onAnswer }: { onAnswer: (sessions: boolean | null) => void }) {
  return (
    <Modal title={t('Open diagnostic sessions?')} onClose={() => onAnswer(null)}>
      <p>
        {t(
          'Many Renault control units only show their fault codes and values after a diagnostic session is opened. OpenDiag only opens the read-only sessions (Renault 10 C0 and the standard extended session 10 03), reads, and closes them again. Nothing is changed, cleared or programmed.',
        )}
      </p>
      <p className="small muted">{t('Keep the car switched on (ready) and do not drive while it scans. Without sessions, some units will show less.')}</p>
      <div className="row" style={{ marginTop: 12 }}>
        <button className="btn primary" onClick={() => onAnswer(true)}>
          {t('Yes, open read-only sessions')}
        </button>
        <button className="btn" onClick={() => onAnswer(false)}>
          {t('Scan without sessions')}
        </button>
        <button className="btn ghost" onClick={() => onAnswer(null)}>
          {t('Cancel')}
        </button>
      </div>
    </Modal>
  );
}

const ANSWER_CHIP = { good: 'ok', concern: 'warn', problem: 'bad' } as const;

/** The crash and high-voltage safety check: what the units remember about crashes, insulation, and the kilometres per unit. */
export function CrashCard({ readings }: { readings: CrashReading[] }) {
  const s = summarize(readings);
  const rows: [string, { answer: 'good' | 'concern' | 'problem'; detail: string } | null][] = [
    ['Crash memory', s.crash],
    ['High-voltage insulation', s.insulation],
    ['Kilometres in each unit', s.km],
  ];
  const read = readings.filter((r) => r.value);
  return (
    <div className="card" style={{ marginTop: 12 }}>
      <h2 style={{ marginTop: 0 }}>{t('Crash and safety check')}</h2>
      {rows.map(([title, r]) => (
        <div key={title} style={{ marginTop: 8 }}>
          <div className="row" style={{ gap: 8 }}>
            <b>{t(title)}</b>
            {r ? (
              <span className={`chip ${ANSWER_CHIP[r.answer]}`}>{t(r.answer === 'good' ? 'Good' : r.answer === 'concern' ? 'Concern' : 'Problem')}</span>
            ) : (
              <span className="chip">{t('Not read')}</span>
            )}
          </div>
          {r && <div className="small">{r.detail}</div>}
        </div>
      ))}
      {read.length > 0 && (
        <details style={{ marginTop: 8 }}>
          <summary className="small">{t('Values read ({n})', { n: read.length })}</summary>
          <dl className="kv small">
            {read.map((r) => (
              <div key={r.item.ecu + r.item.request + r.item.name} style={{ display: 'contents' }}>
                <dt>{t(r.item.label)}</dt>
                <dd className="mono">{r.value!.value}</dd>
              </div>
            ))}
          </dl>
        </details>
      )}
      <p className="small muted">
        {t(
          "Read from the car's own memory; not yet confirmed on a real car with OpenDiag. A remembered crash does not say how well it was repaired, and no crash memory does not prove there was none.",
        )}
      </p>
    </div>
  );
}

export function UnitResult({ u }: { u: RenaultEcuResult }) {
  const chip = !u.answered
    ? ['', t('No answer')]
    : u.dtcs.length > 0
      ? ['bad', t('{n} fault code(s)', { n: u.dtcs.length })]
      : u.dtcs_read
        ? ['ok', t('No fault codes')]
        : ['warn', t('Answered, codes not read')];
  return (
    <div className="card">
      <div className="row between">
        <b>{u.name}</b>
        <span className={`chip ${chip[0]}`}>{chip[1]}</span>
      </div>
      {u.dtcs.map((d) => (
        <div key={d.code} style={{ marginTop: 8 }}>
          <span className="mono">
            <b>{d.code}</b>
          </span>{' '}
          {d.description ?? t('Unknown fault code')}
          {d.failure && <span className="muted"> · {d.failure}</span>}
          <div className="row small" style={{ gap: 6, marginTop: 2 }}>
            {d.active && <span className="chip bad">{t('Failing now')}</span>}
            {d.confirmed && <span className="chip warn">{t('Confirmed')}</span>}
            {d.pending && <span className="chip">{t('Pending')}</span>}
            {d.warning_light && <span className="chip bad">{t('Warning light')}</span>}
            {!d.active && <span className="chip">{t('Stored (not failing now)')}</span>}
          </div>
        </div>
      ))}
      {u.not_faults > 0 && <p className="small muted">{t('{n} more record(s) that are not faults (tests not finished).', { n: u.not_faults })}</p>}
      {u.identity.length > 0 && (
        <details style={{ marginTop: 8 }}>
          <summary className="small">{t('Identification ({n})', { n: u.identity.length })}</summary>
          <dl className="kv small">
            {u.identity.map((v) => (
              <div key={v.name + v.request} style={{ display: 'contents' }}>
                <dt>{v.name}</dt>
                <dd className="mono">{v.value}</dd>
              </div>
            ))}
          </dl>
        </details>
      )}
      {u.session && <p className="small muted">{u.session}</p>}
      {u.notes.map((n) => (
        <p key={n} className="small muted">
          {t(n)}
        </p>
      ))}
    </div>
  );
}

export default function Renault() {
  const { summary, go } = useApp();
  const [cars, setCars] = useState<RenaultCarInfo[]>([]);
  const [carId, setCarId] = useState('');
  const [found, setFound] = useState<string | null | undefined>(undefined);
  const [ask, setAsk] = useState(false);
  const [progress, setProgress] = useState<{ done: number; total: number; unit: string } | null>(null);
  const [scan, setScan] = useState<RenaultScan | null>(null);
  const [partial, setPartial] = useState<RenaultEcuResult[]>([]);
  const [saved, setSaved] = useState<string | null>(null);
  /** The person's answer to the session question, reused for live values. */
  const [sessions, setSessions] = useState<boolean | null>(null);
  const [crash, setCrash] = useState<{ car: string; values: Record<string, RenaultValue[]> } | null>(null);
  const stopRef = useRef(false);
  const car = cars.find((c) => c.id === carId) ?? null;

  const load = useAction(async () => {
    const list = await renaultCars();
    setCars(list);
    setCarId((c) => c || list[0]?.id || '');
    if (summary) {
      const d = await detectRenault();
      setFound(d);
      if (d) setCarId(d);
    }
  });
  useEffect(() => {
    void load.run();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [summary?.session_id]);

  const run = useAction(async (sessions: boolean) => {
    if (!car) return;
    stopRef.current = false;
    setScan(null);
    setCrash(null);
    setSaved(null);
    const s = await scanRenault(
      car,
      sessions,
      (done, total, unit, units) => {
        setProgress({ done, total, unit });
        setPartial([...units]);
      },
      () => stopRef.current,
    );
    if (!stopRef.current && Object.keys(crashRequests(car.id)).length > 0) {
      setProgress({ done: car.ecus.length, total: car.ecus.length, unit: t('crash and safety check') });
      const values = await readCrashValues(car.id, sessions, crashRequests(car.id));
      setCrash({ car: car.id, values });
    }
    setScan(s);
    setProgress(null);
  });

  const save = useAction(async () => {
    if (!scan) return;
    setSaved(await saveFile(textFile(`opendiag-renault-${stamp()}${scan.simulated ? '-SIMULATED' : ''}.json`, JSON.stringify({ ...scan, crash_and_safety: crash }, null, 2))));
  });

  if (!summary) {
    return (
      <>
        <h1>{t('Renault: whole car')}</h1>
        <p className="empty">{t('Connect an adapter first.')}</p>
        <div className="row" style={{ justifyContent: 'center' }}>
          <button className="btn primary" onClick={() => go('connect')}>
            {t('Connect')}
          </button>
        </div>
      </>
    );
  }

  const crashRead = crash ? crashReadings(crash.car, crash.values) : null;
  const shown = scan?.units ?? partial;
  const faults = shown.reduce((n, u) => n + u.dtcs.length, 0);
  const answered = shown.filter((u) => u.answered).length;

  return (
    <>
      <h1>{t('Renault: whole car')}</h1>
      <SimBanner show={summary.simulated} />
      <p>
        {t(
          'Reads every control unit of the car, not only the engine and battery: fault codes with their descriptions, identification (part numbers, software, serial numbers) and live values. Read only. Unit definitions come from the CanZE project.',
        )}
      </p>
      {car && <p className="small muted">{t('Not yet confirmed on a real car with OpenDiag.')}</p>}
      <div className="row">
        <select value={carId} onChange={(e) => setCarId(e.target.value)} style={{ maxWidth: 360 }}>
          {cars.map((c) => (
            <option key={c.id} value={c.id}>
              {c.name}
            </option>
          ))}
        </select>
        {found === null && <span className="small muted">{t('Not detected automatically: choose the car.')}</span>}
        {found && <span className="chip ok">{t('Detected')}</span>}
      </div>
      <div className="row" style={{ marginTop: 10 }}>
        <button className="btn primary" disabled={!car || run.busy} onClick={() => setAsk(true)}>
          {run.busy ? t('Scanning…') : t('Scan all units ({n})', { n: car?.ecus.length ?? 0 })}
        </button>
        {run.busy && (
          <button className="btn" onClick={() => (stopRef.current = true)}>
            {t('Stop')}
          </button>
        )}
        {scan && (
          <button className="btn ghost" onClick={() => save.run()}>
            {t('Save as JSON')}
          </button>
        )}
      </div>
      {ask && (
        <SessionQuestion
          onAnswer={(s) => {
            setAsk(false);
            if (s === null) return;
            setSessions(s);
            void run.run(s);
          }}
        />
      )}
      {saved && <div className="banner ok">{t('Saved: {f}', { f: saved })}</div>}
      <ErrorBox error={load.error ?? run.error ?? save.error} />
      {progress && (
        <div className="card" aria-live="polite" style={{ marginTop: 12 }}>
          <div className="progress">
            <div style={{ width: `${(progress.done / Math.max(progress.total, 1)) * 100}%` }} />
          </div>
          <p className="small">{progress.unit ? t('Reading {unit} ({n} of {total})…', { unit: progress.unit, n: progress.done + 1, total: progress.total }) : t('Finishing…')}</p>
        </div>
      )}
      {crashRead && <CrashCard readings={crashRead} />}
      {shown.length > 0 && (
        <>
          <div className={`banner ${faults > 0 ? 'warn' : 'ok'}`}>{t('{a} of {n} units answered; {f} fault code(s) found.', { a: answered, n: shown.length, f: faults })}</div>
          <div className="stack">
            {[...shown]
              .filter((u) => u.answered)
              .sort((a, b) => b.dtcs.length - a.dtcs.length)
              .map((u) => (
                <UnitResult key={u.ecu} u={u} />
              ))}
          </div>
          {shown.some((u) => !u.answered) && (
            <p className="small muted" style={{ marginTop: 10 }}>
              {t('No answer (not fitted to this car, or asleep): {list}', {
                list: shown
                  .filter((u) => !u.answered)
                  .map((u) => u.name)
                  .join(', '),
              })}
            </p>
          )}
        </>
      )}
      {car && <LiveValues car={car} sessions={sessions} onSessions={setSessions} />}
    </>
  );
}

function LiveValues({ car, sessions, onSessions }: { car: RenaultCarInfo; sessions: boolean | null; onSessions: (s: boolean) => void }) {
  const [ecu, setEcu] = useState('');
  const [fields, setFields] = useState<RenaultFieldInfo[]>([]);
  const [q, setQ] = useState('');
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [values, setValues] = useState<RenaultValue[]>([]);
  const [progress, setProgress] = useState<[number, number] | null>(null);
  const [ask, setAsk] = useState<string[] | null>(null);
  const [notes, setNotes] = useState<string[]>([]);
  const stopRef = useRef(false);
  const unit = car.ecus.find((e) => e.id === ecu) ?? null;

  const loadFields = useAction(async (id: string) => {
    setFields(id ? await call<RenaultFieldInfo[]>('renault_fields', { car: car.id, ecu: id }) : []);
    setPicked(new Set());
    setValues([]);
    setNotes([]);
  });
  useEffect(() => {
    setEcu('');
    setFields([]);
  }, [car.id]);

  const shown = useMemo(() => fields.filter((f) => matches(q, f.name, f.request)), [fields, q]);

  const read = useAction(async (requests: string[], s: boolean) => {
    stopRef.current = false;
    setValues([]);
    setNotes([]);
    const unique = [...new Set(requests)];
    const got: RenaultValue[] = [];
    for (let i = 0; i < unique.length; i += CHUNK) {
      if (stopRef.current) break;
      setProgress([i, unique.length]);
      const r = await call<RenaultReadResult>('renault_read', { car: car.id, ecu, requests: unique.slice(i, i + CHUNK), sessions: s });
      got.push(...r.values);
      setValues([...got]);
      if (r.notes.length) setNotes((n) => [...new Set([...n, ...r.notes])]);
      if (r.values.length === 0 && r.notes.some((n) => n.includes('does not answer'))) break;
    }
    setProgress(null);
  });

  const start = (requests: string[]) => {
    if (sessions === null) setAsk(requests);
    else void read.run(requests, sessions);
  };
  const wanted = (only: boolean) => (only ? fields.filter((f) => picked.has(f.name + f.request)) : shown).map((f) => f.request);
  const toggle = (k: string) =>
    setPicked((p) => {
      const n = new Set(p);
      if (n.has(k)) n.delete(k);
      else n.add(k);
      return n;
    });
  const byName = new Map(values.map((v) => [v.name + v.request, v]));

  return (
    <div className="card" style={{ marginTop: 18 }}>
      <h2 style={{ marginTop: 0 }}>{t('Live values per unit')}</h2>
      <div className="row">
        <select
          value={ecu}
          onChange={(e) => {
            setEcu(e.target.value);
            void loadFields.run(e.target.value);
          }}
          style={{ maxWidth: 360 }}
        >
          <option value="">{t('Choose a unit…')}</option>
          {car.ecus
            .filter((e) => e.values > 0)
            .map((e) => (
              <option key={e.id} value={e.id}>
                {t('{name} ({n} values)', { name: e.name, n: e.values })}
              </option>
            ))}
        </select>
        {unit && <input type="search" placeholder={t('Search in English or French…')} value={q} onChange={(e) => setQ(e.target.value)} style={{ maxWidth: 300 }} />}
      </div>
      {unit && (
        <>
          <div className="row" style={{ marginTop: 10 }}>
            <button className="btn primary" disabled={read.busy || picked.size === 0} onClick={() => start(wanted(true))}>
              {t('Read ticked ({n})', { n: picked.size })}
            </button>
            <button className="btn" disabled={read.busy || shown.length === 0} onClick={() => start(wanted(false))}>
              {q ? t('Read all shown ({n})', { n: shown.length }) : t('Read all ({n})', { n: shown.length })}
            </button>
            {read.busy && (
              <button className="btn" onClick={() => (stopRef.current = true)}>
                {t('Stop')}
              </button>
            )}
            {values.length > 0 && !read.busy && (
              <button
                className="btn ghost"
                onClick={() => void saveFile(textFile(`opendiag-renault-${unit.id}-${stamp()}.json`, JSON.stringify({ car: car.id, unit: unit.id, values }, null, 2)))}
              >
                {t('Save as JSON')}
              </button>
            )}
          </div>
          {progress && (
            <div className="progress" style={{ marginTop: 10 }}>
              <div style={{ width: `${(progress[0] / Math.max(progress[1], 1)) * 100}%` }} />
            </div>
          )}
          <ErrorBox error={loadFields.error ?? read.error} />
          {notes.map((n) => (
            <p key={n} className="small muted">
              {t(n)}
            </p>
          ))}
          {values.length > 0 && <p className="small">{t('{n} value(s) read.', { n: values.length })}</p>}
          <div className="table-wrap" style={{ maxHeight: 520, overflowY: 'auto', marginTop: 8 }}>
            <table className="small">
              <thead>
                <tr>
                  <th />
                  <th>{t('Value')}</th>
                  <th>{t('Reading')}</th>
                  <th className="mono">{t('Request')}</th>
                </tr>
              </thead>
              <tbody>
                {shown.slice(0, 500).map((f) => {
                  const k = f.name + f.request;
                  const v = byName.get(k);
                  return (
                    <tr key={k}>
                      <td>
                        <input type="checkbox" aria-label={f.name} checked={picked.has(k)} onChange={() => toggle(k)} />
                      </td>
                      <td>
                        {f.name}
                        {englishHint(f.name) && <div className="small muted">≈ {englishHint(f.name)}</div>}
                      </td>
                      <td className="mono">{v ? v.value : ''}</td>
                      <td className="mono muted">{f.request}</td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
            {shown.length > 500 && <p className="small muted">{t('Showing the first 500 of {n}; search to narrow the list.', { n: shown.length })}</p>}
          </div>
        </>
      )}
      {ask && (
        <SessionQuestion
          onAnswer={(s) => {
            const r = ask;
            setAsk(null);
            if (s === null) return;
            onSessions(s);
            void read.run(r, s);
          }}
        />
      )}
    </div>
  );
}
