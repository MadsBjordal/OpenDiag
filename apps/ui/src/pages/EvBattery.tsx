import { useEffect, useState } from 'react';
import { call, saveFile, textFile } from '../api';
import { ErrorBox, SimBanner } from '../components';
import { t } from '../i18n';
import { useApp } from '../state';
import type { EvBatteryReport, EvEnergyCheck, EvMileage } from '../types';

const REFRESH_MS = 5000;
const PER_ROW = 12;

function fmt(v: number | null | undefined, digits = 0): string {
  return v === null || v === undefined ? '–' : v.toFixed(digits);
}

/** A rough guide for a battery at rest, not a manufacturer limit. */
function spreadVerdict(mv: number): [string, string] {
  if (mv < 20) return ['ok', t('Well balanced')];
  if (mv <= 50) return ['warn', t('Some imbalance')];
  return ['bad', t('A cell or module sits apart from the rest: worth checking')];
}

/** Values with their own place on the page; the rest go in "More from the battery controller". */
const SHOWN = new Set([
  'soh',
  'soh_lbc',
  'soc',
  'temp_avg',
  'car_km',
  'battery_km',
  'battery_kwh',
  'kwh_charged',
  'full_charges',
  'partial_charges',
  'dc_charges',
  'pack_age_min',
  'available_kwh',
]);

/** Minutes as years and days, e.g. "4 years 37 days". */
function age(min: number): string {
  const days = Math.floor(min / 1440);
  const years = Math.floor(days / 365);
  const rest = days - years * 365;
  return years > 0 ? t('{y} years {d} days', { y: years, d: rest }) : t('{d} days', { d: days });
}

/** Enough decimals for the unit, without long tails. */
function digitsFor(v: number, unit: string): number {
  if (unit === 'V' && Math.abs(v) < 20) return 3;
  if (unit === '' || unit === 'min' || unit === 'rpm') return 0;
  return Math.abs(v) >= 100 ? 1 : 2;
}

function km(v: number): string {
  return `${Math.round(v).toLocaleString()} km`;
}

/** What the difference between the car's and the battery's km suggests. */
function mileageVerdict(m: EvMileage): [string, string] {
  if (m.verdict === 'match') return ['ok', t('The battery has driven as far as the car: most likely the battery the car was built with.')];
  if (m.verdict === 'battery_fewer')
    return [
      'warn',
      t('The battery has driven {d} fewer than the car: most likely it was fitted later (replaced or upgraded). If it was new then, that happened at about {d} on the odometer.', {
        d: km(m.difference_km),
      }),
    ];
  return [
    'warn',
    t('The battery has driven {d} more than the car: most likely it came from a car that had driven further, or the odometer or vehicle controller was replaced.', {
      d: km(-m.difference_km),
    }),
  ];
}

function energyVerdict(e: EvEnergyCheck): [string, string] {
  switch (e.verdict) {
    case 'match':
      return ['ok', t('The energy the battery has given fits the km on the odometer: nothing suggests the battery was fitted later.')];
    case 'battery_younger':
      return ['warn', t('The battery has given far too little energy for the km on the odometer: most likely it was fitted later (replaced or upgraded).')];
    case 'unclear':
      return ['warn', t('The battery has given rather little energy for the km on the odometer: it may have been fitted later, or the car has been driven very gently.')];
    default:
      return ['warn', t('The battery has given more energy than usual for these km: it may have come from a car that had driven further, or its counter works differently.')];
  }
}

/** Without a battery km counter: lifetime energy against the odometer. */
function EnergyCheck({ report }: { report: EvBatteryReport }) {
  const car = report.values.find((v) => v.key === 'car_km')?.value ?? null;
  const e = report.energy_check;
  if (!e) {
    return (
      <>
        {car !== null && (
          <dl className="kv">
            <dt>{t('Car odometer (vehicle controller)')}</dt>
            <dd>{km(car)}</dd>
          </dl>
        )}
        <p className="muted">{t("The car's odometer and the battery's km or energy could not both be read, so they cannot be compared.")}</p>
      </>
    );
  }
  return (
    <>
      <dl className="kv">
        <dt>{t('Car odometer (vehicle controller)')}</dt>
        <dd>{km(e.car_km)}</dd>
        <dt>{t('Energy taken out of the battery since new')}</dt>
        <dd>{Math.round(e.battery_kwh).toLocaleString()} kWh</dd>
        <dt>{t('Per 100 km of the odometer')}</dt>
        <dd>{t('{v} kWh', { v: e.kwh_per_100km.toFixed(1) })}</dd>
        <dt>{t("Driving the battery's energy covers")}</dt>
        <dd>{t('about {a} to {b}', { a: km(e.battery_km_low), b: km(e.battery_km_high) })}</dd>
      </dl>
      <div className={`banner ${energyVerdict(e)[0]}`} style={{ marginTop: 10 }}>
        {energyVerdict(e)[1]}
      </div>
      <p className="small muted">
        {t(
          "This battery does not report usable km of its own, so its lifetime energy is compared with the odometer instead. Electric cars use roughly 13 to 25 kWh per 100 km at the battery; far below that, the battery cannot have done all the car's km. An estimate, not proof.",
        )}
      </p>
    </>
  );
}

