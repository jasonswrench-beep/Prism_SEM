// The data: a grid of the cases (or the matrix that was entered), and a check of them before they are modeled.

import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useApp } from '../context';
import { call } from '../bridge';
import { DATA, TEXT_FILE, pickToOpen } from '../files';
import { bare, count, num, plural, series } from '../format';
import type { DataInfo, Screening } from '../types';
import { Icon } from './Icon';
import { ImportDialog, looksOrdinal, MatrixDialog, MissingDialog, OrdinalDialog, SheetDialog } from './DataDialogs';

type Dialog = { kind: 'matrix' } | { kind: 'sheets'; sheets: string[]; onOpen: (sheet: string) => Promise<boolean> } | { kind: 'import'; path: string } | { kind: 'missing' } | { kind: 'ordinal' } | null;

// The file last opened, for reading it again another way. A path isn't kept in the project, which may move.
let lastPath: string | null = null;
let setDialog: (d: Dialog) => void = () => {};

export function useOpenData() {
  const { state, act, ask, askPath, go, say } = useApp();
  const old = state.data?.source;
  const models = state.models.filter((m) => !m.empty).length;
  /** The models stay when the data are replaced, but their results no longer belong to them. */
  const mayReplace = useCallback(
    async (by: string) =>
      !old ||
      !models ||
      !!(await ask('Replace the data in this project?', `${plural(models, 'model')} in this project ${models === 1 ? 'was' : 'were'} made for ${old}. With ${by} instead, their results are out of date, and they can’t use variables that ${by} doesn’t have. Undo on the Data screen brings ${old} back for as long as the project is open. To keep the two apart, start a new project.`, [{ id: 'yes', label: 'Replace the data' }])),
    [ask, models, old],
  );
  const openData = useCallback(async () => {
    const path = await pickToOpen(DATA, 'Open data', askPath);
    if (!path || !(await mayReplace(path.split(/[\\/]/).pop()!))) return;
    const load = async (sheet?: string) => {
      if (!(await act('open_data', { path, sheet }))) return false;
      lastPath = path;
      go('data');
      if (old && models) say(`The data were replaced. Undo brings ${old} back.`);
      return true;
    };
    // A workbook that can't be read says why when it is opened.
    const sheets = await call<string[]>('sheets', { path }).catch(() => []);
    if (sheets.length) setDialog({ kind: 'sheets', sheets, onOpen: load });
    else await load();
  }, [act, askPath, go, mayReplace, models, old, say]);
  const enterMatrix = useCallback(async () => {
    if (await mayReplace('a matrix')) setDialog({ kind: 'matrix' });
  }, [mayReplace]);
  return { openData, enterMatrix };
}

export function DataScreen() {
  const { state, openExample } = useApp();
  const [dialog, set] = useState<Dialog>(null);
  setDialog = set;
  const { openData, enterMatrix } = useOpenData();
  const d = state.data;
  return (
    <>
      {!d ? (
        <main className="blank" data-help="start">
          <h1>Start with your data</h1>
          <p>Open a data file, or type in a correlation or covariance matrix from a published study.</p>
          <div className="row">
            <button type="button" className="btn primary big" onClick={openData}>
              <Icon name="opendata" /> Open data…
            </button>
            <button type="button" className="btn big" onClick={enterMatrix}>
              <Icon name="matrix" /> Enter a matrix…
            </button>
          </div>
          <p className="muted">Reads CSV, Excel, SPSS, Stata, SAS and JASP files. Your data stay on this computer.</p>
          <p>
            New here?{' '}
            <button type="button" className="helplink" onClick={() => openExample()}>
              Open an example
            </button>
          </p>
        </main>
      ) : (
        <main className="body data" data-help={d.kind === 'cases' ? 'data' : 'matrix'}>
          <section className="card gridcard" aria-label="Data">
            {d.kind === 'cases' ? <Grid key={`${d.source}-${d.sheet}-${d.version}`} data={d} /> : <MatrixView data={d} />}
          </section>
          <aside className="card pad scroll" aria-label="Data check">
            {d.kind === 'cases' ? <DataCheck data={d} onMissing={() => set({ kind: 'missing' })} onOrdinal={() => set({ kind: 'ordinal' })} onReread={lastPath && TEXT_FILE.test(lastPath) && lastPath.endsWith(d.source) ? () => set({ kind: 'import', path: lastPath! }) : undefined} /> : <MatrixCheck data={d} />}
          </aside>
        </main>
      )}
      {dialog?.kind === 'matrix' && <MatrixDialog onClose={() => set(null)} />}
      {dialog?.kind === 'sheets' && <SheetDialog {...dialog} onClose={() => set(null)} />}
      {dialog?.kind === 'import' && <ImportDialog path={dialog.path} onClose={() => set(null)} />}
      {dialog?.kind === 'missing' && d && <MissingDialog data={d} onClose={() => set(null)} />}
      {dialog?.kind === 'ordinal' && d && <OrdinalDialog data={d} onClose={() => set(null)} />}
    </>
  );
}

