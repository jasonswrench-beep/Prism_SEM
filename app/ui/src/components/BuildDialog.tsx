// Builds the models that take many lines to draw or type: factors, a bifactor or higher-order model, latent growth. The
// result is an ordinary model, to change like any other.

import { useState } from 'react';
import { useApp } from '../context';
import { byName, fromModel, type ItemGroup } from '../grouping';
import type { VariableInfo } from '../types';
import { Modal } from './Modal';

type Kind = 'factors' | 'bifactor' | 'higher_order' | 'growth';

const KINDS: { id: Kind; label: string; name: string; hint: string }[] = [
  { id: 'factors', label: 'Factors', name: 'Factors', hint: 'Each group of items measures one thing, and the things are related.' },
  { id: 'bifactor', label: 'Bifactor', name: 'Bifactor', hint: 'Every item measures one general factor, and also its own narrower one.' },
  { id: 'higher_order', label: 'Higher-order', name: 'Higher-order', hint: 'Each group of items measures its factor, and one broader factor lies behind those.' },
  { id: 'growth', label: 'Latent growth', name: 'Growth', hint: 'The same measure at several times: where people start, and how they change.' },
];

export function BuildDialog({ onClose }: { onClose: () => void }) {
  const { state, model, act, say } = useApp();
  const variables = (state.data?.variables ?? []).filter((v) => v.numeric && !/(^|[_.])id$/i.test(v.name));
  const names = variables.map((v) => v.name);
  const [kind, setKind] = useState<Kind>('factors');
  const [groups, setGroups] = useState<ItemGroup[]>(() => {
    const own = fromModel(model.diagram.edges, names);
    return model.options.growth || own.length < 2 ? byName(names) : own;
  });
  const [general, setGeneral] = useState('general');
  const [growth, setGrowth] = useState<Growth>(() => ({ occasions: (byName(names).sort((a, b) => b.items.length - a.items.length)[0]?.items ?? []).map((variable, k) => ({ variable, time: String(k) })), shape: 'linear', equal: false, predictors: [] }));
  const empty = !model.text.trim() && !model.diagram.nodes.length;
  const [name, setName] = useState<string | null>(null);
  const called = name ?? KINDS.find((k) => k.id === kind)!.name;

  const build = async () => {
    const builder =
      kind === 'growth'
        ? { kind, occasions: growth.occasions.map((o) => ({ variable: o.variable, time: Number(o.time.replace(',', '.')) })), shape: growth.shape, equal_residuals: growth.equal, predictors: growth.predictors }
        : { kind, general: general.trim(), factors: groups.map((g) => ({ name: g.name.trim(), items: g.items })) };
    const a = await act('build', { id: model.id, builder, name: empty ? null : called });
    if (!a) return;
    onClose();
    say(empty ? 'Drew the model. Undo takes it away again.' : `Made ${a.model.name}.`);
  };
  const badTime = kind === 'growth' && growth.occasions.some((o) => !o.time.trim() || !Number.isFinite(Number(o.time.replace(',', '.'))));

  return (
    <Modal
      title="Build a model"
      onClose={onClose}
      width={680}
      footer={
        <>
          <button type="button" className="btn" onClick={onClose}>
            Cancel
          </button>
          <button type="button" className="btn primary" disabled={!names.length || badTime || (!empty && !called.trim())} onClick={build}>
            Build
          </button>
        </>
      }
    >
      {!names.length ? (
        <p className="note">Open data first: the models here are built from its variables.</p>
      ) : (
        <>
          <fieldset className="choices">
            <legend>Kind of model</legend>
            {KINDS.map((k) => (
              <label key={k.id} className="tick">
                <input type="radio" name="kind" checked={kind === k.id} onChange={() => setKind(k.id)} />
                <span>
                  {k.label}
                  <span className="hint">{k.hint}</span>
                </span>
              </label>
            ))}
          </fieldset>
          {kind === 'growth' ? <GrowthChoices value={growth} variables={variables} onChange={setGrowth} /> : <Groups groups={groups} variables={variables} onChange={setGroups} />}
          {(kind === 'bifactor' || kind === 'higher_order') && (
            <label className="field">
              {kind === 'bifactor' ? 'Name of the general factor' : 'Name of the higher-order factor'}
              <input className="input" value={general} onChange={(e) => setGeneral(e.target.value)} />
            </label>
          )}
          {!empty && (
            <label className="field">
              Name of the new model
              <input className="input" value={called} onChange={(e) => setName(e.target.value)} />
              <span className="hint">{model.name} stays as it is.</span>
            </label>
          )}
        </>
      )}
    </Modal>
  );
}

