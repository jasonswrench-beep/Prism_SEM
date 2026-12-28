import { useEffect, useState } from 'react';
import { useApp } from '../context';
import { call } from '../bridge';
import { plural } from '../format';
import type { DataInfo, VariableInfo } from '../types';
import { Modal } from './Modal';

function Buttons({ onClose, action, onDo, disabled }: { onClose: () => void; action: string; onDo: () => void; disabled?: boolean }) {
  return (
    <>
      <button type="button" className="btn" onClick={onClose}>
        Cancel
      </button>
      <button type="button" className="btn primary" disabled={disabled} onClick={onDo}>
        {action}
      </button>
    </>
  );
}

export function MatrixDialog({ onClose }: { onClose: () => void }) {
  const { act } = useApp();
  const [f, setF] = useState({ names: '', matrix: '', sds: '', means: '', n: '' });
  const set = (k: keyof typeof f) => (e: { target: { value: string } }) => setF({ ...f, [k]: e.target.value });
  const n = Number(f.n.replace(/[,\s]/g, ''));
  const use = async () => {
    if (await act('open_matrix', { ...f, n })) onClose();
  };
  return (
    <Modal title="Enter a matrix" onClose={onClose} width={680} footer={<Buttons onClose={onClose} action="Use this matrix" onDo={use} disabled={!f.matrix.trim() || !Number.isInteger(n) || n < 1} />}>
      <p>Paste or type correlations or covariances. The lower triangle with its diagonal is enough, one variable to a line.</p>
      <label className="field">
        Variable names
        <input className="input" data-autofocus value={f.names} onChange={set('names')} placeholder="stress sleep mood" />
        <span className="hint">Leave this out if the names are in the matrix.</span>
      </label>
      <label className="field">
        Matrix
        <textarea className="input mono" rows={8} spellCheck={false} value={f.matrix} onChange={set('matrix')} placeholder={'1\n.45  1\n.38  .52  1'} />
      </label>
      <div className="cols">
        <label className="field">
          Standard deviations
          <input className="input" value={f.sds} onChange={set('sds')} placeholder="2.1 1.4 3.0" />
          <span className="hint">With correlations, so standard errors are right</span>
        </label>
        <label className="field">
          Means
          <input className="input" value={f.means} onChange={set('means')} />
          <span className="hint">Only for models with means</span>
        </label>
        <label className="field">
          Sample size
          <input className="input" inputMode="numeric" value={f.n} onChange={set('n')} />
        </label>
      </div>
    </Modal>
  );
}

/** Asks which sheet of a workbook to open, before anything is opened. */
export function SheetDialog({ sheets, onOpen, onClose }: { sheets: string[]; onOpen: (sheet: string) => Promise<boolean>; onClose: () => void }) {
  const [sheet, setSheet] = useState(sheets[0]);
  const open = async () => {
    if (await onOpen(sheet)) onClose();
  };
  return (
    <Modal title="Choose a sheet" onClose={onClose} footer={<Buttons onClose={onClose} action="Open sheet" onDo={open} />}>
      <fieldset className="choices">
        <legend>The file has {sheets.length} sheets.</legend>
        {sheets.map((s) => (
          <label key={s}>
            <input type="radio" name="sheet" checked={s === sheet} onChange={() => setSheet(s)} /> {s}
          </label>
        ))}
      </fieldset>
    </Modal>
  );
}

interface Preview {
  settings: TextSettings;
  columns: { name: string; kind: string }[];
  rows: (string | null)[][];
  notes: string[];
}
interface TextSettings {
  delimiter?: string;
  decimal?: string;
  header?: boolean;
  encoding?: string;
  skip?: number;
}

