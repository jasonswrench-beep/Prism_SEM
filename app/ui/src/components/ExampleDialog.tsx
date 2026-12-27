import { useEffect, useState } from 'react';
import { useApp } from '../context';
import { call } from '../bridge';
import { series } from '../format';
import { Modal } from './Modal';

interface Example {
  id: string;
  title: string;
  summary: string;
  models: string[];
}

/** Which of the example projects to open, and whether its models come with it. */
export function ExampleDialog({ first, onOpen, onClose }: { first?: string; onOpen: (id: string, models: boolean) => void; onClose: () => void }) {
  const { say } = useApp();
  const [list, setList] = useState<Example[]>([]);
  const [chosen, setChosen] = useState(first);
  const [models, setModels] = useState(true);
  useEffect(() => {
    call<Example[]>('examples').then(
      (x) => {
        setList(x);
        setChosen((c) => c ?? x[0].id);
      },
      (e: Error) => say(e.message, true),
    );
  }, [say]);
  const e = list.find((x) => x.id === chosen);
  return (
    <Modal
      title="Open an example"
      width={620}
      onClose={onClose}
      footer={
        <>
          <button type="button" className="btn" onClick={onClose}>
            Cancel
          </button>
          <button type="button" className="btn primary" disabled={!e} onClick={() => e && onOpen(e.id, models)}>
            Open
          </button>
        </>
      }
    >
      <p>These data were made up for learning. An example opens as a new project, so you can change anything in it.</p>
      <fieldset className="choices examples">
        <legend>Example</legend>
        {list.map((x) => (
          <label key={x.id}>
            <input type="radio" name="example" checked={x.id === chosen} data-autofocus={x.id === chosen || undefined} onChange={() => setChosen(x.id)} />
            <span>
              <b>{x.title}</b>
              <span className="hint">{x.summary}</span>
            </span>
          </label>
        ))}
      </fieldset>
      <label className="tick">
        <input type="checkbox" checked={models} onChange={(x) => setModels(x.target.checked)} />
        <span>
          Include the finished models
          <span className="hint">{e && (models ? `${series(e.models)}.` : 'Only the data. You draw the model yourself.')}</span>
        </span>
      </label>
    </Modal>
  );
}
