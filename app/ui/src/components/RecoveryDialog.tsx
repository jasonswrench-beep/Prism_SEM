import { useApp } from '../context';
import { call } from '../bridge';
import { Modal } from './Modal';

export interface Lost {
  id: string;
  name: string;
  path: string | null;
  seconds_ago: number;
}

function ago(s: number): string {
  if (s < 3600) return `${Math.max(1, Math.round(s / 60))} min ago`;
  if (s < 172800) return `${Math.round(s / 3600)} h ago`;
  return `${Math.round(s / 86400)} days ago`;
}

/** Work that was not saved before the program last stopped. */
export function RecoveryDialog({ copies, onDone }: { copies: Lost[]; onDone: (rest: Lost[]) => void }) {
  const { act, go, say } = useApp();
  const open = async (c: Lost) => {
    onDone([]);
    if (await act('recover', { id: c.id })) {
      go('model');
      say(`Recovered ${c.name}. Save it to keep it.`);
    }
  };
  const drop = async (c: Lost) => {
    await call('discard_recovery', { id: c.id }).catch((e: Error) => say(e.message, true));
    onDone(copies.filter((x) => x.id !== c.id));
  };
  return (
    <Modal
      title="Unsaved work was found"
      onClose={() => onDone([])}
      width={560}
      footer={
        <button type="button" className="btn" onClick={() => onDone([])}>
          Decide later
        </button>
      }
    >
      <p>Prism SEM closed before this work was saved.</p>
      <ul className="lost">
        {copies.map((c) => (
          <li key={c.id}>
            <span>
              <b>{c.name}</b> <span className="muted">{ago(c.seconds_ago)}</span>
            </span>
            <button type="button" className="btn" onClick={() => drop(c)}>
              Delete
            </button>
            <button type="button" className="btn primary" onClick={() => open(c)}>
              Recover
            </button>
          </li>
        ))}
      </ul>
    </Modal>
  );
}
