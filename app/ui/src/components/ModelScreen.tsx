// The model: the project's models and the data's variables on the left, the model itself in the middle (as a diagram, as
// syntax or as a list of paths), and on the right what is selected, whether it can be estimated, and how it will be.

import { useCallback, useEffect, useState } from 'react';
import { useApp } from '../context';
import { call } from '../bridge';
import { inferKind, paramName, sameEdge, type DEdge, type DNode, type EdgeKind, type NodeKind } from '../diagram';
import type { Check } from '../types';
import { Canvas, type Tool } from './Canvas';
import { Icon } from './Icon';
import { ModelList } from './ModelList';
import { MethodPanel } from './MethodPanel';
import { PathList } from './PathList';
import { SelectedPanel, type Selection } from './SelectedPanel';
import { SyntaxEditor } from './SyntaxEditor';

type Tab = 'diagram' | 'syntax' | 'paths';
let lastTab: Tab = 'diagram';

const TOOLS: { id: Tool; label: string; hint: string }[] = [
  { id: 'select', label: 'Select', hint: 'Click to select, drag to move. Shift and drag moves a latent variable with its indicators.' },
  { id: 'latent', label: 'Latent', hint: 'Click where the latent variable goes.' },
  { id: 'observed', label: 'Observed', hint: 'Click where the variable from your data goes, or drag it from the list.' },
  { id: 'path', label: 'Path', hint: 'Click where the arrow starts, then where it points.' },
  { id: 'covariance', label: 'Covariance', hint: 'Click the two variables that covary.' },
];

