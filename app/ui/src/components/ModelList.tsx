import { useState } from 'react';
import { useApp } from '../context';
import type { Status } from '../types';
import { BuildDialog } from './BuildDialog';

export const STATUS: Record<Status, string> = { none: 'Not estimated yet', current: 'Results up to date', stale: 'Results out of date' };

/** The project's models, with what can be done to the one that is chosen. */
export function ModelList({ manage }: { manage?: boolean }) {
  const [building, setBuilding] = useState(false);
  const { state, model, act, choose, ask, askText } = useApp();
  const rename = async () => {
    const name = await askText('Rename model', 'Name', 'Rename', model.name);
    if (name) await act('rename_model', { id: model.id, name });
  };
  const remove = async () => {
    if (await ask(`Delete ${model.name}?`, 'The model and its results are taken out of the project. This can’t be undone.', [{ id: 'yes', label: 'Delete' }])) await act('delete_model', { id: model.id });
  };
  return (
    <>
      <h2>Models</h2>
      <ul className="models">
        {state.models.map((m) => (
          <li key={m.id}>
            <button type="button" aria-current={m.id === model.id ? 'true' : undefined} onClick={() => m.id !== model.id && choose(m.id)}>
              {m.name}
              <small className={m.status}>{STATUS[m.status]}</small>
            </button>
          </li>
        ))}
      </ul>
      {manage && (
        <div className="links">
          <button type="button" onClick={() => act('new_model')}>
            + New model
          </button>
          <button type="button" onClick={() => setBuilding(true)}>
            Build a model…
          </button>
          <button type="button" aria-label={`Copy ${model.name}`} onClick={() => act('copy_model', { id: model.id })}>
            Copy
          </button>
          <button type="button" aria-label={`Rename ${model.name}`} onClick={rename}>
            Rename
          </button>
          <button type="button" aria-label={`Delete ${model.name}`} onClick={remove}>
            Delete
          </button>
        </div>
      )}
      {building && <BuildDialog onClose={() => setBuilding(false)} />}
    </>
  );
}