export default function EvBattery() {
  const { summary, go } = useApp();
  const [defs, setDefs] = useState<[string, string][]>([]);
  const [def, setDef] = useState('');
  const [report, setReport] = useState<EvBatteryReport | null>(null);
  const [busy, setBusy] = useState(false);
  const [watch, setWatch] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [saved, setSaved] = useState<string | null>(null);

  useEffect(() => {
    call<[string, string][]>('ev_definitions')
      .then((d) => {
        setDefs(d.length > 1 ? [['auto', t('Find out automatically')], ...d] : d);
        if (d.length) setDef(d.length > 1 ? 'auto' : d[0][0]);
      })
      .catch(setError);
  }, []);

  const read = async () => {
    setBusy(true);
    try {
      const r = await call<EvBatteryReport>('ev_battery', { definition: def });
      setReport(r);
      setError(null);
      if (!r.supported) setWatch(false);
    } catch (e) {
      setError(e);
      setWatch(false);
    } finally {
      setBusy(false);
    }
  };

  useEffect(() => {
    if (!watch) return;
    let stop = false;
    const loop = async () => {
      while (!stop) {
        const began = Date.now();
        await read();
        await new Promise((res) => setTimeout(res, Math.max(0, REFRESH_MS - (Date.now() - began))));
      }
    };
    void loop();
    return () => {
      stop = true;
    };
  }, [watch]);

  if (!summary) {
    return (
      <>
        <h1>{t('EV battery')}</h1>
        <p>{t('Connect to the car first. The car must be switched on (ready or ignition on), not just unlocked.')}</p>
        <button className="btn primary" onClick={() => go('connect')}>
          {t('Connect to Vehicle')}
        </button>
      </>
    );
  }

  const value = (key: string) => report?.values.find((v) => v.key === key) ?? null;
  const avg = report?.average ?? null;
  const rows: (number | null)[][] = [];
  for (let i = 0; i < (report?.cells.length ?? 0); i += PER_ROW) rows.push(report!.cells.slice(i, i + PER_ROW));
  const cellColour = (v: number | null, idx: number) => {
    if (v === null || avg === null) return 'var(--surface-2)';
    if (report?.lowest?.cell === idx + 1 && (report.spread_mv ?? 0) >= 20) return 'var(--bad-soft)';
    const d = (v - avg) * 1000;
    if (d <= -15) return 'var(--warn-soft)';
    if (d >= 15) return 'var(--accent-soft)';
    return 'var(--surface)';
  };
  const json = () => JSON.stringify(report, null, 2);
  // Each save gets its own name (date and time), and the page says where it went.
  const save = async () => {
    try {
      const stamp = new Date().toISOString().slice(0, 19).replace(/[:T]/g, '-');
      const name = `opendiag-ev-battery-${stamp}${report?.simulated ? '-SIMULATED' : ''}.json`;
      setSaved(await saveFile(textFile(name, json())));
      setError(null);
    } catch (e) {
      setSaved(null);
      setError(e);
    }
  };
  const tile = (label: string, val: string, sub?: string) => (
    <div className="gauge">
      <div className="small muted">{label}</div>
      <div className="val">{val}</div>
      {sub && <div className="small muted">{sub}</div>}
    </div>
  );

  return (
    <>
      <h1>{t('Electric car battery')}</h1>
      <SimBanner show={!!report?.simulated} />
      {!summary.vehicle_connected && (
        <div className="banner warn">
          {t(
            'The car did not answer standard OBD-II. Many electric cars (such as the first Renault Zoe) do not; the battery is read directly. Make sure the car is switched on (ready), not just unlocked.',
          )}
        </div>
      )}
      <p>
        {t(
          "Reads the battery controller's own data: every cell's voltage, the module temperatures and the State of Health. Read only. For the most useful cell picture, let the car rest (not charging, not driving) for a while first.",
        )}
      </p>
      <div className="row">
        {defs.length > 1 ? (
          <select value={def} onChange={(e) => setDef(e.target.value)}>
            {defs.map(([id, name]) => (
              <option key={id} value={id}>
                {name}
              </option>
            ))}
          </select>
        ) : (
          <span>
            <b>{t('Car:')}</b> {defs[0]?.[1] ?? '…'}
          </span>
        )}
      </div>
      <div className="row" style={{ marginTop: 10 }}>
        <button className="btn primary" disabled={busy || !def || watch} onClick={read}>
          {busy && !watch ? t('Reading…') : t('Read battery')}
        </button>
        <button className="btn" disabled={!def} onClick={() => setWatch((w) => !w)}>
          {watch ? t('Stop') : t('Keep reading every {s} seconds', { s: REFRESH_MS / 1000 })}
        </button>
        {report?.supported && (
          <button className="btn ghost" onClick={save}>
            {t('Save as JSON')}
          </button>
        )}
      </div>
      {saved && <div className="banner ok">{t('Saved: {f}', { f: saved })}</div>}
      <ErrorBox error={error} />
      {report && !report.supported && <div className="banner warn">{t(report.reason ?? 'The battery controller did not answer.')}</div>}

      {report?.supported && (
        <>
          <p className="small" style={{ marginTop: 14 }}>
            <b>{t('Read as:')}</b> {report.definition_name}
          </p>
          <div className="gauge-grid">
            {tile(
              t('State of Health'),
              `${fmt(value('soh')?.value, value('soh_lbc') ? 0 : 2)} %`,
              value('soh_lbc') ? t('Battery controller: {v} %', { v: fmt(value('soh_lbc')?.value, 1) }) : undefined,
            )}
            {tile(t('State of charge'), `${fmt(value('soc')?.value, 1)} %`)}
            {tile(t('Pack voltage (sum of cells)'), `${fmt(report.pack_volts, 1)} V`)}
            {report.spread_mv !== null &&
              tile(
                t('Difference between cells'),
                `${fmt(report.spread_mv)} mV`,
                `${t('Lowest: cell {c}, {v} V', { c: report.lowest?.cell ?? '?', v: fmt(report.lowest?.volts, 3) })} · ${t('Highest: cell {c}, {v} V', {
                  c: report.highest?.cell ?? '?',
                  v: fmt(report.highest?.volts, 3),
                })}`,
              )}
          </div>
          {report.spread_mv !== null && (
            <div className={`banner ${spreadVerdict(report.spread_mv)[0]}`} style={{ marginTop: 12 }}>
              {spreadVerdict(report.spread_mv)[1]} ({t('rough guide for a battery at rest: under 20 mV well balanced, over 50 mV worth a closer look')})
            </div>
          )}

          <div className="card" style={{ marginTop: 14 }}>
            <h2>{t('Cell voltages')}</h2>
            <p className="small muted">
              {t('In millivolts, cell 1 first. Yellow: 15 mV or more below the average; teal: 15 mV or more above; red: the lowest cell when cells differ by 20 mV or more.')}
            </p>
            <div className="table-wrap" data-no-drag-scroll>
              <table className="mono small">
                <tbody>
                  {rows.map((row, r) => (
                    <tr key={r}>
                      <td className="muted">{r * PER_ROW + 1}</td>
                      {row.map((v, i) => {
                        const idx = r * PER_ROW + i;
                        return (
                          <td
                            key={idx}
                            title={t('Cell {n}', { n: idx + 1 })}
                            style={{
                              background: cellColour(v, idx),
                              textAlign: 'center',
                              padding: '4px 6px',
                            }}
                          >
                            {v === null ? '–' : Math.round(v * 1000)}
                          </td>
                        );
                      })}
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>

          <div className="card" style={{ marginTop: 14 }}>
            <h2>{t('Original battery?')}</h2>
            {report.mileage ? (
              <>
                <dl className="kv">
                  <dt>{t('Car odometer (vehicle controller)')}</dt>
                  <dd>{km(report.mileage.car_km)}</dd>
                  <dt>{t('Battery mileage (battery controller)')}</dt>
                  <dd>{km(report.mileage.battery_km)}</dd>
                  <dt>{t('Difference')}</dt>
                  <dd>{km(report.mileage.difference_km)}</dd>
                  {report.mileage.kwh_per_100km !== null && (
                    <>
                      <dt>{t("Average use over the battery's life")}</dt>
                      <dd>
                        {t('{v} kWh per 100 km', {
                          v: report.mileage.kwh_per_100km.toFixed(1),
                        })}
                      </dd>
                    </>
                  )}
                </dl>
                <div className={`banner ${mileageVerdict(report.mileage)[0]}`} style={{ marginTop: 10 }}>
                  {mileageVerdict(report.mileage)[1]}
                </div>
                <p className="small muted">
                  {t(
                    "The battery controller counts only the km driven with that battery in a car, so a large difference points to a battery fitted later. It is a strong hint, not proof: a replaced control unit or a reset counter can look the same. The dashboard's odometer should match the car's figure here.",
                  )}
                </p>
              </>
            ) : (
              <EnergyCheck report={report} />
            )}
          </div>

          {((report.texts ?? []).length > 0 || value('pack_age_min') || value('available_kwh')) && (
            <div className="card" style={{ marginTop: 14 }}>
              <h2>{t('Battery identity and age')}</h2>
              <dl className="kv">
                {(report.texts ?? []).map((x) => (
                  <span key={x.key} style={{ display: 'contents' }}>
                    <dt>{x.name}</dt>
                    <dd className="mono">{x.value ?? t('not reported by this battery')}</dd>
                  </span>
                ))}
                {value('pack_age_min') && (
                  <>
                    <dt>{t('Time since the pack was first powered up')}</dt>
                    <dd>
                      {value('pack_age_min')?.value != null
                        ? `${age(value('pack_age_min')!.value!)} (${t('{h} hours', { h: Math.round(value('pack_age_min')!.value! / 60).toLocaleString() })})`
                        : t('not reported by this battery')}
                    </dd>
                  </>
                )}
                {value('available_kwh') && (
                  <>
                    <dt>{t('Energy available now')}</dt>
                    <dd>{value('available_kwh')?.value != null ? `${fmt(value('available_kwh')!.value, 1)} kWh` : t('not reported by this battery')}</dd>
                  </>
                )}
              </dl>
              <p className="small muted">
                {t(
                  "The battery's own identification numbers stay with the battery when it is moved to another car. The time since first power-up is counted by the battery controller, so it shows the battery's age even when the car is older. Energy available now divided by the state of charge gives a rough idea of the usable capacity (41 kWh and 52 kWh batteries differ clearly).",
                )}
              </p>
            </div>
          )}

          <div className="grid two" style={{ marginTop: 14 }}>
            <div className="card">
              <h2>{t('Module temperatures')}</h2>
              {report.temperatures.length === 0 ? (
                <p className="muted">{t('Not read.')}</p>
              ) : (
                <div className="row">
                  {report.temperatures.map((v, i) => (
                    <span key={i} className="chip" title={t('Sensor {n}', { n: i + 1 })}>
                      {i + 1}: {fmt(v)} °C
                    </span>
                  ))}
                </div>
              )}
              <p className="small muted">{t('Average: {v} °C', { v: fmt(value('temp_avg')?.value) })}</p>
            </div>
            <div className="card">
              <h2>{t('Battery history')}</h2>
              <dl className="kv">
                <dt>{t('Battery mileage')}</dt>
                <dd>{value('battery_km')?.value != null ? km(value('battery_km')!.value!) : t('not reported by this battery')}</dd>
                <dt>{t(value('battery_kwh')?.name ?? 'Energy through the battery since new')}</dt>
                <dd>{fmt(value('battery_kwh')?.value)} kWh</dd>
                <dt>{t('Full charges')}</dt>
                <dd>{fmt(value('full_charges')?.value)}</dd>
                <dt>{t('Partial charges')}</dt>
                <dd>{fmt(value('partial_charges')?.value)}</dd>
                {value('dc_charges')?.value != null && (
                  <>
                    <dt>{t('Fast (DC) charges')}</dt>
                    <dd>{fmt(value('dc_charges')?.value)}</dd>
                  </>
                )}
                {value('kwh_charged')?.value != null && (
                  <>
                    <dt>{t('Energy charged into the battery since new')}</dt>
                    <dd>{fmt(value('kwh_charged')?.value)} kWh</dd>
                  </>
                )}
              </dl>
            </div>
          </div>

          {report.values.some((v) => !SHOWN.has(v.key)) && (
            <div className="card" style={{ marginTop: 14 }}>
              <h2>{t('More from the battery controller')}</h2>
              <dl className="kv">
                {report.values
                  .filter((v) => !SHOWN.has(v.key))
                  .map((v) => (
                    <span key={v.key} style={{ display: 'contents' }}>
                      <dt>{v.name}</dt>
                      <dd>{v.value === null ? t('not reported by this battery') : `${fmt(v.value, digitsFor(v.value, v.unit))}${v.unit ? ` ${v.unit}` : ''}`}</dd>
                    </span>
                  ))}
              </dl>
              <p className="small muted">
                {t('Read as the battery controller reports them, named as in the CanZE definitions. Power limits and resistance change with temperature and state of charge.')}
              </p>
            </div>
          )}

          {report.notes.length > 0 && (
            <ul className="small muted">
              {report.notes.map((n) => (
                <li key={n}>{n}</li>
              ))}
            </ul>
          )}
          <p className="small muted">
            {t('Data definitions from the CanZE project (GPL-3.0-or-later): {url}', { url: report.source_url })}
            {report.status === 'not_hardware_verified' && <> · {t('Not yet confirmed on a real car with OpenDiag.')}</>}
            {report.status === 'implemented_tested' && <> · {t('Confirmed on a real car with OpenDiag.')}</>}
          </p>
        </>
      )}
    </>
  );
}