export function ModelScreen() {
  const { state, model, act, say, askText, draft } = useApp();
  const [tab, setTab] = useState<Tab>(lastTab);
  lastTab = tab;
  const [tool, setTool] = useState<Tool>('select');
  const [selected, setSelected] = useState<Selection>(null);
  const [check, setCheck] = useState<Check | null>(null);
  const { nodes, edges } = model.diagram;
  const node = (name: string) => nodes.find((n) => n.name === name);

  // Whether it can be estimated, looked at again after each change.
  const version = JSON.stringify([model.text, model.options, nodes.map((n) => [n.name, n.kind]), state.data?.source, state.data?.variables.map((v) => [v.name, v.missing_values, v.ordinal])]);
  useEffect(() => {
    let live = true;
    const t = setTimeout(() => {
      call<Check>('check', { id: model.id }).then(
        (c) => live && setCheck(c),
        (e: Error) => live && say(e.message, true),
      );
    }, 120);
    return () => {
      live = false;
      clearTimeout(t);
    };
  }, [version, model.id, say]);

  // What was selected may be gone after a change.
  useEffect(() => {
    setSelected((s) => (!s ? s : 'node' in s ? (nodes.some((n) => n.name === s.node) ? s : null) : (edges.some((e) => sameEdge(e, s.edge)) ? s : null)));
  }, [nodes, edges]);

  const edit = useCallback((e: Record<string, unknown>) => act('edit', { id: model.id, edit: e }), [act, model.id]);

  const connect = async (a: DNode, b: DNode, kind: EdgeKind) => {
    const e: DEdge = { from: a.name, to: b.name, kind };
    if (await edit({ do: 'add', ...e })) {
      setSelected({ edge: e });
      say(`Added ${paramName(e)}.`);
    }
  };
  const place = async (name: string, kind: NodeKind, at?: [number, number]) => {
    if (await act('place', { id: model.id, name, kind, at: at ?? null })) {
      setSelected({ node: name });
      say(`Added ${name}.`);
      return true;
    }
    return false;
  };
  const placeLatent = async (at?: [number, number]) => {
    const name = await askText('New latent variable', 'Name', 'Add', '');
    if (name) await place(name, 'latent', at);
    setTool('select');
  };
  const remove = async (s: Selection) => {
    if (!s) return;
    const done = 'node' in s ? await edit({ do: 'remove_variable', name: s.node }) : await edit({ do: 'remove', from: s.edge.from, to: s.edge.to, kind: s.edge.kind });
    if (done) {
      setSelected(null);
      say(`Removed ${'node' in s ? s.node : paramName(s.edge)}. Undo brings it back.`);
    }
  };

  const mistake = draft === null ? model.mistake : null;
  const variables = state.data?.variables.filter((v) => v.numeric) ?? [];
  const tabs: [Tab, string][] = [
    ['diagram', 'Diagram'],
    ['syntax', 'Syntax'],
    ['paths', 'List of paths'],
  ];

  return (
    <main className="body model" data-help="drawing">
      <aside className="card pad scroll" aria-label="Models and variables">
        <ModelList manage />
        <h2 className="second">Variables</h2>
        {variables.length ? (
          <>
            <ul className="chips">
              {variables.map((v) => {
                const used = !!node(v.name);
                return (
                  <li key={v.name}>
                    <button type="button" className={`chip${used ? ' used' : ''}`} title={v.label || undefined} aria-label={used ? `${v.name}, in the model` : `Add ${v.name} to the diagram`} draggable={!used} onDragStart={(e) => e.dataTransfer.setData('text/plain', v.name)} onClick={() => (used ? setSelected({ node: v.name }) : void place(v.name, 'observed'))}>
                      {v.name}
                    </button>
                  </li>
                );
              })}
            </ul>
            <p className="muted small">Drag a variable onto the diagram, or click it to add it.</p>
          </>
        ) : (
          <p className="muted small">The variables of your data appear here. You can draw the model first and open the data after.</p>
        )}
      </aside>

      <section className="card center" aria-label={model.name}>
        <div className="tools">
          <div className="tabs" role="tablist" aria-label="Ways to see the model">
            {tabs.map(([id, label], k) => (
              <button
                key={id}
                type="button"
                role="tab"
                id={`tab-${id}`}
                aria-selected={tab === id}
                aria-controls="modelview"
                tabIndex={tab === id ? 0 : -1}
                onClick={() => setTab(id)}
                onKeyDown={(e) => {
                  const step = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
                  if (!step) return;
                  const to = tabs[(k + step + tabs.length) % tabs.length][0];
                  setTab(to);
                  document.getElementById(`tab-${to}`)?.focus();
                }}
              >
                {label}
              </button>
            ))}
          </div>
          {tab === 'diagram' && (
            <div className="toolset" role="toolbar" aria-label="Drawing tools">
              {TOOLS.map((t) => (
                <button key={t.id} type="button" className="btn" aria-pressed={tool === t.id} title={t.hint} onClick={() => setTool(t.id)}>
                  {t.label}
                </button>
              ))}
            </div>
          )}
        </div>
        {mistake && (
          <div className="mistake" role="alert">
            <Icon name="warn" />
            <span>
              {mistake.message}
              {tab === 'diagram' && ' The diagram shows the model as it was before the mistake.'}
            </span>
            {tab !== 'syntax' && (
              <button type="button" className="btn" onClick={() => setTab('syntax')}>
                Show the syntax
              </button>
            )}
          </div>
        )}
        <div className="modelview" id="modelview" data-help={tab === 'syntax' ? 'syntax' : 'drawing'} role="tabpanel" aria-labelledby={`tab-${tab}`}>
          {tab === 'diagram' && (
            <Canvas
              tool={tool}
              hint={TOOLS.find((t) => t.id === tool)!.hint}
              selected={selected}
              assumed={check?.assumed ?? []}
              variables={variables.map((v) => v.name)}
              onSelect={setSelected}
              onConnect={(a, b) => connect(a, b, tool === 'covariance' ? 'covariance' : inferKind(a, b))}
              onPlace={place}
              onPlaceLatent={placeLatent}
              onRemove={remove}
              onDone={() => setTool('select')}
            />
          )}
          {tab === 'syntax' && <SyntaxEditor />}
          {tab === 'paths' && <PathList variables={variables.map((v) => v.name)} onSelect={(e) => setSelected({ edge: e })} onAdd={(from, to, kind) => edit({ do: 'add', from, to, kind })} onRemove={(e) => remove({ edge: e })} />}
        </div>
      </section>

      <aside className="card pad scroll" aria-label="Details">
        <SelectedPanel selected={selected} onSelect={setSelected} onEdit={edit} onRemove={remove} />
        <h2 className="second">{check?.ready ? 'Ready to estimate' : 'Before you estimate'}</h2>
        <ul className="points" aria-live="polite">
          {check?.items.map((i) => (
            <li key={i.id} className={i.state === 'problem' ? 'problem' : i.state === 'note' ? 'review' : 'ok'}>
              <Icon name={i.state === 'ok' ? 'check' : i.state === 'note' ? 'info' : 'warn'} />
              <span>
                {i.state === 'problem' && <span className="sr">To do: </span>}
                {i.text}
              </span>
            </li>
          ))}
        </ul>
        <MethodPanel />
        {tab === 'diagram' && model.text.trim() && (
          <>
            <h2 className="second">Syntax</h2>
            <pre className="code">{model.text}</pre>
          </>
        )}
      </aside>
    </main>
  );
}
