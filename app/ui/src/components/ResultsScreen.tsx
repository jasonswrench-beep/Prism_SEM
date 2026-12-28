// The results of the chosen model, section by section, and the comparison of the project's models.

import { useCallback, useEffect, useState, type ReactNode } from 'react';
import { createPortal } from 'react-dom';
import { useApp } from '../context';
import { call } from '../bridge';
import { copyRich, pickToSave } from '../files';
import { bare, italics, num, pText } from '../format';
import type { Diagnostic, Result, ResultTable, Shown } from '../types';
import { Icon } from './Icon';
import { InvarianceSection } from './InvarianceSection';
import { ModelList } from './ModelList';
import { Modal } from './Modal';
import { ReportSection } from './ReportSection';

type Section = 'summary' | 'fit' | 'estimates' | 'effects' | 'reliability' | 'residuals' | 'modindices' | 'matrices' | 'invariance' | 'compare' | 'report';

const SECTIONS: { id: Section; label: string; help: string }[] = [
  { id: 'summary', label: 'Summary', help: 'fit' },
  { id: 'fit', label: 'Model fit', help: 'fit' },
  { id: 'estimates', label: 'Estimates', help: 'estimates' },
  { id: 'effects', label: 'Effects', help: 'effects' },
  { id: 'reliability', label: 'Reliability', help: 'reliability' },
  { id: 'residuals', label: 'Residuals', help: 'misfit' },
  { id: 'modindices', label: 'Modification indices', help: 'misfit' },
  { id: 'matrices', label: 'Covariance matrices', help: 'estimates' },
  { id: 'invariance', label: 'Invariance', help: 'groups' },
  { id: 'compare', label: 'Compare models', help: 'comparing' },
  { id: 'report', label: 'Report', help: 'report' },
];

/** Where each table is shown. A model of several groups has some tables for each, as residual.1 and residual.2. One that isn't listed goes with the estimates. */
const PLACE: Record<string, Section> = {
  fit: 'fit',
  effects: 'effects',
  defined: 'effects',
  montecarlo: 'effects',
  reliability: 'reliability',
  htmt: 'reliability',
  general: 'reliability',
  residual: 'residuals',
  residual_cor: 'residuals',
  residual_z: 'residuals',
  modindices: 'modindices',
  observed: 'matrices',
  implied: 'matrices',
};
export const sectionOf = (t: ResultTable): Section => PLACE[t.id.replace(/\.\d+$/, '')] ?? 'estimates';

let lastSection: Section = 'summary';
/** The models taken out of the comparison. */
let unticked: number[] = [];

/** After estimating, Results opens on the model's own results: on its summary the first time, and later on the section
 * last looked at, unless that one is about several models. */
export function openAtSummary(first: boolean) {
  if (first || lastSection === 'compare' || lastSection === 'invariance') lastSection = 'summary';
}

/** Another project has other models, and the number of a deleted one may be used again. */
export function forgetChoices(id?: number) {
  if (id === undefined) lastSection = 'summary';
  unticked = id === undefined ? [] : unticked.filter((x) => x !== id);
}