/** How a text file is read, with its first rows as they come out. */
export function ImportDialog({ path, onClose }: { path: string; onClose: () => void }) {
  const { act } = useApp();
  const [options, setOptions] = useState<TextSettings>({});
  const [preview, setPreview] = useState<Preview | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    call<Preview>('preview_data', { path, options }).then(
      (p) => live && (setPreview(p), setError(null)),
      (e: Error) => live && setError(e.message),
    );
    return () => {
      live = false;
    };
  }, [path, options]);
  const s = { ...preview?.settings, ...options };
  const set = (o: TextSettings) => setOptions({ ...options, ...o });
  const use = async () => {
    if (await act('open_data', { path, options })) onClose();
  };
  return (
    <Modal title="Read the file differently" onClose={onClose} width={820} footer={<Buttons onClose={onClose} action="Read it this way" onDo={use} disabled={!!error} />}>
      <div className="cols">
        <label className="field">
          Values are separated by
          <select className="input" value={s.delimiter ?? ','} onChange={(e) => set({ delimiter: e.target.value })}>
            <option value=",">Commas</option>
            <option value=";">Semicolons</option>
            <option value="tab">Tabs</option>
            <option value="|">Vertical bars</option>
            <option value="space">Spaces</option>
          </select>
        </label>
        <label className="field">
          Decimal mark
          <select className="input" value={s.decimal ?? '.'} onChange={(e) => set({ decimal: e.target.value })}>
            <option value=".">Point (1.5)</option>
            <option value=",">Comma (1,5)</option>
          </select>
        </label>
        <label className="field">
          Encoding
          <select className="input" value={s.encoding ?? 'utf-8'} onChange={(e) => set({ encoding: e.target.value })}>
            {[...new Set([s.encoding ?? 'utf-8', 'utf-8', 'windows-1252', 'iso-8859-2', 'windows-1251', 'utf-16le', 'shift_jis'])].map((x) => (
              <option key={x} value={x}>
                {x}
              </option>
            ))}
          </select>
        </label>
        <label className="field">
          Lines to skip first
          <input className="input" type="number" min={0} max={1000} value={s.skip ?? 0} onChange={(e) => set({ skip: Math.max(0, Math.floor(Number(e.target.value))) })} />
        </label>
      </div>
      <label className="tick">
        <input type="checkbox" checked={s.header ?? true} onChange={(e) => set({ header: e.target.checked })} /> The first row holds the variable names
      </label>
      {error && <p className="note bad">{error}</p>}
      {preview && (
        <div className="grid small" tabIndex={0} role="region" aria-label="The first rows">
          <table>
            <thead>
              <tr>
                {preview.columns.map((c, k) => (
                  <th key={k} scope="col">
                    {c.name}
                    <small>{c.kind}</small>
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {preview.rows.slice(0, 8).map((r, k) => (
                <tr key={k}>
                  {r.map((c, j) => (
                    <td key={j}>{c}</td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </Modal>
  );
}

/** Whether a variable could be ordinal: numbers with a few different values. */
export const canBeOrdinal = (v: VariableInfo) => v.numeric && v.categories !== null;
/** Whether it looks it: whole numbers with 3 to 7 values, as answers to a questionnaire have. */
export const looksOrdinal = (v: VariableInfo) => canBeOrdinal(v) && v.whole && v.categories! > 2 && v.categories! < 8;

export function OrdinalDialog({ data, onClose }: { data: DataInfo; onClose: () => void }) {
  const { act, say } = useApp();
  const list = data.variables.filter(canBeOrdinal);
  const [on, setOn] = useState(list.filter((v) => v.ordinal).map((v) => v.name));
  const likely = list.filter(looksOrdinal).map((v) => v.name);
  const use = async () => {
    if (await act('set_ordinal', { variables: on })) {
      say(on.length ? `Marked ${plural(on.length, 'variable')} as ordinal.` : 'No variable is marked as ordinal.');
      onClose();
    }
  };
  return (
    <Modal title="Ordinal variables" onClose={onClose} width={560} footer={<Buttons onClose={onClose} action="Mark these" onDo={use} />}>
      <p>An ordinal variable has a few ordered answers, such as “disagree”, “neutral” and “agree”. Tick the ones that are, and choose WLSMV under Method to model them as such.</p>
      {list.length ? (
        <>
          <fieldset className="choices ticks">
            <legend>Variables with 2 to 20 different values</legend>
            {list.map((v, k) => (
              <label key={v.name} className="tick">
                <input type="checkbox" data-autofocus={k === 0 || undefined} checked={on.includes(v.name)} onChange={() => setOn(on.includes(v.name) ? on.filter((x) => x !== v.name) : [...on, v.name])} />
                <span>
                  {v.name} <span className="muted">({v.categories} values)</span>
                  {v.label && <span className="hint">{v.label}</span>}
                </span>
              </label>
            ))}
          </fieldset>
          <div className="row">
            {likely.length > 0 && (
              <button type="button" className="btn" onClick={() => setOn([...new Set([...on, ...likely])])}>
                Tick all with 3 to 7 whole values
              </button>
            )}
            <button type="button" className="btn" disabled={!on.length} onClick={() => setOn([])}>
              Clear
            </button>
          </div>
        </>
      ) : (
        <p className="note">No variable in these data has 2 to 20 different values.</p>
      )}
    </Modal>
  );
}

export function MissingDialog({ data, onClose }: { data: DataInfo; onClose: () => void }) {
  const { act } = useApp();
  const numeric = data.variables.filter((v) => v.numeric);
  const [variable, setVariable] = useState('');
  const codesOf = (name: string) => (numeric.find((v) => v.name === name) ?? numeric[0])?.missing_values.join(', ') ?? '';
  const [codes, setCodes] = useState(codesOf(''));
  const parts = codes.split(/[\s,;]+/).filter(Boolean);
  const wrong = parts.find((p) => !Number.isFinite(Number(p)));
  const use = async () => {
    if (await act('set_missing', { codes: parts.map(Number), variables: variable ? [variable] : null })) onClose();
  };
  return (
    <Modal title="Missing-value codes" onClose={onClose} footer={<Buttons onClose={onClose} action="Set codes" onDo={use} disabled={!!wrong} />}>
      <p>Some files write a number such as 99 or −1 where an answer is missing. Name those numbers here so they are not taken for scores.</p>
      <label className="field">
        Variables
        <select className="input" value={variable} onChange={(e) => (setVariable(e.target.value), setCodes(codesOf(e.target.value)))}>
          <option value="">Every variable that holds numbers</option>
          {numeric.map((v) => (
            <option key={v.name}>{v.name}</option>
          ))}
        </select>
      </label>
      <label className="field">
        Codes
        <input className="input" data-autofocus value={codes} onChange={(e) => setCodes(e.target.value)} placeholder="99, 98" aria-invalid={!!wrong} />
        <span className="hint">{wrong ? `“${wrong}” is not a number.` : 'Leave this empty if there are none.'}</span>
      </label>
    </Modal>
  );
}