function Groups({ groups, variables, onChange }: { groups: ItemGroup[]; variables: VariableInfo[]; onChange: (g: ItemGroup[]) => void }) {
  const [ticked, setTicked] = useState<string[]>([]);
  const used = groups.flatMap((g) => g.items);
  const free = variables.filter((v) => !used.includes(v.name));
  const add = () => {
    const stem = byName(ticked).length === 1 ? byName(ticked)[0].name : `factor${groups.length + 1}`;
    onChange([...groups, { name: stem, items: variables.map((v) => v.name).filter((n) => ticked.includes(n)) }]);
    setTicked([]);
  };
  return (
    <fieldset>
      <legend>Factors and their items</legend>
      {groups.length > 0 && (
        <ul className="itemgroups">
          {groups.map((g, k) => (
            <li key={k}>
              <input className="input" aria-label={`Name of factor ${k + 1}`} value={g.name} onChange={(e) => onChange(groups.map((x, j) => (j === k ? { ...x, name: e.target.value } : x)))} />
              <span>
                {g.items.map((i) => (
                  <button key={i} type="button" className="chip" aria-label={`Take ${i} out of ${g.name}`} title="Take it out" onClick={() => onChange(groups.map((x, j) => (j === k ? { ...x, items: x.items.filter((y) => y !== i) } : x)).filter((x) => x.items.length))}>
                    {i} ×
                  </button>
                ))}
              </span>
              <button type="button" className="linklike" aria-label={`Remove ${g.name}`} onClick={() => onChange(groups.filter((_, j) => j !== k))}>
                Remove
              </button>
            </li>
          ))}
        </ul>
      )}
      {free.length > 0 && (
        <>
          <p className="hint">Tick the items that go together, and add them.</p>
          <div className="pickbox">
            {free.map((v) => (
              <label key={v.name} title={v.label || undefined}>
                <input type="checkbox" checked={ticked.includes(v.name)} onChange={() => setTicked(ticked.includes(v.name) ? ticked.filter((x) => x !== v.name) : [...ticked, v.name])} /> {v.name}
              </label>
            ))}
          </div>
          <div className="row">
            <button type="button" className="btn" disabled={ticked.length < 2} onClick={add}>
              Add as a factor
            </button>
            {groups.length > 0 && ticked.length > 0 && (
              <label className="field inline">
                or put in
                <select
                  className="input"
                  value=""
                  onChange={(e) => {
                    const at = Number(e.target.value);
                    onChange(groups.map((g, k) => (k === at ? { ...g, items: [...g.items, ...ticked] } : g)));
                    setTicked([]);
                  }}
                >
                  <option value="">Choose a factor</option>
                  {groups.map((g, k) => (
                    <option key={k} value={k}>
                      {g.name}
                    </option>
                  ))}
                </select>
              </label>
            )}
          </div>
        </>
      )}
    </fieldset>
  );
}

interface Growth {
  occasions: { variable: string; time: string }[];
  shape: 'linear' | 'quadratic' | 'free';
  equal: boolean;
  predictors: string[];
}

function GrowthChoices({ value, variables, onChange }: { value: Growth; variables: VariableInfo[]; onChange: (g: Growth) => void }) {
  const { occasions } = value;
  const free = variables.filter((v) => !occasions.some((o) => o.variable === v.name));
  const set = (x: Partial<Growth>) => onChange({ ...value, ...x });
  const last = Number(occasions[occasions.length - 1]?.time);
  const shapes = [
    ['linear', 'A straight line', 'Change goes on at one speed. At least three occasions.'],
    ['quadratic', 'A curve', 'Change speeds up or slows down. At least four occasions.'],
    ['free', 'Whatever the data show', 'The way from the first occasion to the last is estimated. At least three occasions.'],
  ] as const;
  return (
    <>
      <fieldset>
        <legend>Occasions, in order</legend>
        {occasions.length > 0 && (
          <table className="apa left occasions">
            <thead>
              <tr>
                <th scope="col">Variable</th>
                <th scope="col">Time</th>
                <th scope="col">
                  <span className="sr">Actions</span>
                </th>
              </tr>
            </thead>
            <tbody>
              {occasions.map((o, k) => (
                <tr key={o.variable}>
                  <th scope="row">{o.variable}</th>
                  <td>
                    <input className="input short" aria-label={`Time of ${o.variable}`} value={o.time} onChange={(e) => set({ occasions: occasions.map((x, j) => (j === k ? { ...x, time: e.target.value } : x)) })} />
                  </td>
                  <td className="acts">
                    <button type="button" className="linklike" aria-label={`Remove ${o.variable}`} onClick={() => set({ occasions: occasions.filter((_, j) => j !== k) })}>
                      Remove
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
        <label className="field inline">
          Add
          <select className="input" value="" onChange={(e) => set({ occasions: [...occasions, { variable: e.target.value, time: String(Number.isFinite(last) ? last + 1 : occasions.length) }], predictors: value.predictors.filter((p) => p !== e.target.value) })}>
            <option value="">Choose a variable</option>
            {free.map((v) => (
              <option key={v.name}>{v.name}</option>
            ))}
          </select>
        </label>
        <p className="hint">Use the real distances: 0, 1, 2 and 4 when a year was skipped. “Start” is the level at time 0.</p>
      </fieldset>
      <fieldset className="choices">
        <legend>Shape of change</legend>
        {shapes.map(([id, label, hint]) => (
          <label key={id} className="tick">
            <input type="radio" name="shape" checked={value.shape === id} onChange={() => set({ shape: id })} />
            <span>
              {label}
              <span className="hint">{hint}</span>
            </span>
          </label>
        ))}
      </fieldset>
      <label className="tick">
        <input type="checkbox" checked={value.equal} onChange={(e) => set({ equal: e.target.checked })} />
        <span>
          Equal residual variances
          <span className="hint">The scatter around each person’s line is as large at every occasion.</span>
        </span>
      </label>
      {free.length > 0 && (
        <fieldset>
          <legend>Predictors of start and change, if any</legend>
          <div className="pickbox">
            {free.map((v) => (
              <label key={v.name} title={v.label || undefined}>
                <input type="checkbox" checked={value.predictors.includes(v.name)} onChange={() => set({ predictors: value.predictors.includes(v.name) ? value.predictors.filter((x) => x !== v.name) : [...value.predictors, v.name] })} /> {v.name}
              </label>
            ))}
          </div>
        </fieldset>
      )}
    </>
  );
}