export function ResultsScreen({ onEstimate }: { onEstimate: () => void }) {
  const { state, model, go, say, askPath } = useApp();
  // Coming back, often with a model just estimated, starts from its own results and not from the invariance steps.
  const [section, setSection] = useState<Section>(lastSection === 'invariance' ? 'summary' : lastSection);
  lastSection = section;
  const [result, setResult] = useState<Result | null>(null);
  const [raw, setRaw] = useState(false);
  const [group, setGroup] = useState(0);
  const [exporting, setExporting] = useState(false);
  const status = state.models.find((m) => m.id === model.id)?.status ?? 'none';
  const load = useCallback(() => {
    if (status === 'none') return setResult(null);
    // An answer that comes after the model has changed again is about something no longer shown.
    let live = true;
    call<Result>('result', { id: model.id, unstandardized: raw, group }).then(
      (r) => live && setResult(r),
      (e: Error) => live && say(e.message, true),
    );
    return () => void (live = false);
  }, [model.id, status, raw, group, say]);
  // Loaded again whenever the model or its results change; the diagram follows the variables' places.
  useEffect(load, [load, model]);

  const r = result?.id === model.id ? result : null;
  const copy = async (tables: ResultTable[], paragraph = false) => {
    try {
      await copyRich(call<{ html: string; text: string }>('copy', { ids: [model.id], tables: tables.map((t) => t.id), paragraph }));
      say(tables.length === 1 && !paragraph ? 'Copied the table. Paste it into Word.' : 'Copied. Paste it into Word.');
    } catch (e) {
      say((e as Error).message, true);
    }
  };
  const exportAs = async (ext: 'svg' | 'png' | 'pdf', unstandardized: boolean) => {
    const name = { svg: 'SVG drawing', png: 'PNG picture', pdf: 'PDF' }[ext];
    const path = await pickToSave([{ name, extensions: [ext] }], 'Export the diagram', `${state.name} ${model.name}`, askPath);
    if (!path) return;
    try {
      const done = await call<{ path: string }>('export_diagram', { id: model.id, path, unstandardized, group: r?.groups[group] ? group : 0 });
      setExporting(false);
      say(`Saved ${done.path}`);
    } catch (e) {
      say((e as Error).message, true);
    }
  };
  const failed = r?.bundle.status.state === 'failed' ? r.bundle.status.reason : null;
  const here = r?.bundle.tables.filter((t) => sectionOf(t) === section) ?? [];
  const slot = document.getElementById('topactions');
  const main = ['regressions', 'effects', 'general', 'reliability', 'loadings'].flatMap((id) => r?.bundle.tables.filter((t) => t.id === id) ?? []);

  return (
    <main className="body results" data-help={SECTIONS.find((s) => s.id === section)!.help}>
      {slot &&
        r &&
        section !== 'invariance' &&
        createPortal(
          <>
            <button type="button" className="btn" onClick={() => setExporting(true)}>
              Export diagram…
            </button>
            <button type="button" className="btn" onClick={() => copy(section === 'summary' ? main : here.length ? here : main, section === 'summary')}>
              Copy for Word
            </button>
          </>,
          slot,
        )}
      <aside className="card pad scroll" aria-label="Models and results">
        <ModelList />
        <h2 className="second">Results</h2>
        <nav className="sections" aria-label="Results">
          {SECTIONS.map((s) => (
            <button key={s.id} type="button" aria-current={section === s.id ? 'page' : undefined} onClick={() => setSection(s.id)}>
              {s.label}
            </button>
          ))}
        </nav>
      </aside>
      {section === 'compare' ? (
        <section className="card pad scroll wide">
          <Compare />
        </section>
      ) : section === 'invariance' ? (
        <section className="card pad scroll wide">
          <InvarianceSection key={model.id} onModel={() => go('model')} />
        </section>
      ) : !r ? (
        <section className="card blank wide">
          <h1>{model.name} has not been estimated yet</h1>
          <p>Its results appear here once it has been.</p>
          <div className="row">
            <button type="button" className="btn" onClick={() => go('model')}>
              Go to the model
            </button>
            <button type="button" className="btn primary" onClick={onEstimate}>
              Estimate
            </button>
          </div>
        </section>
      ) : (
        <section className={`resultbody${section === 'summary' && !failed ? ' two' : ''}`}>
          {(status === 'stale' || failed) && (
            <div className="banner" role="note">
              <Icon name="warn" />
              <span>{failed ?? 'These results are out of date: the model or the data changed after they were estimated.'}</span>
              <button type="button" className="btn" onClick={failed ? () => go('model') : onEstimate}>
                {failed ? 'Go to the model' : 'Estimate again'}
              </button>
            </div>
          )}
          {section === 'summary' && !failed && <Summary r={r} raw={raw} onRaw={setRaw} group={r.groups[group] ? group : 0} onGroup={setGroup} onCopy={copy} main={main} />}
          {section === 'report' && <ReportSection result={r} />}
          {(section !== 'summary' || failed) && section !== 'report' && (
            <div className="card pad scroll">
              {section === 'fit' && <FitNotes b={r.bundle} />}
              {section === 'summary' && <Checks items={r.bundle.diagnostics} all />}
              {section === 'estimates' && (
                <p className="muted">
                  {r.cases} Estimated by {r.method}.
                </p>
              )}
              {section === 'modindices' && here.length > 0 && <Exploratory />}
              {here.map((t) => (
                <Tabled key={t.id} t={t} onCopy={() => copy([t])}>
                  {t.id === 'modindices' && <TryChange t={t} />}
                </Tabled>
              ))}
              {!here.length && section !== 'fit' && section !== 'summary' && <Nothing section={section} />}
              {section === 'estimates' && (
                <details>
                  <summary>How this was worked out</summary>
                  <p>{r.bundle.method_note}</p>
                </details>
              )}
            </div>
          )}
        </section>
      )}
      {exporting && <ExportDialog raw={raw} onClose={() => setExporting(false)} onExport={exportAs} />}
    </main>
  );
}