const ROW = 32;
const PAGE = 200;

/** Only the rows in view are on the page; the rest are fetched as they are scrolled to. */
function Grid({ data }: { data: DataInfo }) {
  const { say } = useApp();
  const box = useRef<HTMLDivElement>(null);
  const [view, setView] = useState({ top: 0, rows: 40 });
  const [pages, setPages] = useState<Record<number, string[][]>>({});
  const asked = useRef(new Set<number>());
  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const measure = () => setView({ top: Math.floor(el.scrollTop / ROW), rows: Math.ceil(el.clientHeight / ROW) + 1 });
    measure();
    const o = new ResizeObserver(measure);
    o.observe(el);
    return () => o.disconnect();
  }, []);
  const first = Math.max(0, view.top - 10);
  const last = Math.min(data.cases, view.top + view.rows + 10);
  useEffect(() => {
    for (let p = Math.floor(first / PAGE); p <= Math.floor(Math.max(first, last - 1) / PAGE); p++) {
      if (asked.current.has(p)) continue;
      asked.current.add(p);
      call<string[][]>('data_page', { start: p * PAGE, count: PAGE }).then(
        (rows) => setPages((x) => ({ ...x, [p]: rows })),
        (e: Error) => say(e.message, true),
      );
    }
  }, [first, last, say]);
  const missing = useMemo(() => data.variables.map((v) => new Set(v.missing_values.map(String))), [data.variables]);
  return (
    <div className="grid" ref={box} tabIndex={0} role="region" aria-label={`${plural(data.cases, 'case')} of ${plural(data.variables.length, 'variable')}`} onScroll={(e) => setView((v) => ({ ...v, top: Math.floor(e.currentTarget.scrollTop / ROW) }))}>
      <table aria-rowcount={data.cases + 1}>
        <thead>
          <tr aria-rowindex={1}>
            <th scope="col">
              <span className="sr">Case</span>
            </th>
            {data.variables.map((v) => (
              <th key={v.name} scope="col" className={v.numeric ? 'n' : ''} title={v.label || undefined}>
                {v.name}
                {v.ordinal && <small>ordinal</small>}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {first > 0 && <tr style={{ height: first * ROW }} aria-hidden="true" />}
          {Array.from({ length: Math.max(0, last - first) }, (_, k) => first + k).map((r) => {
            const row = pages[Math.floor(r / PAGE)]?.[r % PAGE];
            return (
              <tr key={r} aria-rowindex={r + 2} style={{ height: ROW }}>
                <th scope="row">{r + 1}</th>
                {data.variables.map((v, c) => {
                  const cell = row?.[c] ?? '';
                  return (
                    <td key={v.name} className={`${v.numeric ? 'n' : ''}${missing[c].has(cell) ? ' miss' : ''}`}>
                      {cell}
                    </td>
                  );
                })}
              </tr>
            );
          })}
          {last < data.cases && <tr style={{ height: (data.cases - last) * ROW }} aria-hidden="true" />}
        </tbody>
      </table>
    </div>
  );
}

function MatrixView({ data }: { data: DataInfo }) {
  const m = data.matrix ?? [];
  const names = data.variables.map((v) => v.name);
  return (
    <div className="grid" tabIndex={0} role="region" aria-label="The matrix">
      <table>
        <thead>
          <tr>
            <th scope="col">
              <span className="sr">Variable</span>
            </th>
            {names.map((n) => (
              <th key={n} scope="col" className="n">
                {n}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {m.map((row, i) => (
            <tr key={names[i]}>
              <th scope="row">{names[i]}</th>
              {names.map((n, j) => (
                <td key={n} className="n">
                  {j <= i ? row[j] : ''}
                </td>
              ))}
            </tr>
          ))}
          {([['SD', data.sds], ['Mean', data.means]] as const).map(
            ([label, v]) =>
              v && (
                <tr key={label}>
                  <th scope="row">{label}</th>
                  {v.map((x, k) => (
                    <td key={names[k]} className="n">
                      {x}
                    </td>
                  ))}
                </tr>
              ),
          )}
        </tbody>
      </table>
    </div>
  );
}

function Point({ ok, children }: { ok: boolean; children: React.ReactNode }) {
  return (
    <li className={ok ? 'ok' : 'review'}>
      <Icon name={ok ? 'check' : 'warn'} />
      <span>
        <span className="sr">{ok ? 'Fine: ' : 'Look at this: '}</span>
        {children}
      </span>
    </li>
  );
}

const LIMIT = 60;

function DataCheck({ data, onMissing, onOrdinal, onReread }: { data: DataInfo; onMissing: () => void; onOrdinal: () => void; onReread?: () => void }) {
  const { model } = useApp();
  // A column that numbers the cases says nothing about them.
  const numeric = useMemo(() => data.variables.filter((v) => v.numeric && !/(^|[_.])id$/i.test(v.name)).map((v) => v.name), [data.variables]);
  const inModel = useMemo(() => numeric.filter((n) => model.diagram.nodes.some((x) => x.name === n && x.kind === 'observed')), [numeric, model.diagram.nodes]);
  const [which, setWhich] = useState<'model' | 'all'>(inModel.length > 1 ? 'model' : 'all');
  const all = which === 'model' && inModel.length ? inModel : numeric;
  const chosen = all.slice(0, LIMIT);
  const [result, setResult] = useState<Screening | null>(null);
  const [error, setError] = useState<string | null>(null);
  const key = `${chosen.join()}|${data.source}|${data.sheet}|${data.variables.map((v) => v.missing_values.join('/')).join()}`;
  useEffect(() => {
    let live = true;
    setError(null);
    if (!chosen.length) return setResult(null);
    call<Screening>('screen', { variables: chosen }).then(
      (r) => live && setResult(r),
      (e: Error) => live && (setResult(null), setError(e.message)),
    );
    return () => {
      live = false;
    };
    // The key holds everything the check depends on.
  }, [key]);
  const v = result?.variables ?? [];
  const gone = v.filter((x) => x.missing);
  const odd = v.filter((x) => x.non_normal && !x.near_constant);
  const flat = v.filter((x) => x.near_constant);
  const marked = data.variables.filter((x) => x.ordinal);
  const likely = data.variables.filter((x) => looksOrdinal(x) && !x.ordinal && !/(^|[_.])id$/i.test(x.name));
  const jointly = result?.mardia && result.mardia.kurtosis_p < 0.05;
  return (
    <>
      <h2>Data check</h2>
      {data.notes.map((n) => (
        <p key={n} className="note">
          {n}
        </p>
      ))}
      {inModel.length > 1 && (
        <label className="field inline">
          Variables
          <select className="input" value={which} onChange={(e) => setWhich(e.target.value as 'model' | 'all')}>
            <option value="model">In {model.name}</option>
            <option value="all">All that hold numbers</option>
          </select>
        </label>
      )}
      {error && <p className="note bad">{error}</p>}
      {!numeric.length && <p className="note bad">No variable holds numbers, so none can be modeled.</p>}
      {result && (
        <>
          <table className="apa">
            <thead>
              <tr>
                <th scope="col">Variable</th>
                <th scope="col">Mean</th>
                <th scope="col">SD</th>
                <th scope="col">Skew</th>
                <th scope="col">Kurtosis</th>
              </tr>
            </thead>
            <tbody>
              {v.map((x) => (
                <tr key={x.name} className={x.non_normal || x.near_constant ? 'flag' : undefined}>
                  <th scope="row">{x.name}</th>
                  <td>{num(x.mean)}</td>
                  <td>{num(x.sd)}</td>
                  <td>{num(x.skewness)}</td>
                  <td>{num(x.kurtosis)}</td>
                </tr>
              ))}
            </tbody>
          </table>
          {all.length > LIMIT && <p className="muted">The first {LIMIT} of {count(all.length)} variables. Put the ones you need in a model to check those.</p>}
          <ul className="points">
            {gone.length ? (
              <Point ok={false}>
                {plural(result.cases - result.complete, 'case')} of {count(result.cases)} {result.cases - result.complete === 1 ? 'has' : 'have'} missing values ({series(gone.slice(0, 6).map((x) => `${x.name}: ${count(x.missing)}`))}
                {gone.length > 6 ? ' and others' : ''}). Full information maximum likelihood can use {result.cases - result.complete === 1 ? 'it' : 'them'}.
              </Point>
            ) : (
              <Point ok>No missing values</Point>
            )}
            {odd.length ? <Point ok={false}>{series(odd.map((x) => x.name))} {odd.length === 1 ? 'is' : 'are'} far from normal. Robust estimation (MLR) is the safer choice{odd.some((x) => marked.some((m) => m.name === x.name)) ? ', or WLSMV for ordinal ones' : ''}.</Point> : <Point ok>Skew and kurtosis are small for every variable</Point>}
            {!odd.length && jointly && <Point ok={false}>Taken together the variables depart from multivariate normality (Mardia’s kurtosis, z = {num(result.mardia!.kurtosis_z)}). Robust estimation (MLR) allows for that.</Point>}
            {flat.length ? <Point ok={false}>{series(flat.map((x) => x.name))} hardly {flat.length === 1 ? 'varies' : 'vary'}, so {flat.length === 1 ? 'it' : 'they'} can’t be modeled.</Point> : <Point ok>Every variable varies enough to use</Point>}
            {marked.length > 0 && <Point ok>{marked.length > 6 ? `${marked.length} variables are` : `${series(marked.map((x) => x.name))} ${marked.length === 1 ? 'is' : 'are'}`} marked as ordinal</Point>}
            {!marked.length && likely.length > 0 && <Point ok={false}>{likely.length > 6 ? `${likely.length} variables take` : `${series(likely.map((x) => x.name))} ${likely.length === 1 ? 'takes' : 'take'}`} only 3 to 7 whole values. If those are ordered answers, mark them as ordinal.</Point>}
            {result.outliers.length > 0 && (
              <Point ok={false}>
                {plural(result.outliers.length, 'unusual case')}, far from the others on these variables together: {result.outliers.slice(0, 8).map((o) => `row ${count(o.row)} (p ${o.p < 0.001 ? '< .001' : `= ${bare(o.p)}`})`).join(', ')}
                {result.outliers.length > 8 ? ', …' : ''}
              </Point>
            )}
          </ul>
          {result.note && <p className="muted">{result.note}</p>}
        </>
      )}
      <div className="row">
        <button type="button" className="btn" onClick={onMissing}>
          Missing-value codes…
        </button>
        <button type="button" className="btn" onClick={onOrdinal}>
          Ordinal variables…
        </button>
        {onReread && (
          <button type="button" className="btn" onClick={onReread}>
            Read the file differently…
          </button>
        )}
      </div>
    </>
  );
}

function MatrixCheck({ data }: { data: DataInfo }) {
  return (
    <>
      <h2>Data check</h2>
      <ul className="points">
        <Point ok>The matrix could come from real data (it is positive definite)</Point>
        {data.sds ? <Point ok>Standard deviations are given</Point> : data.matrix?.every((r, i) => r[i] === 1) ? <Point ok={false}>These look like correlations without standard deviations. Standard errors may be wrong; add the deviations if they are published.</Point> : <Point ok>Variances and covariances are given</Point>}
        {!data.means && <Point ok>No means, which most models don’t need</Point>}
      </ul>
      <p className="muted">With a matrix instead of cases, missing values, normality and outliers can’t be checked, and models are estimated by maximum likelihood.</p>
    </>
  );
}
