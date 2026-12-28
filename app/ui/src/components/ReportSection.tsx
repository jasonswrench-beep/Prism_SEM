import { useState } from 'react';
import { useApp } from '../context';
import { call } from '../bridge';
import { pickToSave } from '../files';
import type { Result } from '../types';
import { sectionOf } from './ResultsScreen';

const PARTS = [
  { id: 'paragraph', label: 'Results paragraph' },
  { id: 'diagram', label: 'Diagram with standardized estimates' },
  { id: 'fit', label: 'Model fit' },
  { id: 'estimates', label: 'Estimates' },
  { id: 'effects', label: 'Effects' },
  { id: 'reliability', label: 'Reliability' },
  { id: 'invariance', label: 'Measurement invariance, where it was tested' },
  { id: 'residuals', label: 'Residuals' },
  { id: 'modindices', label: 'Modification indices' },
  { id: 'matrices', label: 'Covariance matrices' },
  { id: 'checks', label: 'Checks and warnings' },
  { id: 'method', label: 'How it was worked out' },
];

/** A Word document of the parts and models that are chosen. */
export function ReportSection({ result }: { result: Result }) {
  const { state, model, say, askPath } = useApp();
  const [parts, setParts] = useState(['paragraph', 'diagram', 'fit', 'estimates', 'effects', 'reliability', 'invariance', 'checks', 'method']);
  const ready = state.models.filter((m) => m.status !== 'none');
  const [ids, setIds] = useState([model.id]);
  const chosen = ready.filter((m) => ids.includes(m.id));
  const [compare, setCompare] = useState(true);
  const flip = <T,>(list: T[], x: T) => (list.includes(x) ? list.filter((y) => y !== x) : [...list, x]);
  const save = async () => {
    const path = await pickToSave([{ name: 'Word document', extensions: ['docx'] }], 'Save the report', state.path ? `${state.name} report` : 'Structural equation modeling report', askPath);
    if (!path) return;
    try {
      // Which tables a part holds is known from each model's own results.
      const all = await Promise.all(chosen.map((m) => (m.id === result.id ? result : call<Result>('result', { id: m.id }))));
      const tables = [...new Set(all.flatMap((r) => r.bundle.tables.filter((t) => parts.includes(sectionOf(t))).map((t) => t.id)))];
      const has = (p: string) => parts.includes(p);
      const date = new Date().toLocaleDateString('en-US', { year: 'numeric', month: 'long', day: 'numeric' });
      const done = await call<{ path: string }>('export_report', { path, ids: chosen.map((m) => m.id), tables, paragraph: has('paragraph'), diagram: has('diagram'), checks: has('checks'), method: has('method'), invariance: has('invariance') ? ['invariance', 'latent_means', ...(has('paragraph') ? ['paragraph'] : [])] : [], compare: compare && chosen.length > 1, date });
      say(`Saved ${done.path}`);
    } catch (e) {
      say((e as Error).message, true);
    }
  };
  return (
    <div className="card pad scroll">
      <h2>Report</h2>
      <p>A Word document with tables in APA style, ready to edit.</p>
      <div className="cols top">
        <fieldset className="choices">
          <legend>What goes in</legend>
          {PARTS.map((p) => (
            <label key={p.id}>
              <input type="checkbox" checked={parts.includes(p.id)} onChange={() => setParts(flip(parts, p.id))} /> {p.label}
            </label>
          ))}
        </fieldset>
        <fieldset className="choices">
          <legend>Models</legend>
          {ready.map((m) => (
            <label key={m.id}>
              <input type="checkbox" checked={ids.includes(m.id)} onChange={() => setIds(flip(ids, m.id))} /> {m.name}
              {m.status === 'stale' && <span className="muted"> (out of date)</span>}
            </label>
          ))}
          {chosen.length > 1 && (
            <label>
              <input type="checkbox" checked={compare} onChange={() => setCompare(!compare)} /> Compare them
            </label>
          )}
        </fieldset>
      </div>
      <button type="button" className="btn primary" disabled={!chosen.length || !parts.length} onClick={save}>
        Save as Word…
      </button>
    </div>
  );
}