function Nothing({ section }: { section: Section }) {
  const why: Partial<Record<Section, string>> = {
    effects: 'This model has no paths from one variable to another, so there are no effects to list.',
    reliability: 'Reliability is worked out for latent variables measured by observed ones. This model has none.',
    modindices: 'No change would improve the fit by a notable amount (a modification index of 3.84 or more).',
  };
  return <p className="muted">{why[section] ?? 'There is nothing to show here for this model.'}</p>;
}

function Tile({ name, value, note }: { name: string; value: string; note: string }) {
  return (
    <div className="tile" title={note}>
      <dt>{name}</dt>
      <dd>{value}</dd>
    </div>
  );
}

const number = (b: Shown, ...keys: string[]) => {
  for (const k of keys) if (typeof b.fields[k] === 'number') return b.fields[k];
  return null;
};

// The robust measures where there are any, or else the scaled ones, or else the plain ones.
const CFI = ['fit.cfi.robust', 'fit.cfi.scaled', 'fit.cfi'];
const RMSEA = ['fit.rmsea.robust', 'fit.rmsea.scaled', 'fit.rmsea'];
const LOWER = ['fit.rmsea.ci.lower.robust', 'fit.rmsea.ci.lower.scaled', 'fit.rmsea.lower'];
const UPPER = ['fit.rmsea.ci.upper.robust', 'fit.rmsea.ci.upper.scaled', 'fit.rmsea.upper'];

function Summary({ r, raw, onRaw, group, onGroup, onCopy, main }: { r: Result; raw: boolean; onRaw: (v: boolean) => void; group: number; onGroup: (g: number) => void; onCopy: (t: ResultTable[], paragraph?: boolean) => void; main: ResultTable[] }) {
  const { model, go } = useApp();
  const b = r.bundle;
  const f = (...k: string[]) => number(b, ...k);
  const df = f('fit.df');
  const lower = f(...LOWER);
  const upper = f(...UPPER);
  return (
    <>
      <div className="card pad scroll">
        {df === 0 ? (
          <p className="note">With no degrees of freedom the model reproduces the data exactly, so its fit can’t be tested.</p>
        ) : (
          <dl className="tiles">
            <Tile name={`χ² (${df})`} value={`${num(f('fit.chisq.scaled', 'fit.chisq'))}, ${pText(f('fit.pvalue.scaled', 'fit.pvalue'))}`} note={NOTES.chisq} />
            <Tile name="CFI" value={bare(f(...CFI))} note={NOTES.cfi} />
            <Tile name="RMSEA [90% CI]" value={`${bare(f(...RMSEA))} [${bare(lower)}, ${bare(upper)}]`} note={NOTES.rmsea} />
            <Tile name="SRMR" value={bare(f('fit.srmr'))} note={NOTES.srmr} />
          </dl>
        )}
        <Checks items={b.diagnostics} />
        {/* Drawn by the engine from the project as it is now, with every name escaped. */}
        <div className="figure" dangerouslySetInnerHTML={{ __html: r.svg }} />
        <div className="row spread">
          <label className="field inline">
            Diagram shows
            <select className="input" value={raw ? 'raw' : 'std'} onChange={(e) => onRaw(e.target.value === 'raw')}>
              <option value="std">Standardized estimates</option>
              <option value="raw">Unstandardized estimates</option>
            </select>
          </label>
          {r.groups.length > 0 && (
            <label className="field inline">
              Group
              <select className="input" value={group} onChange={(e) => onGroup(Number(e.target.value))}>
                {r.groups.map((g, k) => (
                  <option key={g} value={k}>
                    {g}
                  </option>
                ))}
              </select>
            </label>
          )}
          <button type="button" className="linklike" onClick={() => go('model')}>
            Move things in {model.name}
          </button>
        </div>
        {r.paragraph && (
          <>
            <div className="row spread">
              <h2>Results paragraph</h2>
              <button type="button" className="linklike" onClick={() => onCopy([], true)}>
                Copy
              </button>
            </div>
            <p className="paragraph">{italics(r.paragraph).map((p, k) => (p.italic ? <i key={k}>{p.text}</i> : p.text))}</p>
            <p className="muted small">Written from the numbers by a fixed template. Read it against your question before you use it.</p>
          </>
        )}
      </div>
      <div className="card pad scroll">
        {main.map((t) => (
          <Tabled key={t.id} t={t} brief onCopy={() => onCopy([t])} />
        ))}
      </div>
    </>
  );
}

const WORDS: Record<Diagnostic['state'], string> = { no_concern_detected: 'No concern detected', review_needed: 'Review needed', unsupported_condition: 'Unsupported condition', not_assessed: 'Not assessed' };

export function Checks({ items, all }: { items: Diagnostic[]; all?: boolean }) {
  const shown = items.filter((d) => all || d.state !== 'no_concern_detected');
  if (!shown.length) return null;
  return (
    <ul className="points checks">
      {shown.map((d) => (
        <li key={d.id} className={d.state === 'no_concern_detected' ? 'ok' : 'review'}>
          <Icon name={d.state === 'no_concern_detected' ? 'check' : 'warn'} />
          <span>
            <b>{d.title}</b> <span className="muted">({WORDS[d.state]})</span> {d.message}
          </span>
        </li>
      ))}
    </ul>
  );
}

const SHORT = ['Parameter', 'Group', 'Score', 'ω (all factors)', 'ω hierarchical (general)', 'Path', 'Effect', 'Estimate', 'SE', 'p', 'Standardized', 'Factor', 'AVE'];

export function Tabled({ t, brief, onCopy, children }: { t: ResultTable; brief?: boolean; onCopy?: () => void; children?: ReactNode }) {
  // Beside the diagram there is room for the main columns only; the section of the table has them all.
  const cols = t.columns.map((_, k) => k).filter((k) => !brief || SHORT.includes(t.columns[k]) || t.columns[k].startsWith('Composite reliability'));
  const words = (k: number) => k === 0 || t.columns[k] === 'Effect' || t.columns[k] === 'Group';
  return (
    <figure className={`tabled${brief ? ' brief' : ''}`}>
      <div className="row spread">
        <figcaption>
          <h2>{t.title}</h2>
        </figcaption>
        {onCopy && (
          <button type="button" className="linklike" aria-label={`Copy the table ${t.title}`} onClick={onCopy}>
            Copy
          </button>
        )}
      </div>
      <div className="tablebox" tabIndex={0} role="region" aria-label={t.title}>
        <table className={t.id === 'invariance' ? 'apa longnames' : 'apa'}>
          <thead>
            <tr>
              {cols.map((k) => (
                <th key={k} scope="col" className={words(k) ? 'w' : undefined}>
                  {brief && t.columns[k] === 'Standardized' ? 'Std. est.' : t.columns[k]}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {t.rows.map((row, i) => (
              <tr key={i}>
                {cols.map((k) =>
                  k === 0 ? (
                    <th key={k} scope="row">
                      {row[k]}
                    </th>
                  ) : (
                    <td key={k} className={words(k) ? 'w' : undefined}>
                      {row[k]}
                    </td>
                  ),
                )}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {!brief && t.footnotes.length > 0 && (
        <p className="muted small">
          <i>Note.</i> {t.footnotes.join(' ')}
        </p>
      )}
      {children}
    </figure>
  );
}

const NOTES = {
  chisq: 'Tests whether the model fits exactly. A small p says it does not. With many cases, small misfits are enough to reject a useful model; with few, large ones can pass.',
  cfi: 'How much better the model fits than one in which nothing is related. Values near .95 or above are usually called good.',
  tli: 'Like CFI, but it takes off more for complexity. It can pass 1. Values near .95 or above are usually called good.',
  rmsea: 'Misfit for each degree of freedom, so simpler models are favored. Values near .06 or below are usually called good. It is unreliable when there are few degrees of freedom or few cases; the interval shows how much.',
  srmr: 'The typical size of the difference between the correlations observed and those the model gives. Values near .08 or below are usually called good.',
  ic: 'For comparing models of the same variables and cases only: lower is better. The values mean nothing by themselves.',
};

function FitNotes({ b }: { b: Shown }) {
  const f = (...k: string[]) => number(b, ...k);
  const rows: [string, string, string][] = [
    ['χ²', `${num(f('fit.chisq.scaled', 'fit.chisq'))}, df = ${f('fit.df')}, ${pText(f('fit.pvalue.scaled', 'fit.pvalue'))}`, NOTES.chisq],
    ['CFI', bare(f(...CFI)), NOTES.cfi],
    ['TLI', bare(f('fit.tli.robust', 'fit.tli.scaled', 'fit.tli')), NOTES.tli],
    ['RMSEA', `${bare(f(...RMSEA))}, 90% CI [${bare(f(...LOWER))}, ${bare(f(...UPPER))}]`, NOTES.rmsea],
    ['SRMR', bare(f('fit.srmr')), NOTES.srmr],
  ];
  // Least squares has no likelihood.
  if (f('fit.aic') !== null) rows.push(['AIC, BIC', `${num(f('fit.aic'), 1)}, ${num(f('fit.bic'), 1)}`, NOTES.ic]);
  return (
    <>
      <h2>Reading the fit</h2>
      <p>Look at several measures together, and at the residuals, which show where a model misses. The usual cutoffs come from simulations of particular models (Hu &amp; Bentler, 1999). They are guides, not tests, and good fit doesn’t show that a model is right.</p>
      <dl className="fitnotes">
        {rows.map(([name, value, note]) => (
          <div key={name}>
            <dt>
              {name} <b>{value}</b>
            </dt>
            <dd>{note}</dd>
          </div>
        ))}
      </dl>
      <Checks items={b.diagnostics} all />
    </>
  );
}

function Exploratory() {
  return (
    <div className="banner">
      <Icon name="info" />
      <span>These suggestions come from this sample, so they are exploratory. Make a change only when theory supports it, change one thing at a time, say that you did, and check the new model on other data.</span>
    </div>
  );
}

/** Tries a suggested parameter in a copy, so the model that was planned stays as it is. */
function TryChange({ t }: { t: ResultTable }) {
  const { act, model, go, say } = useApp();
  const [which, setWhich] = useState(t.rows[0]?.[0] ?? '');
  const go1 = async () => {
    // In a model of several groups each suggestion is for one group, but a path is added to all of them.
    const m = /^(?:\[.*\] )?(\S+) (=~|~~|~) (\S+)$/.exec(which);
    if (!m) return say('That change has to be made in the syntax.', true);
    const [, l, op, r] = m;
    const edit = op === '=~' ? { from: l, to: r, kind: 'loading' } : op === '~~' ? { from: l, to: r, kind: 'covariance' } : { from: r, to: l, kind: 'regression' };
    const name = model.name;
    // The copy is made on the Model screen: here, its results would be asked for just as the change takes them away.
    go('model');
    const copy = await act('copy_model', { id: model.id });
    if (!copy) return;
    if (await act('edit', { id: copy.model.id, edit: { do: 'add', ...edit } })) {
      say(`${which} was added to a copy. ${name} is as it was.`);
    }
  };
  return (
    <div className="row">
      <label className="field inline">
        Try
        <select className="input" value={which} onChange={(e) => setWhich(e.target.value)}>
          {t.rows.map((r) => (
            <option key={r[0]}>{r[0]}</option>
          ))}
        </select>
      </label>
      <button type="button" className="btn" onClick={go1}>
        Add it to a copy of the model
      </button>
    </div>
  );
}

function Compare() {
  const { state, say } = useApp();
  const ready = state.models.filter((m) => m.status !== 'none');
  const [off, setOff] = useState(unticked);
  unticked = off;
  const ids = ready.map((m) => m.id).filter((id) => !off.includes(id));
  const [shown, setShown] = useState<Shown | null>(null);
  const [error, setError] = useState<string | null>(null);
  const key = ready.map((m) => `${m.id}${m.name}${m.status}${off.includes(m.id)}`).join();
  useEffect(() => {
    let live = true;
    setShown(null);
    setError(null);
    if (ids.length > 1)
      call<Shown>('compare', { ids }).then(
        (b) => live && setShown(b),
        (e: Error) => live && setError(e.message),
      );
    return () => {
      live = false;
    };
    // The key holds what the comparison depends on.
  }, [key]);
  const stale = ready.filter((m) => m.status === 'stale' && ids.includes(m.id));
  const copy = async () => {
    try {
      await copyRich(call<{ html: string; text: string }>('copy', { ids, tables: [], compare: true }));
      say('Copied. Paste it into Word.');
    } catch (e) {
      say((e as Error).message, true);
    }
  };
  return (
    <>
      <div className="row spread">
        <h2>Compare models</h2>
        {shown && (
          <button type="button" className="linklike" onClick={copy}>
            Copy for Word
          </button>
        )}
      </div>
      <p>A χ² difference test asks whether a simpler model fits worse than the one it is nested in, that is, the one it becomes when paths are taken away or held equal. For models that aren’t nested, compare AIC and BIC.</p>
      <fieldset className="choices across">
        <legend>Models</legend>
        {state.models.map((m) => (
          <label key={m.id}>
            <input type="checkbox" disabled={m.status === 'none'} checked={ids.includes(m.id)} onChange={() => setOff(off.includes(m.id) ? off.filter((x) => x !== m.id) : [...off, m.id])} /> {m.name}
            {m.status === 'none' && <span className="muted"> (not estimated yet)</span>}
          </label>
        ))}
      </fieldset>
      {stale.length > 0 && (
        <div className="banner">
          <Icon name="warn" />
          <span>{stale.map((m) => m.name).join(', ')}: out of date. Estimate again before comparing.</span>
        </div>
      )}
      {ids.length < 2 && <p className="muted">Estimate and choose at least two models.</p>}
      {error && <p className="note bad">{error}</p>}
      {shown?.tables.map((t) => <Tabled key={t.id} t={t} />)}
      {shown && <Checks items={shown.diagnostics} />}
    </>
  );
}

function ExportDialog({ raw, onClose, onExport }: { raw: boolean; onClose: () => void; onExport: (ext: 'svg' | 'png' | 'pdf', unstandardized: boolean) => void }) {
  const [ext, setExt] = useState<'svg' | 'png' | 'pdf'>('png');
  const [un, setUn] = useState(raw);
  const kinds = [
    ['png', 'PNG picture', 'For Word and slides, at 300 dots to the inch'],
    ['pdf', 'PDF', 'Sharp at any size, for journals and print'],
    ['svg', 'SVG drawing', 'Can be edited in a drawing program'],
  ] as const;
  return (
    <Modal
      title="Export the diagram"
      onClose={onClose}
      footer={
        <>
          <button type="button" className="btn" onClick={onClose}>
            Cancel
          </button>
          <button type="button" className="btn primary" onClick={() => onExport(ext, un)}>
            Export…
          </button>
        </>
      }
    >
      <fieldset className="choices">
        <legend>Format</legend>
        {kinds.map(([id, label, hint]) => (
          <label key={id} className="tick">
            <input type="radio" name="ext" checked={ext === id} onChange={() => setExt(id)} />
            <span>
              {label}
              <span className="hint">{hint}</span>
            </span>
          </label>
        ))}
      </fieldset>
      <label className="field">
        Values on the paths
        <select className="input" value={un ? 'raw' : 'std'} onChange={(e) => setUn(e.target.value === 'raw')}>
          <option value="std">Standardized estimates</option>
          <option value="raw">Unstandardized estimates</option>
        </select>
      </label>
    </Modal>
  );
}
